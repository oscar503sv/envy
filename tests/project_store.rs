#![cfg(target_os = "linux")]

use std::{
    fs,
    io::ErrorKind,
    os::unix::fs::{DirBuilderExt, MetadataExt, symlink},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use envy::{
    domain::project::{Catalog, CatalogError, FileLabel, Project, Service},
    infrastructure::project_store::{ProjectStore, ProjectStoreError, TomlProjectStore},
};

// The library's unit-test constant is private to the crate.
const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let base = std::env::temp_dir();
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let root = base.join(format!("envy-t055-{}-{id}", std::process::id()));
            match fs::DirBuilder::new().mode(0o700).create(&root) {
                Ok(()) => return Self(root),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(_) => panic!("cannot create test directory"),
            }
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn prepare_file(path: &Path, content: &[u8]) -> Vec<u8> {
    let directory = match path.parent() {
        Some(directory) => directory,
        None => panic!("test path has no parent"),
    };
    assert!(
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(directory)
            .is_ok()
    );
    assert!(fs::write(path, content).is_ok());
    content.to_vec()
}

fn file_uri(path: &Path) -> String {
    format!("file://{}", path.display())
}

#[test]
fn saves_and_restores_catalog_with_private_permissions() {
    let temp = TempDir::new();
    let path = temp.path("envy/projects.toml");
    let store = TomlProjectStore::with_path(&path);

    let folder = file_uri(&temp.path("medicore"));
    let service_folder = format!("{folder}/backend");
    let env_file = format!("{service_folder}/.env.production");
    let catalog = Catalog::with_projects(vec![
        Project::new("project-medicore", "Medicore", &folder)
            .with_service(Service::new("service-backend", "Backend", &service_folder))
            .with_label(FileLabel::new(&env_file, "production"))
            .with_last_view(&env_file),
    ]);

    assert!(store.save(&catalog).is_ok());

    let file_mode = fs::metadata(&path).unwrap().mode() & 0o777;
    assert!(file_mode == 0o600);
    let directory_mode = fs::metadata(temp.path("envy")).unwrap().mode() & 0o777;
    assert!(directory_mode == 0o700);

    let loaded = store.load().unwrap();
    assert!(loaded.duplicates_dropped() == 0);
    let projects = loaded.catalog().projects();
    assert!(projects.len() == 1);
    let project = &projects[0];
    assert!(project.id() == "project-medicore");
    assert!(project.name() == "Medicore");
    assert!(project.uri() == folder.as_str());
    assert!(project.last_view() == Some(env_file.as_str()));
    assert!(project.services().len() == 1);
    assert!(project.services()[0].name() == "Backend");
    assert!(project.services()[0].uri() == service_folder.as_str());
    assert!(project.environment_labels().len() == 1);
    assert!(project.environment_labels()[0].kind() == "production");
    assert!(project.environment_labels()[0].file_uri() == env_file.as_str());

    assert!(store.save(&Catalog::new()).is_ok());
    let emptied = store.load().unwrap();
    assert!(emptied.catalog().projects().is_empty());
}

#[test]
fn missing_file_loads_an_empty_catalog() {
    let temp = TempDir::new();
    let path = temp.path("envy/projects.toml");
    let store = TomlProjectStore::with_path(&path);

    let loaded = store.load().unwrap();
    assert!(loaded.catalog().projects().is_empty());
    assert!(fs::symlink_metadata(&path).is_err());
}

#[test]
fn refuses_to_overwrite_a_corrupt_catalog() {
    let temp = TempDir::new();
    let path = temp.path("envy/projects.toml");
    let original = prepare_file(&path, b"schema_version = 1\n[[projects]\n");
    let store = TomlProjectStore::with_path(&path);

    assert!(matches!(
        store.load(),
        Err(ProjectStoreError::Catalog(CatalogError::MalformedToml))
    ));
    assert!(matches!(
        store.save(&Catalog::new()),
        Err(ProjectStoreError::ReadOnly)
    ));

    let after = fs::read(&path).unwrap();
    assert!(after == original);

    // Read-only is sticky even if the file is repaired during the session.
    let repaired = b"schema_version = 1\n".to_vec();
    assert!(fs::write(&path, &repaired).is_ok());
    assert!(store.load().is_ok());
    assert!(matches!(
        store.save(&Catalog::new()),
        Err(ProjectStoreError::ReadOnly)
    ));
    assert!(fs::read(&path).unwrap() == repaired);
}

#[test]
fn refuses_to_overwrite_a_future_schema_version() {
    let temp = TempDir::new();
    let path = temp.path("envy/projects.toml");
    let original = prepare_file(&path, b"schema_version = 2\n");
    let store = TomlProjectStore::with_path(&path);

    assert!(matches!(
        store.load(),
        Err(ProjectStoreError::Catalog(
            CatalogError::UnsupportedSchemaVersion { found: 2 }
        ))
    ));
    assert!(matches!(
        store.save(&Catalog::new()),
        Err(ProjectStoreError::ReadOnly)
    ));

    let after = fs::read(&path).unwrap();
    assert!(after == original);
}

#[test]
fn refuses_to_overwrite_an_oversized_catalog() {
    let temp = TempDir::new();
    let path = temp.path("envy/projects.toml");
    let oversized = vec![b'a'; 2 * 1024 * 1024];
    let original = prepare_file(&path, &oversized);
    let store = TomlProjectStore::with_path(&path);

    assert!(matches!(store.load(), Err(ProjectStoreError::TooLarge)));
    assert!(matches!(
        store.save(&Catalog::new()),
        Err(ProjectStoreError::ReadOnly)
    ));

    let after = fs::read(&path).unwrap();
    assert!(after == original);
}

#[test]
fn refuses_a_symlink_destination_and_keeps_its_target() {
    let temp = TempDir::new();
    let path = temp.path("envy/projects.toml");
    assert!(
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(temp.path("envy"))
            .is_ok()
    );
    let store = TomlProjectStore::with_path(&path);
    assert!(store.load().is_ok());

    let target = temp.path("target.toml");
    let original = b"schema_version = 1\n".to_vec();
    assert!(fs::write(&target, &original).is_ok());
    assert!(symlink(&target, &path).is_ok());

    assert!(matches!(
        store.save(&Catalog::new()),
        Err(ProjectStoreError::Symlink)
    ));
    assert!(
        fs::symlink_metadata(&path)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert!(fs::read(&target).unwrap() == original);

    let fresh = TomlProjectStore::with_path(&path);
    assert!(matches!(fresh.load(), Err(ProjectStoreError::Symlink)));
    assert!(matches!(
        fresh.save(&Catalog::new()),
        Err(ProjectStoreError::ReadOnly)
    ));
}

#[test]
fn catalog_never_contains_dotenv_values() {
    let temp = TempDir::new();
    let project_folder = temp.path("medicore");
    let env_file = project_folder.join(".env");
    assert!(fs::create_dir(&project_folder).is_ok());
    let document = format!("DATABASE_PASSWORD={SENTINEL}\n");
    assert!(fs::write(&env_file, document).is_ok());
    assert!(fs::read_to_string(&env_file).unwrap().contains(SENTINEL));

    let folder = file_uri(&project_folder);
    let env_uri = file_uri(&env_file);
    let catalog = Catalog::with_projects(vec![
        Project::new(
            "project-medicore",
            "Medicore production credentials",
            &folder,
        )
        .with_label(FileLabel::new(&env_uri, "production"))
        .with_last_view(&env_uri),
    ]);

    let path = temp.path("envy/projects.toml");
    let store = TomlProjectStore::with_path(&path);
    assert!(store.save(&catalog).is_ok());

    let content = fs::read_to_string(&path).unwrap();
    assert!(!content.contains(SENTINEL));
    assert!(content.contains("Medicore production credentials"));
    assert!(content.contains(&folder));
}

#[test]
fn refuses_to_overwrite_a_catalog_changed_after_loading() {
    let temp = TempDir::new();
    let path = temp.path("envy/projects.toml");
    let store = TomlProjectStore::with_path(&path);
    assert!(store.load().is_ok());
    assert!(store.save(&Catalog::new()).is_ok());

    let newer = b"schema_version = 2\n".to_vec();
    assert!(fs::write(&path, &newer).is_ok());

    assert!(matches!(
        store.save(&Catalog::new()),
        Err(ProjectStoreError::Catalog(
            CatalogError::UnsupportedSchemaVersion { found: 2 }
        ))
    ));
    assert!(fs::read(&path).unwrap() == newer);
    assert!(matches!(
        store.save(&Catalog::new()),
        Err(ProjectStoreError::ReadOnly)
    ));
}

#[test]
fn a_fifo_at_the_catalog_path_fails_without_blocking() {
    let temp = TempDir::new();
    assert!(
        fs::DirBuilder::new()
            .mode(0o700)
            .create(temp.path("envy"))
            .is_ok()
    );
    let path = temp.path("envy/projects.toml");
    let status = std::process::Command::new("mkfifo").arg(&path).status();
    assert!(matches!(status, Ok(status) if status.success()));

    let (sender, receiver) = std::sync::mpsc::channel();
    let worker_path = path.clone();
    std::thread::spawn(move || {
        let store = TomlProjectStore::with_path(&worker_path);
        let _ = sender.send(matches!(
            store.load(),
            Err(ProjectStoreError::Read(ErrorKind::InvalidInput))
        ));
    });
    let outcome = receiver.recv_timeout(std::time::Duration::from_secs(5));
    // Unblock a stuck reader so the test process can still exit.
    if outcome.is_err() {
        let _ = fs::OpenOptions::new().write(true).open(&path);
    }
    assert!(matches!(outcome, Ok(true)));
}
