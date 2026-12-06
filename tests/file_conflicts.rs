#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, reason = "test setup and operations must succeed")]

use std::{
    cell::RefCell,
    fs,
    io::ErrorKind,
    os::unix::fs::{DirBuilderExt, MetadataExt, symlink},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use envy::{
    domain::{edit::ConversionPolicy, history::EditRequest, redact::Redacted},
    infrastructure::{
        file_monitor::{CheckTrigger, DEBOUNCE, FileMonitor},
        gio_storage::GioStorage,
    },
    services::{
        document_service::{
            DocumentSession, ExternalChange, SaveAsTarget, SaveOutcome, SessionError,
        },
        storage::{DocumentStorage, ResourceRef, StorageError},
    },
};
use gio::{glib, prelude::*};

const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";
const WAIT_LIMIT: Duration = Duration::from_secs(5);
const POLL_STEP: Duration = Duration::from_millis(10);
const QUIET_PERIOD: Duration = DEBOUNCE.saturating_add(Duration::from_millis(500));

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let cache = PathBuf::from(std::env::var_os("HOME").unwrap()).join(".cache/envy-tests");
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true).mode(0o700);
        assert!(builder.create(&cache).is_ok(), "cannot create test cache");
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let root = cache.join(format!("file-conflicts-{}-{id}", std::process::id()));
            match fs::DirBuilder::new().mode(0o700).create(&root) {
                Ok(()) => return Self(root),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(_) => panic!("cannot create test directory"),
            }
        }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn resource(path: &Path) -> ResourceRef {
    ResourceRef::from_uri(gio::File::for_path(path).uri().as_str())
}

fn contents(key: &str) -> Vec<u8> {
    format!("{key}={SENTINEL}\n").into_bytes()
}

fn open(path: &Path) -> DocumentSession {
    write(path, &contents("BASE"));
    DocumentSession::open(Arc::new(GioStorage), resource(path)).unwrap()
}

fn buffer(session: &DocumentSession) -> Vec<u8> {
    session.document().unwrap().serialize()
}

fn edit(session: &mut DocumentSession) -> Vec<u8> {
    edit_key(session, "LOCAL")
}

fn edit_key(session: &mut DocumentSession, key: &str) -> Vec<u8> {
    assert!(
        session
            .apply(EditRequest::InsertAssignment {
                key: Redacted::new(key),
                value: Redacted::new(SENTINEL),
                policy: ConversionPolicy::Reject,
            })
            .unwrap()
            .is_some()
    );
    assert!(session.is_dirty());
    buffer(session)
}

fn inode(path: &Path) -> (u64, u64) {
    let metadata = fs::metadata(path).unwrap();
    (metadata.dev(), metadata.ino())
}

/// Rewrites the bytes in place while restoring the previous mtime, so only the
/// content hash (and ctime) reveal the change.
fn rewrite_keeping_size_and_mtime(path: &Path, bytes: &[u8]) {
    let before = fs::metadata(path).unwrap();
    assert!(
        bytes.len() as u64 == before.len(),
        "rewrite must keep the size"
    );
    write(path, bytes);
    let file = fs::File::options().write(true).open(path).unwrap();
    assert!(file.set_modified(before.modified().unwrap()).is_ok());
}

/// Same bytes, same size, but a mtime that cannot collide with the baseline.
fn rewrite_identical_with_new_mtime(path: &Path, bytes: &[u8]) {
    write(path, bytes);
    let shifted = fs::metadata(path).unwrap().modified().unwrap() - Duration::from_secs(3600);
    let file = fs::File::options().write(true).open(path).unwrap();
    assert!(file.set_modified(shifted).is_ok());
}

fn with_key_renamed(bytes: &[u8], from: &str, to: &str) -> Vec<u8> {
    let text = std::str::from_utf8(bytes).unwrap();
    let rewritten = text.replacen(from, to, 1);
    assert!(rewritten.len() == text.len(), "rename must keep the size");
    rewritten.into_bytes()
}

fn replace_with_symlink(path: &Path, target: &Path) {
    assert!(fs::remove_file(path).is_ok());
    assert!(symlink(target, path).is_ok());
}

