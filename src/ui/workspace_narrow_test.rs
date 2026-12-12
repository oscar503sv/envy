use std::fs;

use adw::prelude::*;
use envy::{
    domain::project::{Catalog, Project},
    infrastructure::project_store::TomlProjectStore,
    services::project_store::ProjectStore,
};
use glib::subclass::prelude::ObjectSubclassIsExt;

use super::{Arc, Rc, Window, gettext, gio, glib, project_temp_dir::TempDir, tests::drain_until};
use crate::test_support::SENTINEL;

#[allow(clippy::expect_used, reason = "GTK setup uses fixed failure messages")]
pub(super) fn check_workspace_narrow() {
    let temp = TempDir::new();
    let root = temp.path("project");
    assert!(fs::create_dir(&root).is_ok());
    let store = Arc::new(TomlProjectStore::with_path(
        temp.path("config/projects.toml"),
    ));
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
    app.set_application_id(Some("io.github.oscar503sv.Envy.WorkspaceNarrowTest"));
    app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
    assert!(app.register(gio::Cancellable::NONE).is_ok());
    app.activate();
    let window = app
        .windows()
        .into_iter()
        .find_map(|item| item.downcast::<Window>().ok())
        .expect("Workspace window");
    window.set_default_size(360, 480);
    window.present();
    drain_until(|| window.is_workspace_visible());
    let (split, list) = {
        let page = window.imp().workspace_page.borrow();
        let page = page.as_ref().expect("Workspace page");
        (page.split.clone(), page.list())
    };
    let sidebar = split.sidebar().expect("sidebar page");
    let content = split.content().expect("content page");
    drain_until(|| {
        split.is_collapsed() && (340..=360).contains(&window.width()) && sidebar.is_mapped()
    });
    assert!(!split.shows_content() && !content.is_mapped());
    super::accessibility_test::check_icon_buttons(&window);
    assert!(!window.imp().window_header.is_visible());
    let sidebar_header = find_widget::<adw::HeaderBar>(&sidebar, |_| true).expect("sidebar header");
    assert!(sidebar_header.is_mapped() && sidebar.title() == gettext("Workspace"));
    let sidebar_actions = ["win.add-project", "win.refresh-workspace"].map(|action| {
        let button = find_widget::<gtk::Button>(&sidebar_header, |item| {
            item.action_name().as_deref() == Some(action)
        })
        .expect("sidebar action");
        button.upcast::<gtk::Widget>()
    });
    assert_tab_reaches(&window, &sidebar_header, &sidebar_actions);

    let details = find_widget::<gtk::Button>(&sidebar, |item| {
        item.label().as_deref() == Some(&gettext("View Workspace Details"))
    })
    .expect("details button");
    assert!(details.grab_focus() && WidgetExt::activate(&details));
    drain_until(|| split.shows_content() && content.is_mapped());
    let back_button = || {
        find_widget::<gtk::Button>(&content, |item| {
            item.action_name().as_deref() == Some("win.navigate-back")
        })
        .expect("Workspace Back button")
    };
    let back = || {
        let button = back_button();
        assert!(button.grab_focus() && WidgetExt::activate(&button));
        drain_until(|| !split.shows_content() && !content.is_mapped());
    };
    let stack = window.workspace_content().expect("content stack");
    assert!(
        stack
            .visible_child()
            .and_downcast::<adw::StatusPage>()
            .is_some_and(|page| page.title() == gettext("No Environment Files"))
    );
    back();

    let file = root.join(".env.narrow\u{200b}");
    let key = format!("FEATURE_{}", "LONG".repeat(24));
    let tail = format!("MULTILINE=\"{SENTINEL}\n{SENTINEL}\"\n{key}={SENTINEL}\n");
    assert!(fs::write(&file, format!("{key}=old\n{tail}")).is_ok());
    window.refresh_listing();
    let listed = || {
        find_widget::<adw::ActionRow>(&list, |row| {
            row.title() == "\u{2068}.env.narrow\u{fffd}\u{2069}"
        })
    };
    drain_until(|| listed().is_some());
    assert!(
        stack
            .visible_child()
            .and_downcast::<adw::StatusPage>()
            .is_some_and(|page| page.title() == gettext("Select a file"))
    );
    assert!(details.grab_focus() && WidgetExt::activate(&details));
    drain_until(|| split.shows_content() && content.is_mapped());
    back();

    let row = listed().expect("file row");
    assert!(row.grab_focus() && WidgetExt::activate(&row));
    drain_until(|| split.shows_content() && content.is_mapped() && window.session().is_some());
    let session = window.session().expect("open session");
    let editor = window.imp().editor.borrow().clone().expect("editor");
    drain_until(|| editor.test_first_row().is_some() && !sidebar.is_mapped());
    assert!(content.title() == row.title());
    let editor_header = find_widget::<adw::HeaderBar>(&content, |_| true).expect("editor header");
    assert!(editor_header.is_mapped() && !sidebar_header.is_mapped());
    super::accessibility_test::check_icon_buttons(&window);
    let save = find_widget::<gtk::Button>(&editor_header, |item| {
        item.action_name().as_deref() == Some("win.save")
    })
    .expect("Workspace Save");
    assert!(save.icon_name().as_deref() == Some("document-save-symbolic"));
    assert!(save.tooltip_text().as_deref() == Some(&gettext("Save")));
    let menu = find_widget::<gtk::MenuButton>(&editor_header, |_| true).expect("Workspace menu");
    assert!(
        menu.menu_model()
            .and_then(|model| model.item_link(0, gio::MENU_LINK_SECTION))
            == window.imp().window_document_menu.menu_model()
    );
    assert!(window.banner().is_ancestor(&content));
    assert!(window.imp().save_status.is_ancestor(&content));
    assert!(GtkWindowExt::focus(&window).is_some_and(|focus| focus.is_ancestor(&content)));

    let assignment = editor.test_first_row().expect("editable assignment");
    assert!(assignment.focus_field());
    assignment.test_entry().set_text(SENTINEL);
    assert_tab_reaches(
        &window,
        &editor_header,
        &[back_button().upcast(), save.clone().upcast(), menu.upcast()],
    );
    assert!(WidgetExt::activate_action(&window, "win.save", None).is_ok());
    let saved = format!("{key}={SENTINEL}\n{tail}");
    drain_until(|| {
        !session.borrow().is_dirty() && fs::read(&file).is_ok_and(|bytes| bytes == saved.as_bytes())
    });
    assert!((340..=360).contains(&window.width()));
    assert_fits(&assignment, &content);
    let multiline = editor.test_row(1).expect("multiline row");
    let multiline_editor = multiline.multiline().expect("multiline editor");
    assert!(multiline_editor.test_toggle().grab_focus());
    multiline_editor.test_toggle().set_active(true);
    assert!(multiline_editor.test_text_view().is_mapped());
    assert_fits(&multiline, &content);

    editor.test_set_search("FEATURE");
    let search = find_widget::<gtk::SearchBar>(&editor, |_| true).expect("search bar");
    drain_until(|| search.is_search_mode());
    assert_fits(&search, &content);
    search.set_search_mode(false);

    back();
    drain_until(|| {
        list.selected_row()
            .is_some_and(|row| GtkWindowExt::focus(&window).as_ref() == Some(row.upcast_ref()))
    });
    assert!(listed().is_some_and(|row| list.selected_row().as_ref() == Some(row.upcast_ref())));
    assert!(
        window
            .session()
            .is_some_and(|open| Rc::ptr_eq(&open, &session))
    );
    assert!(window.open_documents().len() == 1);

    let quick_file = temp.path(".env.quick");
    assert!(fs::write(&quick_file, saved.as_bytes()).is_ok());
    app.open(&[gio::File::for_path(&quick_file)], "");
    drain_until(|| app.windows().len() == 2);
    let quick = app
        .windows()
        .into_iter()
        .filter_map(|item| item.downcast::<Window>().ok())
        .find(|item| item != &window)
        .expect("Quick Edit window");
    assert!(quick.imp().window_header.is_mapped() && quick.session().is_some());
    assert!(quick.banner().is_ancestor(&*quick.imp().window_toolbar));
    let quick_alias = root.join(".env.quick");
    assert!(fs::hard_link(&quick_file, &quick_alias).is_ok());
    window.refresh_listing();
    let listed_quick =
        || find_widget::<adw::ActionRow>(&list, |row| row.title() == "\u{2068}.env.quick\u{2069}");
    drain_until(|| listed_quick().is_some());
    let quick_row = listed_quick().expect("file open in Quick Edit");
    assert!(quick_row.grab_focus() && WidgetExt::activate(&quick_row));
    drain_until(|| {
        split.shows_content()
            && stack
                .visible_child()
                .and_downcast::<adw::StatusPage>()
                .is_some_and(|page| page.title() == gettext("Open in Another Window"))
    });
    let show_window = find_widget::<gtk::Button>(&content, |button| {
        button.label().as_deref() == Some(&gettext("Show Window"))
    })
    .expect("Show Window action");
    assert!(show_window.grab_focus());
    back();

    window.set_default_size(1000, 480);
    drain_until(|| {
        !split.is_collapsed() && sidebar_header.is_mapped() && editor_header.is_mapped()
    });
    assert!(window.width() > 600 && !window.imp().window_header.is_mapped());
    assert!(save.label().as_deref() == Some(&gettext("Save")));

    window.destroy();

    quick.set_default_size(360, 480);
    drain_until(|| (340..=360).contains(&quick.width()));
    let quick_editor = quick
        .imp()
        .editor
        .borrow()
        .clone()
        .expect("Quick Edit editor");
    quick_editor.open_add_variable();
    check_narrow_dialog(&quick);
    quick.preview_paste_text(format!("{key}={SENTINEL}\ninvalid"));
    check_narrow_dialog(&quick);
    quick.destroy();
}

