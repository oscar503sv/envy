use std::{
    fs,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt, symlink},
    process::Command,
};

use crate::{
    infrastructure::state_store::TomlStateStore,
    services::state_store::{StateStore, WorkspaceState},
};

#[path = "../../tests/common/project_temp_dir.rs"]
mod project_temp_dir;
use project_temp_dir::TempDir;

use crate::test_support::SENTINEL;

#[test]
fn round_trip_keeps_state_private() {
    let temp = TempDir::new();
    let path = temp.path("envy/state.toml");
    let store = TomlStateStore::with_path(&path);
    let uri = format!("file:///test/{SENTINEL}/.env");
    assert!(store.save(&WorkspaceState::new(uri.clone())).is_ok());
    let Some(loaded) = store.load() else {
        panic!("state should load");
    };
    assert!(loaded.last_file() == Some(uri.as_str()));
    assert!(!format!("{loaded:?}").contains(SENTINEL));
    assert!(fs::metadata(path).is_ok_and(|metadata| metadata.mode() & 0o777 == 0o600));
    assert!(fs::metadata(temp.path("envy")).is_ok_and(|metadata| metadata.mode() & 0o777 == 0o700));
}

#[test]
fn missing_state_does_not_create_a_directory() {
    let temp = TempDir::new();
    let store = TomlStateStore::with_path(temp.path("envy/state.toml"));
    assert!(store.load().is_none());
    assert!(!temp.path("envy").exists());
}

#[test]
fn invalid_state_is_ignored_and_can_be_replaced() {
    let temp = TempDir::new();
    let path = temp.path("state.toml");
    let store = TomlStateStore::with_path(&path);
    let uri = format!("file:///test/{SENTINEL}/.env");
    for text in [
        format!("last_file = \"{SENTINEL}"),
        format!("schema_version = 1\nunknown = \"{SENTINEL}\""),
        format!("schema_version = 2\nlast_file = \"{uri}\""),
        format!("schema_version = 1\nlast_file = \"{SENTINEL}\""),
        format!("schema_version = 1\nlast_file = \"{uri}%xx\""),
        format!(
            "schema_version = 1\nlast_file = \"{uri}\"\n# {}",
            "x".repeat(64 * 1024)
        ),
    ] {
        assert!(fs::write(&path, text).is_ok());
        assert!(store.load().is_none());
        assert!(store.save(&WorkspaceState::new(uri.clone())).is_ok());
        assert!(
            store
                .load()
                .is_some_and(|state| state.last_file() == Some(uri.as_str()))
        );
    }
    assert!(fs::write(&path, "schema_version = 1\n").is_ok());
    assert!(
        store
            .load()
            .is_some_and(|state| state.last_file().is_none())
    );
}

#[test]
fn refuses_symlink_and_redacts_write_errors() {
    let temp = TempDir::new();
    let path = temp.path(SENTINEL);
    let target = temp.path("target.toml");
    let uri = format!("file:///test/{SENTINEL}/.env");
    let state = WorkspaceState::new(uri);
    let store = TomlStateStore::with_path(&path);
    let target_store = TomlStateStore::with_path(&target);
    assert!(target_store.save(&state).is_ok());
    let original = fs::read(&target).ok();
    assert!(symlink(&target, &path).is_ok());
    assert!(store.load().is_none());
    let Err(error) = store.save(&state) else {
        panic!("state write should refuse symlink");
    };
    assert!(!format!("{error:?} {error}").contains(SENTINEL));
    assert!(fs::read(&target).ok() == original);
    assert!(fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_symlink()));
}

#[test]
fn fifo_load_finishes_without_a_writer() {
    let temp = TempDir::new();
    let path = temp.path("fifo");
    assert!(
        Command::new("mkfifo")
            .arg(&path)
            .status()
            .is_ok_and(|status| status.success())
    );
    let store = TomlStateStore::with_path(path);
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(store.load().is_none());
    });
    assert!(
        receiver
            .recv_timeout(std::time::Duration::from_secs(2))
            .ok()
            == Some(true)
    );
}

