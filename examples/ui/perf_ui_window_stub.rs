//! Minimal stand-in for the binary's `ui::window::Window`.
//!
//! `ui/editor.rs`, `ui/value_edit.rs`, `ui/copy.rs` and `ui/add_variable.rs`
//! reference the concrete window type at compile time. The performance probe
//! never builds that window and roots the editor under a plain `gtk::Window`,
//! so the downcast that returns this type always fails and none of the
//! methods below run during a measurement.

use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use adw::subclass::prelude::*;
use envy::services::document_service::DocumentSession;
use gtk::{gio, glib};

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Window;

    #[glib::object_subclass]
    impl ObjectSubclass for Window {
        const NAME: &'static str = "EnvyPerfWindowStub";
        type Type = super::Window;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for Window {}
    impl WidgetImpl for Window {}
    impl WindowImpl for Window {}
    impl ApplicationWindowImpl for Window {}
    impl AdwApplicationWindowImpl for Window {}
}

glib::wrapper! {
    pub struct Window(ObjectSubclass<imp::Window>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable,
                    gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl Window {
    pub(crate) fn is_workspace_visible(&self) -> bool {
        false
    }

    pub(in crate::ui) fn has_workspace_sidebar_focus(&self) -> bool {
        false
    }

    pub(in crate::ui) fn has_modal_shortcut_block(&self) -> bool {
        false
    }

    pub(in crate::ui) fn set_opening_add_variable(&self, _: bool) {}

    pub(crate) fn is_close_pending(&self) -> bool {
        false
    }

    pub(crate) fn refresh_status(&self) {}

    pub(crate) fn refresh_draft_save_action(&self) {}

    pub(crate) fn toast_overlay(&self) -> adw::ToastOverlay {
        adw::ToastOverlay::new()
    }

    pub(crate) fn clipboard(&self) -> gtk::gdk::Clipboard {
        if let Some(display) = gtk::gdk::Display::default() {
            display.clipboard()
        } else {
            // Unreachable in a real run: the probe refuses to start without a display.
            std::process::abort()
        }
    }

    pub(crate) fn session(&self) -> Option<Rc<RefCell<DocumentSession>>> {
        None
    }
}
