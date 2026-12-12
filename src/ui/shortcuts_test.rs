use std::{cell::RefCell, rc::Rc, time::Duration};

use adw::prelude::*;
use glib::{subclass::prelude::ObjectSubclassIsExt, translate::IntoGlib};
use gtk::{gdk, gio, glib};

use super::{
    Arc, Window, project_temp_dir,
    tests::{drain_until, read_clipboard, respond},
};
use crate::{
    test_support::SENTINEL,
    ui::{
        add_variable,
        document_status::tests::{edit, open},
    },
};

pub(super) fn check_shortcuts() {
    use envy::{
        infrastructure::project_store::TomlProjectStore, services::project_service::ProjectService,
    };

    let temp = project_temp_dir::TempDir::new();
    let root = temp.path("project");
    assert!(std::fs::create_dir(&root).is_ok());
    let file = root.join(".env");
    let contents = format!("FIRST={SENTINEL}\nSECOND={SENTINEL}\n");
    assert!(std::fs::write(&file, &contents).is_ok());
    let store = Arc::new(TomlProjectStore::with_path(
        temp.path("config/projects.toml"),
    ));
    let service = ProjectService::new(store.clone());
    assert!(
        service
            .add_project(&gio::File::for_path(&root).uri())
            .is_ok()
    );
    let app = crate::application::new_with_project_store(store);
    app.set_application_id(Some("io.github.oscar503sv.Envy.ShortcutsTest"));
    app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
    assert!(app.register(gio::Cancellable::NONE).is_ok());

    check_mappings(&app);
    check_editor(&app, &contents);
    check_shortcut_gating(&app);

    app.activate();
    let window = app
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<Window>().ok())
        .expect("Workspace window");
    drain_until(|| window.is_workspace_visible());
    check_sidebar(&window);
    check_workspace_switch(&window, &root, &contents);
    window.destroy();
}

fn check_mappings(app: &adw::Application) {
    for (name, shortcuts) in [
        ("win.open", &["<Control>o"][..]),
        ("win.save", &["<Control>s"]),
        ("win.search", &["<Control>f"]),
        ("win.add-variable", &["<Control>n"]),
        ("win.undo", &["<Control>z"]),
        ("win.redo", &["<Control><Shift>z", "<Control>y"]),
        ("win.paste-variables", &["<Control><Shift>v"]),
        ("win.save-as", &["<Control><Shift>s"]),
        ("win.refresh-workspace", &["<Control>r", "F5"]),
        ("win.navigate-back", &["<Alt>Left"]),
        ("app.quit", &["<Control>q"]),
        ("window.close", &["<Control>w"]),
    ] {
        assert!(app.accels_for_action(name).len() == shortcuts.len());
        for shortcut in shortcuts {
            assert!(app.actions_for_accel(shortcut).as_slice() == [name]);
        }
    }
    for shortcut in [
        "<Control>c",
        "<Control>x",
        "<Control>v",
        "<Control>a",
        "Escape",
    ] {
        assert!(app.actions_for_accel(shortcut).is_empty());
    }
    assert!(app.accels_for_action("win.copy-document").is_empty());
}

