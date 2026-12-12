//! GTK checks for the `.env.example` comparison panel (ENV-T065).
//!
//! Runs inside the single GTK-initialising test in `window.rs`; this module
//! never calls `gtk::init` or `adw::init` on its own.

use std::{
    cell::RefCell,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use adw::prelude::*;
use envy::{
    domain::{edit::ConversionPolicy, history::EditRequest, redact::Redacted},
    infrastructure::gio_storage::GioStorage,
    services::{document_service::DocumentSession, storage::ResourceRef},
};
use gtk::{gio, glib};

use super::{
    Window,
    example_comparison::{Availability, isolated_key, test_folder_contains_current_file},
    project_temp_dir::TempDir,
    tests::{drain_until, respond},
};
use crate::{i18n::gettext, test_support::SENTINEL};

pub(crate) fn check_example_comparison() {
    // The narrow-width probe measures real window geometry, which needs a
    // window manager; CI runs headless, so it stays opt-in.
    let probes = std::env::var_os("ENVY_QA_PROBES").is_some();
    let temp = TempDir::new();
    let folder = temp.path("project");
    assert!(fs::create_dir(&folder).is_ok());
    let current_path = folder.join(".env");
    let example_path = folder.join(".env.example");
    let original = String::from("# keep\nSHARED=one\nONLY=two\n");
    assert!(fs::write(&current_path, original.as_bytes()).is_ok());
    let example = format!("SHARED={SENTINEL}\nMISSING={SENTINEL}\nDUP=one\nDUP=two\n");
    assert!(fs::write(&example_path, example.as_bytes()).is_ok());

    let window: Window = glib::Object::new();
    window.present();
    let session = open_session(&current_path);
    window.show_document(Rc::clone(&session));
    drain_until(|| window.session().is_some());
    assert!(window.test_comparison_available(Some(&session.borrow())));
    let action = window
        .lookup_action("compare-example")
        .expect("comparison action");
    drain_until(|| action.is_enabled());
    action.activate(None);

    drain_until(|| window.test_comparison_dialog().is_some());
    drain_until(|| window.test_comparison_availability() == Some(Availability::Ready));
    let dialog = window.test_comparison_dialog().expect("comparison dialog");
    assert!(dialog.title() == gettext("Compare with .env.example"));
    super::accessibility_test::check_icon_buttons(&dialog);

    let text = window.test_comparison_text().join("\n");
    assert!(
        !text.contains(SENTINEL),
        "example values must never reach the panel"
    );
    assert!(text.contains(&isolated_key("MISSING")));
    assert!(text.contains(&isolated_key("SHARED")));
    assert!(text.contains(&gettext("Missing")));
    assert!(text.contains(&gettext("Only in current file")));
    assert!(text.contains(&gettext("In both")));

    let (missing, only, both) = window.test_comparison_sections();
    assert!(missing == ["MISSING", "DUP"]);
    assert!(only == ["ONLY"]);
    assert!(both == ["SHARED"]);

    // Keys are wrapped in FSI/PDI so bidi reordering cannot leave them, and
    // spoofing characters inside a key are neutralized, never interpreted.
    assert!(isolated_key("PLAIN") == "\u{2068}PLAIN\u{2069}");
    let isolated = isolated_key("A\u{202E}B");
    assert!(isolated.starts_with('\u{2068}') && isolated.ends_with('\u{2069}'));
    assert!(!isolated.contains('\u{202E}') && isolated.contains('\u{FFFD}'));
    assert!(!isolated.contains('<'));

    // A missing key asks for confirmation; the answer inserts an empty value
    // through the normal pipeline as one undoable edit.
    let row = find_row(&dialog, "MISSING").expect("missing key row");
    assert!(row.is_activatable());
    assert!(row.is_focusable());
    assert!(row.grab_focus() && WidgetExt::activate(&row));
    drain_until(|| window.test_confirmation_dialog().is_some());
    let alert = window.test_confirmation_dialog().expect("confirmation");
    super::accessibility_test::check_icon_buttons(&alert);
    assert!(alert.default_response().as_deref() == Some("add"));
    assert!(alert.close_response() == "cancel");
    let shown = Instant::now();
    drain_until(|| shown.elapsed() > Duration::from_millis(500));
    respond(alert.upcast_ref::<adw::Dialog>(), "add");
    drain_until(|| window.visible_dialog().as_ref() == Some(&dialog));

    drain_until(|| {
        session
            .borrow()
            .document()
            .is_some_and(|document| contains(&document.serialize(), b"MISSING="))
    });
    let expected = format!("{original}MISSING=\n");
    let inserted = session.borrow().document().expect("document").serialize();
    assert!(inserted == expected.as_bytes());
    assert!(!contains(&inserted, SENTINEL.as_bytes()));
    assert!(session.borrow().is_dirty());
    drain_until(|| {
        let (missing, _, both) = window.test_comparison_sections();
        !missing.iter().any(|key| key == "MISSING") && both.iter().any(|key| key == "MISSING")
    });

    session.borrow_mut().undo().expect("undo insertion");
    window.refresh_status();
    let restored = session.borrow().document().expect("document").serialize();
    assert!(restored == original.as_bytes());
    drain_until(|| {
        let (missing, _, _) = window.test_comparison_sections();
        missing.iter().any(|key| key == "MISSING")
    });

    // Redo restores the insertion and the panel follows it back to "In both".
    session.borrow_mut().redo().expect("redo insertion");
    window.refresh_status();
    drain_until(|| {
        session
            .borrow()
            .document()
            .is_some_and(|document| contains(&document.serialize(), b"MISSING="))
    });
    drain_until(|| {
        let (_, _, both) = window.test_comparison_sections();
        both.iter().any(|key| key == "MISSING")
    });
    session.borrow_mut().undo().expect("undo insertion again");
    window.refresh_status();
    drain_until(|| {
        let (missing, _, _) = window.test_comparison_sections();
        missing.iter().any(|key| key == "MISSING")
    });

    check_cancel_never_touches_the_document(&window, &session, &dialog, &original);
    check_double_activation_needs_each_confirmation(&window, &session, &original);
    drain_until(|| window.visible_dialog().as_ref() == Some(&dialog));

    let changed = format!("REFRESHED={SENTINEL}\n");
    assert!(fs::write(&example_path, changed.as_bytes()).is_ok());
    window.reload_visible_example();
    drain_until(|| window.test_comparison_sections().0 == ["REFRESHED"]);
    assert!(window.test_comparison_dialog().as_ref() == Some(&dialog));
    assert!(!window.test_comparison_text().join("\n").contains(SENTINEL));

    close_comparison(&window);

    check_missing_example(&temp, &window);
    check_symlink_example(&temp, &window);
    check_example_as_current(&window, &example_path);
    check_folder_match(&temp, &current_path, &folder);
    check_capped_rows_and_stale_confirmation(&temp, &window);
    check_read_only_document(&window);
    check_protected_document(&window);
    check_conflicted_document_still_compares(&window);
    check_reopen_reloads_a_changed_example(&window);
    check_switch_closes_the_panel(&window);

    window.destroy();
    if probes {
        check_narrow_window_fits_the_panel();
    }
}

fn check_capped_rows_and_stale_confirmation(temp: &TempDir, window: &Window) {
    let folder = temp.path("many-keys");
    assert!(fs::create_dir(&folder).is_ok());
    let path = folder.join(".env");
    assert!(fs::write(&path, b"A=1\n").is_ok());
    let example: String = (0..600)
        .map(|index| format!("K{index}={SENTINEL}\n"))
        .collect();
    assert!(fs::write(folder.join(".env.example"), example.as_bytes()).is_ok());
    let session = open_session(&path);
    window.show_document(Rc::clone(&session));
    window.refresh_status();
    let action = window
        .lookup_action("compare-example")
        .expect("comparison action");
    drain_until(|| action.is_enabled());
    action.activate(None);
    drain_until(|| window.test_comparison_availability() == Some(Availability::Ready));
    let dialog = window.test_comparison_dialog().expect("comparison dialog");
    let text = window.test_comparison_text().join("\n");
    assert!(text.contains(&gettext("{count} more keys are not shown.").replace("{count}", "100")));
    assert!(find_row(&dialog, "K499").is_some());
    assert!(find_row(&dialog, "K500").is_none());

    // A confirmation answered after the document changed must not insert.
    let row = find_row(&dialog, "K0").expect("missing key row");
    adw::prelude::ActionRowExt::activate(&row);
    drain_until(|| window.test_confirmation_dialog().is_some());
    let alert = window.test_confirmation_dialog().expect("confirmation");
    let shown = Instant::now();
    drain_until(|| shown.elapsed() > Duration::from_millis(500));
    let edit = session.borrow_mut().apply(EditRequest::InsertAssignment {
        key: Redacted::new("OTHER"),
        value: Redacted::new(""),
        policy: ConversionPolicy::ConvertToDouble,
    });
    assert!(matches!(edit, Ok(Some(_))));
    window.refresh_status();
    respond(alert.upcast_ref::<adw::Dialog>(), "add");
    let answered = Instant::now();
    drain_until(|| answered.elapsed() > Duration::from_millis(500));
    let document = session.borrow().document().expect("document").serialize();
    assert!(document.as_slice() == b"A=1\nOTHER=\n");

    close_comparison(window);
}

fn check_missing_example(temp: &TempDir, window: &Window) {
    let folder = temp.path("missing-example");
    assert!(fs::create_dir(&folder).is_ok());
    let path = folder.join(".env");
    assert!(fs::write(&path, b"A=1\n").is_ok());
    let session = open_session(&path);
    window.show_document(Rc::clone(&session));
    window.refresh_status();
    let action = window
        .lookup_action("compare-example")
        .expect("comparison action");
    drain_until(|| action.is_enabled());
    action.activate(None);

    drain_until(|| window.test_comparison_dialog().is_some());
    let shown = Instant::now();
    drain_until(|| window.test_comparison_availability() == Some(Availability::Missing));
    let text = window.test_comparison_text().join("\n");
    assert!(text.contains(&gettext("There is no .env.example file in this folder.")));

    // A chosen folder without a file of the current name is not the same
    // folder, so the panel explains instead of comparing.
    let wrong = temp.path("wrong-folder");
    assert!(fs::create_dir(&wrong).is_ok());
    window.test_apply_example_folder(&gio::File::for_path(&wrong));
    drain_until(|| {
        window.test_comparison_availability() == Some(Availability::PortalFolderMismatch)
    });
    let text = window.test_comparison_text().join("\n");
    assert!(text.contains(&gettext(
        "The chosen folder does not contain this file. Choose the folder that contains it."
    )));

    drain_until(|| shown.elapsed() > Duration::from_millis(500));
    close_comparison(window);
}

fn check_symlink_example(temp: &TempDir, window: &Window) {
    let folder = temp.path("symlink-example");
    assert!(fs::create_dir(&folder).is_ok());
    let path = folder.join(".env");
    assert!(fs::write(&path, b"A=1\n").is_ok());
    let target = temp.path("example-target");
    assert!(fs::write(&target, b"A=1\nB=2\n").is_ok());
    assert!(symlink(&target, folder.join(".env.example")).is_ok());

    let session = open_session(&path);
    window.show_document(Rc::clone(&session));
    window.refresh_status();
    let action = window
        .lookup_action("compare-example")
        .expect("comparison action");
    drain_until(|| action.is_enabled());
    action.activate(None);

    drain_until(|| window.test_comparison_dialog().is_some());
    let shown = Instant::now();
    drain_until(|| {
        window.test_comparison_availability()
            == Some(Availability::Unreadable(
                envy::services::example_comparison::ExampleError::Symlink,
            ))
    });
    let text = window.test_comparison_text().join("\n");
    assert!(text.contains(&gettext(
        "The .env.example file is a symbolic link, so it is not read."
    )));
    drain_until(|| shown.elapsed() > Duration::from_millis(500));
    close_comparison(window);
}

fn check_example_as_current(window: &Window, example_path: &Path) {
    let session = open_session(example_path);
    window.show_document(Rc::clone(&session));
    window.refresh_status();
    assert!(!window.test_comparison_available(Some(&session.borrow())));
    let action = window
        .lookup_action("compare-example")
        .expect("comparison action");
    assert!(!action.is_enabled());
}

fn check_folder_match(temp: &TempDir, current_path: &Path, folder: &Path) {
    let current = gio::File::for_path(current_path);
    assert!(test_folder_contains_current_file(
        &current,
        &gio::File::for_path(folder)
    ));

    let other = temp.path("other-folder");
    assert!(fs::create_dir(&other).is_ok());
    assert!(!test_folder_contains_current_file(
        &current,
        &gio::File::for_path(&other)
    ));
    // A file with the current name but a symlink does not count as the folder.
    let link_folder = temp.path("link-folder");
    assert!(fs::create_dir(&link_folder).is_ok());
    assert!(symlink(current_path, link_folder.join(".env")).is_ok());
    assert!(!test_folder_contains_current_file(
        &current,
        &gio::File::for_path(&link_folder)
    ));
}

fn check_cancel_never_touches_the_document(
    window: &Window,
    session: &Rc<RefCell<DocumentSession>>,
    dialog: &adw::Dialog,
    original: &str,
) {
    let row = find_row(dialog, "MISSING").expect("missing key row");
    adw::prelude::ActionRowExt::activate(&row);
    drain_until(|| window.test_confirmation_dialog().is_some());
    let alert = window.test_confirmation_dialog().expect("confirmation");
    // The heading names the key; values from either file never reach it.
    let heading = alert
        .heading()
        .map(|text| text.to_string())
        .unwrap_or_default();
    assert!(heading.contains(&isolated_key("MISSING")));
    assert!(!heading.contains(SENTINEL));
    let body = alert.body().to_string();
    assert!(!body.contains(SENTINEL));
    let shown = Instant::now();
    drain_until(|| shown.elapsed() > Duration::from_millis(500));
    respond(alert.upcast_ref::<adw::Dialog>(), "cancel");
    let bytes = session.borrow().document().expect("document").serialize();
    assert!(bytes == original.as_bytes());
    assert!(!session.borrow().is_dirty());
}

fn check_double_activation_needs_each_confirmation(
    window: &Window,
    session: &Rc<RefCell<DocumentSession>>,
    original: &str,
) {
    let dialog = window.test_comparison_dialog().expect("comparison dialog");
    let row = find_row(&dialog, "MISSING").expect("missing key row");
    adw::prelude::ActionRowExt::activate(&row);
    drain_until(|| window.test_confirmation_dialog().is_some());
    let first = window
        .test_confirmation_dialog()
        .expect("first confirmation");
    let shown = Instant::now();
    drain_until(|| shown.elapsed() > Duration::from_millis(500));
    // A second activation while the question is open must not stack another.
    adw::prelude::ActionRowExt::activate(&row);
    let again = Instant::now();
    drain_until(|| again.elapsed() > Duration::from_millis(200));
    assert!(
        window
            .test_confirmation_dialog()
            .is_some_and(|alert| alert == first)
    );
    respond(first.upcast_ref::<adw::Dialog>(), "add");
    drain_until(|| {
        session
            .borrow()
            .document()
            .is_some_and(|document| count(&document.serialize(), b"MISSING=") == 1)
    });
    let answered = Instant::now();
    drain_until(|| answered.elapsed() > Duration::from_millis(500));
    assert!(
        session
            .borrow()
            .document()
            .is_some_and(|document| count(&document.serialize(), b"MISSING=") == 1)
    );
    session.borrow_mut().undo().expect("undo insertion");
    window.refresh_status();
    let bytes = session.borrow().document().expect("document").serialize();
    assert!(bytes == original.as_bytes());
}

fn check_read_only_document(window: &Window) {
    let temp = TempDir::new();
    let folder = temp.path("read-only-project");
    assert!(fs::create_dir(&folder).is_ok());
    let path = folder.join(".env");
    assert!(fs::write(&path, b"A=1\n").is_ok());
    let example = format!("A={SENTINEL}\nB={SENTINEL}\n");
    assert!(fs::write(folder.join(".env.example"), example.as_bytes()).is_ok());
    assert!(fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).is_ok());
    let session = open_session(&path);
    assert!(session.borrow().is_read_only());
    window.show_document(Rc::clone(&session));
    window.refresh_status();
    let action = window
        .lookup_action("compare-example")
        .expect("comparison action");
    drain_until(|| action.is_enabled());
    action.activate(None);
    drain_until(|| window.test_comparison_dialog().is_some());
    drain_until(|| window.test_comparison_availability() == Some(Availability::Ready));
    let dialog = window.test_comparison_dialog().expect("comparison dialog");
    let row = find_row(&dialog, "B").expect("missing key row");
    assert!(!row.is_activatable());
    adw::prelude::ActionRowExt::activate(&row);
    let shown = Instant::now();
    drain_until(|| shown.elapsed() > Duration::from_millis(300));
    assert!(window.test_confirmation_dialog().is_none());
    let bytes = session.borrow().document().expect("document").serialize();
    assert!(bytes == b"A=1\n");
    let text = window.test_comparison_text().join("\n");
    assert!(!text.contains(SENTINEL));
    close_comparison(window);
}