#[allow(clippy::expect_used, reason = "GTK setup uses fixed failure messages")]
fn check_narrow_dialog(window: &Window) {
    drain_until(|| {
        window
            .visible_dialog()
            .is_some_and(|dialog| dialog.is_mapped())
    });
    let dialog = window
        .visible_dialog()
        .and_downcast::<adw::AlertDialog>()
        .expect("editor dialog");
    let child = dialog.extra_child().expect("dialog fields");
    drain_until(|| child.width() > 0);
    assert!(dialog.width() <= window.width());
    assert!(child.measure(gtk::Orientation::Horizontal, -1).0 <= child.width());
    let shown = std::time::Instant::now();
    // libadwaita 1.5 ignores force_close while opening.
    drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
    dialog.force_close();
    drain_until(|| window.visible_dialog().is_none());
}

/// Temporary QA probes for ENV-T062; not part of the deliverable.
#[allow(clippy::expect_used, reason = "GTK setup uses fixed failure messages")]
pub(super) fn check_workspace_narrow_extras() {
    check_conflict_banner_survives_resizes();
    check_welcome_round_trip_moves_document_status();
}

/// A dirty document whose file changes on disk keeps its conflict banner,
/// multiline draft and search while the split collapses and expands again.
#[allow(clippy::expect_used, reason = "GTK setup uses fixed failure messages")]
fn check_conflict_banner_survives_resizes() {
    let temp = TempDir::new();
    let root = temp.path("project");
    assert!(fs::create_dir(&root).is_ok());
    let store = Arc::new(TomlProjectStore::with_path(
        temp.path("config/projects.toml"),
    ));
    assert!(
        store
            .save(&Catalog::with_projects(vec![Project::new(
                "project",
                "Project",
                gio::File::for_path(&root).uri(),
            )]))
            .is_ok()
    );
    let file = root.join(".env.\u{202e}banner");
    let contents = format!("MULTILINE=\"{SENTINEL}\n{SENTINEL}\"\nOTHER=1\n");
    assert!(fs::write(&file, contents.as_bytes()).is_ok());
    let app = crate::application::new_with_project_store(store);
    app.set_application_id(Some("io.github.oscar503sv.Envy.NarrowExtraBanner"));
    app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
    assert!(app.register(gio::Cancellable::NONE).is_ok());
    app.activate();
    let window = app
        .windows()
        .into_iter()
        .find_map(|item| item.downcast::<Window>().ok())
        .expect("Workspace window");
    window.set_default_size(360, 480);
    window.present();
    drain_until(|| window.is_workspace_visible());
    let (split, list) = {
        let page = window.imp().workspace_page.borrow();
        let page = page.as_ref().expect("Workspace page");
        (page.split.clone(), page.list())
    };
    let sidebar = split.sidebar().expect("sidebar page");
    let content = split.content().expect("content page");
    drain_until(|| {
        split.is_collapsed() && (340..=360).contains(&window.width()) && sidebar.is_mapped()
    });

    let listed = || {
        find_widget::<adw::ActionRow>(&list, |row| {
            row.title() == "\u{2068}.env.\u{fffd}banner\u{2069}"
        })
    };
    drain_until(|| listed().is_some());
    let row = listed().expect("file row");
    assert!(row.grab_focus() && WidgetExt::activate(&row));
    drain_until(|| split.shows_content() && content.is_mapped() && window.session().is_some());
    let session = window.session().expect("open session");
    let editor = window.imp().editor.borrow().clone().expect("editor");
    drain_until(|| editor.test_row(1).is_some() && !sidebar.is_mapped());

    // Window and content titles agree and isolate the spoofing character.
    let expected = "\u{2068}.env.\u{fffd}banner\u{2069}";
    assert!(content.title() == expected);
    assert!(window.title().as_deref() == Some(expected));
    // The editor header shows the document name: via the NavigationPage title
    // in newer libadwaita, via the window title in 1.5 (both carry `expected`).
    let editor_header = find_widget::<adw::HeaderBar>(&content, |_| true).expect("editor header");
    assert!(find_widget::<gtk::Label>(&editor_header, |label| label.text() == expected).is_some());

    // Dirty edit, expanded multiline row and an active search.
    let other = editor.test_row(1).expect("other assignment");
    other.test_activate(SENTINEL);
    assert!(session.borrow().is_dirty());
    let multiline_row = editor.test_row(0).expect("multiline row");
    let multiline = multiline_row.multiline().expect("multiline editor");
    let multiline_id = multiline_row.id().expect("multiline id");
    assert!(multiline.test_toggle().grab_focus());
    multiline.test_toggle().set_active(true);
    assert!(multiline.test_text_view().is_mapped());
    editor.test_set_search("OTHER");
    let search = find_widget::<gtk::SearchBar>(&editor, |_| true).expect("search bar");
    drain_until(|| search.is_search_mode());

    assert!(
        fs::write(
            &file,
            format!("MULTILINE=\"{SENTINEL}\n{SENTINEL}\"\nOTHER=external\n").as_bytes()
        )
        .is_ok()
    );
    drain_until(|| session.borrow().is_conflicted() && window.banner().is_revealed());
    assert!(window.banner().is_ancestor(&content));
    assert!(window.banner().button_label().as_deref() == Some(&gettext("Resolve…")));
    assert_fits(window.banner(), &content);
    assert!(
        window
            .imp()
            .window_toolbar
            .measure(gtk::Orientation::Horizontal, -1)
            .0
            <= window.width()
    );

    let save = find_widget::<gtk::Button>(&editor_header, |item| {
        item.action_name().as_deref() == Some("win.save")
    })
    .expect("Workspace Save");

    // Widen: the split expands without losing any of the document state.
    window.set_default_size(1000, 480);
    drain_until(|| !split.is_collapsed() && sidebar.is_mapped() && content.is_mapped());
    assert!(window.banner().is_revealed() && window.banner().is_ancestor(&content));
    assert!(session.borrow().is_conflicted());
    assert!(editor.is_expanded(multiline_id));
    assert!(search.is_search_mode());
    assert!(save.label().as_deref() == Some(&gettext("Save")));
    assert!(!window.imp().window_header.is_visible());

    // Narrow again with an add-variable dialog open.
    window.set_default_size(360, 480);
    drain_until(|| split.is_collapsed() && (340..=360).contains(&window.width()));
    assert!(window.banner().is_revealed() && editor.is_expanded(multiline_id));
    assert!(save.icon_name().as_deref() == Some("document-save-symbolic"));
    assert!(
        window
            .imp()
            .window_toolbar
            .measure(gtk::Orientation::Horizontal, -1)
            .0
            <= window.width()
    );
    editor.open_add_variable();
    drain_until(|| {
        window
            .visible_dialog()
            .is_some_and(|dialog| dialog.is_mapped())
    });
    window.set_default_size(1000, 480);
    drain_until(|| !split.is_collapsed());
    assert!(
        window
            .visible_dialog()
            .is_some_and(|dialog| dialog.is_mapped())
    );
    window.set_default_size(360, 480);
    drain_until(|| split.is_collapsed());
    assert!(
        window
            .visible_dialog()
            .is_some_and(|dialog| dialog.is_mapped())
    );
    let dialog = window
        .visible_dialog()
        .and_downcast::<adw::AlertDialog>()
        .expect("editor dialog");
    let shown = std::time::Instant::now();
    // libadwaita 1.5 ignores force_close while opening.
    drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
    dialog.force_close();
    drain_until(|| window.visible_dialog().is_none());

    // Back to the sidebar: the banner keeps its state in the hidden pane.
    let back = find_widget::<gtk::Button>(&content, |item| {
        item.action_name().as_deref() == Some("win.navigate-back")
    })
    .expect("Workspace Back button");
    assert!(back.grab_focus() && WidgetExt::activate(&back));
    drain_until(|| !split.shows_content() && !content.is_mapped());
    assert!(window.banner().is_revealed());
    let details = find_widget::<gtk::Button>(&sidebar, |item| {
        item.label().as_deref() == Some(&gettext("View Workspace Details"))
    })
    .expect("details button");
    assert!(!details.is_visible());
    assert!(window.title().as_deref() == Some(expected));
    window.destroy();
}

