#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use envy::{
    infrastructure::project_store::TomlProjectStore, services::project_service::ProjectService,
};
use gio::prelude::*;

#[path = "common/project_temp_dir.rs"]
mod project_temp_dir;
use project_temp_dir::TempDir;

const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

#[derive(PartialEq, Eq)]
struct Entry {
    relative_path: PathBuf,
    size: u64,
    contents: Option<Vec<u8>>,
}

fn listing(root: &Path) -> Vec<Entry> {
    fn visit(root: &Path, directory: &Path, entries: &mut Vec<Entry>) {
        let Ok(items) = fs::read_dir(directory) else {
            panic!("could not read project directory");
        };
        for item in items {
            let Ok(item) = item else {
                panic!("could not read directory entry")
            };
            let path = item.path();
            let Ok(metadata) = item.metadata() else {
                panic!("could not read fixture metadata")
            };
            let Ok(relative_path) = path.strip_prefix(root) else {
                panic!("expected relative path")
            };
            let contents = if metadata.is_file() {
                let Ok(bytes) = fs::read(&path) else {
                    panic!("could not read fixture file")
                };
                Some(bytes)
            } else {
                None
            };
            entries.push(Entry {
                relative_path: relative_path.to_owned(),
                size: metadata.len(),
                contents,
            });
            if metadata.is_dir() {
                visit(root, &path, entries);
            }
        }
    }
    let mut entries = Vec::new();
    visit(root, root, &mut entries);
    entries.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    entries
}

#[test]
fn removing_project_preserves_the_recursive_folder_listing() {
    let temp = TempDir::new();
    let folder = temp.path(SENTINEL);
    let nested = folder.join("nested");
    assert!(fs::create_dir_all(&nested).is_ok());
    assert!(fs::write(folder.join(".env"), SENTINEL).is_ok());
    assert!(fs::write(nested.join("example.env"), format!("KEY={SENTINEL}\n")).is_ok());
    let before = listing(&folder);

    let config = temp.path("config/projects.toml");
    let service = ProjectService::new(Arc::new(TomlProjectStore::with_path(&config)));
    let project = service
        .add_project(&gio::File::for_path(&folder).uri())
        .expect("add project");
    assert!(service.remove_project(project.id()).is_ok());
    assert!(before == listing(&folder));

    let reloaded = ProjectService::new(Arc::new(TomlProjectStore::with_path(&config)));
    assert!(reloaded.projects().expect("load catalog").is_empty());
}

#[test]
fn service_folder_name_derives_from_path_and_rename_survives_reload() {
    let temp = TempDir::new();
    let folder = temp.path(SENTINEL);
    let name = format!("{SENTINEL} service");
    let nested = folder.join(&name);
    assert!(fs::create_dir_all(&nested).is_ok());

    let config = temp.path("config/projects.toml");
    let service = ProjectService::new(Arc::new(TomlProjectStore::with_path(&config)));
    let project = service
        .add_project(&gio::File::for_path(&folder).uri())
        .expect("add project");
    let registered = service
        .add_service(project.id(), &gio::File::for_path(&nested).uri())
        .expect("add service");
    assert!(registered.name() == name);
    assert!(
        service
            .rename_service(project.id(), registered.id(), SENTINEL)
            .is_ok()
    );
    drop(service);

    let reloaded = ProjectService::new(Arc::new(TomlProjectStore::with_path(&config)));
    let projects = reloaded.projects().expect("load catalog");
    let project = projects.first().expect("saved project");
    let current = project.services().first().expect("saved service");
    assert!(current.id() == registered.id() && current.name() == SENTINEL);
}

