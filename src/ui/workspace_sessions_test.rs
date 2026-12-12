use std::{fs, os::unix::fs::symlink};

use adw::prelude::*;
use envy::{
    domain::project::{Catalog, Project},
    infrastructure::project_store::TomlProjectStore,
    services::project_store::ProjectStore,
};
use glib::subclass::prelude::ObjectSubclassIsExt;

use super::{
    Arc, Rc, Window, gettext, gio, glib, project_temp_dir,
    tests::{drain_until, respond},
};
use crate::{test_support::SENTINEL, ui::document_status::tests::edit};

#[allow(
    clippy::expect_used,
    reason = "UI fixture setup uses fixed failure messages"
)]
pub(super) fn check_workspace_sessions() {
    let temp = project_temp_dir::TempDir::new();
    let root = temp.path(SENTINEL);
    assert!(fs::create_dir(&root).is_ok());
    let a = root.join(".env.alpha");
    let b = root.join(format!(".env.beta\u{200b}<{SENTINEL}>"));
    let c = temp.path(".env.quick");
    let initial = format!("FEATURE={SENTINEL}_old\n");
    for path in [&a, &b, &c] {
        assert!(fs::write(path, initial.as_bytes()).is_ok());
    }
    assert!(fs::hard_link(&c, root.join(".env.quick")).is_ok());
    let alias = temp.path("alias");
    assert!(symlink(&root, &alias).is_ok());

    let store = Arc::new(TomlProjectStore::with_path(
        temp.path("config/projects.toml"),
    ));
    let root_uri = gio::File::for_path(&root).uri();
    let catalog = Catalog::with_projects(vec![Project::new("project", "Project", root_uri)]);
    assert!(store.save(&catalog).is_ok());
    let app = crate::application::new_with_project_store(store);
    app.set_application_id(Some("io.github.oscar503sv.Envy.WorkspaceSessionsTest"));
    app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
    assert!(app.register(gio::Cancellable::NONE).is_ok());
    app.activate();
    let window = app
        .active_window()
        .and_downcast::<Window>()
        .expect("Workspace window");
    drain_until(|| window.is_workspace_visible());
    let list = window
        .imp()
        .workspace_page
        .borrow()
        .as_ref()
        .expect("Workspace page")
        .list();

    let a_title = "\u{2068}.env.alpha\u{2069}";
    let b_title = format!("\u{2068}.env.beta\u{fffd}<{SENTINEL}>\u{2069}");
    let c_title = "\u{2068}.env.quick\u{2069}";
    let row = |title: &str| {
        (0..)
            .map_while(|index| list.row_at_index(index))
            .filter_map(|row| row.downcast::<adw::ActionRow>().ok())
            .find(|row| row.title() == title)
            .expect("file row")
    };
    let is_modified = |title: &str| row(title).subtitle().as_deref() == Some(&gettext("Modified"));
    let select = |title: &str| {
        let row = row(title);
        assert!(row.grab_focus());
        assert!(WidgetExt::activate(&row));
    };
    let session_uri = |file: &std::path::Path| gio::File::for_path(file).uri();
    let select_document = |title: &str, file: &std::path::Path| {
        select(title);
        drain_until(|| {
            window
                .session()
                .is_some_and(|session| session.borrow().resource().uri() == session_uri(file))
        });
        window.session().expect("selected document")
    };

    app.open(&[gio::File::for_path(&c)], "");
    drain_until(|| app.windows().len() == 2);
    let quick = app
        .windows()
        .into_iter()
        .filter_map(|item| item.downcast::<Window>().ok())
        .find(|item| item != &window)
        .expect("Quick Edit window");
    let quick_session = quick.session().expect("Quick Edit session");
    edit(&mut quick_session.borrow_mut());
    quick.refresh_status();
    assert!(is_modified(c_title));

    window.present();
    let a_session = select_document(a_title, &a);
    let editor = window
        .imp()
        .editor
        .borrow()
        .clone()
        .expect("Workspace editor");
    drain_until(|| editor.test_first_row().is_some());
    let assignment = editor.test_first_row().expect("editable row");
    assert!(assignment.focus_field());
    assignment.test_entry().set_text(SENTINEL);
    assert!(window.has_open_draft() && !a_session.borrow().is_dirty());
    let b_session = select_document(&b_title, &b);
    edit(&mut b_session.borrow_mut());
    window.refresh_status();
    assert!(is_modified(a_title) && is_modified(&b_title) && is_modified(c_title));

    let reopened = select_document(a_title, &a);
    assert!(Rc::ptr_eq(&a_session, &reopened));
    assert!(a_session.borrow().can_undo());
    assert!(window.imp().editor.borrow().as_ref() == Some(&editor));
    let confirmed = format!("FEATURE={SENTINEL}\n");
    assert!(
        a_session
            .borrow()
            .document()
            .is_some_and(|document| document.serialize() == confirmed.as_bytes())
    );

    let status_page = || {
        window
            .workspace_content()
            .and_then(|content| content.visible_child())
            .and_downcast::<adw::StatusPage>()
    };
    select(c_title);
    drain_until(|| {
        status_page().is_some_and(|page| page.title() == gettext("Open in Another Window"))
    });
    assert!(window.session().is_none() && window.open_documents().len() == 2);
    assert!(
        app.windows().len() == 2
            && quick
                .session()
                .is_some_and(|session| Rc::ptr_eq(&quick_session, &session))
    );
    let button = status_page()
        .and_then(|page| page.child())
        .and_downcast::<gtk::Button>()
        .expect("Show Window button");
    assert!(button.label().as_deref() == Some(&gettext("Show Window")));
    button.emit_clicked();
    drain_until(|| app.active_window().as_ref() == Some(quick.upcast_ref()));

    select_document(&b_title, &b);
    let external = format!("FEATURE={SENTINEL}_disk\n");
    assert!(fs::write(&a, external.as_bytes()).is_ok());
    drain_until(|| a_session.borrow().is_conflicted());
    assert!(!window.banner().is_revealed());

    app.open(&[gio::File::for_path(alias.join(".env.alpha"))], "");
    // Activation is up to the window manager, which may refuse focus on a desktop.
    drain_until(|| {
        window
            .session()
            .is_some_and(|session| Rc::ptr_eq(&a_session, &session))
    });
    assert!(app.windows().len() == 2 && window.banner().is_revealed());
    assert!(list.selected_row().as_ref() == Some(row(a_title).upcast_ref()));

    let close_dialog = || {
        drain_until(|| window.visible_dialog().is_some());
        // libadwaita 1.5 ignores force_close while the dialog is still animating in.
        let shown = std::time::Instant::now();
        drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
        window
            .visible_dialog()
            .and_downcast::<adw::AlertDialog>()
            .expect("Workspace close dialog")
    };
    let check_prompt = |dialog: &adw::AlertDialog| {
        assert!(dialog.body() == gettext("2 files have unsaved changes."));
        assert!(dialog.response_label("save") == gettext("Save All"));
        assert!(dialog.response_label("discard") == gettext("Discard All"));
        let names = dialog
            .extra_child()
            .and_downcast::<gtk::ScrolledWindow>()
            .and_then(|scrolled| scrolled.child())
            .and_downcast::<gtk::Viewport>()
            .and_then(|viewport| viewport.child())
            .and_downcast::<gtk::Label>()
            .expect("unsaved file list");
        assert!(names.text() == format!("{a_title}\n{b_title}"));
    };
    window.close();
    let dialog = close_dialog();
    check_prompt(&dialog);
    respond(dialog.upcast_ref(), "cancel");
    drain_until(|| !window.is_close_pending() && window.visible_dialog().is_none());
    assert!(a_session.borrow().is_dirty() && b_session.borrow().is_dirty());

    // A conflicted file stops Save All before the next file is touched.
    window.close();
    respond(close_dialog().upcast_ref(), "save");
    drain_until(|| !window.is_close_pending() && window.visible_dialog().is_none());
    assert!(window.is_visible() && window.banner().is_revealed());
    assert!(fs::read(&b).is_ok_and(|bytes| bytes == initial.as_bytes()));
    assert!(b_session.borrow().is_dirty());

    quick.destroy();
    drain_until(|| app.windows().len() == 1 && !is_modified(c_title));
    gio::prelude::ActionGroupExt::activate_action(&app, "quit", None);
    let dialog = close_dialog();
    check_prompt(&dialog);
    respond(dialog.upcast_ref(), "cancel");
    drain_until(|| !window.is_close_pending() && window.visible_dialog().is_none());
    assert!(window.is_visible());

    window.test_request_external_action("discard");
    drain_until(|| !a_session.borrow().is_dirty() && !a_session.borrow().is_conflicted());
    edit(&mut a_session.borrow_mut());
    window.refresh_status();
    let contents =
        |session: &Rc<std::cell::RefCell<envy::services::document_service::DocumentSession>>| {
            session
                .borrow()
                .document()
                .expect("editable document")
                .serialize()
        };
    let a_saved = contents(&a_session);
    let b_saved = contents(&b_session);
    let registry = window.registry().expect("Workspace registry");
    window.close();
    respond(close_dialog().upcast_ref(), "save");
    drain_until(|| !window.is_visible());
    assert!(fs::read(&a).is_ok_and(|bytes| bytes == a_saved));
    assert!(fs::read(&b).is_ok_and(|bytes| bytes == b_saved));
    for session in [&a_session, &b_session] {
        let key = Window::session_key(&session.borrow());
        assert!(registry.borrow().lookup(&key).is_none());
    }

    app.activate();
    let window = app
        .active_window()
        .and_downcast::<Window>()
        .expect("reopened Workspace");
    drain_until(|| window.is_workspace_visible());
    let original = gio::File::for_path(&b);
    window.open_workspace_file(&original.uri());
    drain_until(|| window.session().is_some());
    let session = window.session().expect("reopened document");
    let old_key = Window::session_key(&session.borrow());
    let registry = window.registry().expect("Workspace registry");
    let copy = root.join(".env.copy");
    let copy_file = gio::File::for_path(&copy);
    let resource = crate::cli::resource_for(&copy_file).expect("local destination");
    window.imp().is_choosing_destination.set(true);
    assert!(
        glib::MainContext::default().block_on(window.save_selected_destination(
            &session,
            registry.clone(),
            resource,
        ))
    );
    window.imp().is_choosing_destination.set(false);
    window.refresh_status();
    window.resume_pending_observation();
    assert!(registry.borrow().lookup(&old_key).is_none());
    let copy_key = Window::session_key(&session.borrow());
    assert!(registry.borrow().lookup(&copy_key).is_some());
    window.open_workspace_file(&original.uri());
    drain_until(|| {
        window
            .session()
            .is_some_and(|document| !Rc::ptr_eq(&session, &document))
    });
    assert!(registry.borrow().lookup(&copy_key).is_none());
    app.open(&[copy_file], "");
    drain_until(|| app.windows().len() == 2);
    let quick = app
        .windows()
        .into_iter()
        .filter_map(|item| item.downcast::<Window>().ok())
        .find(|item| item != &window)
        .expect("new Quick Edit window");
    let reopened = quick.session().expect("reopened copy");
    assert!(!Rc::ptr_eq(&session, &reopened));
    assert!(contents(&reopened) == b_saved);
    quick.destroy();
    drain_until(|| registry.borrow().lookup(&copy_key).is_none());

    let original = window.session().expect("selected original");
    edit(&mut original.borrow_mut());
    window.refresh_status();
    window.close();
    drain_until(|| window.visible_dialog().is_some());
    let shown = std::time::Instant::now();
    drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
    let dialog = window
        .visible_dialog()
        .and_downcast::<adw::AlertDialog>()
        .expect("discard dialog");
    assert!(dialog.body() == gettext("1 file has unsaved changes."));
    respond(dialog.upcast_ref(), "discard");
    drain_until(|| !window.is_visible() && window.visible_dialog().is_none());
    assert!(fs::read(&copy).is_ok_and(|bytes| bytes == b_saved));
}