fn check_protected_document(window: &Window) {
    let temp = TempDir::new();
    let folder = temp.path("protected-project");
    assert!(fs::create_dir(&folder).is_ok());
    let path = folder.join(".env");
    assert!(fs::write(&path, b"KEY=\xff\n").is_ok());
    assert!(fs::write(folder.join(".env.example"), b"KEY=1\nB=2\n").is_ok());
    let session = open_session(&path);
    assert!(session.borrow().is_protected());
    window.show_document(Rc::clone(&session));
    window.refresh_status();
    let action = window
        .lookup_action("compare-example")
        .expect("comparison action");
    drain_until(|| action.is_enabled());
    action.activate(None);
    drain_until(|| window.test_comparison_dialog().is_some());
    drain_until(|| window.test_comparison_availability() == Some(Availability::Ready));
    let dialog = window.test_comparison_dialog().expect("comparison dialog");
    let text = window.test_comparison_text().join("\n");
    assert!(text.contains(&gettext("This file cannot be compared.")));
    assert!(find_row(&dialog, "B").is_none());
    close_comparison(window);
}

fn check_conflicted_document_still_compares(window: &Window) {
    let temp = TempDir::new();
    let folder = temp.path("conflicted-project");
    assert!(fs::create_dir(&folder).is_ok());
    let path = folder.join(".env");
    assert!(fs::write(&path, b"A=1\n").is_ok());
    assert!(fs::write(folder.join(".env.example"), b"A=1\nB=2\n").is_ok());
    let session = open_session(&path);
    // A local edit plus an external change puts the session in conflict.
    session
        .borrow_mut()
        .apply(EditRequest::InsertAssignment {
            key: Redacted::new("LOCAL"),
            value: Redacted::new(""),
            policy: ConversionPolicy::ConvertToDouble,
        })
        .expect("local edit");
    assert!(fs::write(&path, b"A=changed\n").is_ok());
    session
        .borrow_mut()
        .refresh_external()
        .expect("observe disk");
    assert!(session.borrow().is_conflicted());
    window.show_document(Rc::clone(&session));
    window.refresh_status();
    let action = window
        .lookup_action("compare-example")
        .expect("comparison action");
    drain_until(|| action.is_enabled());
    action.activate(None);
    drain_until(|| window.test_comparison_dialog().is_some());
    drain_until(|| window.test_comparison_availability() == Some(Availability::Ready));
    let dialog = window.test_comparison_dialog().expect("comparison dialog");
    let row = find_row(&dialog, "B").expect("missing key row");
    assert!(row.is_activatable());
    adw::prelude::ActionRowExt::activate(&row);
    drain_until(|| window.test_confirmation_dialog().is_some());
    let alert = window.test_confirmation_dialog().expect("confirmation");
    let shown = Instant::now();
    drain_until(|| shown.elapsed() > Duration::from_millis(500));
    respond(alert.upcast_ref::<adw::Dialog>(), "add");
    drain_until(|| {
        session
            .borrow()
            .document()
            .is_some_and(|document| contains(&document.serialize(), b"B="))
    });
    close_comparison(window);
}

