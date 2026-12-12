//! Welcome page and the Open File action shared by every window.
//!
//! The dialog only chooses a file; the open itself always goes through
//! [`crate::application::open_file`] so the session registry sees it.

use adw::prelude::*;
use envy::services::document_service::DocumentSession;
use glib::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib};

use super::{Rc, RefCell, Window, gettext};
use crate::application::open_file;

pub(super) const PAGE: &str = "welcome";
pub(super) const DESCRIPTION: &str = "Open a .env file to start editing.";

impl Window {
    /// Builds the page a window shows before it owns a document.
    pub(super) fn install_welcome(&self) {
        let page = adw::StatusPage::builder()
            .icon_name("text-x-generic-symbolic")
            .title(gettext("Envy"))
            .description(gettext(DESCRIPTION))
            .build();
        let button = gtk::Button::with_label(gettext("Open File…"));
        button.add_css_class("suggested-action");
        button.add_css_class("pill");
        button.set_action_name(Some("win.open"));
        let add = gtk::Button::with_label(gettext("Add Project…"));
        add.add_css_class("pill");
        add.set_action_name(Some("win.add-project"));

        let actions = gtk::Box::new(gtk::Orientation::Vertical, 12);
        actions.set_halign(gtk::Align::Center);
        actions.append(&button);
        actions.append(&add);
        page.set_child(Some(&actions));
        self.imp().stack.add_named(&page, Some(PAGE));
    }

    pub(super) fn install_open_action(&self) {
        let action = gio::SimpleAction::new("open", None);
        let window = self.downgrade();
        action.connect_activate(move |_, _| {
            if let Some(window) = window.upgrade() {
                window.choose_file();
            }
        });
        self.add_action(&action);
    }

    /// True while this window still shows the welcome page. A window that
    /// already owns a document, shows a symlink notice or was closed while
    /// the file loaded must not be reused.
    pub(crate) fn is_welcome(&self) -> bool {
        !self.is_destroyed() && self.imp().stack.visible_child_name().as_deref() == Some(PAGE)
    }

    /// Takes an already opened session. Split from the chooser so tests can
    /// feed a fake-storage session without a real `FileDialog`.
    pub(crate) fn show_opened_document(&self, session: DocumentSession) {
        self.show_document(Rc::new(RefCell::new(session)));
    }

    fn choose_file(&self) {
        let Some(app) = self.application().and_downcast::<adw::Application>() else {
            return;
        };
        let Some(registry) = self.registry() else {
            return;
        };
        let Some(workspace) = self.workspace() else {
            return;
        };
        let dialog = gtk::FileDialog::builder()
            .title(gettext("Open File"))
            .modal(true)
            .build();
        let environment = gtk::FileFilter::new();
        environment.set_name(Some(gettext("Environment Files")));
        environment.add_pattern(".env*");
        environment.add_pattern("*.env");
        let all_files = gtk::FileFilter::new();
        all_files.set_name(Some(gettext("All Files")));
        all_files.add_pattern("*");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&environment);
        filters.append(&all_files);
        dialog.set_filters(Some(&filters));
        dialog.set_default_filter(Some(&environment));

        self.imp().is_choosing_file.set(true);
        self.refresh_modal_actions();
        let window = self.clone();
        glib::spawn_future_local(async move {
            let result = dialog.open_future(Some(&window)).await;
            window.imp().is_choosing_file.set(false);
            window.refresh_modal_actions();
            match result {
                Ok(file) => {
                    open_file(&app, &registry, &workspace, &file, Some(&window)).await;
                }
                Err(error)
                    if !error.matches(gtk::DialogError::Dismissed)
                        && !error.matches(gtk::DialogError::Cancelled) =>
                {
                    window.toast(gettext("The file dialog could not be opened."));
                }
                Err(_) => {}
            }
        });
    }
}
