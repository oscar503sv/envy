use adw::prelude::*;
use envy::{
    domain::environment::{EnvironmentLabel, infer_from_file_name},
    services::document_service::DocumentSession,
};
use glib::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib};

use super::{Window, gettext};

const ACTION: &str = "set-environment-label";
const MENU_ACTION: &str = "win.set-environment-label";
const AUTOMATIC: &str = "automatic";

pub(super) fn label_text(label: EnvironmentLabel) -> &'static str {
    match label {
        EnvironmentLabel::Development => gettext("Development"),
        EnvironmentLabel::Staging => gettext("Staging"),
        EnvironmentLabel::Production => gettext("Production"),
        EnvironmentLabel::Other => gettext("Other"),
    }
}

pub(super) struct EnvironmentBadge {
    pub(super) widget: gtk::Box,
    icon: gtk::Image,
    text: gtk::Label,
}

impl EnvironmentBadge {
    pub(super) fn new() -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let icon = gtk::Image::new();
        let text = gtk::Label::new(None);
        widget.set_halign(gtk::Align::Center);
        widget.set_valign(gtk::Align::Center);
        text.add_css_class("caption");
        widget.append(&icon);
        widget.append(&text);
        Self { widget, icon, text }
    }

    pub(super) fn set_label(&self, label: EnvironmentLabel) {
        let (icon, style) = match label {
            EnvironmentLabel::Development => ("utilities-terminal-symbolic", Some("success")),
            EnvironmentLabel::Staging => ("system-run-symbolic", Some("accent")),
            EnvironmentLabel::Production => ("dialog-warning-symbolic", Some("error")),
            EnvironmentLabel::Other => ("text-x-generic-symbolic", None),
        };
        for class in ["success", "accent", "error"] {
            if Some(class) == style {
                self.widget.add_css_class(class);
            } else {
                self.widget.remove_css_class(class);
            }
        }
        self.icon.set_icon_name(Some(icon));
        self.text.set_label(label_text(label));
    }
}

pub(super) fn fill_environment_menu(section: &gio::Menu, read_only: Option<bool>) {
    section.remove_all();
    let Some(read_only) = read_only else { return };
    let choices = gio::Menu::new();
    for (text, kind) in std::iter::once((gettext("Automatic"), AUTOMATIC))
        .chain(EnvironmentLabel::ALL.map(|label| (label_text(label), label.kind())))
    {
        let item = gio::MenuItem::new(Some(text), None);
        item.set_action_and_target_value(Some(MENU_ACTION), Some(&kind.to_variant()));
        choices.append_item(&item);
    }
    let title = if read_only {
        gettext("Environment (Catalog Read-Only)")
    } else {
        gettext("Environment")
    };
    section.append_submenu(Some(title), &choices);
}

impl Window {
    pub(super) fn install_environment_label_action(&self) {
        let action = gio::SimpleAction::new_stateful(
            ACTION,
            Some(glib::VariantTy::STRING),
            &AUTOMATIC.to_variant(),
        );
        action.set_enabled(false);
        let weak = self.downgrade();
        action.connect_activate(move |_, argument| {
            let Some(window) = weak.upgrade() else { return };
            let Some(argument) = argument.and_then(glib::Variant::str) else {
                return;
            };
            let label = if argument == AUTOMATIC {
                None
            } else if let Some(label) = EnvironmentLabel::from_kind(argument) {
                Some(label)
            } else {
                return;
            };
            window.correct_environment_label(label);
        });
        // The displayed state follows the catalog, including when a write fails.
        action.connect_change_state(|_, _| {});
        self.add_action(&action);
    }

    pub(super) fn refresh_environment_labels(&self) {
        let session = self.session();
        let session = session.as_ref().map(|session| session.borrow());
        self.update_environment_labels(session.as_deref());
    }

    pub(super) fn update_environment_labels(&self, session: Option<&DocumentSession>) {
        let Some(action) = self
            .lookup_action(ACTION)
            .and_downcast::<gio::SimpleAction>()
        else {
            return;
        };
        let mut page = self.imp().workspace_page.borrow_mut();
        let Some(page) = page.as_mut() else { return };
        let session = session.filter(|_| self.is_workspace_visible());
        let row = session.and_then(|session| self.environment_row(page, session));
        let label = row.map(|(_, _, effective, _)| effective).or_else(|| {
            session
                .and_then(|session| gio::File::for_uri(session.resource().uri()).basename())
                .map(|name| infer_from_file_name(&name.to_string_lossy()))
        });
        let override_label = row.and_then(|(_, _, _, manual)| manual);
        let read_only = self
            .workspace()
            .is_some_and(|workspace| workspace.is_read_only());
        let has_row = row.is_some();
        page.update_environment(label, has_row.then_some(read_only));
        action.set_state(
            &override_label
                .map_or(AUTOMATIC, EnvironmentLabel::kind)
                .to_variant(),
        );
        action.set_enabled(has_row && !read_only && !self.imp().is_setting_environment.get());
    }

    fn environment_row<'a>(
        &self,
        page: &'a super::workspace_sidebar::WorkspacePage,
        session: &DocumentSession,
    ) -> Option<(&'a str, &'a str, EnvironmentLabel, Option<EnvironmentLabel>)> {
        let key = self
            .document()
            .and_then(|document| self.workspace_key(&document));
        page.environment_row(session.resource().uri(), key.as_ref())
    }

    fn correct_environment_label(&self, label: Option<EnvironmentLabel>) {
        if !self.is_workspace_visible() || self.imp().is_setting_environment.get() {
            return;
        }
        let Some((project, uri)) = self.session().and_then(|session| {
            let page = self.imp().workspace_page.borrow();
            let (project, uri, _, _) = self.environment_row(page.as_ref()?, &session.borrow())?;
            Some((project.to_owned(), uri.to_owned()))
        }) else {
            return;
        };
        self.imp().is_setting_environment.set(true);
        self.refresh_environment_labels();
        self.run_workspace_mutation(
            gettext("Environment label updated"),
            move |workspace| workspace.set_environment_label(&project, &uri, label),
            |window| window.imp().is_setting_environment.set(false),
        );
    }
}