fn is_absent(path: &Path) -> bool {
    matches!(fs::symlink_metadata(path), Err(error) if error.kind() == ErrorKind::NotFound)
}

fn write(path: &Path, bytes: &[u8]) {
    assert!(fs::write(path, bytes).is_ok(), "cannot write fixture");
}

fn assert_disk(path: &Path, bytes: &[u8]) {
    assert!(
        fs::read(path).is_ok_and(|actual| actual == bytes),
        "unexpected disk contents"
    );
}

fn assert_conflict(session: &DocumentSession, local: &[u8], external: &[u8]) {
    assert!(session.is_dirty() && session.is_conflicted() && session.can_undo());
    assert!(buffer(session) == local, "local edits changed");
    assert!(
        session
            .external_snapshot()
            .is_some_and(|snapshot| snapshot.bytes.expose() == external),
        "unexpected external snapshot"
    );
    assert!(session.conflict_summary().is_some());
}

fn assert_clean(session: &DocumentSession, expected: &[u8]) {
    assert!(!session.is_dirty() && !session.is_conflicted() && !session.is_missing());
    assert!(session.external_snapshot().is_none());
    assert!(buffer(session) == expected, "unexpected document contents");
}

fn in_context(test: impl AsyncFnOnce()) {
    let context = glib::MainContext::new();
    context
        .with_thread_default(|| context.block_on(test()))
        .unwrap();
}

#[derive(Debug, PartialEq, Eq)]
struct Check {
    trigger: CheckTrigger,
    change: ExternalChange,
    did_reload: bool,
}

type Checks = Rc<RefCell<Vec<Result<Check, SessionError>>>>;

fn watch(path: &Path, session: &Rc<RefCell<DocumentSession>>) -> (FileMonitor, Checks) {
    let checks = Checks::default();
    let received = checks.clone();
    let session = session.clone();
    let watcher = FileMonitor::new(&resource(path), false, move |trigger| {
        let mut session = session.borrow_mut();
        received.borrow_mut().push((|| {
            let change = session.refresh_external()?;
            let did_reload = trigger == CheckTrigger::Monitor && session.reload_if_clean()?;
            Ok(Check {
                trigger,
                change,
                did_reload,
            })
        })());
    })
    .unwrap();
    (watcher, checks)
}

async fn expect_check(
    checks: &Checks,
    trigger: CheckTrigger,
    change: ExternalChange,
    did_reload: bool,
) {
    let deadline = Instant::now() + WAIT_LIMIT;
    while checks.borrow().is_empty() {
        assert!(Instant::now() < deadline, "monitor check timed out");
        glib::timeout_future(POLL_STEP).await;
    }
    assert_eq!(
        checks.take(),
        [Ok(Check {
            trigger,
            change,
            did_reload
        })]
    );

    // Keep dispatching through another debounce window to catch duplicate checks.
    let quiet_until = Instant::now() + QUIET_PERIOD;
    while Instant::now() < quiet_until {
        glib::timeout_future(POLL_STEP).await;
        assert!(checks.borrow().is_empty(), "unexpected duplicate check");
    }
}

#[test]
fn clean_session_reloads_after_atomic_replace_and_in_place_write() {
    in_context(async || {
        let dir = TempDir::new();
        let path = dir.0.join(".env");
        let staging = dir.0.join("staging");
        let session = Rc::new(RefCell::new(open(&path)));
        let (_watcher, checks) = watch(&path, &session);

        let renamed = contents("RENAMED");
        write(&staging, &renamed);
        assert!(fs::rename(&staging, &path).is_ok());
        expect_check(
            &checks,
            CheckTrigger::Monitor,
            ExternalChange::ReloadAvailable,
            true,
        )
        .await;
        assert_clean(&session.borrow(), &renamed);

        // The in-place write also verifies the watch was rearmed on the new inode.
        let rewritten = contents("REWRITTEN");
        write(&path, &rewritten);
        expect_check(
            &checks,
            CheckTrigger::Monitor,
            ExternalChange::ReloadAvailable,
            true,
        )
        .await;
        assert_clean(&session.borrow(), &rewritten);
    });
}

