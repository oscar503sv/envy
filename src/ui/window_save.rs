use std::io::ErrorKind;

use adw::prelude::*;
use envy::services::{
    document_service::{SaveAsTarget, SaveJob, SaveOutcome, SessionError},
    session_registry::{OpenStatus, SessionKey},
    storage::{PostWriteFailure, ResourceRef, StorageError},
};
use glib::subclass::prelude::ObjectSubclassIsExt;

use super::{
    DocumentSession, Rc, RefCell, Window, WindowRegistry, conflict_view::ExternalState, gettext,
    glib,
};
use crate::{application::reserve_window, cli};

struct SaveDestination {
    registry: WindowRegistry,
    key: SessionKey,
}

impl Drop for SaveDestination {
    fn drop(&mut self) {
        self.registry.borrow_mut().cancel_open(&self.key);
    }
}

impl Window {
    pub(crate) fn attach_registry(&self, registry: WindowRegistry) {
        if self.imp().registry.borrow().is_some() {
            return;
        }
        self.imp().registry.replace(Some(registry));
        // Hiding a toplevel also unrealizes it, which would drop unsaved Workspace
        // sessions. Windows are only ever destroyed today; keep it that way or
        // release on destroy alone.
        self.connect_unrealize(Self::release_registry_entries);
        self.connect_destroy(Self::release_registry_entries);
    }

    fn release_registry_entries(&self) {
        self.release_workspace_documents();
        self.release_window_registry_key();
    }

    pub(super) fn release_window_registry_key(&self) {
        if let (Some(registry), Some(key)) = (self.registry(), self.imp().registry_key.take()) {
            registry
                .borrow_mut()
                .remove_if(&key, |handle| handle.id == self.registry_id());
        }
    }