#[test]
fn environment_label_round_trips_by_exact_file_uri_and_automatic_removes_it() {
    use envy::domain::environment::EnvironmentLabel::{Development, Production};

    let temp = TempDir::new();
    let config = temp.path("config/projects.toml");
    let open_catalog = || ProjectService::new(Arc::new(TomlProjectStore::with_path(&config)));
    let service = open_catalog();
    let folder = format!("file:///project/{SENTINEL}");
    let service_folder = format!("{folder}/service");
    let file = format!("{folder}/.env.local");
    let other_file = format!("{service_folder}/.env.local");
    let project = service.add_project(&folder).expect("add project");
    assert!(service.add_service(project.id(), &service_folder).is_ok());
    assert!(
        service
            .set_environment_label(project.id(), &file, Some(Production))
            .is_ok()
    );
    assert!(
        service
            .set_environment_label(project.id(), &other_file, Some(Development))
            .is_ok()
    );
    let invalid_file = format!("{folder}/unregistered/.env.local");
    assert!(
        service
            .set_environment_label(project.id(), &invalid_file, Some(Production))
            .is_err()
    );

    let reloaded = open_catalog();
    let projects = reloaded.projects().expect("load catalog");
    let saved = projects.first().expect("project");
    assert!(saved.environment_label(&file) == Some(Production));
    assert!(saved.environment_label(&other_file) == Some(Development));
    assert!(saved.environment_label(&invalid_file).is_none());

    assert!(
        reloaded
            .set_environment_label(project.id(), &file, None)
            .is_ok()
    );
    let projects = open_catalog().projects().expect("reload catalog");
    let saved = projects.first().expect("project");
    assert!(saved.environment_label(&file).is_none());
    assert!(saved.environment_label(&other_file) == Some(Development));
    assert!(saved.environment_labels().len() == 1);
}

#[test]
fn environment_label_cannot_overwrite_a_read_only_catalog() {
    use envy::{
        domain::environment::EnvironmentLabel,
        services::{project_service::ProjectServiceError, project_store::ProjectStoreError},
    };

    let temp = TempDir::new();
    let config = temp.path("config/projects.toml");
    let service = ProjectService::new(Arc::new(TomlProjectStore::with_path(&config)));
    let project = service.add_project("file:///project").expect("add project");
    assert!(fs::write(&config, SENTINEL).is_ok());
    let file = "file:///project/.env";
    assert!(
        service
            .set_environment_label(project.id(), file, Some(EnvironmentLabel::Production))
            .is_err()
    );
    assert!(service.is_read_only());
    assert!(matches!(
        service.set_environment_label(project.id(), file, None),
        Err(ProjectServiceError::Store(ProjectStoreError::ReadOnly))
    ));
    assert!(fs::read(&config).is_ok_and(|bytes| bytes == SENTINEL.as_bytes()));
}

#[test]
fn environment_label_rejects_escaping_and_malformed_file_uris() {
    use envy::{
        domain::environment::EnvironmentLabel, services::project_service::ProjectServiceError,
    };

    let temp = TempDir::new();
    let config = temp.path("config/projects.toml");
    let service = ProjectService::new(Arc::new(TomlProjectStore::with_path(&config)));
    let folder = format!("file:///project/{SENTINEL}");
    let service_folder = format!("{folder}/service");
    let project = service.add_project(&folder).expect("add project");
    assert!(service.add_service(project.id(), &service_folder).is_ok());

    for uri in [
        "file:///",
        "file://remote/project/.env",
        "sftp:///project/.env",
        "relative/.env",
        format!("{folder}/").as_str(),
        format!("{folder}/.").as_str(),
        format!("{folder}/..").as_str(),
        format!("{folder}/unregistered/.env").as_str(),
        format!("{folder}/service/sub/.env").as_str(),
        format!("{folder}/service/../.env").as_str(),
    ] {
        assert!(
            matches!(
                service.set_environment_label(
                    project.id(),
                    uri,
                    Some(EnvironmentLabel::Production)
                ),
                Err(ProjectServiceError::InvalidFolder | ProjectServiceError::NotFound)
            ),
            "uri kind must be rejected"
        );
    }

    // The catalog is keyed by the exact URI; a registered folder is enough
    // and the file itself may not exist on disk yet.
    let root_file = format!("{folder}/.env");
    let service_file = format!("{service_folder}/.env");
    let encoded_file = format!("{folder}/.en%76");
    assert!(
        service
            .set_environment_label(project.id(), &root_file, Some(EnvironmentLabel::Production))
            .is_ok()
    );
    assert!(
        service
            .set_environment_label(
                project.id(),
                &service_file,
                Some(EnvironmentLabel::Development)
            )
            .is_ok()
    );
    assert!(
        service
            .set_environment_label(project.id(), &encoded_file, Some(EnvironmentLabel::Staging))
            .is_ok()
    );

    let saved = service.projects().expect("catalog");
    let saved = saved.first().expect("project");
    assert!(saved.environment_label(&root_file) == Some(EnvironmentLabel::Production));
    assert!(saved.environment_label(&service_file) == Some(EnvironmentLabel::Development));
    // A percent-encoded spelling is its own key and never shadows `.env`.
    assert!(saved.environment_label(&encoded_file) == Some(EnvironmentLabel::Staging));
    assert!(saved.environment_labels().len() == 3);

    // A legacy host spelling is stored under the canonical URI, so it
    // replaces the label of the same file instead of adding an entry.
    let legacy_file = format!(
        "FILE://localhost/{}",
        root_file.trim_start_matches("file:///")
    );
    assert!(
        service
            .set_environment_label(project.id(), &legacy_file, Some(EnvironmentLabel::Other))
            .is_ok()
    );
    let saved = service.projects().expect("catalog");
    let saved = saved.first().expect("project");
    assert!(saved.environment_label(&root_file) == Some(EnvironmentLabel::Other));
    assert!(saved.environment_label(&legacy_file).is_none());
    assert!(saved.environment_labels().len() == 3);
}

