use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use adw::prelude::*;
use adw::subclass::prelude::ObjectSubclassIsExt;
use envy::services::storage::DocumentStorage;
use gtk::{gio, glib};

use super::{
    Window,
    project_temp_dir::TempDir,
    tests::{drain_until, open_quick_edit, quick_edit_app, read_clipboard, respond},
};
use crate::{test_support::SENTINEL, ui::document_status::tests::open};

fn respond_after_animation(dialog: &adw::Dialog, response: &str) {
    let shown = Instant::now();
    drain_until(|| shown.elapsed() >= Duration::from_millis(500));
    respond(dialog, response);
}

pub(super) fn check_recycled_drafts() {
    const LAST_ROW: u32 = 601;
    let mut source = String::from("FIRST=baseline\nNOTE=\"first\nsecond\"\n");
    for index in 1..LAST_ROW {
        source.push_str(&format!("ROW_{index}=baseline\n"));
    }

    let window: Window = glib::Object::new();
    let (storage, session) = open(source.as_bytes());
    let session = Rc::new(RefCell::new(session));
    window.show_document(Rc::clone(&session));
    window.present();
    let editor = window.imp().editor.borrow().clone().expect("editor");
    drain_until(|| {
        editor
            .test_first_row()
            .is_some_and(|row| row.is_mapped() && row.height() > 0)
    });

    // Remove focus so GtkListView can recycle the list item.
    gtk::prelude::RootExt::set_focus(&window, None::<&gtk::Widget>);
    let first = editor.test_first_row().expect("first row");
    first.test_entry().set_text(SENTINEL);
    let note = editor.test_row(1).expect("multiline row");
    let multiline = note.multiline().expect("multiline editor");
    let note_draft = format!("{SENTINEL}\r\nsecond");
    multiline.test_toggle().set_active(true);
    multiline.set_text(&note_draft);
    editor.test_scroll_to(LAST_ROW);
    drain_until(|| {
        editor.test_first_row().is_none()
            && editor.test_row(1).is_none()
            && editor.test_row(LAST_ROW).is_some()
    });
    assert!(window.has_open_draft() && !session.borrow().is_dirty());

    window.close();
    drain_until(|| window.visible_dialog().is_some());
    let dialog = window.visible_dialog().expect("close prompt");
    assert!(
        dialog
            .downcast_ref::<adw::AlertDialog>()
            .is_some_and(|alert| alert.heading().as_deref() == Some("Save changes?"))
    );
    respond_after_animation(&dialog, "cancel");
    drain_until(|| !window.is_close_pending());

    editor.test_scroll_to(0);
    drain_until(|| editor.test_first_row().is_some());
    let row = editor.test_first_row().expect("rebound row");
    assert!(row.test_entry().text() == SENTINEL);
    let note = editor.test_row(1).expect("rebound multiline row");
    let multiline = note.multiline().expect("multiline editor");
    assert!(multiline.text() == note_draft && multiline.test_apply().is_sensitive());
    note.test_copy_button().emit_clicked();
    assert!(read_clipboard(&window.clipboard()).as_deref() == Some(note_draft.as_str()));
    editor.test_scroll_to(LAST_ROW);
    drain_until(|| editor.test_first_row().is_none());

    let save = window.lookup_action("save").expect("save action");
    assert!(save.is_enabled());
    save.activate(None);
    drain_until(|| storage.replace_calls() == 1 && !window.is_save_active());
    let snapshot = storage
        .read(session.borrow().resource())
        .expect("saved snapshot");
    assert!(
        snapshot
            .bytes
            .expose()
            .starts_with(format!("FIRST={SENTINEL}\nNOTE=\"{SENTINEL}\nsecond\"\n").as_bytes())
    );
    assert!(!window.has_open_draft());

    editor.test_scroll_to(0);
    drain_until(|| editor.test_first_row().is_some());
    let row = editor.test_first_row().expect("first row");
    let draft = format!(" {SENTINEL}");
    row.test_entry().set_text(&draft);
    editor.test_scroll_to(LAST_ROW);
    drain_until(|| editor.test_first_row().is_none());
    save.activate(None);
    drain_until(|| window.visible_dialog().is_some());
    let dialog = window.visible_dialog().expect("conversion prompt");
    respond_after_animation(&dialog, "cancel");
    assert!(window.has_open_draft() && storage.replace_calls() == 1);
    drain_until(|| window.visible_dialog().is_none());
    save.activate(None);
    drain_until(|| window.visible_dialog().is_some());
    let dialog = window.visible_dialog().expect("conversion prompt");
    respond_after_animation(&dialog, "convert");
    drain_until(|| !window.has_open_draft());
    assert!(
        session
            .borrow()
            .document()
            .expect("document")
            .serialize()
            .starts_with(format!("FIRST=\" {SENTINEL}\"\n").as_bytes())
    );
    window.destroy();
}

