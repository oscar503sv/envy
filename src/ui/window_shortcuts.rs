use adw::prelude::*;
use envy::services::document_service::DocumentSession;
use glib::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib};

use super::{EditorView, Window, example_comparison};
use crate::ui::workspace_refresh::REFRESH_ACTION;

impl Window {
    pub(super) fn install_shortcut_actions(&self) {
        for (name, activate) in [
            ("search", Self::search as fn(&Self)),
            ("add-variable", Self::add_variable),
            ("navigate-back", Self::navigate_back),
        ] {
            let action = gio::SimpleAction::new(name, None);
            action.set_enabled(false);
            let weak = self.downgrade();
            action.connect_activate(move |_, _| {
                if let Some(window) = weak.upgrade() {
                    activate(&window);
                }
            });
            self.add_action(&action);
        }

        let weak = self.downgrade();
        self.stack().connect_visible_child_name_notify(move |_| {
            if let Some(window) = weak.upgrade() {
                window.refresh_shortcut_visibility();
            }
        });
    }

    pub(super) fn refresh_shortcut_visibility(&self) {
        let session = self.session();
        let session = session
            .as_ref()
            .and_then(|session| session.try_borrow().ok());
        self.refresh_shortcut_actions(session.as_deref());
    }

    pub(in crate::ui) fn refresh_modal_actions(&self) {
        let session = self.session();
        let session = session.as_ref().map(|session| session.borrow());
        self.refresh_save_actions(session.as_deref());
        self.refresh_history_actions(session.as_deref());
        self.refresh_shortcut_actions(session.as_deref());
        self.refresh_paste_action(session.as_deref());
    }

    pub(in crate::ui) fn set_opening_add_variable(&self, is_opening: bool) {
        self.imp().is_opening_add_variable.set(is_opening);
        self.refresh_modal_actions();
    }

    pub(crate) fn has_modal_shortcut_block(&self) -> bool {
        self.visible_dialog().is_some()
            || self.imp().is_choosing_file.get()
            || self.imp().is_choosing_example_folder.get()
            || self.imp().is_choosing_destination.get()
            || self.imp().is_opening_add_variable.get()
    }

    pub(super) fn refresh_shortcut_actions(&self, session: Option<&DocumentSession>) {
        let is_available = !self.has_modal_shortcut_block();
        let is_editable = is_available
            && self.active_editor().is_some()
            && session.is_some_and(|session| !session.is_read_only() && !session.is_protected());
        for (name, enabled) in [
            ("open", is_available),
            ("search", is_editable),
            (
                "add-variable",
                is_editable && session.is_some_and(|session| !session.is_saving()),
            ),
            (
                example_comparison::COMPARE_ACTION,
                is_available && example_comparison::can_compare(session),
            ),
            (REFRESH_ACTION, is_available && self.is_workspace_visible()),
            ("navigate-back", is_available && self.back_split().is_some()),
        ] {
            if let Some(action) = self.lookup_action(name).and_downcast::<gio::SimpleAction>() {
                action.set_enabled(enabled);
            }
        }
    }

    fn active_editor(&self) -> Option<EditorView> {
        let editor = self.imp().editor.borrow().clone()?;
        let stack = self.stack();
        let visible_stack = if self.is_workspace_visible() {
            let split = stack
                .visible_child()
                .and_downcast::<adw::NavigationSplitView>()?;
            if split.is_collapsed() && !split.shows_content() {
                return None;
            }
            if !editor.is_ancestor(&split) {
                return None;
            }
            editor.parent().and_downcast::<gtk::Stack>()?
        } else {
            stack.clone()
        };
        (visible_stack.visible_child().as_ref() == Some(editor.upcast_ref())).then_some(editor)
    }

    fn search(&self) {
        if let Some(editor) = self.active_editor() {
            editor.open_search();
        }
    }

    fn add_variable(&self) {
        if let Some(editor) = self.active_editor() {
            editor.open_add_variable();
        }
    }

    fn back_split(&self) -> Option<adw::NavigationSplitView> {
        self.stack()
            .visible_child()
            .and_downcast::<adw::NavigationSplitView>()
            .filter(|split| split.is_collapsed() && split.shows_content())
    }

    fn navigate_back(&self) {
        if let Some(split) = self.back_split() {
            split.set_show_content(false);
        }
    }
}
