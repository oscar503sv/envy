use adw::prelude::*;
use envy::services::{
    document_service::{SaveAsTarget, SaveJob, SaveOutcome, SessionError},
    session_registry::OpenStatus,
    storage::{PostWriteFailure, ResourceRef, StorageError},
};
use glib::subclass::prelude::ObjectSubclassIsExt;

use super::{DocumentSession, Rc, RefCell, Window, WindowRegistry, gettext, glib};
use crate::cli;

struct SaveDestination {
    registry: WindowRegistry,
    resource: ResourceRef,
}

impl Drop for SaveDestination {
    fn drop(&mut self) {
        self.registry.borrow_mut().cancel_open(&self.resource);
    }
}

impl Window {
    pub(crate) fn attach_registry(&self, registry: WindowRegistry) {
        if self.imp().registry.borrow().is_some() {
            return;
        }
        *self.imp().registry.borrow_mut() = Some(Rc::clone(&registry));
        self.connect_destroy(move |window| {
            if let Some(session) = window.session() {
                registry.borrow_mut().remove(session.borrow().resource());
            } else if let Some(resource) = window.notice_resource() {
                registry.borrow_mut().remove(&resource);
            }
        });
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

        let Some(session) = session else {
            return;
        };
        let file = gio::File::for_uri(session.resource().uri());
        if let Some(path) = file.path() {
            self.set_title(Some(&glib::filename_display_basename(path)));
        }

        let message = match (
            session.is_saving() || is_deferred,
            session.has_unverified_permissions(),
        ) {
            (true, true) => Some(gettext("Saving… File permissions may have changed.")),
            (true, false) => Some(gettext("Saving…")),
            (false, true) => Some(gettext("File permissions may have changed.")),
            (false, false) => None,
        };
        let label = &self.imp().save_status;
        label.set_label(message.unwrap_or_default());
        label.set_visible(message.is_some());
    }

    fn refresh_save_actions(&self, session: Option<&DocumentSession>) {
        let can_save_as = !self.imp().is_choosing_destination.get()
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
        let editor = self.imp().editor.borrow().clone();
        if editor.is_none_or(|editor| editor.confirm_open_drafts()) {
            return true;
        }
        self.toast(gettext("Finish editing the value before saving."));
        false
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
                    self.toast(gettext("The save dialog could not be opened."));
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
        let original = session.borrow().resource().clone();
        if target == original {
            self.show_save_result(Err(SessionError::InvalidSaveAs));
            return false;
        }
        let Some(registry) = self.imp().registry.borrow().clone() else {
            self.toast(gettext("Envy could not save the file."));
            return false;
        };
        let status = registry.borrow_mut().begin_open(&target);
        if !matches!(status, OpenStatus::Reserved) {
            self.toast(gettext(
                "The destination is already open or in use by another window.",
            ));
            return false;
        }
        let destination = SaveDestination {
            registry,
            resource: target,
        };

        // The chooser returns a file without telling us whether it confirmed
        // replacement. Use exclusive creation and ask explicitly before replacing.
        let mut outcome = self
            .save_to(session, &destination.resource, SaveAsTarget::New)
            .await;
        if outcome == Err(StorageError::AlreadyExists.into()) {
            self.refresh_status();
            if !self.confirm_replacement().await {
                return false;
            }
            outcome = self
                .save_to(
                    session,
                    &destination.resource,
                    SaveAsTarget::ReplaceExisting,
                )
                .await;
        }
        if session.borrow().resource() == &destination.resource {
            // Even a write with a verification warning can publish the new file.
            destination
                .registry
                .borrow_mut()
                .rekey_reserved(&original, destination.resource.clone());
        }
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

    async fn confirm_replacement(&self) -> bool {
        let dialog = adw::AlertDialog::new(
            Some(gettext("Replace Existing File?")),
            Some(gettext(
                "The destination already exists. Replacing it will overwrite its contents.",
            )),
        );
        dialog.add_responses(&[
            ("cancel", gettext("Cancel")),
            ("replace", gettext("Replace")),
        ]);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        dialog.set_response_appearance("replace", adw::ResponseAppearance::Destructive);
        dialog.choose_future(Some(self)).await == "replace"
    }

    async fn run_save(
        &self,
        session: &RefCell<DocumentSession>,
        job: SaveJob,
    ) -> Result<SaveOutcome, SessionError> {
        let report = gio::spawn_blocking(move || job.run()).await.ok();
        let outcome = session.borrow_mut().finish_save(report);
        self.refresh_status();
        self.observe_after_save();
        outcome
    }

    fn show_save_result(&self, result: Result<SaveOutcome, SessionError>) {
        self.refresh_status();
        match result {
            Ok(SaveOutcome::Reloaded) => self.toast(gettext("Reloaded")),
            Ok(SaveOutcome::Saved) if !self.has_open_draft() => self.toast(gettext("Saved")),
            Ok(SaveOutcome::WrittenWithWarning {
                reason: PostWriteFailure::Content,
                ..
            }) => {
                self.toast(gettext(
                    "The file was written, but Envy could not verify its contents.",
                ));
            }
            Ok(_) => {}
            Err(error) => self.toast(cli::save_error_message(error)),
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

pub(super) fn post_write_warning(reason: PostWriteFailure) -> &'static str {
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