/// Removing the last project moves the status widgets to the window toolbar
/// and adding one back moves them into the editor pane without stale state.
#[allow(clippy::expect_used, reason = "GTK setup uses fixed failure messages")]
fn check_welcome_round_trip_moves_document_status() {
    let temp = TempDir::new();
    let root = temp.path("project");
    assert!(fs::create_dir(&root).is_ok());
    let store = Arc::new(TomlProjectStore::with_path(
        temp.path("config/projects.toml"),
    ));
    let catalog = Catalog::with_projects(vec![Project::new(
        "project",
        "Project",
        gio::File::for_path(&root).uri(),
    )]);
    assert!(store.save(&catalog).is_ok());
    let app = crate::application::new_with_project_store(store.clone());
    app.set_application_id(Some("io.github.oscar503sv.Envy.NarrowRoundTrip"));
    app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
    assert!(app.register(gio::Cancellable::NONE).is_ok());
    app.activate();
    let window = app
        .windows()
        .into_iter()
        .find_map(|item| item.downcast::<Window>().ok())
        .expect("Workspace window");
    window.set_default_size(360, 480);
    window.present();
    drain_until(|| window.is_workspace_visible());
    let (split, page_snapshot) = {
        let page = window.imp().workspace_page.borrow();
        let page = page.as_ref().expect("Workspace page");
        (page.split.clone(), page.editor_toolbar.clone())
    };
    drain_until(|| split.is_collapsed() && (340..=360).contains(&window.width()));
    assert!(window.imp().document_status.is_ancestor(&page_snapshot));

    gio::prelude::ActionGroupExt::activate_action(
        &window,
        "remove-project",
        Some(&"project".to_variant()),
    );
    drain_until(|| {
        window
            .visible_dialog()
            .is_some_and(|dialog| dialog.is_mapped())
    });
    // libadwaita 1.5 does not close a dialog answered while it is still animating in.
    let shown = std::time::Instant::now();
    drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
    super::tests::respond(&window.visible_dialog().expect("remove prompt"), "confirm");
    drain_until(|| window.is_welcome() && window.visible_dialog().is_none());
    assert!(window.imp().window_header.is_mapped());
    assert!(
        window
            .imp()
            .document_status
            .is_ancestor(&*window.imp().window_toolbar)
    );
    assert!(!window.banner().is_revealed());

    assert!(
        window
            .workspace()
            .and_then(|service| service.add_project(&gio::File::for_path(&root).uri()).ok())
            .is_some()
    );
    window.refresh_listing();
    drain_until(|| window.is_workspace_visible());
    assert!(!window.imp().window_header.is_mapped());
    assert!(window.imp().document_status.is_ancestor(&page_snapshot));
    assert!(!window.banner().is_revealed());
    assert!(window.title().as_deref() == Some(&gettext("Envy")));
    let add_project = {
        let page = window.imp().workspace_page.borrow();
        let page = page.as_ref().expect("Workspace page");
        page.add_project_button()
    };
    drain_until(|| {
        GtkWindowExt::focus(&window).is_some_and(|focus| {
            focus.upcast_ref::<gtk::Widget>() == add_project.upcast_ref::<gtk::Widget>()
                || focus.is_ancestor(&add_project)
        })
    });
    let list = {
        let page = window.imp().workspace_page.borrow();
        let page = page.as_ref().expect("Workspace page");
        page.list()
    };
    assert!(list.selected_row().is_none());
    window.destroy();
}

