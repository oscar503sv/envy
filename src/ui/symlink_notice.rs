//! Symlink notice: links are never read or edited directly. The user picks the
//! target explicitly in a file chooser, which then goes through the normal
//! open flow.

use adw::prelude::*;
use envy::services::storage::ResourceRef;
use glib::subclass::prelude::ObjectSubclassIsExt;
use gtk::gio;

use super::{Window, gettext, glib};
use crate::application::{OpenOutcome, open_file_with_outcome};

const PAGE: &str = "symlink-notice";

impl Window {
    /// Shows a notice instead of an editor. Deliberately takes no target: the
    /// link is not read, and its parent is only used to seed the chooser.
    pub(crate) fn show_symlink_notice(&self, link: &gio::File, resource: ResourceRef) {
        *self.imp().link.borrow_mut() = Some((link.clone(), resource));
        let title = gettext("Symbolic link");
        let description = gettext(
            "This file is a symbolic link. Envy does not edit links directly. Choose the file it points to.",
        );
        if self.is_workspace_visible() {
            self.show_workspace_status(
                &title,
                Some(&description),
                Some(&self.choose_target_button()),
            );
            return;
        }
        self.set_title(Some(&title));

        if self.imp().stack.child_by_name(PAGE).is_none() {
            let page = adw::StatusPage::builder()
                .icon_name("emblem-symbolic-link")
                .title(title)
                .description(description)
                .build();
            page.set_child(Some(&self.choose_target_button()));
            self.imp().stack.add_named(&page, Some(PAGE));
        }
        self.imp().stack.set_visible_child_name(PAGE);
        // No session: save, save-as and undo stay unavailable.
        self.refresh_status();
    }

    fn choose_target_button(&self) -> gtk::Button {
        let button = gtk::Button::with_label(&gettext("Choose Target…"));
        button.add_css_class("suggested-action");
        button.add_css_class("pill");
        let window = self.downgrade();
        button.connect_clicked(move |_| {
            if let Some(window) = window.upgrade() {
                window.choose_target();
            }
        });
        button
    }

    /// Resource used by the window registry so a repeat open focuses this
    /// notice instead of creating another one.
    pub(crate) fn notice_resource(&self) -> Option<ResourceRef> {
        // The registry key is kept as opened, not re-derived from the file.
        self.imp()
            .link
            .borrow()
            .as_ref()
            .map(|(_, resource)| resource.clone())
    }

    pub(super) async fn open_chosen_target(
        &self,
        app: &adw::Application,
        registry: &super::WindowRegistry,
        workspace: &std::sync::Arc<envy::services::project_service::ProjectService>,
        file: &gio::File,
    ) {
        let original = self.notice_resource();
        let outcome = open_file_with_outcome(app, registry, workspace, file, Some(self)).await;
        if original.is_none() || original != self.notice_resource() {
            return;
        }
        match outcome {
            OpenOutcome::Notice(window) if window != *self => {
                if self.is_workspace_visible() {
                    self.dismiss_workspace_link();
                } else {
                    self.destroy();
                }
            }
            OpenOutcome::Document if !self.is_workspace_visible() => self.destroy(),
            _ => {}
        }
    }

    fn choose_target(&self) {
        let Some(link) = self
            .imp()
            .link
            .borrow()
            .as_ref()
            .map(|(link, _)| link.clone())
        else {
            return;
        };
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
            .title(gettext("Choose Target"))
            .modal(true)
            .build();
        // The chooser starts beside the link. Reading the link or resolving it
        // would expose the target before the user picks it.
        if let Some(parent) = link.parent() {
            dialog.set_initial_folder(Some(&parent));
        }
        let window = self.clone();
        glib::spawn_future_local(async move {
            match dialog.open_future(Some(&window)).await {
                Ok(file) => {
                    window
                        .open_chosen_target(&app, &registry, &workspace, &file)
                        .await
                }
                Err(error)
                    if !error.matches(gtk::DialogError::Dismissed)
                        && !error.matches(gtk::DialogError::Cancelled) =>
                {
                    window.toast(&gettext("The file dialog could not be opened."));
                }
                Err(_) => {}
            }
        });
    }
}