#[test]
fn removing_a_service_keeps_its_labels_but_removing_the_project_drops_them() {
    use envy::domain::environment::EnvironmentLabel;

    let temp = TempDir::new();
    let config = temp.path("config/projects.toml");
    let open_catalog = || ProjectService::new(Arc::new(TomlProjectStore::with_path(&config)));
    let service = open_catalog();
    let folder = format!("file:///project/{SENTINEL}");
    let service_folder = format!("{folder}/service");
    let project = service.add_project(&folder).expect("add project");
    let registered = service
        .add_service(project.id(), &service_folder)
        .expect("add service");
    let file = format!("{service_folder}/.env");
    assert!(
        service
            .set_environment_label(project.id(), &file, Some(EnvironmentLabel::Production))
            .is_ok()
    );

    // The label outlives the service entry: it is orphaned, not deleted.
    assert!(
        service
            .remove_service(project.id(), registered.id())
            .is_ok()
    );
    let saved = service.projects().expect("catalog");
    let saved = saved.first().expect("project");
    assert!(saved.environment_label(&file) == Some(EnvironmentLabel::Production));
    // While the folder is unregistered the label can no longer be edited.
    assert!(
        service
            .set_environment_label(project.id(), &file, Some(EnvironmentLabel::Staging))
            .is_err()
    );

    // Re-registering the same folder resurrects the stored label.
    assert!(service.add_service(project.id(), &service_folder).is_ok());
    let saved = service.projects().expect("catalog");
    let saved = saved.first().expect("project");
    assert!(saved.environment_label(&file) == Some(EnvironmentLabel::Production));

    // Removing the whole project drops its labels with it.
    assert!(service.remove_project(project.id()).is_ok());
    assert!(
        open_catalog()
            .projects()
            .expect("reload catalog")
            .is_empty()
    );
}

#[test]
fn labels_are_per_project_for_a_folder_shared_by_two_projects() {
    use envy::domain::environment::EnvironmentLabel;

    let temp = TempDir::new();
    let config = temp.path("config/projects.toml");
    let service = ProjectService::new(Arc::new(TomlProjectStore::with_path(&config)));
    let first = service.add_project("file:///first").expect("add project");
    let second = service.add_project("file:///second").expect("add project");
    let shared = format!("file:///shared/{SENTINEL}");
    assert!(service.add_service(first.id(), &shared).is_ok());
    assert!(service.add_service(second.id(), &shared).is_ok());
    let file = format!("{shared}/.env");

    assert!(
        service
            .set_environment_label(first.id(), &file, Some(EnvironmentLabel::Production))
            .is_ok()
    );
    let saved = service.projects().expect("catalog");
    let first = saved.first().expect("first project");
    let second = saved.last().expect("second project");
    assert!(first.environment_label(&file) == Some(EnvironmentLabel::Production));
    // The second project shows the same file without the first project's label.
    assert!(second.environment_label(&file).is_none());
    // Each project can hold a different correction for the same file.
    assert!(
        service
            .set_environment_label(second.id(), &file, Some(EnvironmentLabel::Staging))
            .is_ok()
    );
    let saved = service.projects().expect("catalog");
    let first = saved.first().expect("first project");
    let second = saved.last().expect("second project");
    assert!(first.environment_label(&file) == Some(EnvironmentLabel::Production));
    assert!(second.environment_label(&file) == Some(EnvironmentLabel::Staging));
}

