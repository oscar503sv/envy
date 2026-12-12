//! TOML project catalog at `$XDG_CONFIG_HOME/envy/projects.toml`.
//!
//! The catalog never holds variable values. Safe saving uses a private staging
//! file in the same directory, `fsync`, and an atomic rename. After a failed
//! load the store refuses to overwrite the file for the rest of the session.

use std::{
    fmt,
    fs::OpenOptions,
    io::{self, ErrorKind, Read},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::atomic::{AtomicU8, Ordering},
};

use gio::glib;

use crate::{
    domain::project::{Catalog, ValidatedCatalog},
    services::project_store::{ProjectStore, ProjectStoreError},
};

const DEFAULT_DIR_NAME: &str = "envy";
const DEFAULT_FILE_NAME: &str = "projects.toml";
/// A catalog above this size cannot be a reasonable project list and would
/// only amplify memory use from a corrupt or hostile file.
const MAX_CATALOG_SIZE: u64 = 1024 * 1024;

const UNLOADED: u8 = 0;
const LOADED: u8 = 1;
const READ_ONLY: u8 = 2;

/// File-backed store. The path is injectable for tests and for a future
/// sandbox-specific location; the default follows `glib::user_config_dir()`.
pub struct TomlProjectStore {
    path: PathBuf,
    state: AtomicU8,
}

impl TomlProjectStore {
    pub fn new() -> Self {
        Self::with_path(
            glib::user_config_dir()
                .join(DEFAULT_DIR_NAME)
                .join(DEFAULT_FILE_NAME),
        )
    }

    pub fn with_path(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            state: AtomicU8::new(UNLOADED),
        }
    }

    fn ensure_loaded(&self) -> Result<(), ProjectStoreError> {
        if self.state.load(Ordering::Acquire) == UNLOADED {
            self.load()?;
        }
        Ok(())
    }

    fn read_catalog(&self) -> Result<ValidatedCatalog, ProjectStoreError> {
        let file = match OpenOptions::new()
            .read(true)
            // `O_NONBLOCK` keeps a FIFO planted at the path from blocking the
            // open before the file-type check below can reject it.
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(&self.path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Catalog::new().validate().map_err(ProjectStoreError::from);
            }
            Err(error) => return Err(read_error(error)),
        };
        // `O_NOFOLLOW` already rejected a symlink; this also rejects devices
        // and FIFOs that could stream unbounded data.
        let metadata = file.metadata().map_err(read_error)?;
        if !metadata.file_type().is_file() {
            return Err(ProjectStoreError::Read(ErrorKind::InvalidInput));
        }
        if metadata.len() > MAX_CATALOG_SIZE {
            return Err(ProjectStoreError::TooLarge);
        }
        // The file can grow after `fstat`, so the read itself is bounded too.
        let mut text = String::new();
        file.take(MAX_CATALOG_SIZE + 1)
            .read_to_string(&mut text)
            .map_err(read_error)?;
        if text.len() as u64 > MAX_CATALOG_SIZE {
            return Err(ProjectStoreError::TooLarge);
        }
        Catalog::from_toml(&text).map_err(ProjectStoreError::from)
    }

    fn write_catalog(&self, content: &[u8]) -> Result<(), ProjectStoreError> {
        if content.len() as u64 > MAX_CATALOG_SIZE {
            return Err(ProjectStoreError::TooLarge);
        }
        super::private_file::atomic_write_private(&self.path, content).map_err(|error| {
            if error.raw_os_error() == Some(libc::ELOOP) {
                ProjectStoreError::Symlink
            } else {
                ProjectStoreError::Write(error.kind())
            }
        })
    }
}

impl Default for TomlProjectStore {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for TomlProjectStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TomlProjectStore").finish_non_exhaustive()
    }
}

impl ProjectStore for TomlProjectStore {
    fn load(&self) -> Result<ValidatedCatalog, ProjectStoreError> {
        let result = self.read_catalog();
        if result.is_ok() {
            // Read-only is sticky: a later successful read must not re-enable
            // overwriting a file that was corrupt during this session.
            let _ =
                self.state
                    .compare_exchange(UNLOADED, LOADED, Ordering::AcqRel, Ordering::Acquire);
        } else {
            self.state.store(READ_ONLY, Ordering::Release);
        }
        result
    }

    fn is_read_only(&self) -> bool {
        self.state.load(Ordering::Acquire) == READ_ONLY
    }

    fn save(&self, catalog: &Catalog) -> Result<(), ProjectStoreError> {
        self.ensure_loaded()?;
        if self.is_read_only() {
            return Err(ProjectStoreError::ReadOnly);
        }
        // The file may have been edited by hand or by a newer Envy since the
        // session loaded it; never replace a catalog that no longer validates.
        if let Err(error) = self.read_catalog() {
            self.state.store(READ_ONLY, Ordering::Release);
            return Err(error);
        }
        let text = catalog.to_toml()?;
        self.write_catalog(text.as_bytes())
    }
}

fn read_error(error: io::Error) -> ProjectStoreError {
    if error.raw_os_error() == Some(libc::ELOOP) {
        ProjectStoreError::Symlink
    } else {
        ProjectStoreError::Read(error.kind())
    }
}