pub(super) fn check_history_and_copy() {
    let source = format!("FIRST=\"{SENTINEL}\"\nSECOND={SENTINEL}\n");
    let window: Window = glib::Object::new();
    let (_, session) = open(source.as_bytes());
    let session = Rc::new(RefCell::new(session));
    window.show_document(Rc::clone(&session));
    window.present();
    let editor = window.imp().editor.borrow().clone().expect("editor");
    drain_until(|| editor.test_row(1).is_some());
    let first = editor.test_first_row().expect("first assignment");
    let second = editor.test_row(1).expect("second assignment");
    assert!(second.focus_field());
    second.test_activate(&format!("{SENTINEL}-changed"));

    let copy = first.test_copy_button();
    let clipboard = window.clipboard();
    copy.emit_clicked();
    assert!(read_clipboard(&clipboard).as_deref() == Some(SENTINEL));
    let draft = format!("{SENTINEL}-draft");
    first.test_entry().set_text(&draft);
    copy.emit_clicked();
    assert!(read_clipboard(&clipboard).as_deref() == Some(draft.as_str()));
    assert!(window.has_open_draft());

    // Undo and redo keep a draft whose value they do not touch.
    let revision = session.borrow().revision();
    let undo = window.lookup_action("undo").expect("undo action");
    let redo = window.lookup_action("redo").expect("redo action");
    undo.activate(None);
    assert!(window.has_open_draft());
    assert!(session.borrow().revision() == revision + 1);
    let document = || session.borrow().document().expect("document").serialize();
    assert!(document() == source.as_bytes());
    redo.activate(None);
    let changed = format!("FIRST=\"{SENTINEL}\"\nSECOND={SENTINEL}-changed\n");
    assert!(document() == changed.as_bytes());
    drain_until(|| editor.test_first_row().is_some());
    let first = editor.test_first_row().expect("first assignment");
    assert!(window.has_open_draft() && first.test_entry().text() == draft);

    // A draft typed over a value that undo changes is discarded.
    // Without focus, Ctrl+Z is not taken by a field's own draft.
    gtk::prelude::RootExt::set_focus(&window, None::<&gtk::Widget>);
    let second = editor.test_row(1).expect("second assignment");
    second.test_entry().set_text(&format!("{SENTINEL}-stale"));
    undo.activate(None);
    assert!(document() == source.as_bytes());
    drain_until(|| editor.test_row(1).is_some());
    let second = editor.test_row(1).expect("second assignment");
    assert!(second.test_entry().text() == SENTINEL);
    assert!(window.has_open_draft());
    assert!(
        editor
            .test_first_row()
            .expect("first assignment")
            .test_entry()
            .text()
            == draft
    );
    window.destroy();
}

/// A real click on the copy button first moves focus to the list item that
/// hosts the row; the draft must survive that and be the copied text.
pub(super) fn check_copy_click_keeps_draft() {
    let source = format!("FIRST={SENTINEL}\nSECOND={SENTINEL}\n");
    let window: Window = glib::Object::new();
    let (_, session) = open(source.as_bytes());
    let session = Rc::new(RefCell::new(session));
    window.show_document(Rc::clone(&session));
    window.present();
    let editor = window.imp().editor.borrow().clone().expect("editor");
    drain_until(|| editor.test_row(1).is_some() && window.is_active());
    let first = editor.test_first_row().expect("first assignment");
    assert!(first.focus_field());
    let draft = format!("{SENTINEL}-draft");
    first.test_entry().set_text(&draft);
    let host = first.parent().expect("list item");

    first.test_press_button();
    host.grab_focus();
    let field_has_focus = || {
        gtk::prelude::GtkWindowExt::focus(&window).is_some_and(|focus| {
            focus == *first.test_entry().upcast_ref::<gtk::Widget>()
                || focus.is_ancestor(first.test_entry())
        })
    };
    assert!(!field_has_focus());
    drain_until(field_has_focus);
    assert!(window.has_open_draft() && first.test_entry().text() == draft);
    first.test_copy_button().emit_clicked();
    assert!(read_clipboard(&window.clipboard()).as_deref() == Some(draft.as_str()));

    // Without a press on the row's own buttons, leaving the field discards.
    host.grab_focus();
    drain_until(|| !window.has_open_draft());
    assert!(first.test_entry().text() == SENTINEL);
    window.destroy();
}

pub(super) fn check_replaced_symlink_notice() {
    use std::{fs, os::unix::fs::symlink};

    let temp = TempDir::new();
    let target = temp.path("target.env");
    let next_link = temp.path("next.env");
    let first_link = temp.path("first.env");
    assert!(fs::write(&target, format!("VALUE={SENTINEL}\n")).is_ok());
    assert!(symlink(&target, &next_link).is_ok());
    assert!(symlink(&next_link, &first_link).is_ok());
    let app = quick_edit_app(
        &temp.path("projects.toml"),
        "io.github.oscar503sv.Envy.TestNoticeReplacement",
    );
    let notice = open_quick_edit(&app, &first_link);
    let registry = notice.registry().expect("registry");
    let workspace = notice.workspace().expect("workspace");

    let choose = |path: &std::path::Path| {
        glib::MainContext::default().block_on(notice.open_chosen_target(
            &app,
            &registry,
            &workspace,
            &gio::File::for_path(path),
        ));
    };
    choose(&first_link);
    assert!(!notice.is_destroyed() && app.windows().len() == 1);
    choose(&next_link);
    assert!(notice.is_destroyed() && app.windows().len() == 1);
    let replacement = app
        .active_window()
        .and_downcast::<Window>()
        .expect("new notice");
    assert!(replacement.session().is_none() && replacement.notice_resource().is_some());
    replacement.destroy();
}