#[test]
fn burst_coalesces_for_clean_and_dirty_sessions() {
    in_context(async || {
        for is_dirty in [false, true] {
            let dir = TempDir::new();
            let path = dir.0.join(".env");
            let mut session = open(&path);
            let local = is_dirty.then(|| edit(&mut session));
            let session = Rc::new(RefCell::new(session));
            let (_watcher, checks) = watch(&path, &session);

            for index in 0..12 {
                write(&path, &contents(&format!("BURST_{index}")));
            }
            let external = contents("FINAL");
            write(&path, &external);

            if let Some(local) = local {
                expect_check(
                    &checks,
                    CheckTrigger::Monitor,
                    ExternalChange::Conflict,
                    false,
                )
                .await;
                let mut session = session.borrow_mut();
                assert_eq!(session.save(), Err(SessionError::Conflict));
                assert_conflict(&session, &local, &external);
            } else {
                expect_check(
                    &checks,
                    CheckTrigger::Monitor,
                    ExternalChange::ReloadAvailable,
                    true,
                )
                .await;
                assert_clean(&session.borrow(), &external);
            }
            assert_disk(&path, &external);
        }
    });
}

#[test]
fn missing_after_delete_or_move_preserves_edits_for_save_as() {
    for is_moved in [false, true] {
        let dir = TempDir::new();
        let path = dir.0.join(".env");
        let moved = dir.0.join("moved");
        let copy = dir.0.join("copy");
        let mut session = open(&path);
        let local = edit(&mut session);

        if is_moved {
            assert!(fs::rename(&path, &moved).is_ok());
        } else {
            assert!(fs::remove_file(&path).is_ok());
        }
        assert_eq!(session.refresh_external(), Ok(ExternalChange::Missing));
        assert!(session.is_missing());
        assert_eq!(
            session.save(),
            Err(SessionError::Storage(StorageError::NotFound))
        );
        assert!(session.is_missing() && session.is_dirty() && session.can_undo());
        assert!(buffer(&session) == local, "local edits changed");

        assert_eq!(
            session.save_as(resource(&copy), SaveAsTarget::New),
            Ok(SaveOutcome::Saved)
        );
        assert!(session.resource() == &resource(&copy));
        assert_clean(&session, &local);
        assert_disk(&copy, &local);
        assert!(
            fs::symlink_metadata(&path).is_err_and(|error| error.kind() == ErrorKind::NotFound)
        );
        if is_moved {
            assert_disk(&moved, &contents("BASE"));
        }
    }
}

#[test]
fn monitor_ignores_verified_save_echo() {
    in_context(async || {
        let dir = TempDir::new();
        let path = dir.0.join(".env");
        let mut session = open(&path);
        let saved = edit(&mut session);
        let session = Rc::new(RefCell::new(session));
        let (_watcher, checks) = watch(&path, &session);

        assert_eq!(session.borrow_mut().save(), Ok(SaveOutcome::Saved));
        expect_check(
            &checks,
            CheckTrigger::Monitor,
            ExternalChange::Unchanged,
            false,
        )
        .await;
        let session = session.borrow();
        assert_clean(&session, &saved);
        assert!(session.can_undo());
        assert_disk(&path, &saved);
    });
}

#[test]
fn save_without_monitor_observation_detects_disk_change() {
    let dir = TempDir::new();
    let path = dir.0.join(".env");
    let mut session = open(&path);
    let local = edit(&mut session);
    let external = contents("EXTERNAL");
    write(&path, &external);
    assert!(!session.is_conflicted() && session.external_snapshot().is_none());

    assert_eq!(
        session.save(),
        Err(SessionError::Storage(StorageError::Conflict))
    );
    assert_conflict(&session, &local, &external);
    assert_disk(&path, &external);
}

