//! Directory monitors for Workspace discovery refreshes.
//!
//! One [`gio::FileMonitor`] per registered folder, created on the caller's
//! thread-default main context. Bursts are coalesced before the callback runs,
//! so a rename that emits several events re-lists a folder once. Content
//! writes are ignored: only entries appearing, disappearing or changing type
//! can change a dotenv listing.
//!
//! Creating a monitor is best effort. A folder on a backend without monitor
//! support is simply not watched; the manual Refresh action still works and
//! no error is reported per folder. The callback receives the folder URI in
//! memory and must never log it (PRD §8.2).

use std::{cell::RefCell, collections::HashSet, rc::Rc, time::Duration};

use gio::{FileMonitorEvent, FileMonitorFlags, glib, prelude::*};

/// Delay that coalesces a burst of directory events into one callback.
pub const DEBOUNCE: Duration = Duration::from_millis(300);

/// Watches registered folders and reports which folder changed.
///
/// Create, use and drop it on the main thread that owns the thread-default
/// main context. The callback runs on that context.
pub struct DirectoryMonitor {
    state: Rc<State>,
}

struct State {
    context: glib::MainContext,
    folders: RefCell<Vec<WatchedFolder>>,
    pending: RefCell<Option<glib::JoinHandle<()>>>,
    pending_uris: RefCell<HashSet<String>>,
    on_change: Box<dyn Fn(&str)>,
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
        let state = Rc::new(State {
            context: glib::MainContext::ref_thread_default(),
            folders: RefCell::new(Vec::new()),
            pending: RefCell::new(None),
            pending_uris: RefCell::new(HashSet::new()),
            on_change: Box::new(on_change),
        });
        let monitor = Self { state };
        monitor.set_folders(folder_uris);
        monitor
    }

    /// Replaces the watched set. Monitors for folders that stay are kept;
    /// monitors for removed folders are cancelled and never fire again.
    pub fn set_folders<S: Into<String>>(&self, folder_uris: impl IntoIterator<Item = S>) {
        self.state.set_folders(folder_uris);
    }
}

impl State {
    fn set_folders<S: Into<String>>(self: &Rc<Self>, folder_uris: impl IntoIterator<Item = S>) {
        let mut seen = HashSet::new();
        let mut requested = Vec::new();
        for uri in folder_uris {
            let uri = uri.into();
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
        let monitor = self
            .context
            .with_thread_default(|| {
                file.monitor_directory(FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
            })
            .ok()?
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
        // A future on the monitors' own context, instead of the global
        // `timeout_add_local_once`, so tests can drive an isolated context.
        let weak = Rc::downgrade(self);
        let task = self.context.spawn_local(async move {
            glib::timeout_future(DEBOUNCE).await;
            if let Some(state) = weak.upgrade() {
                state.flush();
            }
        });
        self.pending.replace(Some(task));
    }

    fn flush(self: &Rc<Self>) {
        self.pending.take();
        let pending: Vec<String> = self.pending_uris.borrow_mut().drain().collect();
        // Collect before calling out: the callback may replace the watched set
        // or drop the monitor.
        let watched: HashSet<String> = self
            .folders
            .borrow()
            .iter()
            .map(|folder| folder.uri.clone())
            .collect();
        for uri in pending {
            if watched.contains(&uri) {
                (self.on_change)(&uri);
            }
        }
    }
}

impl Drop for DirectoryMonitor {
    fn drop(&mut self) {
        if let Some(task) = self.state.pending.take() {
            task.abort();
        }
        for folder in self.state.folders.borrow_mut().drain(..) {
            folder.monitor.cancel();
        }
        self.state.pending_uris.borrow_mut().clear();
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