fn check_reopen_reloads_a_changed_example(window: &Window) {
    let temp = TempDir::new();
    let folder = temp.path("changed-example");
    assert!(fs::create_dir(&folder).is_ok());
    let path = folder.join(".env");
    assert!(fs::write(&path, b"A=1\n").is_ok());
    assert!(fs::write(folder.join(".env.example"), b"A=1\n").is_ok());
    let session = open_session(&path);
    window.show_document(Rc::clone(&session));
    window.refresh_status();
    let action = window
        .lookup_action("compare-example")
        .expect("comparison action");
    drain_until(|| action.is_enabled());
    action.activate(None);
    drain_until(|| window.test_comparison_dialog().is_some());
    drain_until(|| window.test_comparison_availability() == Some(Availability::Ready));
    let (missing, _, _) = window.test_comparison_sections();
    assert!(missing.is_empty());
    close_comparison(window);
    // The example gained a key on disk; a reopened panel must see it.
    assert!(fs::write(folder.join(".env.example"), b"A=1\nNEW=1\n").is_ok());
    drain_until(|| action.is_enabled());
    action.activate(None);
    drain_until(|| window.test_comparison_dialog().is_some());
    drain_until(|| window.test_comparison_availability() == Some(Availability::Ready));
    let (missing, _, _) = window.test_comparison_sections();
    assert!(missing == ["NEW"]);
    close_comparison(window);
}