fn check_editor(app: &adw::Application, contents: &str) {
    use envy::services::storage::fake::FakeSettings;

    let window = Window::new(app);
    let enabled = |name| {
        window
            .lookup_action(name)
            .is_some_and(|action| action.is_enabled())
    };
    let activate = |name| {
        window
            .lookup_action(name)
            .expect("window action")
            .activate(None)
    };
    assert!(!enabled("search") && !enabled("add-variable") && !enabled("refresh-workspace"));
    let (storage, session) = open(contents.as_bytes());
    let session = Rc::new(RefCell::new(session));
    window.show_document(Rc::clone(&session));
    window.present();
    let editor = window.imp().editor.borrow().clone().expect("editor");
    drain_until(|| editor.test_first_row().is_some());
    let row = editor.test_first_row().expect("row");
    assert!(row.parent().is_some_and(|item| item.grab_focus()));
    activate("search");
    drain_until(|| editor.search_has_focus());
    assert!(emit_key(&editor, gdk::Key::Escape));
    assert!(!editor.is_searching());
    activate("add-variable");
    cancel_dialog(&window);

    assert!(row.focus_field());
    let entry = row.test_entry();
    let text = entry
        .delegate()
        .and_downcast::<gtk::Text>()
        .expect("entry text");
    text.select_region(0, 4);
    text.emit_by_name::<()>("copy-clipboard", &[]);
    assert!(read_clipboard(&window.clipboard()).as_deref() == SENTINEL.get(..4));

    let draft = format!("{SENTINEL}_draft");
    entry.set_text(&draft);
    let revision = session.borrow().revision();
    activate("search");
    drain_until(|| editor.search_has_focus());
    assert!(emit_key(&editor, gdk::Key::Escape));
    assert!(entry.text() == draft);
    assert!(emit_key(&editor, gdk::Key::Escape));
    assert!(entry.text() == SENTINEL && session.borrow().revision() == revision);

    entry.set_text(&draft);
    activate("add-variable");
    for name in [
        "open",
        "save",
        "save-as",
        "search",
        "add-variable",
        "undo",
        "redo",
        "paste-variables",
    ] {
        assert!(!enabled(name));
    }
    cancel_dialog(&window);
    assert!(entry.text() == draft && session.borrow().revision() == revision);
    drain_until(|| enabled("search") && enabled("add-variable"));
    assert!(row.focus_field());
    assert!(emit_key(&editor, gdk::Key::Escape));
    window.clipboard().set_text(&format!("PASTED={SENTINEL}"));
    activate("paste-variables");
    cancel_dialog(&window);
    assert!(session.borrow().revision() == revision);

    let mut settings = FakeSettings::default();
    settings.capabilities.is_writable = false;
    assert!(
        storage
            .configure(session.borrow().resource(), settings)
            .is_ok()
    );
    assert!(session.borrow_mut().refresh_external().is_ok());
    window.refresh_status();
    assert!(!enabled("search") && !enabled("add-variable"));
    window.destroy();
}

fn cancel_dialog(window: &Window) {
    drain_until(|| window.visible_dialog().is_some());
    let dialog = window.visible_dialog().expect("dialog");
    let started = std::time::Instant::now();
    drain_until(|| started.elapsed() >= Duration::from_millis(500));
    let alert = dialog
        .downcast_ref::<adw::AlertDialog>()
        .expect("alert dialog");
    assert!(alert.close_response() == "cancel");
    respond(&dialog, "cancel");
    drain_until(|| window.visible_dialog().is_none());
}

fn check_sidebar(window: &Window) {
    let (split, list) = {
        let page = window.imp().workspace_page.borrow();
        let page = page.as_ref().expect("Workspace page");
        (page.split.clone(), page.list())
    };
    let group = list.row_at_index(0).expect("project group");
    let file = list.row_at_index(1).expect("project file");
    assert!(group.grab_focus() && file.is_visible());
    assert!(emit_key(&list, gdk::Key::Left));
    assert!(!file.is_visible());
    assert!(emit_key(&list, gdk::Key::Right));
    assert!(file.is_visible());
    assert!(file.grab_focus());
    assert!(emit_key(&list, gdk::Key::Left));
    assert!(GtkWindowExt::focus(window).as_ref() == Some(group.upcast_ref()));

    assert!(WidgetExt::activate(&group));
    assert!(!file.is_visible());
    assert!(WidgetExt::activate(&group));
    assert!(file.is_visible());
    assert!(WidgetExt::activate(&file));
    let search = window.lookup_action("search").expect("search action");
    drain_until(|| search.is_enabled());

    window.set_default_size(360, 480);
    drain_until(|| split.is_collapsed());
    if let Some(view) = split
        .content()
        .and_then(|page| page.ancestor(adw::NavigationView::static_type()))
        .and_downcast::<adw::NavigationView>()
    {
        assert!(!view.is_pop_on_escape());
    }
    split.set_show_content(true);
    let back = window.lookup_action("navigate-back").expect("back action");
    assert!(back.is_enabled());
    back.activate(None);
    assert!(!split.shows_content() && !back.is_enabled());
    assert!(!search.is_enabled());
    assert!(
        window
            .lookup_action("refresh-workspace")
            .is_some_and(|action| action.is_enabled())
    );
}

