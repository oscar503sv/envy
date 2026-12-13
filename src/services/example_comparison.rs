//! Loads the key set of a sibling `.env.example` for comparison (ENV-T065).
//!
//! Only keys leave this module. [`load_example_keys`] parses the example,
//! extracts its keys and drops the document, so values can never reach the
//! panel, the inserted assignment or any cached state. The resulting
//! [`ReferenceKeys`] is value-free and safe to keep for the life of a dialog.

use crate::domain::{
    compare::{KeyComparison, ReferenceKeys, compare_with_reference},
    document::EnvDocument,
    error::DomainError,
    parser::parse_file,
};

use super::storage::{DocumentStorage, ResourceRef, StorageError};

/// Why the example keys are unavailable. Carries no file name, path or value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ExampleError {
    #[error("there is no .env.example file in this folder")]
    Missing,
    #[error("the .env.example file cannot be read")]
    PermissionDenied,
    #[error("the .env.example file is a symbolic link")]
    Symlink,
    #[error("the .env.example path is not a regular file")]
    NotRegularFile,
    #[error("the .env.example file is too large")]
    TooLarge,
    #[error("the .env.example file is not valid UTF-8")]
    InvalidUtf8,
    #[error("the .env.example file is unavailable")]
    Unavailable,
}

impl ExampleError {
    /// Maps a storage failure without carrying any resource data across.
    pub fn from_storage(error: StorageError) -> Self {
        match error {
            StorageError::NotFound => Self::Missing,
            StorageError::PermissionDenied => Self::PermissionDenied,
            StorageError::Symlink => Self::Symlink,
            StorageError::NotRegularFile => Self::NotRegularFile,
            StorageError::TooLarge => Self::TooLarge,
            StorageError::Io {
                kind: std::io::ErrorKind::NotFound,
            } => Self::Missing,
            StorageError::Io {
                kind: std::io::ErrorKind::PermissionDenied,
            } => Self::PermissionDenied,
            _ => Self::Unavailable,
        }
    }

    /// A failure that, under the Flatpak document portal, may only mean the
    /// sibling folder was not granted. The UI offers a folder chooser instead
    /// of treating it as a permanent error (D-18, T054 note).
    pub fn may_need_folder_access(self) -> bool {
        matches!(
            self,
            Self::Missing | Self::PermissionDenied | Self::Unavailable
        )
    }
}

/// Reads and parses `resource`, returning only its live assignment keys.
///
/// Uses the regular [`DocumentStorage`] limits: size cap, no symlink
/// following, regular files only. Invalid UTF-8 is reported without exposing
/// offsets. Values are dropped with the parsed document before returning.
pub fn load_example_keys(
    storage: &dyn DocumentStorage,
    resource: &ResourceRef,
) -> Result<ReferenceKeys, ExampleError> {
    let snapshot = storage.read(resource).map_err(ExampleError::from_storage)?;
    let document = parse_file(snapshot.bytes.into_inner()).map_err(|error| match error {
        DomainError::TooManyLines => ExampleError::TooLarge,
        _ => ExampleError::InvalidUtf8,
    })?;
    let keys = ReferenceKeys::from_document(&document);
    // `document` (and every value in it) is dropped here.
    Ok(keys)
}

