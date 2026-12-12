use std::fs;

use adw::prelude::*;
use envy::{
    domain::{
        environment::EnvironmentLabel,
        project::{Catalog, Project},
    },
    infrastructure::project_store::TomlProjectStore,
    services::project_store::ProjectStore,
};
use glib::subclass::prelude::ObjectSubclassIsExt;

use super::workspace_narrow_test::find_widget;
use super::{Arc, Window, gettext, gio, glib, project_temp_dir::TempDir, tests::drain_until};
use crate::test_support::SENTINEL;

#[allow(clippy::expect_used, reason = "GTK setup uses fixed failure messages")]
pub(crate) fn check_environment_labels() {
    let temp = TempDir::new();
    let root = temp.path("project");
    let config = temp.path("config/projects.toml");
    assert!(fs::create_dir(&root).is_ok());
    let file = root.join(".env.production");
    assert!(fs::write(&file, format!("KEY={SENTINEL}\n")).is_ok());
    let uri = gio::File::for_path(&file).uri();
    let store = Arc::new(TomlProjectStore::with_path(&config));
    assert!(
        store
            .save(&Catalog::with_projects(vec![Project::new(
                "project",
                "Project",
                gio::File::for_path(&root).uri(),
            )]))
            .is_ok()
    );

    let app = crate::application::new_with_project_store(store);
    app.set_application_id(Some("io.github.oscar503sv.Envy.EnvironmentLabelsTest"));
    app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
    assert!(app.register(gio::Cancellable::NONE).is_ok());
    app.activate();
    let window = app
        .active_window()
        .and_downcast::<Window>()
        .expect("Workspace window");
    window.set_default_size(360, 550);
    drain_until(|| window.is_workspace_visible());
    let (list, toolbar, split) = {
        let page = window.imp().workspace_page.borrow();
        let page = page.as_ref().expect("Workspace page");
        (page.list(), page.editor_toolbar.clone(), page.split.clone())
    };
    let row = || list.row_at_index(1).expect("file row");
    assert!(has_visible_label(&row(), &gettext("Production")));
    super::a11y_test_support::check_description(&row(), "Environment: Production");
    assert!(WidgetExt::activate(&row()));
    drain_until(|| split.shows_content() && has_visible_label(&toolbar, &gettext("Production")));
    assert!((340..=360).contains(&window.width()));

    let header = find_widget::<adw::HeaderBar>(&toolbar, |_| true).expect("editor header");
    let menu = find_widget::<gtk::MenuButton>(&header, |_| true).expect("document menu");
    let environment_section = menu
        .menu_model()
        .and_then(|model| model.item_link(1, gio::MENU_LINK_SECTION))
        .expect("environment section");
    let submenu_title = |title: &str| {
        environment_section
            .item_attribute_value(0, gio::MENU_ATTRIBUTE_LABEL, None)
            .is_some_and(|value| value.str() == Some(title))
    };
    assert!(submenu_title(&gettext("Environment")));
    let choices = environment_section
        .item_link(0, gio::MENU_LINK_SUBMENU)
        .expect("choices");
    assert!(choices.n_items() == 5);
    for (index, kind) in (0..).zip(["automatic", "development", "staging", "production", "other"]) {
        assert!(
            choices
                .item_attribute_value(index, gio::MENU_ATTRIBUTE_ACTION, None)
                .is_some_and(|value| value.str() == Some("win.set-environment-label"))
        );
        assert!(
            choices
                .item_attribute_value(index, gio::MENU_ATTRIBUTE_TARGET, None)
                .is_some_and(|value| value.str() == Some(kind))
        );
    }

    let action = window
        .lookup_action("set-environment-label")
        .expect("label action");
    let state_is = |kind| {
        action
            .state()
            .is_some_and(|value| value.str() == Some(kind))
    };
    assert!(state_is("automatic") && action.is_enabled());
    action.activate(Some(&"staging".to_variant()));
    drain_until(|| state_is("staging") && has_visible_label(&toolbar, &gettext("Staging")));
    assert!(has_visible_label(&row(), &gettext("Staging")));
    let reopened = TomlProjectStore::with_path(&config)
        .load()
        .expect("reload catalog");
    assert!(
        reopened
            .catalog()
            .projects()
            .first()
            .and_then(|project| project.environment_label(&uri))
            == Some(EnvironmentLabel::Staging)
    );

    // A correction clicked while another is still in flight is dropped, not
    // queued: only the first click may land in the catalog.
    action.activate(Some(&"production".to_variant()));
    action.activate(Some(&"other".to_variant()));
    drain_until(|| state_is("production") && has_visible_label(&toolbar, &gettext("Production")));
    assert!(has_visible_label(&row(), &gettext("Production")));

    action.activate(Some(&"automatic".to_variant()));
    drain_until(|| state_is("automatic") && has_visible_label(&toolbar, &gettext("Production")));
    assert!(has_visible_label(&row(), &gettext("Production")));

    assert!(fs::write(&config, SENTINEL).is_ok());
    action.activate(Some(&"staging".to_variant()));
    drain_until(|| !window.imp().is_setting_environment.get());
    assert!(!action.is_enabled() && state_is("automatic"));
    assert!(submenu_title(&gettext("Environment (Catalog Read-Only)")));
    assert!(has_visible_label(&toolbar, &gettext("Production")));
    assert!(fs::read(&config).is_ok_and(|bytes| bytes == SENTINEL.as_bytes()));
    window.destroy();
}

fn has_visible_label(widget: &impl IsA<gtk::Widget>, text: &str) -> bool {
    let widget = widget.as_ref();
    if !widget.is_visible() {
        return false;
    }
    if widget
        .downcast_ref::<gtk::Label>()
        .is_some_and(|label| label.label() == text)
    {
        return true;
    }
    let mut child = widget.first_child();
    while let Some(widget) = child {
        if has_visible_label(&widget, text) {
            return true;
        }
        child = widget.next_sibling();
    }
    false
}