fn emit_key(widget: &impl IsA<gtk::Widget>, key: gdk::Key) -> bool {
    let keys = widget
        .observe_controllers()
        .iter::<glib::Object>()
        .filter_map(Result::ok)
        .find_map(|controller| controller.downcast::<gtk::EventControllerKey>().ok())
        .expect("key controller");
    keys.emit_by_name::<bool>(
        "key-pressed",
        &[&key.into_glib(), &0u32, &gdk::ModifierType::empty()],
    )
}

/// Exercises the modal gating ENV-T072 adds: an accepted dialog must apply
/// without waiting for its own close animation, and window close and app
/// quit must refuse while a dialog blocks the window.
fn check_shortcut_gating(app: &adw::Application) {
    // The insert runs from the dialog response, while the dialog is still
    // `visible-dialog` during its close animation.
    let window = Window::new(app);
    let (_, session) = open(b"A=1\n");
    let session = Rc::new(RefCell::new(session));
    window.show_document(Rc::clone(&session));
    window.present();
    let enabled = |window: &Window, name: &str| {
        window
            .lookup_action(name)
            .is_some_and(|action| action.is_enabled())
    };
    let activate = |window: &Window, name: &str| {
        window
            .lookup_action(name)
            .expect("window action")
            .activate(None)
    };
    drain_until(|| enabled(&window, "add-variable"));
    activate(&window, "add-variable");
    drain_until(|| window.visible_dialog().is_some());
    let dialog = window.visible_dialog().expect("add variable dialog");
    let alert = dialog
        .downcast_ref::<adw::AlertDialog>()
        .expect("alert dialog");
    // libadwaita 1.5 does not close a dialog answered while it animates in.
    let shown = std::time::Instant::now();
    drain_until(|| shown.elapsed() >= Duration::from_millis(500));
    let key = add_variable::test_widget(&dialog, add_variable::KEY_ENTRY)
        .and_then(|widget| widget.downcast::<gtk::Entry>().ok())
        .expect("key entry");
    let value = add_variable::test_widget(&dialog, add_variable::VALUE_ENTRY)
        .and_then(|widget| widget.downcast::<gtk::Entry>().ok())
        .expect("value entry");
    key.set_text("ADDED");
    value.set_text(SENTINEL);
    assert!(alert.is_response_enabled("add"));
    // A real click closes the dialog with the standard animation; the insert
    // must not wait for `visible-dialog` to clear.
    alert.emit_by_name::<()>("response", &[&"add"]);
    let expected = format!("A=1\nADDED={SENTINEL}\n");
    drain_until(|| {
        session
            .borrow()
            .document()
            .is_some_and(|document| document.serialize() == expected.as_bytes())
    });
    // The insert completed while the dialog was still the window's
    // `visible-dialog`: applying must not wait for the close animation.
    assert!(window.visible_dialog().is_some());
    dialog.force_close();
    drain_until(|| window.visible_dialog().is_none());
    window.destroy();

    // Window close is refused while a dialog owns the window and reaches the
    // unsaved-changes guard once the dialog is gone.
    let window = Window::new(app);
    let (_, mut dirty) = open(b"A=1\n");
    edit(&mut dirty);
    let dirty = Rc::new(RefCell::new(dirty));
    window.show_document(Rc::clone(&dirty));
    window.present();
    drain_until(|| enabled(&window, "add-variable"));
    activate(&window, "add-variable");
    drain_until(|| window.visible_dialog().is_some());
    let dialog = window.visible_dialog().expect("add variable dialog");
    // libadwaita 1.5 does not close a dialog answered while it is still animating in.
    let shown = std::time::Instant::now();
    drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
    // A close request while a dialog is up must not close the window:
    // libadwaita dismisses the dialog and the guard still refuses the window.
    window.close();
    drain_until(|| true);
    assert!(window.is_visible() && !window.is_close_pending());
    if window.visible_dialog().is_some() {
        respond(&dialog, "cancel");
        drain_until(|| window.visible_dialog().is_none());
    }
    // Once no dialog is up, close reaches the unsaved-changes guard.
    window.close();
    drain_until(|| window.is_close_pending() && window.visible_dialog().is_some());
    let shown = std::time::Instant::now();
    drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
    respond(&window.visible_dialog().expect("close prompt"), "cancel");
    drain_until(|| !window.is_close_pending() && window.visible_dialog().is_none());
    assert!(window.is_visible());
    window.destroy();

    // App quit is swallowed while the active window is modal-blocked, and
    // prompts normally once the block is gone.
    let window = Window::new(app);
    let (_, mut dirty) = open(b"A=1\n");
    edit(&mut dirty);
    let dirty = Rc::new(RefCell::new(dirty));
    window.show_document(Rc::clone(&dirty));
    window.present();
    drain_until(|| app.active_window().as_ref() == Some(window.upcast_ref()));
    activate(&window, "add-variable");
    drain_until(|| window.visible_dialog().is_some());
    let dialog = window.visible_dialog().expect("add variable dialog");
    let shown = std::time::Instant::now();
    drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
    gio::prelude::ActionGroupExt::activate_action(app, "quit", None);
    drain_until(|| true);
    assert!(window.is_visible() && !window.is_close_pending());
    respond(&dialog, "cancel");
    drain_until(|| window.visible_dialog().is_none());
    gio::prelude::ActionGroupExt::activate_action(app, "quit", None);
    drain_until(|| window.is_close_pending() && window.visible_dialog().is_some());
    let shown = std::time::Instant::now();
    drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
    respond(&window.visible_dialog().expect("quit prompt"), "cancel");
    drain_until(|| !window.is_close_pending() && window.visible_dialog().is_none());
    assert!(window.is_visible());
    window.destroy();
}