#[test]
fn load_ignores_a_directory_and_an_unreadable_state() {
    let temp = TempDir::new();
    let path = temp.path("state-dir");
    assert!(fs::create_dir(&path).is_ok());
    assert!(TomlStateStore::with_path(&path).load().is_none());

    let locked = temp.path("locked.toml");
    assert!(fs::write(&locked, b"schema_version = 1\n").is_ok());
    assert!(fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).is_ok());
    // Root ignores file modes, so only assert when the open is really denied.
    if fs::OpenOptions::new().read(true).open(&locked).is_err() {
        assert!(TomlStateStore::with_path(&locked).load().is_none());
    }
}

#[test]
fn load_rejects_relative_remote_and_decorated_uris() {
    let temp = TempDir::new();
    let path = temp.path("state.toml");
    let store = TomlStateStore::with_path(&path);
    for text in [
        format!("schema_version = 1\nlast_file = \"file:{SENTINEL}\""),
        format!("schema_version = 1\nlast_file = \"file://host/{SENTINEL}\""),
        format!("schema_version = 1\nlast_file = \"file:///{SENTINEL}.env?query=1\""),
        format!("schema_version = 1\nlast_file = \"file:///{SENTINEL}.env#frag\""),
    ] {
        assert!(fs::write(&path, text).is_ok());
        assert!(store.load().is_none());
    }
}

#[test]
fn save_rejects_a_state_that_cannot_be_a_uri() {
    let temp = TempDir::new();
    let path = temp.path("envy/state.toml");
    let store = TomlStateStore::with_path(&path);
    let state = WorkspaceState::new(format!("{SENTINEL} is not a uri"));
    let Err(error) = store.save(&state) else {
        panic!("save should reject a state without a valid URI");
    };
    assert!(!format!("{error:?} {error}").contains(SENTINEL));
    assert!(!path.exists());
    assert!(!temp.path("envy").exists());
}

#[test]
fn save_refuses_a_parent_that_is_a_regular_file() {
    let temp = TempDir::new();
    let blocked = temp.path("blocked");
    assert!(fs::write(&blocked, b"not a directory").is_ok());
    let store = TomlStateStore::with_path(blocked.join("state.toml"));
    let state = WorkspaceState::new(format!("file:///{SENTINEL}/.env"));
    let Err(error) = store.save(&state) else {
        panic!("save behind a regular file should fail");
    };
    assert!(!format!("{error:?} {error}").contains(SENTINEL));
    assert!(fs::symlink_metadata(&blocked).is_ok_and(|metadata| metadata.is_file()));
}

#[test]
fn save_tightens_an_existing_state_directory() {
    let temp = TempDir::new();
    let directory = temp.path("envy");
    assert!(fs::create_dir(&directory).is_ok());
    assert!(fs::set_permissions(&directory, fs::Permissions::from_mode(0o777)).is_ok());
    let state = WorkspaceState::new(format!("file:///{SENTINEL}/.env"));
    assert!(
        TomlStateStore::with_path(directory.join("state.toml"))
            .save(&state)
            .is_ok()
    );
    assert!(fs::metadata(&directory).is_ok_and(|metadata| metadata.mode() & 0o777 == 0o700));
}

#[test]
fn save_refuses_a_fifo_without_hanging() {
    let temp = TempDir::new();
    let path = temp.path("fifo");
    assert!(
        Command::new("mkfifo")
            .arg(&path)
            .status()
            .is_ok_and(|status| status.success())
    );
    let store = TomlStateStore::with_path(&path);
    let state = WorkspaceState::new(format!("file:///{SENTINEL}/.env"));
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(store.save(&state).is_err());
    });
    assert!(
        receiver
            .recv_timeout(std::time::Duration::from_secs(2))
            .ok()
            == Some(true)
    );
    assert!(fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.file_type().is_fifo()));
}
