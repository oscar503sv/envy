use std::{
    future::poll_fn,
    task::{Poll, Waker},
};

use adw::prelude::*;
use envy::{
    domain::{
        compare::{ConflictSummary, KeyChangeStatus},
        redact::Redacted,
    },
    infrastructure::{
        file_monitor::{CheckTrigger, FileMonitor},
        gio_storage::portal_relative_path,
    },
    services::{
        document_service::{ExternalChange, SessionError},
        storage::{DiskVersion, ResourceRef, StorageError},
    },
};
use glib::subclass::prelude::ObjectSubclassIsExt;

use super::{Cell, DocumentSession, Rc, RefCell, Window, gettext, glib, save};
use crate::{i18n::ngettext, ui::assignment_row::gtk_safe};

const MAX_REVIEW_KEYS: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Clear,
    ReloadNow,
    OfferReload,
    AcceptMetadata,
    OfferContinue,
    Resolve,
    SaveAs,
}

fn decide(
    change: ExternalChange,
    is_dirty: bool,
    has_history: bool,
    is_missing: bool,
    is_conflicted: bool,
    has_open_draft: bool,
    trigger: CheckTrigger,
) -> Action {
    if is_missing || change == ExternalChange::Missing {
        return Action::SaveAs;
    }
    if change == ExternalChange::Unchanged {
        return Action::Clear;
    }
    if is_conflicted || change == ExternalChange::Conflict {
        return Action::Resolve;
    }
    let requires_confirmation = has_history || has_open_draft || trigger == CheckTrigger::Poll;
    match change {
        ExternalChange::ReloadAvailable if is_dirty => Action::Resolve,
        ExternalChange::ReloadAvailable if requires_confirmation => Action::OfferReload,
        ExternalChange::ReloadAvailable => Action::ReloadNow,
        ExternalChange::MetadataOnly if is_dirty || requires_confirmation => Action::OfferContinue,
        ExternalChange::MetadataOnly => Action::AcceptMetadata,
        _ => Action::Clear,
    }
}

