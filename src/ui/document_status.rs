use envy::services::{document_service::DocumentSession, storage::StorageError};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DocumentStatus {
    Unchanged,
    Modified,
    Conflict,
    ReadOnly,
    Unavailable,
}

impl DocumentStatus {
    /// Availability takes precedence because missing files also report as
    /// read-only. Conflicts need attention before restrictions or local edits.
    /// Order: Unavailable > Conflict > ReadOnly (including protected content)
    /// > Modified > Unchanged.
    pub(super) fn from_session(session: &DocumentSession) -> Self {
        if session.is_missing()
            || session.last_observation_error() == Some(StorageError::PermissionDenied)
        {
            Self::Unavailable
        } else if session.is_conflicted() {
            Self::Conflict
        } else if session.is_protected() || session.is_read_only() {
            Self::ReadOnly
        } else if session.is_dirty() {
            Self::Modified
        } else {
            Self::Unchanged
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::Arc;

    use envy::domain::{edit::ConversionPolicy, history::EditRequest, redact::Redacted};
    use envy::services::storage::{
        DocumentStorage, ResourceRef,
        fake::{FakeSettings, FakeStorage, snapshot_from_bytes},
    };

    use super::*;

    const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

    pub(in crate::ui) fn open(bytes: &[u8]) -> (Arc<FakeStorage>, DocumentSession) {
        let storage = Arc::new(FakeStorage::default());
        let resource = ResourceRef::from_uri(SENTINEL);
        storage
            .set_snapshot(&resource, Some(snapshot_from_bytes(bytes.to_vec())))
            .expect("seed fake storage");
        let session = DocumentSession::open(storage.clone(), resource).expect("open session");
        (storage, session)
    }

    pub(in crate::ui) fn edit(session: &mut DocumentSession) {
        session
            .apply(EditRequest::InsertAssignment {
                key: Redacted::new(SENTINEL),
                value: Redacted::new(SENTINEL),
                policy: ConversionPolicy::Reject,
            })
            .expect("apply local edit");
    }

    #[test]
    fn status_prioritizes_missing_conflict_and_read_only_over_local_edits() {
        let (storage, mut session) = open(b"");
        let status = DocumentStatus::from_session;
        assert!(status(&session) == DocumentStatus::Unchanged);
        edit(&mut session);
        assert!(status(&session) == DocumentStatus::Modified);

        let mut settings = FakeSettings::default();
        settings.capabilities.is_writable = false;
        storage
            .configure(session.resource(), settings)
            .expect("set read-only");
        session.refresh_external().expect("observe read-only file");
        assert!(session.is_dirty() && session.is_read_only());
        assert!(status(&session) == DocumentStatus::ReadOnly);

        let external = format!("{SENTINEL}={SENTINEL}\n");
        storage
            .set_snapshot(
                session.resource(),
                Some(snapshot_from_bytes(external.into_bytes())),
            )
            .expect("simulate external write");
        session.refresh_external().expect("observe conflict");
        assert!(session.is_conflicted() && session.is_read_only());
        assert!(status(&session) == DocumentStatus::Conflict);

        storage
            .set_snapshot(session.resource(), None)
            .expect("simulate deletion");
        session.refresh_external().expect("observe deletion");
        assert!(session.is_conflicted() && session.is_read_only() && session.is_missing());
        assert!(status(&session) == DocumentStatus::Unavailable);
    }

    #[test]
    fn revoked_read_access_makes_document_unavailable() {
        let (_, mut session) = open(b"");
        assert!(
            session
                .observe_external(Err(StorageError::PermissionDenied))
                .is_err()
        );
        assert!(!session.is_missing() && session.is_read_only());
        assert!(DocumentStatus::from_session(&session) == DocumentStatus::Unavailable);
    }

    #[test]
    fn protected_fixture_opens_read_only_without_replacement() {
        let bytes = include_bytes!("../../tests/fixtures/invalid-utf8.bin");
        let (storage, session) = open(bytes);
        assert!(session.is_protected() && !session.is_read_only());
        assert!(session.document().is_none());
        assert!(DocumentStatus::from_session(&session) == DocumentStatus::ReadOnly);
        assert!(storage.replace_calls() == 0);
        let disk = storage.read(session.resource()).expect("read fake storage");
        assert!(disk.bytes.expose().as_slice() == bytes);
    }
}
