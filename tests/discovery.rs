#![cfg(target_os = "linux")]

use std::{
    fs::{self, Permissions},
    io::ErrorKind,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use envy::{
    domain::project::{Project, Service},
    infrastructure::filesystem::GioDirectoryLister,
    services::environment_service::{
        EnvironmentService, FolderError, FolderListing, ProjectListing,
    },
};
use gio::prelude::*;

const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let root =
                std::env::temp_dir().join(format!("envy-discovery-{}-{id}", std::process::id()));
            match fs::create_dir(&root) {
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

fn uri(path: &Path) -> String {
    gio::File::for_path(path).uri().to_string()
}

fn write_file(path: &Path) {
    assert!(fs::write(path, SENTINEL).is_ok());
}

fn make_fifo(path: &Path) {
    let status = Command::new("mkfifo").arg(path).status();
    assert!(status.is_ok_and(|status| status.success()));
}

fn names(listing: &FolderListing) -> Vec<&str> {
    listing.entries().iter().map(|file| file.name()).collect()
}

fn discover_with_timeout(project: Project) -> ProjectListing {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let listing = EnvironmentService::new(GioDirectoryLister).discover(&project);
        let _ = sender.send(listing);
    });
    match receiver.recv_timeout(Duration::from_secs(5)) {
        Ok(listing) => listing,
        Err(_) => panic!("discovery blocked or panicked"),
    }
}

#[test]
fn discovers_dotenv_files_without_opening_them() {
    let dir = TempDir::new();
    let root = dir.path("root");
    let service = dir.path("service");
    let missing = dir.path("missing");
    assert!(fs::create_dir(&root).is_ok());
    assert!(fs::create_dir(&service).is_ok());

    for name in [
        ".env",
        ".env.2",
        ".env.10",
        ".env.production.local",
        ".env.example.txt",
        ".envrc",
        "service.env",
    ] {
        write_file(&root.join(name));
    }
    let locked = root.join(".env.locked");
    write_file(&locked);
    assert!(fs::set_permissions(&locked, Permissions::from_mode(0o000)).is_ok());

    assert!(fs::create_dir(root.join(".env.d")).is_ok());
    let node_modules = root.join("node_modules");
    let sub = root.join("sub");
    assert!(fs::create_dir(&node_modules).is_ok());
    assert!(fs::create_dir(&sub).is_ok());
    write_file(&node_modules.join(".env"));
    write_file(&sub.join(".env.sub"));

    assert!(symlink(".env", root.join(".env.link")).is_ok());
    assert!(symlink("does-not-exist", root.join(".env.dangling")).is_ok());
    make_fifo(&root.join(".env.pipe"));

    write_file(&service.join(".env"));
    write_file(&service.join(".env.local"));

    let project = Project::new("project", "Project", uri(&root))
        .with_service(Service::new("service", "Service", uri(&service)))
        .with_service(Service::new("missing", "Missing", uri(&missing)));

    // The FIFO must never be opened: a blocking read would time out here.
    let listing = discover_with_timeout(project);

    let root_names = names(listing.root());
    assert!(
        root_names
            == [
                ".env",
                ".env.2",
                ".env.10",
                ".env.dangling",
                ".env.link",
                ".env.locked",
                ".env.production.local",
                "service.env",
            ]
    );
    assert!(root_names.iter().filter(|name| **name == ".env").count() == 1);

    for absent in [
        ".envrc",
        ".env.example.txt",
        ".env.d",
        ".env.pipe",
        ".env.sub",
    ] {
        assert!(!root_names.contains(&absent));
    }

    for link in [".env.link", ".env.dangling"] {
        let file = listing
            .root()
            .entries()
            .iter()
            .find(|file| file.name() == link);
        assert!(file.is_some_and(|file| file.is_symlink()));
    }
    assert!(
        listing
            .root()
            .entries()
            .iter()
            .filter(|file| { file.name() != ".env.link" && file.name() != ".env.dangling" })
            .all(|file| !file.is_symlink())
    );

    let Some(service_listing) = listing.service("service") else {
        panic!("service folder was not listed");
    };
    assert!(names(service_listing) == [".env", ".env.local"]);

    assert!(matches!(
        listing.service("missing"),
        Some(FolderListing::Failed(FolderError::Missing))
    ));
    assert!(root_names.contains(&".env"));
}