#[test]
fn conflict_requires_explicit_discard_or_confirmed_overwrite() {
    for should_overwrite in [false, true] {
        let dir = TempDir::new();
        let path = dir.0.join(".env");
        let mut session = open(&path);
        let local = edit(&mut session);
        let baseline = session.baseline().clone();
        let external = contents("EXTERNAL");
        write(&path, &external);

        assert_eq!(
            session.observe_external(GioStorage.read(&resource(&path))),
            Ok(ExternalChange::Conflict)
        );
        assert_conflict(&session, &local, &external);
        assert_eq!(session.reload_if_clean(), Ok(false));
        assert_eq!(session.save(), Err(SessionError::Conflict));
        assert_eq!(
            session.save_as(resource(&path), SaveAsTarget::ReplaceExisting),
            Err(SessionError::InvalidSaveAs)
        );
        assert_eq!(
            session.overwrite_confirmed(&baseline),
            Err(SessionError::Conflict)
        );
        assert_eq!(session.refresh_external(), Ok(ExternalChange::Conflict));
        assert_conflict(&session, &local, &external);
        assert_disk(&path, &external);

        if should_overwrite {
            let reviewed = session.external_snapshot().unwrap().version.clone();
            assert_eq!(
                session.overwrite_confirmed(&reviewed),
                Ok(SaveOutcome::Saved)
            );
            assert_clean(&session, &local);
            assert_disk(&path, &local);
        } else {
            assert!(session.reload_and_discard().is_ok());
            assert_clean(&session, &external);
            assert!(!session.can_undo());
            assert_disk(&path, &external);
        }
    }
}

#[test]
fn missing_without_observation_blocks_save_and_confirmed_overwrite() {
    for is_moved in [false, true] {
        let dir = TempDir::new();
        let path = dir.0.join(".env");
        let moved = dir.0.join("moved");
        let mut session = open(&path);
        let local = edit(&mut session);
        let baseline = session.baseline().clone();

        if is_moved {
            assert!(fs::rename(&path, &moved).is_ok());
        } else {
            assert!(fs::remove_file(&path).is_ok());
        }
        assert!(!session.is_missing());

        assert_eq!(
            session.save(),
            Err(SessionError::Storage(StorageError::NotFound))
        );
        assert!(session.is_missing());
        assert_eq!(
            session.overwrite_confirmed(&baseline),
            Err(SessionError::Storage(StorageError::NotFound))
        );
        assert!(session.is_dirty() && session.can_undo());
        assert!(buffer(&session) == local, "local edits changed");
        assert!(is_absent(&path));
        if is_moved {
            assert_disk(&moved, &contents("BASE"));
        }
    }
}

#[test]
fn same_size_same_mtime_rewrite_conflicts_with_own_save() {
    let dir = TempDir::new();
    let path = dir.0.join(".env");
    let mut session = open(&path);
    let saved = edit(&mut session);
    assert_eq!(session.save(), Ok(SaveOutcome::Saved));
    let local = edit_key(&mut session, "LOCAL2");

    let external = with_key_renamed(&saved, "BASE", "BASX");
    let before = inode(&path);
    rewrite_keeping_size_and_mtime(&path, &external);
    assert!(inode(&path) == before);

    assert_eq!(
        session.save(),
        Err(SessionError::Storage(StorageError::Conflict))
    );
    assert_conflict(&session, &local, &external);
    assert_disk(&path, &external);
}

#[test]
fn same_size_same_mtime_rewrite_offers_reload_for_clean_session() {
    in_context(async || {
        let dir = TempDir::new();
        let path = dir.0.join(".env");
        let mut session = open(&path);
        let saved = edit(&mut session);
        assert_eq!(session.save(), Ok(SaveOutcome::Saved));

        let session = Rc::new(RefCell::new(session));
        let (_watcher, checks) = watch(&path, &session);
        let external = with_key_renamed(&saved, "BASE", "BASX");
        let before = inode(&path);
        rewrite_keeping_size_and_mtime(&path, &external);
        assert!(inode(&path) == before);

        expect_check(
            &checks,
            CheckTrigger::Monitor,
            ExternalChange::ReloadAvailable,
            true,
        )
        .await;
        assert_clean(&session.borrow(), &external);
        assert_disk(&path, &external);
    });
}

