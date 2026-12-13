use std::rc::Rc;

use adw::prelude::*;
use glib::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib};

use super::{
    Arc, Window, gettext, project_temp_dir, tests::drain_until, workspace_narrow_test::find_widget,
};
use crate::ui::document_status::tests::edit;

pub(super) fn check_workspace_sidebar() {
    use crate::test_support::SENTINEL;
    use envy::domain::project::{Catalog, Project, Service};
    use envy::infrastructure::project_store::TomlProjectStore;
    use envy::services::project_store::ProjectStore;

    let temp = project_temp_dir::TempDir::new();
    let root = temp.path("project");
    let service = root.join("service");
    assert!(std::fs::create_dir_all(&service).is_ok());
    assert!(std::fs::write(root.join(".env"), b"").is_ok());
    let file_name = format!(".env.<{SENTINEL}&>\u{200B}");
    let file = service.join(&file_name);
    assert!(std::fs::write(&file, b"").is_ok());
    assert!(std::os::unix::fs::symlink(".env", root.join(".env.link")).is_ok());
    let uri = |path: &std::path::Path| gio::File::for_path(path).uri();
    let name = format!("<b>{SENTINEL}</b>");
    let service_name = format!("{name}\u{FEFF}");
    let catalog = Catalog::with_projects(vec![
        Project::new("project", &name, uri(&root))
            .with_service(Service::new("service", &service_name, uri(&service)))
            .with_service(Service::new(
                "missing",
                "Missing",
                uri(&root.join("missing")),
            )),
    ]);
    let store = Arc::new(TomlProjectStore::with_path(
        temp.path("config/projects.toml"),
    ));
    assert!(store.save(&catalog).is_ok());
    let app = crate::application::new_with_project_store(store);
    app.set_application_id(Some("io.github.oscar503sv.Envy.SidebarTest"));
    app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
    assert!(app.register(gio::Cancellable::NONE).is_ok());
    app.activate();
    let window = app
        .active_window()
        .and_downcast::<Window>()
        .expect("workspace window");
    drain_until(|| window.is_workspace_visible() && !window.imp().is_listing.get());
    super::accessibility_test::check_icon_buttons(&window);
    let page = window.imp().workspace_page.borrow();
    let list = page.as_ref().expect("workspace page").list();
    drop(page);
    let row_at = |index| {
        list.row_at_index(index)
            .and_downcast::<adw::ActionRow>()
            .expect("sidebar row")
    };
    let project_row = row_at(0);
    let service_row = row_at(3);
    let file_row = row_at(4);
    assert!(!project_row.property::<bool>("use-markup"));
    assert!(project_row.title() == format!("\u{2068}{name}\u{2069}"));
    assert!(service_row.title() == format!("\u{2068}{name}\u{fffd}\u{2069}"));
    assert!(file_row.title() == format!("\u{2068}.env.<{SENTINEL}&>\u{fffd}\u{2069}"));
    assert!(row_at(1).title() == "\u{2068}.env\u{2069}");
    assert!(row_at(2).subtitle().as_deref() == Some(&gettext("Symbolic link")));
    super::a11y_test_support::check_description(
        row_at(2).upcast_ref::<gtk::Widget>(),
        "Environment: Other. Symbolic link",
    );
    assert!(row_at(6).title() == gettext("Folder access was removed or the folder is missing."));

    assert!(project_row.grab_focus());
    list.emit_move_cursor(gtk::MovementStep::DisplayLines, 1, false, false);
    // `has_focus` also needs the toplevel to be active, which a busy live
    // session does not guarantee; the window's focus widget does not.
    assert!(
        GtkWindowExt::focus(&window)
            .is_some_and(|focus| focus == row_at(1).upcast::<gtk::Widget>())
    );
    assert!(service_row.grab_focus());
    assert!(WidgetExt::activate(&service_row));
    assert!(!file_row.is_visible());

    list.select_row(Some(&service_row));
    let menu = |row: &adw::ActionRow| {
        find_widget::<gtk::MenuButton>(row, |_| true).expect("service actions")
    };
    assert!(menu(&service_row).grab_focus());
    let monitor = window.imp().workspace_monitor.take();
    window.refresh_listing();
    drain_until(|| !window.imp().is_listing.get());
    let service_row = row_at(3);
    let file_row = row_at(4);
    assert!(!file_row.is_visible());
    assert!(list.selected_row().is_some_and(|row| row == service_row));
    let focused_menu = menu(&service_row);
    assert!(GtkWindowExt::focus(&window).is_some_and(|focus| {
        focus == *focused_menu.upcast_ref::<gtk::Widget>() || focus.is_ancestor(&focused_menu)
    }));
    window.imp().workspace_monitor.replace(monitor);
    // Re-listing recreates the notice and its action, which must retain focus.
    let choose_folder = || {
        find_widget::<gtk::Button>(&row_at(6), |button| {
            button.action_name().as_deref() == Some("win.relocate-service")
        })
        .expect("choose folder button")
    };
    let choose = choose_folder();
    assert!(
        choose
            .action_target_value()
            .and_then(|target| target.get::<(String, String)>())
            == Some(("project".to_owned(), "missing".to_owned()))
    );
    assert!(choose.grab_focus());
    let monitor = window.imp().workspace_monitor.take();
    window.refresh_listing();
    drain_until(|| !window.imp().is_listing.get());
    let choose = choose_folder();
    assert!(GtkWindowExt::focus(&window).is_some_and(|focus| {
        focus == *choose.upcast_ref::<gtk::Widget>() || focus.is_ancestor(&choose)
    }));
    window.imp().workspace_monitor.replace(monitor);
    let service_row = row_at(3);
    let file_row = row_at(4);
    assert!(WidgetExt::activate(&service_row));
    assert!(file_row.is_visible());
    assert!(file_row.grab_focus());
    assert!(WidgetExt::activate(&file_row));
    let editor_window = || {
        app.windows()
            .into_iter()
            .filter_map(|window| window.downcast::<Window>().ok())
            .find(|window| window.session().is_some())
    };
    drain_until(|| editor_window().is_some());
    let editor = editor_window().expect("file window");
    assert!(editor == window && app.windows().len() == 1);
    let session = editor.session().expect("file session");
    assert!(session.borrow().resource().uri() == uri(&file));
    assert!(window.is_workspace_visible());
    assert!(file_row.subtitle().as_deref() == Some(""));

    edit(&mut session.borrow_mut());
    editor.refresh_status();
    assert!(file_row.subtitle().as_deref() == Some(&gettext("Modified")));
    super::a11y_test_support::check_description(
        file_row.upcast_ref::<gtk::Widget>(),
        "Environment: Other. Modified",
    );
    super::accessibility_test::check_icon_buttons(&window);
    assert!(session.borrow_mut().undo() == Ok(true));
    editor.refresh_status();
    assert!(file_row.subtitle().as_deref() == Some(""));
    edit(&mut session.borrow_mut());
    editor.refresh_status();
    assert!(file_row.subtitle().as_deref() == Some(&gettext("Modified")));

    let row_titled = |title: &str| {
        let mut index = 0;
        while let Some(row) = list.row_at_index(index).and_downcast::<adw::ActionRow>() {
            if row.title() == title {
                return Some(row);
            }
            index += 1;
        }
        None
    };
    let local_title = "\u{2068}.env.local\u{2069}";
    assert!(std::fs::write(root.join(".env.local"), b"").is_ok());
    drain_until(|| row_titled(local_title).is_some());
    assert!(row_titled(local_title).is_some());
    assert!(std::fs::remove_file(root.join(".env.local")).is_ok());
    drain_until(|| row_titled(local_title).is_none() && !window.imp().is_listing.get());
    assert!(row_titled(local_title).is_none());

    // Stop watching so only the manual action can pick up the next file.
    if let Some(monitor) = window.imp().workspace_monitor.borrow().as_ref() {
        monitor.set_folders(Vec::<String>::new());
    }
    assert!(std::fs::write(root.join(".env.manual"), b"").is_ok());
    let quiet = std::time::Instant::now();
    drain_until(|| quiet.elapsed() > std::time::Duration::from_secs(1));
    assert!(row_titled("\u{2068}.env.manual\u{2069}").is_none());
    assert!(WidgetExt::activate_action(&window, "win.refresh-workspace", None).is_ok());
    drain_until(|| row_titled("\u{2068}.env.manual\u{2069}").is_some());
    assert!(row_titled("\u{2068}.env.manual\u{2069}").is_some());

    // Refreshing the listing must leave the open session and its edits alone.
    assert!(
        editor
            .session()
            .is_some_and(|open| Rc::ptr_eq(&open, &session))
    );
    assert!(session.borrow().is_dirty());
    let file_title = format!("\u{2068}.env.<{SENTINEL}&>\u{fffd}\u{2069}");
    let file_row = row_titled(&file_title).expect("file row after refresh");
    assert!(file_row.subtitle().as_deref() == Some(&gettext("Modified")));

    let link = root.join(".env.link");
    let link_row = row_titled("\u{2068}.env.link\u{2069}").expect("symlink row");
    assert!(WidgetExt::activate(&link_row));
    drain_until(|| {
        window
            .workspace_content()
            .and_then(|content| content.visible_child())
            .and_downcast::<adw::StatusPage>()
            .is_some_and(|page| page.title() == gettext("Symbolic link"))
    });
    let registry = window.registry().expect("Workspace registry");
    let workspace = window.workspace().expect("Workspace service");
    assert!(
        !glib::MainContext::default().block_on(crate::application::open_file(
            &app,
            &registry,
            &workspace,
            &gio::File::for_path(&link),
            None,
        ))
    );
    assert!(app.windows().len() == 1 && session.borrow().is_dirty());

    let replacement = temp.path("replacement.env");
    assert!(std::os::unix::fs::symlink(&link, &replacement).is_ok());
    glib::MainContext::default().block_on(window.open_chosen_target(
        &app,
        &registry,
        &workspace,
        &gio::File::for_path(replacement),
    ));
    assert!(window.is_workspace_visible() && window.notice_resource().is_none());
    assert!(session.borrow().is_dirty());
    assert!(
        window
            .workspace_content()
            .and_then(|content| content.visible_child())
            .and_downcast::<adw::StatusPage>()
            .is_some_and(|page| page.title() == gettext("Select a file"))
    );
    let replacement = app
        .windows()
        .into_iter()
        .find(|candidate| candidate != window.upcast_ref::<gtk::Window>())
        .and_downcast::<Window>()
        .expect("replacement notice");
    assert!(replacement.notice_resource().is_some());
    replacement.destroy();
    window.destroy();
}