fn action_for(session: &DocumentSession, has_open_draft: bool, trigger: CheckTrigger) -> Action {
    if session.last_observation_error() == Some(StorageError::Symlink) {
        return Action::SaveAs;
    }
    decide(
        session.external_change(),
        session.is_dirty(),
        session.can_undo() || session.can_redo(),
        session.is_missing(),
        session.is_conflicted(),
        has_open_draft,
        trigger,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Request {
    Check(CheckTrigger),
    Reload { revision: u64 },
    Continue,
    Discard { revision: u64 },
}

impl Request {
    fn is_check(self) -> bool {
        matches!(self, Self::Check(_))
    }

    fn matches_revision(self, current: u64) -> bool {
        match self {
            Self::Reload { revision } | Self::Discard { revision } => revision == current,
            _ => true,
        }
    }
}

pub(super) struct ExternalState {
    pub(super) session: Rc<RefCell<DocumentSession>>,
    activity: ExternalActivity,
}

#[derive(Default)]
struct ExternalActivity {
    monitor: RefCell<Option<(ResourceRef, Option<FileMonitor>)>>,
    is_reading: Cell<bool>,
    announced_read_only: Cell<bool>,
    announced_disk_action: Cell<Option<Action>>,
    pending: Cell<Option<Request>>,
    should_save: Cell<bool>,
    save_waiter: RefCell<Option<Waker>>,
    is_resolving: Cell<bool>,
    review: RefCell<Option<(ReviewKey, Redacted<String>)>>,
}

impl ExternalState {
    pub(super) fn new(session: Rc<RefCell<DocumentSession>>) -> Self {
        Self {
            session,
            activity: ExternalActivity::default(),
        }
    }
}

#[derive(PartialEq, Eq)]
struct ReviewKey {
    version: DiskVersion,
    revision: u64,
}

impl ReviewKey {
    fn current(session: &DocumentSession) -> Option<Self> {
        Some(Self {
            version: session.external_snapshot()?.version.clone(),
            revision: session.revision(),
        })
    }
}

impl Window {
    pub(super) fn install_external_actions(&self) {
        self.connect_is_active_notify(|window| {
            if window.is_active() {
                window.reload_visible_example();
                for document in window.open_documents() {
                    window.poll_document(&document);
                }
            }
        });
        // GTK can destroy the native window while a dialog still owns a reference.
        self.connect_unrealize(Self::stop_external_actions);
        self.connect_destroy(Self::stop_external_actions);
    }

    fn stop_external_actions(&self) {
        self.imp().is_destroyed.set(true);
        for document in self.open_documents() {
            let state = &document.activity;
            state.monitor.take();
            state.should_save.set(false);
            if let Some(waiter) = state.save_waiter.take() {
                waiter.wake();
            }
        }
    }

    pub(super) fn poll_document(&self, document: &Rc<ExternalState>) {
        if let Some((resource, monitor)) = document.activity.monitor.borrow().as_ref() {
            if let Some(monitor) = monitor {
                monitor.poll_now();
            } else if resource.uri().starts_with("file:") {
                self.queue_document_observation(document, Request::Check(CheckTrigger::Poll));
            }
        }
    }

    pub(super) fn sync_monitor(&self, document: &Rc<ExternalState>, session: &DocumentSession) {
        let state = &document.activity;
        if self.is_destroyed() {
            return;
        }
        let mut binding = state.monitor.borrow_mut();
        if binding
            .as_ref()
            .is_none_or(|(resource, _)| resource != session.resource())
        {
            let resource = session.resource().clone();
            let should_poll_periodically = gio::File::for_uri(resource.uri())
                .path()
                .is_some_and(|path| portal_relative_path(&path).is_some());
            let weak = self.downgrade();
            let document = Rc::downgrade(document);
            let monitor = FileMonitor::new(&resource, should_poll_periodically, move |trigger| {
                if let (Some(window), Some(document)) = (weak.upgrade(), document.upgrade()) {
                    window.queue_document_observation(&document, Request::Check(trigger));
                }
            })
            .ok();
            *binding = Some((resource, monitor));
        }
        if let Some((_, Some(monitor))) = binding.as_ref() {
            monitor.set_polling_paused(session.is_saving() || state.should_save.get());
        }
    }

    #[cfg(test)]
    pub(super) fn test_is_observing(&self) -> bool {
        self.document()
            .is_some_and(|document| document.activity.is_reading.get())
    }

    pub(super) fn observe_after_save(&self) {
        self.queue_observation(Request::Check(CheckTrigger::Poll));
    }

    #[cfg(test)]
    pub(super) fn test_monitor_observation(&self) {
        self.queue_observation(Request::Check(CheckTrigger::Monitor));
    }

    #[cfg(test)]
    pub(super) fn test_request_external_action(&self, request: &str) {
        let revision = self.session().expect("test session").borrow().revision();
        self.queue_observation(match request {
            "reload" => Request::Reload { revision },
            "continue" => Request::Continue,
            "discard" => Request::Discard { revision },
            _ => panic!("unknown test action"),
        });
    }

    pub(super) fn has_deferred_save(&self) -> bool {
        self.document()
            .is_some_and(|document| document.activity.should_save.get())
    }

    pub(crate) fn is_destroyed(&self) -> bool {
        self.imp().is_destroyed.get()
    }

    pub(super) fn has_open_draft(&self) -> bool {
        self.imp().editor.try_borrow().is_ok_and(|editor| {
            editor
                .as_ref()
                .is_some_and(|editor| editor.has_open_draft())
        })
    }

    pub(super) fn defer_save_if_observing(&self) -> bool {
        if let Some(document) = self.document()
            && document.activity.is_reading.get()
        {
            document.activity.should_save.set(true);
            self.refresh_status();
            return true;
        }
        false
    }

    pub(super) async fn wait_for_observation(&self) {
        let Some(document) = self.document() else {
            return;
        };
        let state = &document.activity;
        poll_fn(|cx| {
            if state.is_reading.get() && !self.is_destroyed() {
                state.save_waiter.replace(Some(cx.waker().clone()));
                Poll::Pending
            } else {
                state.save_waiter.take();
                Poll::Ready(())
            }
        })
        .await;
    }

    fn queue_observation(&self, request: Request) {
        if let Some(document) = self.document() {
            self.queue_document_observation(&document, request);
        }
    }

    fn queue_document_observation(&self, document: &Rc<ExternalState>, request: Request) {
        let state = &document.activity;
        if self.is_destroyed() {
            return;
        }
        if !request.is_check() && document.session.borrow().permission_warning().is_some() {
            self.toast(&gettext(
                "Acknowledge the verification warning before continuing.",
            ));
            return;
        }
        if !request.is_check()
            || state.pending.get().is_none()
            || (request == Request::Check(CheckTrigger::Monitor)
                && state.pending.get() == Some(Request::Check(CheckTrigger::Poll)))
        {
            state.pending.set(Some(request));
        }
        self.start_observation(document);
    }

    pub(super) fn resume_pending_observation(&self) {
        if let Some(document) = self.document() {
            self.start_observation(&document);
        }
    }

    fn start_observation(&self, document: &Rc<ExternalState>) {
        let state = &document.activity;
        if self.is_destroyed() || state.is_reading.get() || state.save_waiter.borrow().is_some() {
            return;
        }
        let Some(request) = state.pending.get() else {
            return;
        };
        let Ok(job) = document.session.borrow().prepare_observation() else {
            return;
        };
        state.pending.set(None);
        state.is_reading.set(true);
        let weak = self.downgrade();
        let document = Rc::downgrade(document);
        glib::spawn_future_local(async move {
            let report = gio::spawn_blocking(move || job.run()).await;
            let (Some(window), Some(document)) = (weak.upgrade(), document.upgrade()) else {
                return;
            };
            let state = &document.activity;
            let session = &document.session;
            state.is_reading.set(false);
            if window.is_destroyed() {
                return;
            }
            let is_visible = window
                .document()
                .is_some_and(|current| Rc::ptr_eq(&current, &document));
            if is_visible || request.is_check() {
                if request.matches_revision(session.borrow().revision()) {
                    let outcome =
                        report
                            .map_err(|_| SessionError::SaveInterrupted)
                            .and_then(|report| {
                                let mut session = session.borrow_mut();
                                if session.permission_warning().is_some() && !request.is_check() {
                                    return Err(SessionError::PostWriteWarningUnacknowledged);
                                }
                                match request {
                                    Request::Check(_) | Request::Reload { .. } => {
                                        session.observe_external_report(report)?;
                                        window.apply_observation_policy(
                                            &mut session,
                                            request,
                                            is_visible && window.has_open_draft(),
                                        )
                                    }
                                    Request::Continue => {
                                        session.accept_metadata_change(report)?;
                                        Ok(false)
                                    }
                                    Request::Discard { .. } => {
                                        session.reload_and_discard_report(report)?;
                                        Ok(true)
                                    }
                                }
                            });
                    if is_visible && matches!(outcome, Ok(true)) {
                        window.announce_status(
                            &gettext("The file changed on disk and was reloaded"),
                            gtk::AccessibleAnnouncementPriority::Medium,
                        );
                        window.toast(&gettext("Reloaded"));
                    } else if outcome == Err(SessionError::PostWriteWarningUnacknowledged) {
                        window.toast(&gettext(
                            "Acknowledge the verification warning before continuing.",
                        ));
                    } else if outcome == Err(SessionError::TooManyLines) && !request.is_check() {
                        window.toast(&gettext("This file has too many lines to open."));
                    } else if outcome.is_err() && !request.is_check() {
                        window.toast(&gettext("The file could not be read."));
                    }
                } else {
                    window.toast(&gettext("The document changed. Review the conflict again."));
                }
                if is_visible {
                    window.refresh_status();
                } else {
                    window.refresh_registry_key(&document, &session.borrow());
                    window.publish_workspace_dirty_state();
                }
            }
            let waiter = state.save_waiter.borrow().clone();
            if let Some(waiter) = waiter {
                waiter.wake();
            } else {
                if state.should_save.replace(false) {
                    window.save_document();
                    window.refresh_status();
                }
                window.start_observation(&document);
            }
        });
    }

    fn apply_observation_policy(
        &self,
        session: &mut DocumentSession,
        request: Request,
        has_open_draft: bool,
    ) -> Result<bool, SessionError> {
        if session.permission_warning().is_some() {
            return Ok(false);
        }
        let trigger = match request {
            Request::Check(trigger) => trigger,
            Request::Reload { .. } => CheckTrigger::Monitor,
            _ => CheckTrigger::Poll,
        };
        match action_for(session, has_open_draft, trigger) {
            Action::ReloadNow => session.reload_observed_if_clean(),
            Action::OfferReload if matches!(request, Request::Reload { .. }) => {
                session.reload_observed_if_clean()
            }
            Action::AcceptMetadata => {
                session.accept_observed_metadata()?;
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    pub(super) fn refresh_external_banner(&self, session: &DocumentSession) {
        let action = action_for(session, self.has_open_draft(), CheckTrigger::Poll);
        if let Some(document) = self.document() {
            let activity = &document.activity;
            let is_read_only = session.is_read_only() || session.is_protected();
            if !activity.announced_read_only.replace(is_read_only) && is_read_only {
                self.announce_status(
                    &gettext("This file is read-only"),
                    gtk::AccessibleAnnouncementPriority::Medium,
                );
            }
            if activity.announced_disk_action.replace(Some(action)) != Some(action)
                && action != Action::Clear
            {
                let message = if action == Action::Resolve {
                    gettext("The file changed on disk and needs attention.")
                } else {
                    gettext("The file changed on disk")
                };
                self.announce_status(&message, gtk::AccessibleAnnouncementPriority::High);
            }
        }
        let (title, button) = if let Some(reason) = session.permission_warning() {
            (
                Some(save::post_write_warning(reason)),
                Some(gettext("Acknowledge")),
            )
        } else {
            let (title, button) = match action {
                Action::SaveAs
                    if session.last_observation_error() == Some(StorageError::Symlink) =>
                {
                    (
                        gettext("The file was replaced by a symbolic link"),
                        gettext("Save As…"),
                    )
                }
                Action::SaveAs => (
                    gettext("The file is no longer available"),
                    gettext("Save As…"),
                ),
                Action::Resolve => (
                    if session.is_dirty() {
                        gettext("The file changed on disk and you have unsaved changes")
                    } else {
                        gettext("The file changed on disk and needs attention.")
                    },
                    gettext("Resolve…"),
                ),
                Action::OfferContinue | Action::AcceptMetadata => (
                    gettext("The file changed on disk without content differences"),
                    gettext("Continue"),
                ),
                Action::OfferReload | Action::ReloadNow => {
                    (gettext("The file changed on disk"), gettext("Reload"))
                }
                Action::Clear => (String::new(), String::new()),
            };
            (
                (action != Action::Clear).then_some(title),
                (action != Action::Clear).then_some(button),
            )
        };
        let banner = self.banner();
        banner.set_button_label(
            if action == Action::SaveAs
                && session.is_protected()
                && session.permission_warning().is_none()
            {
                None
            } else {
                button.as_deref()
            },
        );
        banner.set_sensitive(
            !session.is_saving()
                && !self.has_deferred_save()
                && !self.imp().is_choosing_destination.get()
                && !self.is_resolving_external_change(),
        );
        if let Some(title) = title.as_deref() {
            banner.set_title(title);
        }
        banner.set_revealed(title.is_some());
    }

    pub(super) fn activate_external_banner(&self) {
        let Some(document) = self.document() else {
            return;
        };
        let session = &document.session;
        if self.is_save_active() || document.activity.is_resolving.get() {
            return;
        }
        if session.borrow().permission_warning().is_some() {
            session.borrow_mut().acknowledge_post_write_warning();
            self.refresh_status();
            self.observe_after_save();
            return;
        }
        let action = action_for(&session.borrow(), self.has_open_draft(), CheckTrigger::Poll);
        match action {
            Action::OfferReload | Action::ReloadNow => {
                let revision = session.borrow().revision();
                self.queue_observation(Request::Reload { revision });
            }
            Action::OfferContinue | Action::AcceptMetadata => {
                self.queue_observation(Request::Continue)
            }
            Action::SaveAs => self.choose_destination(),
            Action::Resolve => {
                document.activity.is_resolving.set(true);
                self.refresh_status();
                let window = self.clone();
                glib::spawn_future_local(async move {
                    window.resolve_conflict(&document).await;
                    document.activity.is_resolving.set(false);
                    window.refresh_status();
                });
            }
            Action::Clear => {}
        }
    }

    pub(super) fn is_resolving_external_change(&self) -> bool {
        self.document()
            .is_some_and(|document| document.activity.is_resolving.get())
    }

    async fn resolve_conflict(&self, document: &ExternalState) {
        let session = document.session.as_ref();
        let dialog = adw::AlertDialog::new(Some(&gettext("File Changed on Disk")), None);
        dialog.add_responses(&[
            ("cancel", &gettext("Cancel")),
            ("review", &gettext("Review Changes")),
            ("save-as", &gettext("Save As…")),
            ("discard", &gettext("Reload and Discard")),
        ]);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        match dialog.choose_future(Some(self)).await.as_str() {
            "review" => self.review_changes(document).await,
            "save-as" => self.choose_destination(),
            "discard"
                if self.confirm_discard().await
                    && self.session().is_some_and(|current| {
                        std::ptr::eq(current.as_ref(), session) && current.borrow().is_conflicted()
                    }) =>
            {
                let revision = session.borrow().revision();
                self.queue_observation(Request::Discard { revision });
            }
            _ => {}
        }
    }

    async fn confirm_discard(&self) -> bool {
        let dialog = adw::AlertDialog::new(
            Some(&gettext("Reload and Discard?")),
            Some(&gettext(
                "Reloading the file will discard your unsaved changes.",
            )),
        );
        dialog.add_responses(&[
            ("cancel", &gettext("Cancel")),
            ("discard", &gettext("Reload and Discard")),
        ]);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        dialog.choose_future(Some(self)).await == "discard"
    }

    async fn review_changes(&self, document: &ExternalState) {
        let session = &document.session;
        let key = ReviewKey::current(&session.borrow());
        let cached = document
            .activity
            .review
            .borrow()
            .as_ref()
            .filter(|(cached_key, _)| Some(cached_key) == key.as_ref())
            .map(|(_, body)| body.expose().clone());
        let body = if let Some(body) = cached {
            body
        } else if let Some(key) = key {
            let job = session.borrow().prepare_conflict_summary();
            let Some(job) = job else { return };
            let Ok(summary) = gio::spawn_blocking(move || job.run()).await else {
                self.toast(&gettext("The changes could not be reviewed."));
                return;
            };
            if ReviewKey::current(&session.borrow()).as_ref() != Some(&key) {
                self.toast(&gettext(
                    "The file changed again. Review the latest changes.",
                ));
                return;
            }
            let body = review_text(summary);
            document
                .activity
                .review
                .replace(Some((key, Redacted::new(body.clone()))));
            body
        } else {
            gettext("The disk version is unavailable for review.")
        };
        let dialog = adw::AlertDialog::new(Some(&gettext("Review Changes")), None);
        let label = gtk::Label::new(Some(&body));
        label.set_wrap(true);
        label.set_xalign(0.0);
        label.set_selectable(true);
        let scrolled = gtk::ScrolledWindow::builder()
            .max_content_height(320)
            .propagate_natural_height(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&label)
            .build();
        dialog.set_extra_child(Some(&scrolled));
        dialog.add_response("close", &gettext("Close"));
        dialog.set_default_response(Some("close"));
        dialog.set_close_response("close");
        dialog.choose_future(Some(self)).await;
    }
}

fn review_text(summary: ConflictSummary) -> String {
    use std::fmt::Write;

    let (differing_lines, changes) = match summary {
        ConflictSummary::Structured {
            differing_lines,
            changes,
        } => (differing_lines, changes),
        ConflictSummary::LinesOnly { differing_lines } => (differing_lines, Vec::new()),
    };
    let mut body = match differing_lines {
        0 => gettext("No differing lines"),
        count => ngettext("{count} differing line", "{count} differing lines", count)
            .replace("{count}", &count.to_string()),
    };
    for change in changes.iter().take(MAX_REVIEW_KEYS) {
        let status = match change.status {
            KeyChangeStatus::Added => gettext("Added"),
            KeyChangeStatus::Removed => gettext("Removed"),
            KeyChangeStatus::Changed => gettext("Changed"),
        };
        let key = gtk_safe(change.key.expose());
        let _ = write!(body, "\n{status} — {key}");
    }
    if changes.len() > MAX_REVIEW_KEYS {
        body.push('\n');
        let count = changes.len() - MAX_REVIEW_KEYS;
        let remaining = ngettext("and {count} more key", "and {count} more keys", count)
            .replace("{count}", &count.to_string());
        body.push_str(&remaining);
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_policy_distinguishes_history_content_and_metadata() {
        use ExternalChange::{Conflict, MetadataOnly, Missing, ReloadAvailable, Unchanged};

        let cases = [
            (Unchanged, true, true, false, false, Action::Clear),
            (
                ReloadAvailable,
                false,
                false,
                false,
                false,
                Action::ReloadNow,
            ),
            (
                ReloadAvailable,
                false,
                true,
                false,
                false,
                Action::OfferReload,
            ),
            (ReloadAvailable, true, false, false, false, Action::Resolve),
            (
                MetadataOnly,
                false,
                false,
                false,
                false,
                Action::AcceptMetadata,
            ),
            (
                MetadataOnly,
                false,
                true,
                false,
                false,
                Action::OfferContinue,
            ),
            (
                MetadataOnly,
                true,
                false,
                false,
                false,
                Action::OfferContinue,
            ),
            (MetadataOnly, false, true, false, true, Action::Resolve),
            (Conflict, false, true, false, true, Action::Resolve),
            (Conflict, true, true, true, true, Action::SaveAs),
            (Missing, false, false, false, false, Action::SaveAs),
        ];
        for (change, dirty, history, missing, conflicted, expected) in cases {
            assert_eq!(
                decide(
                    change,
                    dirty,
                    history,
                    missing,
                    conflicted,
                    false,
                    CheckTrigger::Monitor
                ),
                expected
            );
        }
    }

    #[test]
    fn drafts_and_polls_require_confirmation() {
        for (change, automatic, offered) in [
            (
                ExternalChange::ReloadAvailable,
                Action::ReloadNow,
                Action::OfferReload,
            ),
            (
                ExternalChange::MetadataOnly,
                Action::AcceptMetadata,
                Action::OfferContinue,
            ),
        ] {
            for (trigger, has_draft, expected) in [
                (CheckTrigger::Monitor, false, automatic),
                (CheckTrigger::Monitor, true, offered),
                (CheckTrigger::Poll, false, offered),
                (CheckTrigger::Poll, true, offered),
            ] {
                assert_eq!(
                    decide(change, false, false, false, false, has_draft, trigger),
                    expected
                );
            }
        }
    }
}