#[test]
fn stale_reviewed_version_is_rejected_without_writing() {
    let dir = TempDir::new();
    let path = dir.0.join(".env");
    let mut session = open(&path);
    let local = edit(&mut session);
    let reviewed_change = contents("EXTERNAL");
    write(&path, &reviewed_change);
    assert_eq!(session.refresh_external(), Ok(ExternalChange::Conflict));
    let reviewed = session.external_snapshot().unwrap().version.clone();

    let newer = contents("NEWER_EXTERNAL");
    write(&path, &newer);
    assert_eq!(
        session.overwrite_confirmed(&reviewed),
        Err(SessionError::Conflict)
    );
    assert_conflict(&session, &local, &newer);
    assert_eq!(session.save(), Err(SessionError::Conflict));
    assert!(buffer(&session) == local, "local edits changed");
    assert_disk(&path, &newer);
}

#[test]
fn symlink_swap_after_review_is_rejected() {
    let dir = TempDir::new();
    let path = dir.0.join(".env");
    let sibling = dir.0.join("sibling");
    let sibling_bytes = contents("SIBLING");
    let mut session = open(&path);
    let local = edit(&mut session);
    let reviewed_change = contents("EXTERNAL");
    write(&path, &reviewed_change);
    assert_eq!(session.refresh_external(), Ok(ExternalChange::Conflict));
    let reviewed = session.external_snapshot().unwrap().version.clone();

    write(&sibling, &sibling_bytes);
    replace_with_symlink(&path, &sibling);
    assert_eq!(
        session.overwrite_confirmed(&reviewed),
        Err(SessionError::Storage(StorageError::ReadOnly))
    );
    assert!(session.is_dirty() && session.can_undo());
    assert!(buffer(&session) == local, "local edits changed");
    assert_disk(&sibling, &sibling_bytes);
    assert!(fs::read_link(&path).is_ok_and(|target| target == sibling));
}

#[test]
fn symlink_replacement_blocks_refresh_save_and_discard() {
    let dir = TempDir::new();
    let path = dir.0.join(".env");
    let target = dir.0.join("target");
    let target_bytes = contents("TARGET");
    write(&target, &target_bytes);
    let mut session = open(&path);
    let local = edit(&mut session);
    replace_with_symlink(&path, &target);

    assert_eq!(
        session.refresh_external(),
        Err(SessionError::Storage(StorageError::Symlink))
    );
    assert_eq!(
        session.save(),
        Err(SessionError::Storage(StorageError::ReadOnly))
    );
    assert_eq!(
        session.reload_and_discard(),
        Err(SessionError::Storage(StorageError::Symlink))
    );
    assert!(session.is_dirty() && session.can_undo());
    assert!(buffer(&session) == local, "local edits changed");
    assert_disk(&target, &target_bytes);
    assert!(fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_symlink()));
}

#[test]
fn monitor_reports_missing_after_delete_or_move() {
    in_context(async || {
        for is_moved in [false, true] {
            let dir = TempDir::new();
            let path = dir.0.join(".env");
            let moved = dir.0.join("moved");
            let mut session = open(&path);
            let local = edit(&mut session);
            let session = Rc::new(RefCell::new(session));
            let (_watcher, checks) = watch(&path, &session);

            if is_moved {
                assert!(fs::rename(&path, &moved).is_ok());
            } else {
                assert!(fs::remove_file(&path).is_ok());
            }
            expect_check(
                &checks,
                CheckTrigger::Monitor,
                ExternalChange::Missing,
                false,
            )
            .await;

            let session = session.borrow();
            assert!(session.is_missing() && session.is_dirty());
            assert!(buffer(&session) == local, "local edits changed");
            assert!(is_absent(&path));
            if is_moved {
                assert_disk(&moved, &contents("BASE"));
            }
        }
    });
}

#[test]
fn monitor_reports_conflict_across_rename_then_rewrite() {
    in_context(async || {
        let dir = TempDir::new();
        let path = dir.0.join(".env");
        let staging = dir.0.join("staging");
        let mut session = open(&path);
        let local = edit(&mut session);
        let session = Rc::new(RefCell::new(session));
        let (_watcher, checks) = watch(&path, &session);

        let renamed = contents("RENAMED");
        write(&staging, &renamed);
        assert!(fs::rename(&staging, &path).is_ok());
        expect_check(
            &checks,
            CheckTrigger::Monitor,
            ExternalChange::Conflict,
            false,
        )
        .await;

        // The watch must be re-armed on the replacement inode.
        let rewritten = contents("REWRITTEN");
        write(&path, &rewritten);
        expect_check(
            &checks,
            CheckTrigger::Monitor,
            ExternalChange::Conflict,
            false,
        )
        .await;

        let session = session.borrow();
        assert_conflict(&session, &local, &rewritten);
        assert_disk(&path, &rewritten);
    });
}

