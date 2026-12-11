//! Gio-based folder listing for dotenv discovery.
//!
//! The adapter reads directory metadata only. It never follows symlinks and
//! never opens a child, so a FIFO, a socket or an unreadable regular file
//! cannot block or leak the listing. Calls are synchronous and may block on
//! slow mounts; the UI must run them off the main thread.

use gio::{FileQueryInfoFlags, FileType, IOErrorEnum, glib, prelude::*};

use super::gio_storage::device_and_inode;
use crate::services::environment_service::{
    CancelFlag, DirectoryEntry, DirectoryLister, DirectoryListing, EntryKind, FolderError,
};

const ATTRIBUTES: &str =
    "standard::name,standard::type,standard::is-symlink,unix::device,unix::inode";

/// Stateless [`DirectoryLister`] backed by `gio::File::enumerate_children`.
#[derive(Debug, Default, Clone, Copy)]
pub struct GioDirectoryLister;

impl DirectoryLister for GioDirectoryLister {
    fn list_children(
        &self,
        folder_uri: &str,
        limit: usize,
        cancel: &CancelFlag,
    ) -> Result<DirectoryListing, FolderError> {
        if cancel.is_cancelled() {
            return Err(FolderError::Cancelled);
        }
        let folder = gio::File::for_uri(folder_uri);
        // The catalog already restricts folders to local `file:` URIs; checking
        // here too keeps a hand-built Project from sending gvfs to the network.
        if !folder.has_uri_scheme("file") || folder.path().is_none() {
            return Err(FolderError::Unavailable);
        }
        let enumerator = folder
            .enumerate_children(
                ATTRIBUTES,
                FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
                gio::Cancellable::NONE,
            )
            .map_err(map_folder_error)?;

        let mut entries = Vec::new();
        let mut inspected = 0_usize;
        let mut truncated = false;
        loop {
            if cancel.is_cancelled() {
                let _ = enumerator.close(gio::Cancellable::NONE);
                return Err(FolderError::Cancelled);
            }
            let Some(info) = enumerator
                .next_file(gio::Cancellable::NONE)
                .map_err(map_folder_error)?
            else {
                break;
            };
            // Count every child, skipped ones included, so names that are not
            // UTF-8 cannot stretch the enumeration past the cap.
            if inspected >= limit {
                truncated = true;
                break;
            }
            inspected += 1;
            let name = info.name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let child = enumerator.child(&info);
            entries.push(
                DirectoryEntry::new(name, child.uri().to_string(), entry_kind(&info))
                    .with_identity(device_and_inode(&info)),
            );
        }
        let _ = enumerator.close(gio::Cancellable::NONE);

        if cancel.is_cancelled() {
            return Err(FolderError::Cancelled);
        }
        Ok(DirectoryListing::new(entries, truncated))
    }
}

fn entry_kind(info: &gio::FileInfo) -> EntryKind {
    if info.is_symlink() {
        return EntryKind::Symlink;
    }
    match info.file_type() {
        FileType::Regular => EntryKind::Regular,
        FileType::Directory => EntryKind::Directory,
        FileType::SymbolicLink => EntryKind::Symlink,
        _ => EntryKind::Other,
    }
}

fn map_folder_error(error: glib::Error) -> FolderError {
    match error.kind::<IOErrorEnum>() {
        Some(IOErrorEnum::NotFound) => FolderError::Missing,
        Some(IOErrorEnum::PermissionDenied) => FolderError::PermissionDenied,
        Some(IOErrorEnum::NotDirectory) => FolderError::NotADirectory,
        _ => FolderError::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use std::{ffi::OsStr, fs, os::unix::ffi::OsStrExt};

    use gio::prelude::FileExt;

    use super::{CancelFlag, DirectoryLister, FolderError, GioDirectoryLister};

    #[test]
    fn rejects_non_local_folders_without_enumerating() {
        let cancel = CancelFlag::new();
        for uri in ["sftp://host/work", "smb://host/share", "http://host/work"] {
            assert!(matches!(
                GioDirectoryLister.list_children(uri, 10, &cancel),
                Err(FolderError::Unavailable)
            ));
        }
    }

    #[test]
    fn a_cancelled_flag_skips_enumeration() {
        let cancel = CancelFlag::new();
        cancel.cancel();
        assert!(matches!(
            GioDirectoryLister.list_children("file:///does-not-exist", 10, &cancel),
            Err(FolderError::Cancelled)
        ));
    }

    #[test]
    fn counts_skipped_non_utf8_names_against_the_cap() {
        let root = std::env::temp_dir().join(format!("envy-t057-cap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        assert!(fs::create_dir(&root).is_ok());
        for byte in [0xff_u8, 0xfe, 0xfd, 0xfc, 0xfb] {
            let name = [b'.', b'e', b'n', b'v', b'.', byte];
            assert!(fs::write(root.join(OsStr::from_bytes(&name)), b"").is_ok());
        }
        assert!(fs::write(root.join(".env"), b"").is_ok());

        let uri = gio::File::for_path(&root).uri();
        let listing = GioDirectoryLister.list_children(&uri, 3, &CancelFlag::new());
        let _ = fs::remove_dir_all(&root);
        assert!(listing.is_ok_and(|listing| listing.is_truncated()));
    }
}