fn assert_fits(widget: &impl IsA<gtk::Widget>, pane: &adw::NavigationPage) {
    assert!(widget.measure(gtk::Orientation::Horizontal, -1).0 <= pane.width());
}

fn assert_tab_reaches(window: &Window, header: &adw::HeaderBar, actions: &[gtk::Widget]) {
    GtkWindowExt::set_focus(window, None::<&gtk::Widget>);
    let mut visited = Vec::new();
    while header.child_focus(gtk::DirectionType::TabForward) {
        let Some(focus) = GtkWindowExt::focus(window) else {
            break;
        };
        if visited.contains(&focus) {
            break;
        }
        visited.push(focus);
    }
    assert!(actions.iter().all(|action| {
        visited
            .iter()
            .any(|focus| focus == action || focus.is_ancestor(action))
    }));
}

pub(super) fn find_widget<T: IsA<gtk::Widget>>(
    root: &impl IsA<gtk::Widget>,
    matches: impl Fn(&T) -> bool,
) -> Option<T> {
    fn find<T: IsA<gtk::Widget>>(root: &gtk::Widget, matches: &impl Fn(&T) -> bool) -> Option<T> {
        if let Some(widget) = root.downcast_ref::<T>().filter(|widget| matches(widget)) {
            return Some(widget.clone());
        }
        let mut child = root.first_child();
        while let Some(widget) = child {
            if let Some(found) = find(&widget, matches) {
                return Some(found);
            }
            child = widget.next_sibling();
        }
        None
    }
    find(root.as_ref(), &matches)
}
