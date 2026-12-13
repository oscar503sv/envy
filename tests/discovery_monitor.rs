#![cfg(target_os = "linux")]

//! Directory-monitor refresh for Workspace discovery.
//!
//! Temporary folders live under `$HOME/.cache` because `/tmp` is a small
//! tmpfs on some hosts. URIs are compared in memory only and never printed.

use std::{
    cell::RefCell,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use envy::{
    infrastructure::{
        directory_monitor::{DEBOUNCE, DirectoryMonitor},
        filesystem::GioDirectoryLister,
    },
    services::environment_service::{CancelFlag, EnvironmentService, FolderListing},
};
use gio::{glib, prelude::*};

const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";
const WAIT_LIMIT: Duration = Duration::from_secs(5);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let Some(home) = std::env::var_os("HOME") else {
            panic!("monitor tests need HOME to keep temporaries off /tmp");
        };
        let base = PathBuf::from(home).join(".cache");
        if fs::create_dir_all(&base).is_err() {
            panic!("cannot create the test cache directory");
        }
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let root = base.join(format!("envy-monitor-{}-{id}", std::process::id()));
            match fs::create_dir(&root) {
                Ok(()) => return Self(root),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(_) => panic!("cannot create test directory"),
            }
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

type Events = Rc<RefCell<Vec<String>>>;

fn folder_uri(path: &Path) -> String {
    gio::File::for_path(path).uri().to_string()
}

fn write(path: &Path) {
    assert!(fs::write(path, SENTINEL).is_ok());
}

fn names(listing: &FolderListing) -> Vec<&str> {
    listing.entries().iter().map(|file| file.name()).collect()
}

fn recorder() -> (Events, impl Fn(&str)) {
    let events = Events::default();
    let received = Rc::clone(&events);
    (events, move |uri: &str| {
        received.borrow_mut().push(uri.to_owned());
    })
}

fn in_context(test: impl AsyncFnOnce()) {
    let context = glib::MainContext::new();
    let result = context.with_thread_default(|| context.block_on(test()));
    assert!(result.is_ok());
}

async fn wait_for_next(events: &Events, previous: usize) -> usize {
    let deadline = Instant::now() + WAIT_LIMIT;
    loop {
        let current = events.borrow().len();
        if current > previous {
            return current;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for a directory event"
        );
        glib::timeout_future(Duration::from_millis(20)).await;
    }
}

/// Waits out the debounce window and returns the event count.
async fn settle(events: &Events) -> usize {
    glib::timeout_future(DEBOUNCE + Duration::from_millis(250)).await;
    events.borrow().len()
}

#[test]
fn creating_deleting_and_renaming_dotenv_files_refreshes_the_folder() {
    in_context(async || {
        let dir = TempDir::new();
        let root = dir.path("project");
        assert!(fs::create_dir(&root).is_ok());
        let uri = folder_uri(&root);
        let (events, on_change) = recorder();
        let _monitor = DirectoryMonitor::new([uri.clone()], on_change);
        let mut count = settle(&events).await;
        assert!(count == 0);

        write(&root.join(".env.local"));
        let next = wait_for_next(&events, count).await;
        count = settle(&events).await;
        assert!(next <= count);

        let listing =
            EnvironmentService::new(GioDirectoryLister).discover_folder(&uri, &CancelFlag::new());
        assert!(names(&listing).contains(&".env.local"));

        write(&root.join(".env"));
        wait_for_next(&events, count).await;
        count = settle(&events).await;

        assert!(fs::remove_file(root.join(".env.local")).is_ok());
        wait_for_next(&events, count).await;
        count = settle(&events).await;

        assert!(fs::rename(root.join(".env"), root.join(".env.renamed")).is_ok());
        wait_for_next(&events, count).await;
        count = settle(&events).await;

        assert!(count >= 4);
        assert!(events.borrow().iter().all(|event| event == &uri));
    });
}

#[test]
fn writing_content_does_not_relist_repeatedly() {
    in_context(async || {
        let dir = TempDir::new();
        let root = dir.path("project");
        assert!(fs::create_dir(&root).is_ok());
        let file = root.join(".env");
        write(&file);
        let uri = folder_uri(&root);
        let (events, on_change) = recorder();
        let _monitor = DirectoryMonitor::new([uri], on_change);
        let baseline = settle(&events).await;

        for value in 0..20 {
            assert!(fs::write(&file, format!("A={value}\n{SENTINEL}\n")).is_ok());
        }
        let after = settle(&events).await;
        // A single stray metadata event is fine; a storm is not.
        assert!(after.saturating_sub(baseline) <= 1);
        assert!(settle(&events).await == after);
    });
}

#[test]
fn replacing_the_watched_set_ignores_the_removed_folder() {
    in_context(async || {
        let dir = TempDir::new();
        let first = dir.path("first");
        let second = dir.path("second");
        assert!(fs::create_dir(&first).is_ok());
        assert!(fs::create_dir(&second).is_ok());
        let first_uri = folder_uri(&first);
        let second_uri = folder_uri(&second);
        let (events, on_change) = recorder();
        let monitor = DirectoryMonitor::new([first_uri.clone(), second_uri.clone()], on_change);
        let mut count = settle(&events).await;
        assert!(count == 0);

        write(&first.join(".env"));
        wait_for_next(&events, count).await;
        settle(&events).await;
        assert!(events.borrow().last() == Some(&first_uri));

        monitor.set_folders([second_uri.clone()]);
        count = settle(&events).await;

        write(&first.join(".env.local"));
        let after_removed = settle(&events).await;
        assert!(after_removed == count);

        write(&second.join(".env"));
        wait_for_next(&events, after_removed).await;
        let final_count = settle(&events).await;
        assert!(final_count > after_removed);
        assert!(events.borrow().last() == Some(&second_uri));
    });
}

#[test]
fn dropping_the_monitor_stops_callbacks() {
    in_context(async || {
        let dir = TempDir::new();
        let root = dir.path("project");
        assert!(fs::create_dir(&root).is_ok());
        let uri = folder_uri(&root);
        let (events, on_change) = recorder();
        let monitor = DirectoryMonitor::new([uri], on_change);
        assert!(settle(&events).await == 0);

        drop(monitor);
        write(&root.join(".env"));
        assert!(settle(&events).await == 0);
    });
}

#[test]
fn a_cancelled_listing_reports_cancelled() {
    let dir = TempDir::new();
    let root = dir.path("project");
    assert!(fs::create_dir(&root).is_ok());
    write(&root.join(".env"));

    let cancel = CancelFlag::new();
    cancel.cancel();
    let listing =
        EnvironmentService::new(GioDirectoryLister).discover_folder(&folder_uri(&root), &cancel);
    assert!(listing.is_cancelled());
    assert!(listing.entries().is_empty());
}

#[test]
fn a_recreated_folder_is_watched_again_after_the_next_listing() {
    in_context(async || {
        let dir = TempDir::new();
        let root = dir.path("project");
        assert!(fs::create_dir(&root).is_ok());
        write(&root.join(".env"));
        let uri = folder_uri(&root);
        let (events, on_change) = recorder();
        let monitor = DirectoryMonitor::new([uri.clone()], on_change);
        let mut count = settle(&events).await;

        // Like `rm -rf` followed by a fresh clone at the same path.
        assert!(fs::remove_dir_all(&root).is_ok());
        assert!(fs::create_dir(&root).is_ok());
        wait_for_next(&events, count).await;
        count = settle(&events).await;

        // The window re-lists and hands the same set back.
        monitor.set_folders([uri.clone()]);
        let deadline = Instant::now() + WAIT_LIMIT;
        let probe = root.join(".env.local");
        while events.borrow().len() == count {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for a recreated watch"
            );
            write(&probe);
            assert!(fs::remove_file(&probe).is_ok());
            glib::timeout_future(Duration::from_millis(50)).await;
        }
        assert!(events.borrow().iter().all(|event| event == &uri));
    });
}