/// Compares the current document against a value-free example key set.
pub fn compare_with_example(document: &EnvDocument, example: &ReferenceKeys) -> KeyComparison {
    compare_with_reference(document, example)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::{
        domain::{
            edit::ConversionPolicy, history::EditRequest, parser::parse_file, redact::Redacted,
        },
        services::{
            document_service::DocumentSession,
            storage::{
                ResourceRef, StorageError,
                fake::{FakeSettings, FakeStorage, snapshot_from_bytes},
            },
        },
        test_support::SENTINEL,
    };

    use super::{ExampleError, compare_with_example, load_example_keys};

    fn fake_with(bytes: &[u8]) -> (FakeStorage, ResourceRef) {
        let storage = FakeStorage::default();
        let resource = ResourceRef::from_uri("file:///project/.env.example");
        storage
            .set_snapshot(&resource, Some(snapshot_from_bytes(bytes.to_vec())))
            .expect("seed example");
        (storage, resource)
    }

    #[test]
    fn loads_keys_in_order_with_duplicate_counts() {
        let (storage, resource) = fake_with(b"B=1\nA=2\nB=3\n# comment\nraw line\n");
        let keys = load_example_keys(&storage, &resource).expect("example loads");

        let names: Vec<&str> = keys.keys().map(|key| key.expose().as_str()).collect();
        assert!(names == ["B", "A"]);
        assert!(keys.occurrence_count("B") == Some(2));
        assert!(keys.occurrence_count("A") == Some(1));
    }

    #[test]
    fn example_values_never_reach_the_key_set_or_a_debug_output() {
        let source = format!("PRESENT={SENTINEL}\nMISSING={SENTINEL}\n");
        let (storage, resource) = fake_with(source.as_bytes());
        let keys = load_example_keys(&storage, &resource).expect("example loads");

        assert!(!format!("{keys:?} {keys:#?}").contains(SENTINEL));
        assert!(keys.occurrence_count("PRESENT") == Some(1));
    }

    #[test]
    fn missing_and_unreadable_examples_are_reported_without_details() {
        let storage = FakeStorage::default();
        let resource = ResourceRef::from_uri("file:///project/.env.example");
        assert!(load_example_keys(&storage, &resource) == Err(ExampleError::Missing));

        storage
            .set_snapshot(&resource, Some(snapshot_from_bytes(b"A=1\n".to_vec())))
            .expect("seed example");
        storage
            .configure(
                &resource,
                FakeSettings {
                    read_error: Some(StorageError::PermissionDenied),
                    ..Default::default()
                },
            )
            .expect("configure failure");
        assert!(load_example_keys(&storage, &resource) == Err(ExampleError::PermissionDenied));
        assert!(
            !ExampleError::PermissionDenied
                .to_string()
                .contains("project")
        );
    }

    #[test]
    fn symlink_and_oversized_examples_are_rejected() {
        for (storage_error, expected) in [
            (StorageError::Symlink, ExampleError::Symlink),
            (StorageError::TooLarge, ExampleError::TooLarge),
            (StorageError::NotRegularFile, ExampleError::NotRegularFile),
        ] {
            let storage = FakeStorage::default();
            let resource = ResourceRef::from_uri("file:///project/.env.example");
            storage
                .set_snapshot(&resource, Some(snapshot_from_bytes(b"A=1\n".to_vec())))
                .expect("seed example");
            storage
                .configure(
                    &resource,
                    FakeSettings {
                        read_error: Some(storage_error),
                        ..Default::default()
                    },
                )
                .expect("configure failure");
            assert!(load_example_keys(&storage, &resource) == Err(expected));
        }
    }

    #[test]
    fn invalid_utf8_is_unavailable_without_offsets() {
        let (storage, resource) = fake_with(b"KEY=\xff\n");
        let error = load_example_keys(&storage, &resource).expect_err("invalid UTF-8");
        assert!(error == ExampleError::InvalidUtf8);
        assert!(!error.to_string().contains("byte"));
    }

    #[test]
    fn compare_with_example_keeps_only_keys_and_marks_missing_ones() {
        let example =
            parse_file(b"A=example\nB=example\nD=example\n".to_vec()).expect("example parses");
        let keys = crate::domain::compare::ReferenceKeys::from_document(&example);
        let current = parse_file(b"A=real\nC=real\n".to_vec()).expect("current parses");

        let comparison = compare_with_example(&current, &keys);
        let missing: Vec<&str> = comparison
            .missing
            .iter()
            .map(|entry| entry.key.expose().as_str())
            .collect();
        let only: Vec<&str> = comparison
            .only_in_current
            .iter()
            .map(|entry| entry.key.expose().as_str())
            .collect();
        let both: Vec<&str> = comparison
            .in_both
            .iter()
            .map(|entry| entry.key.expose().as_str())
            .collect();
        assert!(missing == ["B", "D"]);
        assert!(only == ["C"]);
        assert!(both == ["A"]);
        assert!(!format!("{comparison:?}").contains("example"));
    }

    #[test]
    fn inserting_a_missing_key_uses_an_empty_value_and_undo_restores_bytes() {
        let original = b"# keep\r\nA=1\r\nB=2";
        let storage = Arc::new(FakeStorage::default());
        let resource = ResourceRef::from_uri("file:///project/.env");
        storage
            .set_snapshot(&resource, Some(snapshot_from_bytes(original.to_vec())))
            .expect("seed document");
        let mut session = DocumentSession::open(storage, resource).expect("open session");

        session
            .apply(EditRequest::InsertAssignment {
                key: Redacted::new("MISSING"),
                value: Redacted::new(""),
                policy: ConversionPolicy::ConvertToDouble,
            })
            .expect("insert missing key")
            .expect("a command");
        assert!(session.is_dirty());
        let inserted = session.document().expect("document").serialize();
        assert!(
            !inserted
                .windows(SENTINEL.len())
                .any(|part| part == SENTINEL.as_bytes())
        );
        assert!(inserted.windows(8).any(|part| part == b"MISSING="));
        assert!(!inserted.windows(9).any(|part| part == b"MISSING= "));

        session.undo().expect("undo insertion");
        let restored = session.document().expect("document").serialize();
        assert!(restored.as_slice() == original);
    }
}