/// The search and add-variable actions follow the active session in the
/// Workspace, including a read-only file reached from the sidebar.
pub(super) fn check_workspace_switch(window: &Window, root: &std::path::Path, contents: &str) {
    use std::os::unix::fs::PermissionsExt;

    let second = root.join(".env.2");
    assert!(std::fs::write(&second, format!("SECOND={SENTINEL}\n")).is_ok());
    assert!(std::fs::set_permissions(&second, std::fs::Permissions::from_mode(0o444)).is_ok());
    let search = window.lookup_action("search").expect("search action");
    let add = window
        .lookup_action("add-variable")
        .expect("add-variable action");
    window
        .lookup_action("refresh-workspace")
        .expect("refresh action")
        .activate(None);
    let list = {
        let page = window.imp().workspace_page.borrow();
        let page = page.as_ref().expect("Workspace page");
        page.list()
    };
    drain_until(|| list.row_at_index(2).is_some_and(|row| row.is_visible()));
    let second_row = list.row_at_index(2).expect("read-only file row");
    assert!(WidgetExt::activate(&second_row));
    let second = format!("SECOND={SENTINEL}\n");
    drain_until(|| {
        window.session().is_some_and(|session| {
            session
                .borrow()
                .document()
                .is_some_and(|document| document.serialize() == second.as_bytes())
        })
    });
    assert!(!search.is_enabled() && !add.is_enabled());
    // Switching back re-enables them for the writable file.
    let first_row = list.row_at_index(1).expect("writable file row");
    assert!(WidgetExt::activate(&first_row));
    drain_until(|| {
        window.session().is_some_and(|session| {
            session
                .borrow()
                .document()
                .is_some_and(|document| document.serialize() == contents.as_bytes())
        })
    });
    assert!(search.is_enabled() && add.is_enabled());
}
