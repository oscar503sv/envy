use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use adw::prelude::*;
use envy::services::state_store::{StateStore, WorkspaceState};
use gtk::{gio, glib};

pub(crate) const STATE_WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const WRITE_DELAY: Duration = Duration::from_millis(150);

pub(crate) struct WorkspaceStateWriter {
    store: Arc<dyn StateStore>,
    pending: RefCell<Option<(Instant, WorkspaceState)>>,
    writing: RefCell<Option<StateWrite>>,
    last_window_closed: Cell<u64>,
}

struct StateWrite {
    finished: gio::Cancellable,
    hold: Option<gio::ApplicationHoldGuard>,
}

impl WorkspaceStateWriter {
    pub(crate) fn new(store: Arc<dyn StateStore>) -> Self {
        Self {
            store,
            pending: RefCell::default(),
            writing: RefCell::default(),
            last_window_closed: Cell::default(),
        }
    }

    pub(crate) fn store(&self) -> Arc<dyn StateStore> {
        Arc::clone(&self.store)
    }

    pub(crate) fn record(self: &Rc<Self>, app: &gtk::Application, uri: String) {
        self.pending.replace(Some((
            Instant::now() + WRITE_DELAY,
            WorkspaceState::new(uri),
        )));
        if let Some(write) = self.writing.borrow_mut().as_mut() {
            write.hold.get_or_insert_with(|| app.hold());
            return;
        }
        let finished = gio::Cancellable::new();
        self.writing.replace(Some(StateWrite {
            finished: finished.clone(),
            hold: Some(app.hold()),
        }));
        let writer = Rc::clone(self);
        glib::spawn_future_local(async move {
            loop {
                let Some(deadline) = writer
                    .pending
                    .borrow()
                    .as_ref()
                    .map(|(deadline, _)| *deadline)
                else {
                    break;
                };
                let wait = deadline.saturating_duration_since(Instant::now());
                if !wait.is_zero() {
                    glib::timeout_future(wait).await;
                    continue;
                }
                let pending = writer.pending.take();
                if let Some((_, state)) = pending {
                    let store = writer.store();
                    let _ = gio::spawn_blocking(move || store.save(&state)).await;
                }
            }
            writer.writing.take();
            finished.cancel();
        });
    }

    pub(crate) fn pending_write(&self) -> Option<gio::Cancellable> {
        self.writing
            .borrow()
            .as_ref()
            .map(|write| write.finished.clone())
    }

    #[cfg(test)]
    pub(crate) fn test_has_application_hold(&self) -> bool {
        self.writing
            .borrow()
            .as_ref()
            .is_some_and(|write| write.hold.is_some())
    }

    pub(crate) fn bound_hold_after_last_window(self: &Rc<Self>, app: &gtk::Application) {
        let Some(finished) = self.pending_write() else {
            return;
        };
        let generation = self.last_window_closed.get().wrapping_add(1);
        self.last_window_closed.set(generation);
        let writer = self.clone();
        let app = app.downgrade();
        glib::spawn_future_local(async move {
            if glib::future_with_timeout(STATE_WRITE_TIMEOUT, finished.future())
                .await
                .is_err()
                && writer.last_window_closed.get() == generation
                && app.upgrade().is_some_and(|app| app.windows().is_empty())
                && let Some(write) = writer.writing.borrow_mut().as_mut()
                && write.finished == finished
            {
                write.hold.take();
            }
        });
    }
}
