use std::{
    fs::{self, File, OpenOptions, Permissions},
    io::{self, ErrorKind, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const PRIVATE_DIR_MODE: u32 = 0o700;
const PRIVATE_FILE_MODE: u32 = 0o600;
const MAX_STAGING_ATTEMPTS: usize = 8;

pub(super) fn atomic_write_private(path: &Path, content: &[u8]) -> io::Result<()> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or(ErrorKind::InvalidInput)?;
    ensure_private_directory(directory)?;
    refuse_non_regular(path)?;
    let mut staged = StagedFile::create(directory)?;
    staged.write(content)?;
    // Check again after writing: rename never follows a link, but refusing
    // here leaves the user's link untouched instead of replacing it.
    refuse_non_regular(path)?;
    fs::rename(staged.path(), path)?;
    staged.commit();

    // Best effort: the data is already published atomically.
    if let Ok(directory) = File::open(directory) {
        let _ = directory.sync_all();
    }
    Ok(())
}

fn ensure_private_directory(directory: &Path) -> io::Result<()> {
    match fs::symlink_metadata(directory) {
        Ok(metadata) if metadata.file_type().is_dir() => {}
        Ok(_) => return Err(ErrorKind::NotADirectory.into()),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(PRIVATE_DIR_MODE)
                .create(directory)?;
        }
        Err(error) => return Err(error),
    }
    let metadata = fs::symlink_metadata(directory)?;
    if !metadata.file_type().is_dir() {
        return Err(ErrorKind::NotADirectory.into());
    }
    // Tighten an existing directory too: the files reveal paths and names.
    fs::set_permissions(directory, Permissions::from_mode(PRIVATE_DIR_MODE))
}

fn refuse_non_regular(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(io::Error::from_raw_os_error(libc::ELOOP))
        }
        Ok(metadata) if !metadata.is_file() => Err(ErrorKind::InvalidInput.into()),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn staging_name() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos());
    format!(".envy-{}-{sequence}-{nanos}.tmp", std::process::id())
}

/// Private staging file removed on drop unless the rename succeeded.
struct StagedFile {
    path: PathBuf,
    file: File,
    committed: bool,
}

impl StagedFile {
    fn create(directory: &Path) -> io::Result<Self> {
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
                        .set_permissions(Permissions::from_mode(PRIVATE_FILE_MODE))?;
                    return Ok(staged);
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }

    fn write(&mut self, content: &[u8]) -> io::Result<()> {
        self.file.write_all(content)?;
        self.file.sync_all()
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
