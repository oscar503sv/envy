//! Directory monitors for Workspace discovery refreshes.
//!
//! One [`gio::FileMonitor`] per registered folder, owned by a worker with a
//! private main context. Bursts are coalesced before the caller's callback runs,
//! so a rename that emits several events re-lists a folder once. Content
//! writes are ignored: only entries appearing, disappearing or changing type
//! can change a dotenv listing.
//!
//! Creating a monitor is best effort. A folder on a backend without monitor
//! support is simply not watched; the manual Refresh action still works and
//! no error is reported per folder. The callback receives the folder URI in
//! memory and must never log it (PRD §8.2).

use std::{
    cell::RefCell,
    collections::HashSet,
    rc::Rc,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use gio::{FileMonitorEvent, FileMonitorFlags, glib, prelude::*};

/// Delay that coalesces a burst of directory events into one callback.
pub const DEBOUNCE: Duration = Duration::from_millis(300);

/// Watches registered folders and reports which folder changed.
///
/// Create, use and drop it on the main thread that owns the thread-default
/// main context. The callback runs on that context.
pub struct DirectoryMonitor {
    requested: Rc<RefCell<Vec<String>>>,
    requests: Arc<Mailbox<WatchRequest>>,
    events: Option<glib::JoinHandle<()>>,
}

#[derive(Default)]
enum WatchRequest {
    #[default]
    Idle,
    Replace(Vec<String>),
    Shutdown,
}

struct Mailbox<T>(Mutex<(T, gio::Cancellable)>);

impl<T: Default> Default for Mailbox<T> {
    fn default() -> Self {
        Self(Mutex::new((T::default(), gio::Cancellable::new())))
    }
}

impl<T: Default> Mailbox<T> {
    fn update(&self, update: impl FnOnce(&mut T)) {
        let signal = {
            let mut slot = self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            update(&mut slot.0);
            slot.1.clone()
        };
        signal.cancel();
    }

    async fn receive(&self) -> T {
        let signal = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .1
            .clone();
        // The cancellable is a one-shot wakeup for the current batch.
        signal.await;
        let mut slot = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        slot.1 = gio::Cancellable::new();
        std::mem::take(&mut slot.0)
    }
}

struct State {
    context: glib::MainContext,
    folders: RefCell<Vec<WatchedFolder>>,
    pending: RefCell<Option<glib::JoinHandle<()>>>,
    pending_uris: RefCell<HashSet<String>>,
    events: Arc<Mailbox<HashSet<String>>>,
}

struct WatchedFolder {
    uri: String,
    monitor: gio::FileMonitor,
    /// The folder itself was deleted or moved; the next `set_folders` makes a
    /// new watch instead of keeping this dead one.
    is_stale: std::cell::Cell<bool>,
}

impl DirectoryMonitor {
    /// Watches the initial folder set. Folders that cannot be watched are
    /// skipped silently.
    pub fn new<S: Into<String>>(
        folder_uris: impl IntoIterator<Item = S>,
        on_change: impl Fn(&str) + 'static,
    ) -> Self {
        let requests = Arc::new(Mailbox::default());
        let events = Arc::new(Mailbox::<HashSet<String>>::default());
        let requested = Rc::new(RefCell::new(Vec::new()));
        let inbox = Arc::clone(&requests);
        let outbox = Arc::clone(&events);
        let worker = thread::Builder::new()
            .name("envy-folder-monitor".into())
            .spawn(move || {
                run_worker(&inbox, outbox);
            });
        let events = worker.ok().map(|_| {
            let requested = Rc::clone(&requested);
            glib::MainContext::ref_thread_default().spawn_local(async move {
                loop {
                    for uri in events.receive().await {
                        let is_requested = requested.borrow().contains(&uri);
                        if is_requested {
                            on_change(&uri);
                        }
                    }
                }
            })
        });
        let monitor = Self {
            requested,
            requests,
            events,
        };
        monitor.set_folders(folder_uris);
        monitor
    }

    /// Replaces the desired set asynchronously. Existing watches are retained
    /// when possible. Events from removed folders are ignored immediately.
    pub fn set_folders<S: Into<String>>(&self, folder_uris: impl IntoIterator<Item = S>) {
        let folders: Vec<_> = folder_uris.into_iter().map(Into::into).collect();
        self.requested.replace(folders.clone());
        self.requests
            .update(|request| *request = WatchRequest::Replace(folders));
    }
}

impl Drop for DirectoryMonitor {
    fn drop(&mut self) {
        self.requested.borrow_mut().clear();
        if let Some(events) = self.events.take() {
            events.abort();
        }
        self.requests
            .update(|request| *request = WatchRequest::Shutdown);
    }
}

fn run_worker(requests: &Mailbox<WatchRequest>, events: Arc<Mailbox<HashSet<String>>>) {
    let context = glib::MainContext::new();
    // GIO binds monitor delivery to the thread-default context at creation.
    let _ = context.with_thread_default(|| {
        context.block_on(async {
            let state = Rc::new(State {
                context: context.clone(),
                folders: RefCell::default(),
                pending: RefCell::default(),
                pending_uris: RefCell::default(),
                events,
            });
            loop {
                match requests.receive().await {
                    WatchRequest::Replace(folders) => state.set_folders(folders),
                    WatchRequest::Shutdown => break,
                    WatchRequest::Idle => {}
                }
            }
        });
    });
}

impl State {
    fn set_folders(self: &Rc<Self>, folder_uris: Vec<String>) {
        let mut seen = HashSet::new();
        let mut requested = Vec::new();
        for uri in folder_uris {
            if seen.insert(uri.clone()) {
                requested.push(uri);
            }
        }

        let mut existing: Vec<WatchedFolder> = self.folders.borrow_mut().drain(..).collect();
        let mut retained = Vec::with_capacity(requested.len());
        for uri in requested {
            match existing
                .iter()
                .position(|folder| folder.uri == uri && !folder.is_stale.get())
            {
                Some(index) => retained.push(existing.swap_remove(index)),
                None => {
                    if let Some(monitor) = self.watch(&uri) {
                        retained.push(WatchedFolder {
                            uri,
                            monitor,
                            is_stale: std::cell::Cell::new(false),
                        });
                    }
                }
            }
        }
        for folder in existing {
            folder.monitor.cancel();
        }

        {
            let watched: HashSet<&str> =
                retained.iter().map(|folder| folder.uri.as_str()).collect();
            self.pending_uris
                .borrow_mut()
                .retain(|uri| watched.contains(uri.as_str()));
        }
        *self.folders.borrow_mut() = retained;
    }

    fn watch(self: &Rc<Self>, uri: &str) -> Option<gio::FileMonitor> {
        let file = gio::File::for_uri(uri);
        // Keep gvfs and other remote backends out, matching the lister.
        if !file.has_uri_scheme("file") || file.path().is_none() {
            return None;
        }
        let monitor = file
            .monitor_directory(FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
            .ok()?;
        let weak = Rc::downgrade(self);
        let folder_uri = uri.to_owned();
        monitor.connect_changed(move |_, changed, _, event| {
            if !affects_listing(event) {
                return;
            }
            let Some(state) = weak.upgrade() else {
                return;
            };
            // The watch dies with the folder's inode. Dropping it lets the
            // next `set_folders` watch a folder recreated at the same path.
            if is_removal(event) && changed.equal(&file) {
                state.forget(&folder_uri);
            }
            state.schedule(folder_uri.clone());
        });
        Some(monitor)
    }

    fn forget(&self, folder_uri: &str) {
        let Ok(folders) = self.folders.try_borrow() else {
            return;
        };
        for folder in folders.iter().filter(|folder| folder.uri == folder_uri) {
            folder.is_stale.set(true);
        }
    }

    fn schedule(self: &Rc<Self>, folder_uri: String) {
        self.pending_uris.borrow_mut().insert(folder_uri);
        if self.pending.borrow().is_some() {
            return;
        }
        // The global default context belongs to the UI.
        let weak = Rc::downgrade(self);
        let task = self.context.spawn_local(async move {
            glib::timeout_future(DEBOUNCE).await;
            if let Some(state) = weak.upgrade() {
                state.flush();
            }
        });
        self.pending.replace(Some(task));
    }

    fn flush(&self) {
        self.pending.take();
        let pending = self.pending_uris.take();
        if !pending.is_empty() {
            self.events.update(|batch| batch.extend(pending));
        }
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(task) = self.pending.get_mut().take() {
            task.abort();
        }
        for folder in self.folders.get_mut().drain(..) {
            folder.monitor.cancel();
        }
    }
}

fn is_removal(event: FileMonitorEvent) -> bool {
    matches!(
        event,
        FileMonitorEvent::Deleted | FileMonitorEvent::MovedOut | FileMonitorEvent::Renamed
    )
}

/// Whether an event can change which dotenv files a folder lists.
///
/// `Changed` and `ChangesDoneHint` describe file content, so they are ignored
/// and an editor writing bytes does not cause a listing storm.
fn affects_listing(event: FileMonitorEvent) -> bool {
    matches!(
        event,
        FileMonitorEvent::Created
            | FileMonitorEvent::Deleted
            | FileMonitorEvent::Moved
            | FileMonitorEvent::Renamed
            | FileMonitorEvent::MovedIn
            | FileMonitorEvent::MovedOut
            | FileMonitorEvent::AttributeChanged
    )
}

#[cfg(test)]
mod tests {
    use super::affects_listing;
    use gio::FileMonitorEvent;

    #[test]
    fn content_events_do_not_trigger_a_listing() {
        assert!(!affects_listing(FileMonitorEvent::Changed));
        assert!(!affects_listing(FileMonitorEvent::ChangesDoneHint));
    }

    #[test]
    fn entry_events_trigger_a_listing() {
        for event in [
            FileMonitorEvent::Created,
            FileMonitorEvent::Deleted,
            FileMonitorEvent::Moved,
            FileMonitorEvent::Renamed,
            FileMonitorEvent::MovedIn,
            FileMonitorEvent::MovedOut,
            FileMonitorEvent::AttributeChanged,
        ] {
            assert!(affects_listing(event));
        }
    }
}
