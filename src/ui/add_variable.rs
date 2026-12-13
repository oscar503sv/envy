//! The Add Variable dialog (Ctrl+N): key validation and insertion (ENV-T045).

use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use envy::{
    domain::{
        edit::{ConversionPolicy, EditCommand, EditError, is_valid_key},
        history::EditRequest,
        redact::Redacted,
    },
    services::document_service::{DocumentSession, SessionError},
};
use gtk::glib;

use super::editor::{EditorView, has_assignment_key};
use crate::i18n::gettext;

pub(super) const KEY_ENTRY: &str = "envy-add-variable-key";
pub(super) const VALUE_ENTRY: &str = "envy-add-variable-value";
pub(super) const ERROR_LABEL: &str = "envy-add-variable-error";
pub(super) const WARNING_LABEL: &str = "envy-add-variable-warning";

/// Feedback for the key currently typed into the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyStatus {
    Empty,
    Invalid,
    Duplicate,
    Valid,
}

impl KeyStatus {
    fn allows_add(self) -> bool {
        matches!(self, Self::Valid | Self::Duplicate)
    }

    fn is_invalid(self) -> bool {
        self == Self::Invalid
    }

    fn is_duplicate(self) -> bool {
        self == Self::Duplicate
    }
}

pub(super) fn key_status(key: &str, is_duplicate: bool) -> KeyStatus {
    if key.is_empty() {
        KeyStatus::Empty
    } else if !is_valid_key(key) {
        KeyStatus::Invalid
    } else if is_duplicate {
        KeyStatus::Duplicate
    } else {
        KeyStatus::Valid
    }
}

struct AddVariableForm {
    dialog: adw::AlertDialog,
    key_entry: gtk::Entry,
    value_entry: gtk::Entry,
}

impl AddVariableForm {
    fn new(session: &Rc<RefCell<DocumentSession>>) -> Self {
        let key_label = field_label(&gettext("_Key"));
        let key_entry = entry(KEY_ENTRY);
        let value_label = field_label(&gettext("_Value"));
        let value_entry = entry(VALUE_ENTRY);
        value_entry.set_input_hints(gtk::InputHints::PRIVATE | gtk::InputHints::NO_SPELLCHECK);
        let error_label = feedback(
            ERROR_LABEL,
            "error",
            &gettext(
                "The key must start with a letter or underscore and use only letters, digits and underscores.",
            ),
        );
        let warning_label = feedback(
            WARNING_LABEL,
            "warning",
            &gettext("This key already exists"),
        );

        key_label.set_mnemonic_widget(Some(&key_entry));
        value_label.set_mnemonic_widget(Some(&value_entry));
        key_entry.update_relation(&[gtk::accessible::Relation::LabelledBy(&[
            key_label.upcast_ref()
        ])]);
        value_entry.update_relation(&[gtk::accessible::Relation::LabelledBy(&[
            value_label.upcast_ref()
        ])]);
        key_entry.update_relation(&[gtk::accessible::Relation::DescribedBy(&[
            error_label.upcast_ref(),
            warning_label.upcast_ref(),
        ])]);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
        content.set_margin_start(12);
        content.set_margin_end(12);
        content.set_margin_top(12);
        content.set_margin_bottom(12);
        content.append(&key_label);
        content.append(&key_entry);
        content.append(&error_label);
        content.append(&warning_label);
        content.append(&value_label);
        content.append(&value_entry);

        let dialog = adw::AlertDialog::new(Some(&gettext("Add Variable")), None);
        dialog.add_responses(&[("cancel", &gettext("Cancel")), ("add", &gettext("Add"))]);
        dialog.set_default_response(Some("add"));
        dialog.set_close_response("cancel");
        dialog.set_response_appearance("add", adw::ResponseAppearance::Suggested);
        dialog.set_response_enabled("add", false);
        dialog.set_extra_child(Some(&content));
        dialog.set_focus(Some(&key_entry));

        let session = Rc::downgrade(session);
        let error = error_label.clone();
        let warning = warning_label.clone();
        let dialog_handle = dialog.downgrade();
        key_entry.connect_changed(move |entry| {
            let (Some(dialog), Some(session)) = (dialog_handle.upgrade(), session.upgrade()) else {
                return;
            };
            let text = entry.text();
            let is_duplicate = {
                let session = session.borrow();
                session
                    .document()
                    .is_some_and(|document| has_assignment_key(document, text.as_str()))
            };
            let status = key_status(text.as_str(), is_duplicate);
            error.set_visible(status.is_invalid());
            warning.set_visible(status.is_duplicate());
            entry.update_state(&[gtk::accessible::State::Invalid(if status.is_invalid() {
                gtk::AccessibleInvalidState::True
            } else {
                gtk::AccessibleInvalidState::False
            })]);
            dialog.set_response_enabled("add", status.allows_add());
        });

        Self {
            dialog,
            key_entry,
            value_entry,
        }
    }
}