fn check_switch_closes_the_panel(window: &Window) {
    let temp = TempDir::new();
    let folder = temp.path("switch-project");
    assert!(fs::create_dir(&folder).is_ok());
    let first = folder.join(".env");
    assert!(fs::write(&first, b"A=1\n").is_ok());
    assert!(fs::write(folder.join(".env.example"), b"A=1\nB=2\n").is_ok());
    let second = folder.join(".env.local");
    assert!(fs::write(&second, b"A=1\n").is_ok());
    let session = open_session(&first);
    window.show_document(Rc::clone(&session));
    window.refresh_status();
    let action = window
        .lookup_action("compare-example")
        .expect("comparison action");
    drain_until(|| action.is_enabled());
    action.activate(None);
    drain_until(|| window.test_comparison_dialog().is_some());
    drain_until(|| window.test_comparison_availability() == Some(Availability::Ready));
    // libadwaita 1.5 never finishes closing a dialog that is still animating in.
    let shown = Instant::now();
    drain_until(|| shown.elapsed() > Duration::from_millis(500));
    // Opening another document closes the panel: it belongs to its document.
    let other = open_session(&second);
    window.show_document(Rc::clone(&other));
    window.refresh_status();
    drain_until(|| window.test_comparison_dialog().is_none());
}

fn check_narrow_window_fits_the_panel() {
    let temp = TempDir::new();
    let folder = temp.path("narrow-project");
    assert!(fs::create_dir(&folder).is_ok());
    let path = folder.join(".env");
    assert!(fs::write(&path, b"A=1\n").is_ok());
    assert!(fs::write(folder.join(".env.example"), b"A=1\nB=2\n").is_ok());
    let narrow: Window = glib::Object::new();
    narrow.set_default_size(360, 294);
    narrow.present();
    drain_until(|| narrow.is_visible());
    let session = open_session(&path);
    narrow.show_document(Rc::clone(&session));
    narrow.refresh_status();
    let action = narrow
        .lookup_action("compare-example")
        .expect("comparison action");
    drain_until(|| action.is_enabled());
    action.activate(None);
    drain_until(|| narrow.test_comparison_dialog().is_some());
    drain_until(|| narrow.test_comparison_availability() == Some(Availability::Ready));
    let dialog = narrow.test_comparison_dialog().expect("comparison dialog");
    let shown = Instant::now();
    drain_until(|| shown.elapsed() > Duration::from_millis(500));
    // A 360 px window must fit the panel without horizontal scrolling.
    assert!(dialog.width() <= 360, "panel must fit the narrow window");
    narrow.destroy();
}

