use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use adw::prelude::*;
use envy::services::state_store::{StateStore, WorkspaceState};
use gtk::{gio, glib};

const WRITE_DELAY: Duration = Duration::from_millis(150);

pub(crate) struct WorkspaceStateWriter {
    store: Arc<dyn StateStore>,
    pending: RefCell<Option<(Instant, WorkspaceState)>>,
    writing: RefCell<Option<gio::Cancellable>>,
}

impl WorkspaceStateWriter {
    pub(crate) fn new(store: Arc<dyn StateStore>) -> Self {
        Self {
            store,
            pending: RefCell::default(),
            writing: RefCell::default(),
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
        if self.writing.borrow().is_some() {
            return;
        }
        let finished = gio::Cancellable::new();
        self.writing.replace(Some(finished.clone()));
        let hold = app.hold();
        let writer = Rc::clone(self);
        glib::spawn_future_local(async move {
            let _hold = hold;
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
        self.writing.borrow().clone()
    }
}