fn field_label(text: &str) -> gtk::Label {
    let label = gtk::Label::with_mnemonic(text);
    label.set_xalign(0.0);
    label
}

fn entry(name: &str) -> gtk::Entry {
    let entry = gtk::Entry::new();
    entry.set_widget_name(name);
    entry.set_hexpand(true);
    entry.set_width_chars(0);
    entry.set_enable_undo(false);
    entry
}

/// Validation feedback is a live region: the `Alert` role makes screen
/// readers announce it when it appears (GTK 4.14 has no ARIA-live property).
fn feedback(name: &str, css_class: &str, text: &str) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(text)
        .accessible_role(gtk::AccessibleRole::Alert)
        .build();
    label.set_widget_name(name);
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_visible(false);
    label.add_css_class(css_class);
    label
}

impl EditorView {
    pub(super) fn open_add_variable(&self) {
        if self.is_read_only() || !self.is_editor_page_visible() {
            return;
        }
        let Some(session) = self.session() else {
            return;
        };
        if session.borrow().is_saving() || session.borrow().document().is_none() {
            return;
        }
        let Some(window) = self.edit_window() else {
            return;
        };
        if window.has_modal_shortcut_block() {
            return;
        }

        window.set_opening_add_variable(true);
        let form = AddVariableForm::new(&session);
        let response = form.dialog.clone().choose_future(Some(&window));
        let key_entry = form.key_entry.clone();
        let value_entry = form.value_entry.clone();
        let editor = self.downgrade();
        let window = window.downgrade();
        glib::spawn_future_local(async move {
            let should_add = response.await == "add";
            if let Some(window) = window.upgrade() {
                window.set_opening_add_variable(false);
            }
            let fields = should_add.then(|| (key_entry.text(), value_entry.text()));
            key_entry.set_text("");
            value_entry.set_text("");
            if let (Some(editor), Some((key, value))) = (editor.upgrade(), fields)
                && editor.confirm_open_drafts()
            {
                editor.insert_variable(key.as_str(), value.as_str());
            }
        });
    }

    pub(super) fn insert_variable(&self, key: &str, value: &str) {
        let Some(session) = self.session() else {
            return;
        };
        if self.is_read_only() || session.borrow().is_read_only() {
            self.add_error_toast(SessionError::Protected);
            return;
        }
        // A brand-new line rewrites no existing bytes, so double quotes never
        // change content the user already accepted.
        let outcome = session.borrow_mut().apply(EditRequest::InsertAssignment {
            key: Redacted::new(key),
            value: Redacted::new(value),
            policy: ConversionPolicy::ConvertToDouble,
        });
        match outcome {
            Ok(Some(EditCommand::InsertAssignment { created_id, .. })) => {
                self.rebuild_rows(session.borrow().document());
                self.reveal_added_row(created_id);
                if let Some(window) = self.edit_window() {
                    window.refresh_status();
                }
            }
            Ok(_) => {}
            Err(error) => self.add_error_toast(error),
        }
    }

    fn add_error_toast(&self, error: SessionError) {
        match error {
            SessionError::Edit(EditError::UnclosedQuote) => self.edit_toast(&gettext(
                "A variable cannot be added after an unclosed quote",
            )),
            SessionError::Edit(EditError::InvalidKey) => {
                self.edit_toast(&gettext("The key is not valid"))
            }
            SessionError::Edit(EditError::Unrepresentable) => self.edit_toast(&gettext(
                "This value contains a character that cannot be saved",
            )),
            SessionError::Saving => self.edit_toast(&gettext("Wait for the save to finish")),
            SessionError::Protected => self.edit_toast(&gettext("This file is read-only")),
            _ => self.edit_toast(&gettext("The variable could not be added")),
        }
    }
}

#[cfg(test)]
pub(super) fn test_widget(dialog: &adw::Dialog, name: &str) -> Option<gtk::Widget> {
    let alert = dialog.downcast_ref::<adw::AlertDialog>()?;
    find_widget(&alert.extra_child()?, name)
}

#[cfg(test)]
fn find_widget(root: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    if root.widget_name() == name {
        return Some(root.clone());
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = find_widget(&widget, name) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_status_reports_empty_invalid_duplicate_and_valid() {
        assert!(key_status("", false) == KeyStatus::Empty);
        assert!(!key_status("", true).allows_add());
        assert!(key_status("1A", false) == KeyStatus::Invalid);
        assert!(!key_status("1A", true).allows_add());
        assert!(key_status("A", true) == KeyStatus::Duplicate);
        assert!(key_status("A", true).allows_add());
        assert!(key_status("A", false) == KeyStatus::Valid);
        assert!(key_status("A", false).allows_add());
        for status in [
            KeyStatus::Empty,
            KeyStatus::Invalid,
            KeyStatus::Duplicate,
            KeyStatus::Valid,
        ] {
            assert!(status.is_invalid() == (status == KeyStatus::Invalid));
            assert!(status.is_duplicate() == (status == KeyStatus::Duplicate));
        }
    }
}
