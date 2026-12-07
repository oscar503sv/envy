//! TOML project catalog at `$XDG_CONFIG_HOME/envy/projects.toml`.
//!
//! The catalog never holds variable values. Safe saving uses a private staging
//! file in the same directory, `fsync`, and an atomic rename. After a failed
//! load the store refuses to overwrite the file for the rest of the session.

use std::{
    fmt,
    fs::{self, File, OpenOptions, Permissions},
    io::{self, ErrorKind, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU8, AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use gio::glib;

use crate::domain::project::{Catalog, CatalogError, ValidatedCatalog};

const DEFAULT_DIR_NAME: &str = "envy";
const DEFAULT_FILE_NAME: &str = "projects.toml";
const PRIVATE_DIR_MODE: u32 = 0o700;
const PRIVATE_FILE_MODE: u32 = 0o600;
const MAX_STAGING_ATTEMPTS: usize = 8;
/// A catalog above this size cannot be a reasonable project list and would
/// only amplify memory use from a corrupt or hostile file.
const MAX_CATALOG_SIZE: u64 = 1024 * 1024;

const UNLOADED: u8 = 0;
const LOADED: u8 = 1;
const READ_ONLY: u8 = 2;

/// Catalog persistence used by the project service.
pub trait ProjectStore: Send + Sync {
    /// Reads and validates the catalog. A missing file is an empty catalog.
    /// Any other failure blocks later saves for this store instance.
    fn load(&self) -> Result<ValidatedCatalog, ProjectStoreError>;

    /// Replaces the catalog atomically with a private file.
    fn save(&self, catalog: &Catalog) -> Result<(), ProjectStoreError>;
}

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
        let directory = self
            .path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .ok_or(ProjectStoreError::Write(ErrorKind::InvalidInput))?;
        ensure_private_directory(directory)?;
        refuse_symlink(&self.path)?;

        let mut staged = StagedFile::create(directory)?;
        staged.write(content)?;
        // Check again after writing: rename never follows a link, but refusing
        // here leaves the user's link untouched instead of replacing it.
        refuse_symlink(&self.path)?;
        fs::rename(staged.path(), &self.path)
            .map_err(|error| ProjectStoreError::Write(error.kind()))?;
        staged.commit();

        // Best effort: the data is already published atomically.
        if let Ok(directory) = File::open(directory) {
            let _ = directory.sync_all();
        }
        Ok(())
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

    fn save(&self, catalog: &Catalog) -> Result<(), ProjectStoreError> {
        self.ensure_loaded()?;
        if self.state.load(Ordering::Acquire) == READ_ONLY {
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

fn ensure_private_directory(directory: &Path) -> Result<(), ProjectStoreError> {
    match fs::symlink_metadata(directory) {
        Ok(metadata) if metadata.file_type().is_dir() => {}
        Ok(_) => return Err(ProjectStoreError::Write(ErrorKind::NotADirectory)),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(PRIVATE_DIR_MODE)
                .create(directory)
                .map_err(|error| ProjectStoreError::Write(error.kind()))?;
        }
        Err(error) => return Err(ProjectStoreError::Write(error.kind())),
    }
    let metadata =
        fs::symlink_metadata(directory).map_err(|error| ProjectStoreError::Write(error.kind()))?;
    if !metadata.file_type().is_dir() {
        return Err(ProjectStoreError::Write(ErrorKind::NotADirectory));
    }
    // Tighten an existing directory too: the catalog reveals paths and names.
    fs::set_permissions(directory, Permissions::from_mode(PRIVATE_DIR_MODE))
        .map_err(|error| ProjectStoreError::Write(error.kind()))
}

fn refuse_symlink(path: &Path) -> Result<(), ProjectStoreError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(ProjectStoreError::Symlink),
        Ok(metadata) if !metadata.is_file() => {
            Err(ProjectStoreError::Write(ErrorKind::InvalidInput))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(ProjectStoreError::Write(error.kind())),
    }
}

fn staging_name() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos());
    format!(".projects-{}-{sequence}-{nanos}.tmp", std::process::id())
}

/// Private staging file removed on drop unless the rename succeeded.
struct StagedFile {
    path: PathBuf,
    file: File,
    committed: bool,
}

impl StagedFile {
    fn create(directory: &Path) -> Result<Self, ProjectStoreError> {
        for _ in 0..MAX_STAGING_ATTEMPTS {
            let path = directory.join(staging_name());
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(PRIVATE_FILE_MODE)
                .open(&path)
            {
                Ok(file) => {
                    let staged = Self {
                        path,
                        file,
                        committed: false,
                    };
                    // `mode()` is filtered by umask; set it explicitly.
                    staged
                        .file
                        .set_permissions(Permissions::from_mode(PRIVATE_FILE_MODE))
                        .map_err(|error| ProjectStoreError::Write(error.kind()))?;
                    return Ok(staged);
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(ProjectStoreError::Write(error.kind())),
            }
        }
        Err(ProjectStoreError::Write(ErrorKind::AlreadyExists))
    }

    fn write(&mut self, content: &[u8]) -> Result<(), ProjectStoreError> {
        self.file
            .write_all(content)
            .map_err(|error| ProjectStoreError::Write(error.kind()))?;
        self.file
            .sync_all()
            .map_err(|error| ProjectStoreError::Write(error.kind()))
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn commit(&mut self) {
        self.committed = true;
    }
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        if !self.committed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Store failures. No variant carries a path, name or URI.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ProjectStoreError {
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error("catalog could not be read ({0:?})")]
    Read(ErrorKind),
    #[error("catalog could not be written ({0:?})")]
    Write(ErrorKind),
    #[error("catalog path is a symbolic link")]
    Symlink,
    #[error("catalog file is too large")]
    TooLarge,
    #[error("catalog is read-only for this session")]
    ReadOnly,
}
