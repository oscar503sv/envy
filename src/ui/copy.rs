//! Explicit clipboard actions: one assignment value or the whole document.
//!
//! Nothing here copies on its own: both actions only run from a button or a
//! menu item the user activates (PRD US-04).

use envy::domain::{
    codec::decode,
    document::{EnvDocument, NodeId, NodeKind},
    redact::Redacted,
};
use envy::services::document_service::DocumentSession;
use gtk::gio;
use gtk::prelude::*;

use super::editor::EditorView;
use super::window::Window;
use crate::i18n::gettext;

/// Never promises a clipboard wipe: other processes may retain the content.
fn copied_message() -> String {
    gettext("Copied. Other apps can read the clipboard until it is replaced.")
}

fn decoded_assignment(document: &EnvDocument, id: NodeId) -> Option<String> {
    let node = document.node(id).filter(|node| !node.is_removed())?;
    let NodeKind::Assignment(syntax) = node.kind() else {
        return None;
    };
    let text = std::str::from_utf8(document.current_bytes(node)?).ok()?;
    Some(decode(syntax.quote, text.get(syntax.value_range.clone())?))
        .filter(|value| !value.contains('\0'))
}

impl EditorView {
    /// Copies the visible draft verbatim, or the decoded value if no draft is open.
    pub(super) fn copy_value(&self, id: NodeId) {
        let value = self.draft(id).map(|(_, text)| text).or_else(|| {
            let session = self.session()?;
            session
                .borrow()
                .document()
                .and_then(|document| decoded_assignment(document, id))
                .map(Redacted::new)
        });
        let Some(value) = value else {
            self.edit_toast(&gettext("This value cannot be copied"));
            return;
        };
        self.clipboard().set_text(value.expose());
        self.edit_toast(&copied_message());
    }
}

impl Window {
    pub(super) fn install_copy_actions(&self) {
        let action = gio::SimpleAction::new("copy-document", None);
        action.set_enabled(false);
        let window = self.downgrade();
        action.connect_activate(move |_, _| {
            if let Some(window) = window.upgrade() {
                window.copy_document();
            }
        });
        self.add_action(&action);
    }

    /// A protected session has no document to serialize, and a symlink notice
    /// has no session at all.
    pub(super) fn refresh_copy_actions(&self, session: Option<&DocumentSession>) {
        let enabled =
            session.is_some_and(|session| !session.is_protected() && session.document().is_some());
        if let Some(action) = self
            .lookup_action("copy-document")
            .and_downcast::<gio::SimpleAction>()
        {
            action.set_enabled(enabled);
        }
    }

    fn copy_document(&self) {
        let Some(session) = self.session() else {
            return;
        };
        let serialized = session.borrow().document().map(EnvDocument::serialize);
        let Some(bytes) = serialized else {
            self.copy_toast(&gettext("This document cannot be copied"));
            return;
        };
        // GDK takes a C string: an interior NUL would truncate the copy, so
        // copying nothing beats copying part of the document silently.
        let Ok(text) = std::str::from_utf8(&bytes) else {
            self.copy_toast(&gettext("This document cannot be copied"));
            return;
        };
        if text.contains('\0') {
            self.copy_toast(&gettext(
                "This document contains a null character and cannot be copied",
            ));
            return;
        }
        self.clipboard().set_text(text);
        self.copy_toast(&copied_message());
    }

    fn copy_toast(&self, message: &str) {
        self.toast_overlay().add_toast(adw::Toast::new(message));
    }
}