fn count(haystack: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() {
        return 0;
    }
    haystack
        .windows(needle.len())
        .filter(|part| *part == needle)
        .count()
}

fn open_session(path: &Path) -> Rc<RefCell<DocumentSession>> {
    let resource = ResourceRef::from_uri(gio::File::for_path(path).uri());
    let session = DocumentSession::open(Arc::new(GioStorage), resource).expect("open document");
    Rc::new(RefCell::new(session))
}

fn close_comparison(window: &Window) {
    let Some(dialog) = window.test_comparison_dialog() else {
        return;
    };
    let shown = Instant::now();
    drain_until(|| shown.elapsed() > Duration::from_millis(500));
    dialog.close();
    drain_until(|| window.test_comparison_dialog().is_none());
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|part| part == needle)
}

pub(super) fn find_row(root: &impl IsA<gtk::Widget>, key: &str) -> Option<adw::ActionRow> {
    fn find(root: &gtk::Widget, key: &str) -> Option<adw::ActionRow> {
        if let Some(row) = root.downcast_ref::<adw::ActionRow>()
            && row.title().contains(key)
        {
            return Some(row.clone());
        }
        let mut child = root.first_child();
        while let Some(widget) = child {
            if let Some(found) = find(&widget, key) {
                return Some(found);
            }
            child = widget.next_sibling();
        }
        None
    }
    find(root.as_ref(), key)
}