#[test]
fn parent_rename_poll_reports_missing_and_blocks_save() {
    in_context(async || {
        let dir = TempDir::new();
        let nested = dir.0.join("nested");
        assert!(fs::create_dir(&nested).is_ok());
        let path = nested.join(".env");
        let mut session = open(&path);
        let local = edit(&mut session);
        let session = Rc::new(RefCell::new(session));
        let (watcher, checks) = watch(&path, &session);

        assert!(fs::rename(&nested, dir.0.join("moved")).is_ok());
        watcher.poll_now();
        expect_check(&checks, CheckTrigger::Poll, ExternalChange::Missing, false).await;

        let mut session = session.borrow_mut();
        assert!(session.is_missing());
        assert!(buffer(&session) == local, "local edits changed");
        assert_eq!(
            session.save(),
            Err(SessionError::Storage(StorageError::NotFound))
        );
        assert!(is_absent(&path));
    });
}

#[test]
fn identical_rewrite_is_metadata_only_and_save_keeps_local_edits() {
    in_context(async || {
        let dir = TempDir::new();
        let path = dir.0.join(".env");
        let baseline = contents("BASE");
        let mut session = open(&path);
        let local = edit(&mut session);
        let session = Rc::new(RefCell::new(session));
        let (_watcher, checks) = watch(&path, &session);

        // Same bytes with a new mtime: the hash matches but the version moved.
        rewrite_identical_with_new_mtime(&path, &baseline);
        expect_check(
            &checks,
            CheckTrigger::Monitor,
            ExternalChange::MetadataOnly,
            false,
        )
        .await;
        {
            let session = session.borrow();
            assert!(session.is_dirty() && !session.is_conflicted() && !session.is_missing());
            assert!(buffer(&session) == local, "local edits changed");
            assert!(
                session
                    .external_snapshot()
                    .is_some_and(|snapshot| snapshot.bytes.expose() == &baseline),
                "unexpected external snapshot"
            );
        }

        let mut session = session.borrow_mut();
        assert_eq!(
            session.save(),
            Err(SessionError::Storage(StorageError::Conflict))
        );
        assert_eq!(session.external_change(), ExternalChange::MetadataOnly);
        assert!(session.is_dirty() && !session.is_conflicted() && session.can_undo());
        assert!(buffer(&session) == local);
        assert_disk(&path, &baseline);

        let report = session
            .prepare_observation()
            .expect("prepare fresh observation")
            .run();
        assert_eq!(
            session.accept_metadata_change(report),
            Ok(ExternalChange::Unchanged)
        );
        assert!(session.is_dirty() && session.can_undo());
        assert_disk(&path, &baseline);
        assert_eq!(session.save(), Ok(SaveOutcome::Saved));
        assert_clean(&session, &local);
        assert_disk(&path, &local);
    });
}

#[test]
fn recreated_file_after_missing_is_a_conflict() {
    in_context(async || {
        let dir = TempDir::new();
        let path = dir.0.join(".env");
        let mut session = open(&path);
        let local = edit(&mut session);
        let session = Rc::new(RefCell::new(session));
        let (_watcher, checks) = watch(&path, &session);

        assert!(fs::remove_file(&path).is_ok());
        expect_check(
            &checks,
            CheckTrigger::Monitor,
            ExternalChange::Missing,
            false,
        )
        .await;
        assert!(session.borrow().is_missing());

        let recreated = contents("RECREATED");
        write(&path, &recreated);
        expect_check(
            &checks,
            CheckTrigger::Monitor,
            ExternalChange::Conflict,
            false,
        )
        .await;

        let session = session.borrow();
        assert!(!session.is_missing());
        assert_conflict(&session, &local, &recreated);
        assert_disk(&path, &recreated);
    });
}