#[test]
fn hand_edited_catalog_with_unknown_kind_or_missing_file_stays_ignored_but_rewritable() {
    use envy::{
        domain::{
            environment::EnvironmentLabel,
            project::{Catalog, FileLabel, Project},
        },
        services::project_store::ProjectStore,
    };

    let temp = TempDir::new();
    let config = temp.path("config/projects.toml");
    let folder = format!("file:///work/{SENTINEL}");
    let file = format!("{folder}/.env.production");
    let missing = format!("{folder}/.env.staging");
    let store = TomlProjectStore::with_path(&config);
    assert!(
        store
            .save(&Catalog::with_projects(vec![
                Project::new("project", "Project", folder.clone(),)
                    .with_label(FileLabel::new(file.clone(), "qa"))
                    .with_label(FileLabel::new(missing.clone(), "production"))
            ]))
            .is_ok()
    );

    let service = ProjectService::new(Arc::new(TomlProjectStore::with_path(&config)));
    let saved = service.projects().expect("catalog");
    let saved = saved.first().expect("project");
    // Both hand-written entries survive validation; nothing is dropped.
    assert!(saved.environment_labels().len() == 2);
    // An unknown kind is ignored, so the UI falls back to inference.
    assert!(saved.environment_label(&file).is_none());
    // A label for a file that is not on disk still answers by exact key.
    assert!(saved.environment_label(&missing) == Some(EnvironmentLabel::Production));

    // A stale-kind entry never blocks ordinary catalog mutations, and such
    // a mutation round-trips the hand-written entries unchanged.
    assert!(service.rename_project("project", SENTINEL).is_ok());
    let saved = service.projects().expect("catalog");
    let saved = saved.first().expect("project");
    assert!(saved.environment_labels().len() == 2);
    assert!(saved.name() == SENTINEL);
    assert!(saved.environment_label(&missing) == Some(EnvironmentLabel::Production));

    // Correcting the file replaces the unknown-kind entry in place.
    assert!(
        service
            .set_environment_label("project", &file, Some(EnvironmentLabel::Development))
            .is_ok()
    );
    let saved = service.projects().expect("catalog");
    let saved = saved.first().expect("project");
    assert!(saved.environment_label(&file) == Some(EnvironmentLabel::Development));
    assert!(saved.environment_labels().len() == 2);
    // Automatic removes even an unknown-kind entry.
    assert!(
        service
            .set_environment_label("project", &missing, None)
            .is_ok()
    );
    let saved = service.projects().expect("catalog");
    let saved = saved.first().expect("project");
    assert!(saved.environment_labels().len() == 1);
}

#[test]
fn concurrent_label_writes_on_one_catalog_all_persist() {
    use envy::domain::environment::EnvironmentLabel::{Development, Other, Production, Staging};

    let temp = TempDir::new();
    let config = temp.path("config/projects.toml");
    let service = ProjectService::new(Arc::new(TomlProjectStore::with_path(&config)));
    let folder = format!("file:///project/{SENTINEL}");
    let project = service.add_project(&folder).expect("add project");
    let kinds = [Development, Staging, Production, Other];
    let files: Vec<String> = (0..8)
        .map(|index| format!("{folder}/{index}.env"))
        .collect();
    std::thread::scope(|scope| {
        for (index, file) in files.iter().enumerate() {
            let service = &service;
            let project_id = project.id();
            let label = kinds[index % kinds.len()];
            scope.spawn(move || {
                assert!(
                    service
                        .set_environment_label(project_id, file, Some(label))
                        .is_ok()
                );
            });
        }
    });
    let saved = service.projects().expect("catalog");
    let saved = saved.first().expect("project");
    assert!(saved.environment_labels().len() == files.len());
    for (index, file) in files.iter().enumerate() {
        let expected = kinds[index % kinds.len()];
        assert!(saved.environment_label(file) == Some(expected));
    }
}
