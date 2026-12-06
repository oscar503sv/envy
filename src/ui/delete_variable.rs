//! Deleting one assignment occurrence from a row (ENV-T045, D-40).

use adw::prelude::*;
use envy::{
    domain::{document::NodeId, history::EditRequest},
    services::document_service::SessionError,
};

use super::editor::EditorView;
use crate::i18n::gettext;

impl EditorView {
    /// Removes the occurrence `id` and returns the session revision that guards the
    /// toast's undo, or `None` when nothing was removed.
    pub(super) fn delete_assignment(&self, id: NodeId) -> Option<u64> {
        let session = self.session()?;
        // The cached editor flag lags behind a monitor event until the next status refresh.
        if self.is_read_only() || session.borrow().is_read_only() {
            return None;
        }
        let neighbor = self.adjacent_id(id);
        let scroll = self.scroll_value();
        let had_focus = self.has_row_focus();
        let (outcome, revision) = {
            let mut session = session.borrow_mut();
            let outcome = session.apply(EditRequest::RemoveAssignment { node_id: id });
            (outcome, session.revision())
        };
        match outcome {
            Ok(Some(_)) => {
                // A draft on the deleted row disappears with it.
                self.set_expanded(id, false);
                self.rebuild_rows(session.borrow().document());
                self.select_visible(neighbor);
                self.restore_scroll(scroll);
                if had_focus {
                    self.focus_row_when_realized(neighbor);
                }
                if let Some(window) = self.edit_window() {
                    window.refresh_status();
                }
                self.show_undo_toast(revision);
                Some(revision)
            }
            Ok(None) => None,
            Err(error) => {
                self.delete_error_toast(error);
                None
            }
        }
    }

    /// Undoes the removal only if the history still ends with it.
    pub(super) fn undo_delete(&self, revision: u64) {
        let Some(session) = self.session() else {
            return;
        };
        let outcome = {
            let mut session = session.borrow_mut();
            if self.is_read_only() || session.is_read_only() {
                self.edit_toast(gettext("This file is read-only"));
                return;
            }
            if session.revision() != revision {
                self.edit_toast(gettext("The deletion can no longer be undone"));
                return;
            }
            session.undo()
        };
        match outcome {
            Ok(true) => {
                self.rebuild_rows(session.borrow().document());
                if let Some(window) = self.edit_window() {
                    window.refresh_status();
                }
            }
            Ok(false) => {}
            Err(error) => self.delete_error_toast(error),
        }
    }

    fn show_undo_toast(&self, revision: u64) {
        let Some(window) = self.edit_window() else {
            return;
        };
        let toast = adw::Toast::new(gettext("Variable deleted"));
        toast.set_button_label(Some(gettext("Undo")));
        let editor = self.downgrade();
        toast.connect_button_clicked(move |_| {
            if let Some(editor) = editor.upgrade() {
                editor.undo_delete(revision);
            }
        });
        self.track_deletion_toast(&toast);
        window.toast_overlay().add_toast(toast);
    }

    fn delete_error_toast(&self, error: SessionError) {
        match error {
            SessionError::Saving => self.edit_toast(gettext("Wait for the save to finish")),
            SessionError::Protected => self.edit_toast(gettext("This file is read-only")),
            _ => self.edit_toast(gettext("The variable could not be deleted")),
        }
    }
}