    /// Stable for the window's lifetime and never reused, unlike its address,
    /// so a stale registry handle can never match a newer window.
    pub(crate) fn registry_id(&self) -> usize {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
        let imp = self.imp();
        if imp.registry_id.get() == 0 {
            imp.registry_id
                .set(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        }
        imp.registry_id.get()
    }

    pub(crate) fn set_registry_key(&self, key: SessionKey) {
        self.imp().registry_key.replace(Some(key));
    }

    pub(crate) fn session_key(session: &DocumentSession) -> SessionKey {
        SessionKey::new(session.resource(), session.device_and_inode())
    }

    fn adopt_registry_key(
        &self,
        document: &Rc<ExternalState>,
        registry: &WindowRegistry,
        reserved: &SessionKey,
        key: SessionKey,
        resource: &ResourceRef,
    ) {
        let workspace_key = self.workspace_key(document);
        let old = workspace_key
            .clone()
            .or_else(|| self.imp().registry_key.borrow().clone());
        if !self.is_destroyed()
            && let Some(old) = old
            && registry
                .borrow_mut()
                .rekey_reserved(&old, reserved, key.clone())
        {
            if workspace_key.is_some() {
                self.rekey_workspace_document(&old, key, resource);
            } else {
                self.set_registry_key(key);
            }
        }
    }

    pub(super) fn refresh_registry_key(
        &self,
        document: &Rc<ExternalState>,
        session: &DocumentSession,
    ) {
        let key = Self::session_key(session);
        if self
            .workspace_key(document)
            .or_else(|| self.imp().registry_key.borrow().clone())
            .as_ref()
            .is_some_and(|old| old != &key)
            && let Some(registry) = self.registry()
            && matches!(reserve_window(&registry, &key), OpenStatus::Reserved)
        {
            self.adopt_registry_key(document, &registry, &key, key.clone(), session.resource());
            registry.borrow_mut().cancel_open(&key);
        }
    }

    pub(super) fn install_save_actions(&self) {
        let save = gio::SimpleAction::new("save", None);
        save.set_enabled(false);
        let window = self.downgrade();
        save.connect_activate(move |_, _| {
            if let Some(window) = window.upgrade() {
                window.save_document();
            }
        });
        self.add_action(&save);

        let save_as = gio::SimpleAction::new("save-as", None);
        save_as.set_enabled(false);
        let window = self.downgrade();
        save_as.connect_activate(move |_, _| {
            if let Some(window) = window.upgrade() {
                window.choose_destination();
            }
        });
        self.add_action(&save_as);
    }

    pub(crate) fn is_save_active(&self) -> bool {
        self.imp().is_choosing_destination.get()
            || self.imp().is_close_save_waiting.get()
            || self.has_deferred_save()
            || self
                .session()
                .is_some_and(|session| session.borrow().is_saving())
    }

    pub(super) fn refresh_save_status(&self, session: Option<&DocumentSession>) {
        self.refresh_save_actions(session);
        let is_deferred = self.has_deferred_save() || self.imp().is_close_save_waiting.get();

        let name = session
            .and_then(|session| gio::File::for_uri(session.resource().uri()).basename())
            .map(|name| {
                super::workspace_sidebar::isolated_name(&glib::filename_display_name(&name))
            });
        if self.is_workspace_visible() {
            let title = name.unwrap_or_else(|| gettext("Envy"));
            self.set_workspace_document_title(&title);
            self.set_title(Some(&title));
        } else if let Some(name) = &name {
            self.set_title(Some(name));
        }

        let label = &self.imp().save_status;
        let Some(session) = session else {
            label.set_visible(false);
            return;
        };
        let message = match (
            session.is_saving() || is_deferred,
            session.has_unverified_permissions(),
        ) {
            (true, true) => Some(gettext("Saving… File permissions may have changed.")),
            (true, false) => Some(gettext("Saving…")),
            (false, true) => Some(gettext("File permissions may have changed.")),
            (false, false) => None,
        };
        label.set_label(message.as_deref().unwrap_or_default());
        label.set_visible(message.is_some());
    }

    pub(super) fn refresh_save_actions(&self, session: Option<&DocumentSession>) {
        let can_save_as = !self.has_modal_shortcut_block()
            && !self.imp().is_close_save_waiting.get()
            && !self.has_deferred_save()
            && session.is_some_and(|session| !session.is_protected() && !session.is_saving());
        let can_save = can_save_as
            && session.is_some_and(|session| {
                can_overwrite(session) && (session.is_dirty() || self.has_open_draft())
            });
        for (name, enabled) in [("save", can_save), ("save-as", can_save_as)] {
            if let Some(action) = self.lookup_action(name).and_downcast::<gio::SimpleAction>() {
                action.set_enabled(enabled);
            }
        }
    }

    pub(in crate::ui) fn refresh_draft_save_action(&self) {
        if let Some(session) = self.session()
            && let Ok(session) = session.try_borrow()
        {
            self.refresh_save_actions(Some(&session));
        }
    }

    pub(super) fn save_document(&self) {
        let Some(session) = self.session() else {
            return;
        };
        if self.is_destroyed() || self.is_save_active() || !can_overwrite(&session.borrow()) {
            return;
        }
        if !self.confirm_drafts_for_save()
            || !session.borrow().is_dirty()
            || self.defer_save_if_observing()
        {
            return;
        }
        self.start_save(session);
    }

    fn confirm_drafts_for_save(&self) -> bool {
        if self.confirm_open_drafts() {
            return true;
        }
        self.toast(&gettext("Finish editing the value before saving."));
        false
    }

    pub(super) fn confirm_open_drafts(&self) -> bool {
        let editor = self.imp().editor.borrow().clone();
        editor.is_none_or(|editor| editor.confirm_open_drafts())
    }

    fn start_save(&self, session: Rc<RefCell<DocumentSession>>) -> Option<glib::JoinHandle<bool>> {
        let prepared = session.borrow_mut().prepare_save();
        let job = match prepared {
            Ok(job) => job,
            Err(error) => {
                self.show_save_result(Err(error));
                return None;
            }
        };
        self.refresh_status();
        let window = self.clone();
        Some(glib::spawn_future_local(async move {
            let outcome = window.run_save(&session, job).await;
            window.show_save_result(outcome);
            is_successful(outcome)
        }))
    }

    pub(super) async fn save_for_close(&self, save_as: bool) -> bool {
        let Some(session) = self.session() else {
            return false;
        };
        if self.is_save_active() {
            return false;
        }
        // Neither Save nor Save As can succeed until the banner is acknowledged,
        // so say so before the user walks through a file chooser.
        if session.borrow().permission_warning().is_some() {
            self.show_save_result(Err(SessionError::PostWriteWarningUnacknowledged));
            return false;
        }
        if !self.confirm_drafts_for_save() {
            return false;
        }
        if save_as {
            return match self.start_save_as(session) {
                Some(save) => matches!(save.await, Ok(true)),
                None => false,
            };
        }
        self.imp().is_close_save_waiting.set(true);
        self.refresh_status();
        self.wait_for_observation().await;
        self.imp().is_close_save_waiting.set(false);
        self.refresh_status();
        if self.is_destroyed()
            || !self
                .session()
                .is_some_and(|current| Rc::ptr_eq(&current, &session))
            || self.has_open_draft()
        {
            return false;
        }
        match self.start_save(session) {
            Some(save) => matches!(save.await, Ok(true)),
            None => false,
        }
    }

    pub(super) fn choose_destination(&self) {
        let Some(session) = self.session() else {
            return;
        };
        if !self.is_save_active() && self.confirm_drafts_for_save() {
            self.start_save_as(session);
        }
    }

    fn start_save_as(
        &self,
        session: Rc<RefCell<DocumentSession>>,
    ) -> Option<glib::JoinHandle<bool>> {
        if self.is_destroyed() || self.is_save_active() || session.borrow().is_protected() {
            return None;
        }
        self.imp().is_choosing_destination.set(true);
        self.refresh_status();
        let window = self.clone();
        Some(glib::spawn_future_local(async move {
            let is_saved = window.save_copy(&session).await;
            window.imp().is_choosing_destination.set(false);
            window.refresh_status();
            window.resume_pending_observation();
            is_saved
        }))
    }

    async fn save_copy(&self, session: &RefCell<DocumentSession>) -> bool {
        let dialog = gtk::FileDialog::builder()
            .title(gettext("Save As"))
            .modal(true)
            .build();
        let file = match dialog.save_future(Some(self)).await {
            Ok(file) => file,
            Err(error) => {
                if !error.matches(gtk::DialogError::Dismissed)
                    && !error.matches(gtk::DialogError::Cancelled)
                {
                    self.toast(&gettext("The save dialog could not be opened."));
                }
                return false;
            }
        };
        let target = match cli::resource_for(&file) {
            Ok(resource) => resource,
            Err(error) => {
                self.show_save_result(Err(error));
                return false;
            }
        };
        if target == *session.borrow().resource() {
            self.show_save_result(Err(SessionError::InvalidSaveAs));
            return false;
        }
        let Some(registry) = self.imp().registry.borrow().clone() else {
            self.toast(&gettext("Envy could not save the file."));
            return false;
        };
        self.save_selected_destination(session, registry, target)
            .await
    }

    pub(super) async fn save_selected_destination(
        &self,
        session: &RefCell<DocumentSession>,
        registry: WindowRegistry,
        resource: ResourceRef,
    ) -> bool {
        let identity = match cli::probe_identity(&resource).await {
            Ok(identity) => Some(identity),
            Err(ErrorKind::NotFound) => None,
            Err(kind) => {
                self.show_save_result(Err(StorageError::Io { kind }.into()));
                return false;
            }
        };
        let key = SessionKey::new(&resource, identity);
        if !matches!(reserve_window(&registry, &key), OpenStatus::Reserved) {
            self.toast(&gettext(
                "The destination is already open or in use by another window.",
            ));
            return false;
        }
        let destination = SaveDestination { registry, key };
        let target = identity.map_or(SaveAsTarget::New, SaveAsTarget::ReplaceObserved);
        let outcome = match self.save_to(session, &resource, target).await {
            Err(SessionError::Storage(StorageError::AlreadyExists)) => {
                Err(StorageError::Conflict.into())
            }
            outcome => outcome,
        };
        if session.borrow().resource() == &resource
            && let Some(document) = self.document()
        {
            let key = Self::session_key(&session.borrow());
            self.adopt_registry_key(
                &document,
                &destination.registry,
                &destination.key,
                key,
                &resource,
            );
        }
        self.observe_after_save();
        self.show_save_result(outcome);
        is_successful(outcome)
    }

    async fn save_to(
        &self,
        session: &RefCell<DocumentSession>,
        resource: &ResourceRef,
        target: SaveAsTarget,
    ) -> Result<SaveOutcome, SessionError> {
        self.wait_for_observation().await;
        if self.is_destroyed()
            || !self
                .session()
                .is_some_and(|current| std::ptr::eq(current.as_ref(), session))
        {
            return Err(SessionError::SaveInterrupted);
        }
        let job = session
            .borrow_mut()
            .prepare_save_as(resource.clone(), target)?;
        self.refresh_status();
        self.run_save(session, job).await
    }

    async fn run_save(
        &self,
        session: &RefCell<DocumentSession>,
        job: SaveJob,
    ) -> Result<SaveOutcome, SessionError> {
        let report = gio::spawn_blocking(move || job.run()).await.ok();
        let outcome = session.borrow_mut().finish_save(report);
        self.refresh_status();
        if !self.imp().is_choosing_destination.get() {
            self.observe_after_save();
        }
        outcome
    }

    fn show_save_result(&self, result: Result<SaveOutcome, SessionError>) {
        self.refresh_status();
        match result {
            Ok(SaveOutcome::Reloaded) => {
                self.announce_status(
                    &gettext("The file changed on disk and was reloaded"),
                    gtk::AccessibleAnnouncementPriority::Medium,
                );
                self.toast(&gettext("Reloaded"));
            }
            Ok(SaveOutcome::Saved) => {
                self.announce_status(
                    &gettext("Saved"),
                    gtk::AccessibleAnnouncementPriority::Medium,
                );
                if !self.has_open_draft() {
                    self.toast(&gettext("Saved"));
                }
            }
            Ok(SaveOutcome::WrittenWithWarning {
                reason: PostWriteFailure::Content,
                ..
            }) => {
                let message =
                    gettext("The file was written, but Envy could not verify its contents.");
                self.announce_status(&message, gtk::AccessibleAnnouncementPriority::High);
                self.toast(&message);
            }
            Ok(_) => {}
            Err(error) => {
                self.announce_status(
                    &gettext("Saving failed"),
                    gtk::AccessibleAnnouncementPriority::High,
                );
                self.toast(&cli::save_error_message(error));
            }
        }
    }

    pub(super) fn toast(&self, message: &str) {
        self.toast_overlay().add_toast(adw::Toast::new(message));
    }
}

fn is_successful(outcome: Result<SaveOutcome, SessionError>) -> bool {
    matches!(outcome, Ok(SaveOutcome::Saved | SaveOutcome::Unchanged))
}

fn can_overwrite(session: &DocumentSession) -> bool {
    !session.is_read_only()
        && !session.is_protected()
        && !session.is_conflicted()
        && !session.is_saving()
        && session.permission_warning().is_none()
}

pub(super) fn post_write_warning(reason: PostWriteFailure) -> String {
    match reason {
        PostWriteFailure::Mode => gettext(
            "The file was written, but its permission bits could not be verified. Acknowledge this warning to save again.",
        ),
        PostWriteFailure::Owner => gettext(
            "The file was written, but its owner and group could not be verified. Acknowledge this warning to save again.",
        ),
        PostWriteFailure::Acl => gettext(
            "The file was written, but its access control list could not be verified. Acknowledge this warning to save again.",
        ),
        PostWriteFailure::SelinuxLabel => gettext(
            "The file was written, but its SELinux label could not be verified. Acknowledge this warning to save again.",
        ),
        PostWriteFailure::Identity => gettext(
            "The file was written, but its identity could not be verified. Acknowledge this warning to continue.",
        ),
        _ => gettext("The file was written, but verification failed."),
    }
}
