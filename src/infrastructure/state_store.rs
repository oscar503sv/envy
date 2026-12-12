use std::{fs::OpenOptions, io::Read, os::unix::fs::OpenOptionsExt, path::PathBuf};

use crate::services::state_store::{StateStore, StateWriteError, WorkspaceState};

use super::private_file::atomic_write_private;

const MAX_STATE_SIZE: u64 = 64 * 1024;

pub struct TomlStateStore {
    path: PathBuf,
}

impl TomlStateStore {
    pub fn new() -> Self {
        Self::with_path(gio::glib::user_state_dir().join("envy").join("state.toml"))
    }

    pub fn with_path(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

impl Default for TomlStateStore {
    fn default() -> Self {
        Self::new()
    }
}

impl StateStore for TomlStateStore {
    fn load(&self) -> Option<WorkspaceState> {
        let file = OpenOptions::new()
            .read(true)
            // A FIFO must not block the worker before the metadata check.
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(&self.path)
            .ok()?;
        let metadata = file.metadata().ok()?;
        if !metadata.is_file() || metadata.len() > MAX_STATE_SIZE {
            return None;
        }
        let mut text = String::new();
        file.take(MAX_STATE_SIZE + 1)
            .read_to_string(&mut text)
            .ok()?;
        if text.len() as u64 > MAX_STATE_SIZE {
            return None;
        }
        let state: WorkspaceState = toml::from_str(&text).ok()?;
        is_valid(&state).then_some(state)
    }

    fn save(&self, state: &WorkspaceState) -> Result<(), StateWriteError> {
        if !is_valid(state) {
            return Err(StateWriteError);
        }
        let text = toml::to_string(state).map_err(|_| StateWriteError)?;
        if text.len() as u64 > MAX_STATE_SIZE {
            return Err(StateWriteError);
        }
        atomic_write_private(&self.path, text.as_bytes()).map_err(|_| StateWriteError)
    }
}

fn is_valid(state: &WorkspaceState) -> bool {
    state.is_valid()
        && state.last_file().is_none_or(|uri| {
            gio::glib::Uri::parse(uri, gio::glib::UriFlags::ENCODED_PATH)
                .is_ok_and(|uri| uri.query().is_none() && uri.fragment().is_none())
        })
}

#[cfg(test)]
#[path = "state_store_test.rs"]
mod tests;
