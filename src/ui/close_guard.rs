use std::rc::Weak;

use adw::prelude::*;
use envy::domain::{document::NodeId, redact::Redacted};
use glib::subclass::prelude::ObjectSubclassIsExt;

use super::{
    Cell, DocumentSession, Rc, RefCell, Window, conflict_view::ExternalState, gettext, gio, glib,
};

const STATE_WRITE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

struct ClosePrompt(glib::WeakRef<Window>);

impl Drop for ClosePrompt {
    fn drop(&mut self) {
        if let Some(window) = self.0.upgrade() {
            window.imp().is_close_pending.set(false);
            window.resume_workspace_redirect();
        }
    }
}

enum CloseDecision {
    Cancel,
    Discard,
    Saved,
}

struct DiscardApproval {
    window: glib::WeakRef<Window>,
    documents: Vec<(Weak<RefCell<DocumentSession>>, u64)>,
    drafts: Vec<(NodeId, Redacted<String>)>,
}

impl DiscardApproval {
    fn new(window: &Window) -> Self {
        Self {
            window: window.downgrade(),
            documents: Self::document_revisions(window),
            drafts: window.draft_snapshot(),
        }
    }

    fn matches(&self, window: &Window) -> bool {
        self.window.upgrade().as_ref() == Some(window)
            && self.drafts == window.draft_snapshot()
            && {
                let revisions = Self::document_revisions(window);
                self.documents.len() == revisions.len()
                    && self.documents.iter().zip(revisions).all(
                        |((document, revision), (current, latest))| {
                            document.ptr_eq(&current) && *revision == latest
                        },
                    )
            }
    }

    fn document_revisions(window: &Window) -> Vec<(Weak<RefCell<DocumentSession>>, u64)> {
        let mut documents: Vec<_> = window
            .unsaved_documents()
            .iter()
            .map(|document| {
                (
                    Rc::downgrade(&document.session),
                    document.session.borrow().revision(),
                )
            })
            .collect();
        documents.sort_unstable_by_key(|(document, _)| document.as_ptr());
        documents
    }
}

impl Window {
    pub(in crate::ui) fn is_close_pending(&self) -> bool {
        self.imp().is_close_pending.get()
    }

    pub(super) fn guard_close(&self) -> bool {
        if self.refuse_close_during_save() || self.is_close_pending() {
            return true;
        }
        if !self.has_unsaved_changes() {
            return false;
        }
        let prompt = self.begin_close_prompt();
        glib::spawn_future_local(async move {
            if matches!(
                prompt.resolve().await,
                CloseDecision::Discard | CloseDecision::Saved
            ) && let Some(window) = prompt.0.upgrade()
            {
                window.destroy();
            }
        });
        true
    }

    pub(crate) fn request_quit(
        app: &adw::Application,
        is_quit_pending: &Rc<Cell<bool>>,
        state: Option<Rc<crate::workspace_state::WorkspaceStateWriter>>,
    ) {
        let windows = app.windows();
        if let Some(window) = windows
            .iter()
            .filter_map(|window| window.downcast_ref::<Self>())
            .find(|window| window.is_close_pending())
        {
            window.present();
            return;
        }
        if is_quit_pending.replace(true) {
            return;
        }
        let is_quit_pending = Rc::clone(is_quit_pending);
        let app = app.downgrade();
        glib::spawn_future_local(async move {
            Self::resolve_quit(&app, state.as_deref()).await;
            is_quit_pending.set(false);
        });
    }

    async fn resolve_quit(
        app: &glib::WeakRef<adw::Application>,
        state: Option<&crate::workspace_state::WorkspaceStateWriter>,
    ) {
        let mut discarded: Vec<DiscardApproval> = Vec::new();
        let mut has_waited_for_state = false;
        loop {
            let Some(application) = app.upgrade() else {
                return;
            };
            let windows = application
                .windows()
                .into_iter()
                .filter_map(|window| window.downcast::<Self>().ok())
                .collect::<Vec<_>>();
            if let Some(window) = windows.iter().find(|window| window.is_close_pending()) {
                window.present();
                return;
            }
            if windows.iter().any(Self::refuse_close_during_save) {
                return;
            }
            // Recheck approvals since another window can change while a prompt is open.
            let next = windows.iter().find(|window| {
                window.has_unsaved_changes()
                    && !discarded.iter().any(|approval| approval.matches(window))
            });
            let Some(window) = next else {
                // Explicit quit bypasses the application's hold for the write.
                // The wait is bounded: the state is only a convenience and a
                // hung mount must not keep Envy from quitting.
                if !has_waited_for_state
                    && let Some(write) = state.and_then(|state| state.pending_write())
                {
                    has_waited_for_state = true;
                    drop(windows);
                    drop(application);
                    let _ = glib::future_with_timeout(STATE_WRITE_TIMEOUT, write.future()).await;
                    continue;
                }
                application.quit();
                return;
            };
            window.present();
            let prompt = window.begin_close_prompt();
            drop(windows);
            drop(application);
            match prompt.resolve().await {
                CloseDecision::Cancel => return,
                CloseDecision::Saved => {}
                CloseDecision::Discard => {
                    if let Some(window) = prompt.0.upgrade() {
                        discarded.push(DiscardApproval::new(&window));
                    }
                }
            }
        }
    }

