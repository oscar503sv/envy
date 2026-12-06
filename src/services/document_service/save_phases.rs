#![allow(
    clippy::expect_used,
    reason = "unexpected failures should fail the test"
)]

use std::sync::Arc;

use crate::{
    domain::{edit::ConversionPolicy, history::EditRequest, redact::Redacted},
    services::{
        document_service::{DocumentSession, SaveAsTarget, SaveOutcome, SessionError},
        storage::{
            DocumentStorage, PostWriteFailure, ResourceRef, StorageError,
            fake::{FakeSettings, FakeStorage, snapshot_from_bytes},
        },
    },
    test_support::SENTINEL,
};

fn setup() -> (Arc<FakeStorage>, DocumentSession, ResourceRef) {
    let storage = Arc::new(FakeStorage::default());
    let original = ResourceRef::from_uri(format!("file:///{SENTINEL}/original"));
    let destination = ResourceRef::from_uri(format!("file:///{SENTINEL}/copy"));
    storage
        .set_snapshot(&original, Some(snapshot_from_bytes(Vec::new())))
        .expect("seed original");
    let mut session = DocumentSession::open(storage.clone(), original).expect("open session");
    session.apply(edit()).expect("apply edit");
    (storage, session, destination)
}

fn edit() -> EditRequest<'static> {
    EditRequest::InsertAssignment {
        key: Redacted::new(SENTINEL),
        value: Redacted::new(SENTINEL),
        policy: ConversionPolicy::Reject,
    }
}

#[test]
fn save_blocks_mutation_through_worker_completion_and_preserves_edits_on_failure() {
    let (storage, mut session, destination) = setup();
    storage
        .configure(
            session.resource(),
            FakeSettings {
                write_error: Some(StorageError::PermissionDenied),
                ..FakeSettings::default()
            },
        )
        .expect("configure failure");
    let bytes = session.document().expect("editable").serialize();

    let job = session.prepare_save().expect("prepare save");
    assert!(session.is_saving() && storage.replace_calls() == 0);
    assert!(matches!(session.prepare_save(), Err(SessionError::Saving)));
    assert!(matches!(
        session.prepare_save_as(destination, SaveAsTarget::New),
        Err(SessionError::Saving)
    ));
    assert!(matches!(session.apply(edit()), Err(SessionError::Saving)));
    assert!(session.undo() == Err(SessionError::Saving));
    assert!(session.redo() == Err(SessionError::Saving));
    assert!(session.reload_and_discard() == Err(SessionError::Saving));
    let report = std::thread::spawn(move || job.run())
        .join()
        .expect("complete job");
    assert!(session.is_saving());
    assert!(session.finish_save(Some(report)) == Err(StorageError::PermissionDenied.into()));
    assert!(!session.is_saving() && session.is_dirty());
    assert!(session.document().expect("editable").serialize() == bytes);
}

#[test]
fn interrupted_worker_releases_the_save_guard() {
    let (storage, mut session, _) = setup();
    let job = session.prepare_save().expect("prepare save");
    drop(job);
    assert!(session.finish_save(None) == Err(SessionError::SaveInterrupted));
    assert!(!session.is_saving() && session.is_dirty() && storage.replace_calls() == 0);
    assert!(session.save() == Ok(SaveOutcome::Saved));
}

#[test]
fn save_as_changes_resource_only_for_publication_and_verified_save_clears_warning() {
    let (storage, mut session, destination) = setup();
    let original = session.resource().clone();
    storage
        .configure(
            &destination,
            FakeSettings {
                create_error: Some(StorageError::PermissionDenied),
                ..FakeSettings::default()
            },
        )
        .expect("configure pre-publication failure");
    let job = session
        .prepare_save_as(destination.clone(), SaveAsTarget::New)
        .expect("prepare copy");
    assert!(session.finish_save(Some(job.run())) == Err(StorageError::PermissionDenied.into()));
    assert!(session.resource() == &original && session.is_dirty() && !session.is_saving());

    let reason = PostWriteFailure::Mode;
    storage
        .configure(
            &destination,
            FakeSettings {
                create_error: Some(StorageError::PostWriteVerificationFailed { reason }),
                ..FakeSettings::default()
            },
        )
        .expect("configure post-write failure");
    let job = session
        .prepare_save_as(destination.clone(), SaveAsTarget::New)
        .expect("prepare copy");
    let report = job.run();
    assert!(session.resource() == &original);
    assert!(
        session.finish_save(Some(report))
            == Ok(SaveOutcome::WrittenWithWarning {
                reason,
                baseline_recovered: true,
                recovery_error: None,
            })
    );
    assert!(session.resource() == &destination && session.is_dirty());
    assert!(
        storage
            .read(&original)
            .expect("read original")
            .bytes
            .expose()
            .is_empty()
    );
    assert!(session.permission_warning() == Some(reason) && session.has_unverified_permissions());
    session.acknowledge_post_write_warning();
    assert!(session.permission_warning().is_none() && session.has_unverified_permissions());
    assert!(session.save() == Ok(SaveOutcome::Saved));
    assert!(!session.has_unverified_permissions() && !session.is_dirty());
}
