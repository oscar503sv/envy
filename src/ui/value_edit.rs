//! Confirmation and conversion of inline value drafts.

use std::rc::Rc;

use adw::prelude::*;
use envy::{
    domain::{
        codec::ConversionReason,
        edit::{ConversionPolicy, EditError},
        history::EditRequest,
        redact::Redacted,
    },
    services::document_service::SessionError,
};
use gtk::gio;

use super::{
    assignment_row::{BoundValue, EditorRow},
    editor::EditorView,
    window::Window,
};
use crate::i18n::gettext;

impl EditorView {
    pub(super) fn confirm_value(
        &self,
        row: &EditorRow,
        bound: &Rc<BoundValue>,
        text: Redacted<String>,
    ) -> bool {
        self.apply_value(row, bound, text, ConversionPolicy::Reject)
    }

    fn apply_value(
        &self,
        row: &EditorRow,
        bound: &Rc<BoundValue>,
        text: Redacted<String>,
        policy: ConversionPolicy,
    ) -> bool {
        let Some(session) = self.session() else {
            return false;
        };
        if session.borrow().generation() != bound.generation {
            self.edit_toast(&gettext("Edit discarded"));
            return false;
        }
        let outcome = if self.is_read_only() {
            Err(SessionError::Protected)
        } else {
            session.borrow_mut().apply(EditRequest::SetValue {
                node_id: bound.id,
                value: Redacted::new(text.expose().as_str()),
                policy,
            })
        };
        if outcome.is_err() {
            row.keep_draft(bound, text.expose().as_str());
        }
        match outcome {
            Ok(command) => {
                row.clear_draft(bound);
                if command.is_some() {
                    if let Some(document) = session.borrow().document() {
                        self.refresh(document, bound.id);
                    }
                    if let Some(window) = self.edit_window() {
                        window.refresh_status();
                    }
                }
                return true;
            }
            Err(SessionError::Edit(EditError::NeedsConversion(needs)))
                if policy == ConversionPolicy::Reject =>
            {
                self.offer_conversion(row, bound, text, needs.reason);
            }
            Err(SessionError::Edit(EditError::Unrepresentable)) => self.edit_toast(&gettext(
                "This value contains a character that cannot be saved",
            )),
            Err(SessionError::Saving) => self.edit_toast(&gettext("Wait for the save to finish")),
            Err(SessionError::Protected) => self.edit_toast(&gettext("This value is read-only")),
            Err(_) => self.edit_toast(&gettext("The value could not be saved")),
        }
        false
    }

    fn offer_conversion(
        &self,
        row: &EditorRow,
        bound: &Rc<BoundValue>,
        text: Redacted<String>,
        reason: ConversionReason,
    ) {
        let Some(window) = self.edit_window() else {
            return;
        };
        bound.is_converting.set(true);
        let dialog = adw::AlertDialog::new(
            Some(&gettext("Convert Value to Double Quotes?")),
            Some(&conversion_hint(reason)),
        );
        dialog.add_responses(&[
            ("cancel", &gettext("Cancel")),
            ("convert", &gettext("Convert to Double Quotes")),
        ]);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        dialog.set_response_appearance("convert", adw::ResponseAppearance::Suggested);

        self.track_conversion(&dialog);
        let editor = self.downgrade();
        let row = row.downgrade();
        let bound = Rc::clone(bound);
        dialog.choose(Some(&window), gio::Cancellable::NONE, move |response| {
            bound.is_converting.set(false);
            if let (Some(editor), Some(row)) = (editor.upgrade(), row.upgrade())
                && editor.edit_window().is_some()
                && let Some((current, draft)) = row.draft()
                && Rc::ptr_eq(&current, &bound)
                && draft.expose() == text.expose()
            {
                row.focus_field();
                if response == "convert" {
                    editor.apply_value(&row, &bound, text, ConversionPolicy::ConvertToDouble);
                }
            }
        });
    }

    pub(super) fn edit_window(&self) -> Option<Window> {
        self.root().and_downcast()
    }

    pub(super) fn edit_toast(&self, message: &str) {
        if let Some(window) = self.edit_window() {
            window.toast_overlay().add_toast(adw::Toast::new(message));
        }
    }
}

fn conversion_hint(reason: ConversionReason) -> String {
    match reason {
        ConversionReason::ContainsQuote => gettext("The value contains a single quote."),
        ConversionReason::ContainsCarriageReturn => {
            gettext("The value contains a carriage return.")
        }
        ConversionReason::ContainsNewline => gettext("The value contains a line break."),
        ConversionReason::EdgeWhitespace => gettext("The value starts or ends with whitespace."),
        _ => gettext("The current quote style cannot preserve this value."),
    }
}