    fn has_unsaved_changes(&self) -> bool {
        !self.unsaved_documents().is_empty()
    }

    pub(super) fn unsaved_documents(&self) -> Vec<Rc<ExternalState>> {
        let active = self.document();
        let has_draft = self.has_open_draft();
        self.open_documents()
            .into_iter()
            .filter(|document| {
                document.session.borrow().is_dirty()
                    || (has_draft
                        && active
                            .as_ref()
                            .is_some_and(|active| Rc::ptr_eq(active, document)))
            })
            .collect()
    }

    fn draft_snapshot(&self) -> Vec<(NodeId, Redacted<String>)> {
        self.imp()
            .editor
            .borrow()
            .as_ref()
            .map_or_else(Vec::new, |editor| {
                editor
                    .rows_with_drafts()
                    .filter_map(|row| Some((row.id()?, row.draft()?.1)))
                    .collect()
            })
    }

    fn refuse_close_during_save(&self) -> bool {
        if self.is_save_active() {
            let active = &self.imp().wait_for_save_toast;
            if active.borrow().is_none() {
                let toast = adw::Toast::new(gettext("Wait for the save to finish"));
                let weak = self.downgrade();
                toast.connect_dismissed(move |_| {
                    if let Some(window) = weak.upgrade() {
                        window.imp().wait_for_save_toast.take();
                    }
                });
                active.replace(Some(toast.clone()));
                self.toast_overlay().add_toast(toast);
            }
            return true;
        }
        false
    }

    fn begin_close_prompt(&self) -> ClosePrompt {
        self.imp().is_close_pending.set(true);
        ClosePrompt(self.downgrade())
    }
}

impl ClosePrompt {
    async fn resolve(&self) -> CloseDecision {
        let Some(window) = self.0.upgrade().filter(|window| !window.is_destroyed()) else {
            return CloseDecision::Cancel;
        };
        let save_as = window.session().is_some_and(|session| {
            let session = session.borrow();
            session.is_read_only() || session.is_conflicted()
        });
        let is_workspace = window.is_workspace_visible();
        let dialog = if is_workspace {
            window.workspace_close_dialog()
        } else {
            quick_edit_close_dialog(save_as)
        };

        // AlertDialog::choose_future would retain the parent for the whole prompt.
        let parent = window.downgrade();
        drop(window);
        let response = gio::GioFuture::new(&dialog, move |dialog, cancellable, sender| {
            if let Some(window) = parent.upgrade() {
                dialog
                    .clone()
                    .choose(Some(&window), Some(cancellable), move |response| {
                        sender.resolve(response);
                    });
            } else {
                sender.resolve("cancel".into());
            }
        })
        .await;

        let Some(window) = self.0.upgrade().filter(|window| !window.is_destroyed()) else {
            return CloseDecision::Cancel;
        };
        if window.refuse_close_during_save() {
            return CloseDecision::Cancel;
        }
        match response.as_str() {
            "discard" => CloseDecision::Discard,
            "save" => {
                let is_saved = if is_workspace {
                    window.save_all_workspace_documents().await
                } else {
                    window.save_for_close(save_as).await
                };
                if is_saved && !window.has_unsaved_changes() {
                    CloseDecision::Saved
                } else {
                    CloseDecision::Cancel
                }
            }
            _ => CloseDecision::Cancel,
        }
    }
}

fn quick_edit_close_dialog(save_as: bool) -> adw::AlertDialog {
    let dialog = adw::AlertDialog::new(
        Some(gettext("Save changes?")),
        Some(gettext("Unsaved changes will be lost if you discard them.")),
    );
    dialog.add_responses(&[
        ("cancel", gettext("Cancel")),
        ("discard", gettext("Discard")),
        (
            "save",
            if save_as {
                gettext("Save As…")
            } else {
                gettext("Save")
            },
        ),
    ]);
    configure_close_responses(&dialog);
    dialog
}

pub(super) fn configure_close_responses(dialog: &adw::AlertDialog) {
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
}
