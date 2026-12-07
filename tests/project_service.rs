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
