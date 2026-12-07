use std::{io::ErrorKind, sync::Arc};

use envy::{
    infrastructure::gio_storage::GioStorage,
    services::{
        document_service::DocumentSession,
        document_service::SessionError,
        storage::{ResourceRef, StorageError},
    },
};
use gio::prelude::*;

use crate::i18n::gettext;

pub(crate) fn resource_for(file: &gio::File) -> Result<ResourceRef, SessionError> {
    if !file.has_uri_scheme("file") || file.path().is_none() {
        return Err(StorageError::Io {
            kind: ErrorKind::Unsupported,
        }
        .into());
    }
    Ok(ResourceRef::from_uri(file.uri()))
}

/// Opens a resource whose canonical identity the caller already resolved.
pub(crate) async fn open_resource(resource: ResourceRef) -> Result<DocumentSession, SessionError> {
    // Storage preflight and staging cleanup can block on the filesystem.
    gio::spawn_blocking(move || DocumentSession::open(Arc::new(GioStorage), resource))
        .await
        .unwrap_or(Err(StorageError::Io {
            kind: ErrorKind::Other,
        }
        .into()))
}

pub(crate) async fn probe_identity(resource: &ResourceRef) -> Result<(u64, u64), ErrorKind> {
    let resource = resource.clone();
    gio::spawn_blocking(move || {
        GioStorage::device_and_inode(&resource).map_err(|error| error.kind())
    })
    .await
    .unwrap_or(Err(ErrorKind::Other))
}

pub(crate) fn open_error_message(error: SessionError) -> &'static str {
    match error {
        SessionError::Storage(StorageError::NotFound) => gettext("The file could not be found."),
        SessionError::Storage(
            StorageError::PermissionDenied
            | StorageError::Io {
                kind: ErrorKind::PermissionDenied,
            },
        ) => gettext("You do not have permission to read this file."),
        SessionError::Storage(StorageError::NotRegularFile) => {
            gettext("Choose a regular file. Folders and other special files cannot be opened.")
        }
        SessionError::Storage(StorageError::Symlink) => {
            gettext("This file is a symbolic link. Open its target directly.")
        }
        SessionError::Storage(StorageError::TooLarge) => {
            gettext("The file exceeds Envy’s size limit.")
        }
        SessionError::Storage(StorageError::Io {
            kind: ErrorKind::Unsupported,
        }) => gettext("Envy can only open local files."),
        SessionError::Storage(StorageError::Conflict) => {
            gettext("The file changed while it was being opened. Try again.")
        }
        SessionError::InvalidDocument => gettext("The file could not be read as a .env document."),
        _ => gettext("Envy could not read the file."),
    }
}

pub(crate) fn save_error_message(error: SessionError) -> &'static str {
    match error {
        SessionError::Storage(StorageError::NotFound) => gettext("The file could not be found."),
        SessionError::Storage(StorageError::ReadOnly) => {
            gettext("The file is read-only. Choose Save As to save a copy.")
        }
        SessionError::Storage(
            StorageError::PermissionDenied
            | StorageError::Io {
                kind: ErrorKind::PermissionDenied,
            },
        ) => gettext("You do not have permission to save this file."),
        SessionError::Storage(StorageError::Symlink | StorageError::NotRegularFile) => {
            gettext("Choose a regular file that is not a symbolic link.")
        }
        SessionError::Storage(StorageError::AlreadyExists) => {
            gettext("The destination already exists.")
        }
        SessionError::Storage(StorageError::Io {
            kind: ErrorKind::Unsupported,
        }) => gettext("Envy can only save local files."),
        SessionError::Conflict | SessionError::Storage(StorageError::Conflict) => {
            gettext("The file changed on disk. Review it before saving.")
        }
        SessionError::SaveAsRequired { .. } => {
            gettext("Envy could not safely replace this file. Choose Save As to save a copy.")
        }
        SessionError::InvalidSaveAs => gettext("Choose a different file for Save As."),
        SessionError::PostWriteWarningUnacknowledged => {
            gettext("Acknowledge the verification warning before saving.")
        }
        SessionError::BaselineUnavailable => {
            gettext("Envy could not verify the file on disk. Choose Save As to save a copy.")
        }
        SessionError::SaveInterrupted => {
            gettext("Saving was interrupted. Check the file before trying again.")
        }
        _ => gettext("Envy could not save the file."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_arguments_produce_the_same_resource() {
        let path = "/invoker/work%20dir/plain file.env";
        let expected = ResourceRef::from_uri("file:///invoker/work%2520dir/plain%20file.env");
        for file in [
            gio::File::for_commandline_arg_and_cwd("plain file.env", "/invoker/work%20dir"),
            gio::File::for_commandline_arg_and_cwd(path, "/other"),
            gio::File::for_uri(expected.uri()),
        ] {
            assert!(resource_for(&file).is_ok_and(|resource| resource == expected));
        }
    }

    #[test]
    fn rejects_nonlocal_uri() {
        for uri in [
            "sftp://example.invalid/plain.env",
            "https://example.invalid/plain.env",
        ] {
            assert!(matches!(
                resource_for(&gio::File::for_uri(uri)),
                Err(SessionError::Storage(StorageError::Io {
                    kind: ErrorKind::Unsupported
                }))
            ));
        }
    }

    #[test]
    fn open_failures_have_readable_messages() {
        let cases = [
            (
                StorageError::NotFound.into(),
                "The file could not be found.",
            ),
            (
                StorageError::PermissionDenied.into(),
                "You do not have permission to read this file.",
            ),
            (
                StorageError::Io {
                    kind: ErrorKind::PermissionDenied,
                }
                .into(),
                "You do not have permission to read this file.",
            ),
            (
                StorageError::NotRegularFile.into(),
                "Choose a regular file. Folders and other special files cannot be opened.",
            ),
            (
                StorageError::Symlink.into(),
                "This file is a symbolic link. Open its target directly.",
            ),
            (
                StorageError::TooLarge.into(),
                "The file exceeds Envy’s size limit.",
            ),
            (
                StorageError::Io {
                    kind: ErrorKind::Unsupported,
                }
                .into(),
                "Envy can only open local files.",
            ),
            (
                StorageError::Conflict.into(),
                "The file changed while it was being opened. Try again.",
            ),
            (
                SessionError::InvalidDocument,
                "The file could not be read as a .env document.",
            ),
            (
                StorageError::Io {
                    kind: ErrorKind::Other,
                }
                .into(),
                "Envy could not read the file.",
            ),
        ];
        for (error, expected) in cases {
            assert_eq!(open_error_message(error), expected);
        }
    }
}
