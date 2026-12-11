//! GTK checks for duplicate-key badges and the editor summary (ENV-T066).

use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use adw::subclass::prelude::ObjectSubclassIsExt;
use glib::translate::{IntoGlib, ToGlibPtr};
use gtk::glib;

use super::{Window, tests::drain_until};
use crate::i18n::gettext;
use crate::ui::document_status::tests::open;

pub(super) fn check_duplicate_keys() {
    let window: Window = glib::Object::new();
    window.present();

    let bytes = include_bytes!("../../tests/fixtures/duplicate-keys.env");
    let (_, session) = open(bytes);
    window.show_document(Rc::new(RefCell::new(session)));
    let editor = window.imp().editor.borrow().clone().expect("editor");
    drain_until(|| editor.test_row(4).is_some());

    let badge_text = |count| format!("{} ×{count}", gettext("Duplicate"));
    let description = |count| {
        format!(
            "{}, {count} {}",
            gettext("Duplicate key"),
            gettext("occurrences")
        )
    };

    // Three live A occurrences: every one carries the same count.
    for position in [0u32, 2, 4] {
        let row = editor.test_row(position).expect("duplicate row");
        let badge = row.test_duplicate_label();
        assert!(badge.is_visible());
        assert!(badge.text() == badge_text(3));
        assert!(badge.has_css_class("caption") && badge.has_css_class("warning"));
        check_description(&row, &description(3));
    }
    let unique = editor.test_row(1).expect("unique row");
    assert!(!unique.test_duplicate_label().is_visible());

    let summary = editor.test_duplicate_label();
    assert!(summary.is_visible());
    assert!(summary.text().as_str() == gettext("1 key is defined more than once"));
    assert!(summary.is_focusable());

    // Removing one occurrence leaves two: counts shrink but the key repeats.
    let first = editor
        .test_row(0)
        .and_then(|row| row.id())
        .expect("node id");
    assert!(editor.delete_assignment(first).is_some());
    drain_until(|| {
        [1u32, 3].into_iter().all(|position| {
            editor
                .test_row(position)
                .is_some_and(|row| row.test_duplicate_label().text() == badge_text(2))
        })
    });
    for position in [1u32, 3] {
        let row = editor.test_row(position).expect("remaining duplicate");
        let badge = row.test_duplicate_label();
        assert!(badge.is_visible() && badge.text() == badge_text(2));
        check_description(&row, &description(2));
    }
    assert!(
        !editor
            .test_row(2)
            .expect("comment row")
            .test_duplicate_label()
            .is_visible()
    );
    assert!(editor.test_duplicate_label().is_visible());

    // Removing the second occurrence leaves a single key: badges and summary go.
    let remaining = editor
        .test_row(1)
        .and_then(|row| row.id())
        .expect("node id");
    assert!(editor.delete_assignment(remaining).is_some());
    drain_until(|| !editor.test_duplicate_label().is_visible());
    assert!(!editor.test_duplicate_label().is_visible());
    for position in 0..3 {
        if let Some(row) = editor.test_row(position) {
            assert!(!row.test_duplicate_label().is_visible());
        }
    }

    check_multiline_rows(&window, &badge_text, &description);
    check_hidden_duplicates(&window, &description);
    window.destroy();
}

fn check_multiline_rows(
    window: &Window,
    badge_text: &impl Fn(usize) -> String,
    description: &impl Fn(usize) -> String,
) {
    let source = "MULTI=\"one\ntwo\"\nMULTI=2\n";
    let (_, session) = open(source.as_bytes());
    window.show_document(Rc::new(RefCell::new(session)));
    let editor = window.imp().editor.borrow().clone().expect("editor");
    drain_until(|| editor.test_row(1).is_some());

    let multiline = editor.test_row(0).expect("multiline row");
    assert!(
        multiline
            .multiline()
            .is_some_and(|editor| editor.widget().is_visible())
    );
    let badge = multiline.test_duplicate_label();
    assert!(badge.is_visible() && badge.text() == badge_text(2));
    check_description(&multiline, &description(2));
    let summary = editor.test_duplicate_label();
    assert!(summary.is_visible());
    assert!(summary.text().as_str() == gettext("1 key is defined more than once"));
}

fn check_hidden_duplicates(window: &Window, description: &impl Fn(usize) -> String) {
    let (_, session) = open(b"API_TOKEN=one\nAPI_TOKEN=two\n");
    window.show_document(Rc::new(RefCell::new(session)));
    let editor = window.imp().editor.borrow().clone().expect("editor");
    drain_until(|| editor.test_row(1).is_some());

    // A masked duplicate must announce both facts, not only the duplicate.
    let row = editor.test_row(0).expect("hidden duplicate row");
    let combined = format!("{}. {}", description(2), gettext("Hidden value"));
    check_description(&row, &combined);
    row.test_reveal_button().emit_clicked();
    check_description(&row, &description(2));
}

fn check_description(widget: &impl IsA<gtk::Accessible>, expected: &str) {
    let expected = glib::GString::from(expected);
    #[allow(
        unsafe_code,
        reason = "GTK exposes the accessibility test query as varargs"
    )]
    // SAFETY: Description takes a single NUL-terminated string. GTK returns
    // NULL on a match or an owned GLib string on a mismatch.
    let matches = unsafe {
        let mismatch = gtk::ffi::gtk_test_accessible_check_property(
            widget.as_ref().to_glib_none().0,
            gtk::AccessibleProperty::Description.into_glib(),
            expected.as_ptr(),
        );
        let matches = mismatch.is_null();
        glib::ffi::g_free(mismatch.cast());
        matches
    };
    assert!(matches, "accessible description mismatch");
}
