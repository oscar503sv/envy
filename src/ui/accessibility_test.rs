use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use glib::subclass::prelude::ObjectSubclassIsExt;
use gtk::glib;

use super::{
    Window,
    a11y_test_support::{check_description, has_text_property},
    example_comparison_test,
    tests::{drain_until, read_clipboard},
    workspace_narrow_test::{self, find_widget},
    workspace_sidebar_test,
};
use crate::{
    i18n::gettext,
    test_support::SENTINEL,
    ui::{add_variable, document_status::tests::open},
};

pub(crate) fn check_accessibility() {
    check_quick_edit();
    check_announcements_are_safe();
    workspace_sidebar_test::check_workspace_sidebar();
    workspace_narrow_test::check_workspace_narrow();
    example_comparison_test::check_example_comparison();
}

fn check_announcements_are_safe() {
    // Under the test AT context GTK would call a NULL announce vfunc and
    // crash, so Window::announce_status must detect it and skip; under a
    // real AT-SPI context the announcement is delivered. Either way the
    // mapped window has to survive the announcements used by save flows.
    let window: Window = glib::Object::new();
    window.present();
    drain_until(|| window.is_mapped());
    window.announce_status(
        &gettext("Saved"),
        gtk::AccessibleAnnouncementPriority::Medium,
    );
    window.announce_status(
        &gettext("The file changed on disk"),
        gtk::AccessibleAnnouncementPriority::High,
    );
    drain_until(|| window.is_mapped());
    window.destroy();
}

fn check_quick_edit() {
    let window: Window = glib::Object::new();
    window.present();
    drain_until(|| window.is_mapped());
    check_icon_buttons(&window);

    let source = format!("PASSWORD={SENTINEL}\nPASSWORD={SENTINEL}\n");
    let (storage, session) = open(source.as_bytes());
    let session = Rc::new(RefCell::new(session));
    window.show_document(Rc::clone(&session));
    let editor = window.imp().editor.borrow().clone().expect("editor");
    drain_until(|| editor.test_row(1).is_some_and(|row| row.is_mapped()));
    check_icon_buttons(&window);

    let row = || editor.test_first_row().expect("editable row");
    let first = row();
    check_description(&first, "Duplicate key, 2 occurrences. Hidden value");
    let field = first
        .test_entry()
        .delegate()
        .and_downcast::<gtk::Text>()
        .expect("value field");
    check_description(&field, "Duplicate key, 2 occurrences. Hidden value");
    check_description(
        &first.parent().expect("row container"),
        "Duplicate key, 2 occurrences. Hidden value",
    );
    assert!(!field.is_visible());
    assert!(first.focus_field());
    tab_to(&window, first.test_reveal_button());
    assert!(WidgetExt::activate(first.test_reveal_button()));
    drain_until(|| field.is_visible());
    assert!(WidgetExt::activate(first.test_reveal_button()));
    drain_until(|| !field.is_visible());

    tab_to(&window, first.test_copy_button());
    window.clipboard().set_text("");
    assert!(WidgetExt::activate(first.test_copy_button()));
    drain_until(|| read_clipboard(&window.clipboard()).as_deref() == Some(SENTINEL));

    assert!(first.focus_field());
    let value = format!("{SENTINEL}_edited");
    first.test_entry().set_text(&value);
    check_icon_buttons(&window);
    field.emit_by_name::<()>("activate", &[]);
    let edited = format!("PASSWORD={value}\nPASSWORD={SENTINEL}\n");
    let contents_match = |expected: &str| {
        session
            .borrow()
            .document()
            .is_some_and(|doc| doc.serialize() == expected.as_bytes())
    };
    drain_until(|| contents_match(&edited));

    let first = row();
    assert!(first.focus_field());
    tab_to(&window, first.test_delete_button());
    assert!(WidgetExt::activate(first.test_delete_button()));
    let remaining = format!("PASSWORD={SENTINEL}\n");
    drain_until(|| contents_match(&remaining));
    assert!(window.visible_dialog().is_none());

    let run_action = |action| assert!(WidgetExt::activate_action(&window, action, None).is_ok());
    run_action("win.undo");
    drain_until(|| contents_match(&edited));
    run_action("win.save");
    drain_until(|| !session.borrow().is_dirty() && storage.replace_calls() == 1);
    run_action("win.search");
    drain_until(|| editor.search_has_focus());
    check_icon_buttons(&window);
    editor.test_set_search("ABSENT");
    drain_until(|| editor.test_first_row().is_none());
    let close_search = find_widget::<gtk::Button>(&window, |button| {
        button.is_mapped() && button.tooltip_text().as_deref() == Some(&gettext("Close search"))
    })
    .expect("search close button");
    tab_to(&window, &close_search);
    assert!(WidgetExt::activate(&close_search));
    drain_until(|| editor.test_first_row().is_some());

    run_action("win.add-variable");
    check_add_variable(&window);
    drain_until(|| contents_match(&format!("{edited}FEATURE={SENTINEL}\n")));
    window.destroy();
}

fn check_add_variable(window: &Window) {
    drain_until(|| {
        window
            .visible_dialog()
            .is_some_and(|dialog| dialog.is_mapped())
    });
    let dialog = window.visible_dialog().expect("add dialog");
    let entry = |name| {
        add_variable::test_widget(&dialog, name)
            .and_downcast::<gtk::Entry>()
            .expect("add dialog field")
    };
    let key = entry(add_variable::KEY_ENTRY);
    let value = entry(add_variable::VALUE_ENTRY);
    let has_focus = |entry: &gtk::Entry| {
        dialog.focus().is_some_and(|focus| {
            focus == *entry.upcast_ref::<gtk::Widget>() || focus.is_ancestor(entry)
        })
    };
    let shown = std::time::Instant::now();
    drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
    assert!(has_focus(&key));
    key.set_text("FEATURE");
    assert!(dialog.child_focus(gtk::DirectionType::TabForward));
    assert!(has_focus(&value));
    value.set_text(SENTINEL);
    let add = find_widget::<gtk::Button>(&dialog, |button| {
        button.label().as_deref() == Some(&gettext("Add"))
    })
    .expect("add response");
    assert!((0..4).any(|_| {
        dialog.child_focus(gtk::DirectionType::TabForward);
        dialog
            .focus()
            .is_some_and(|focus| focus == *add.upcast_ref::<gtk::Widget>())
    }));
    assert!(WidgetExt::activate(&add));
    drain_until(|| window.visible_dialog().is_none());
}

fn tab_to(window: &Window, button: &gtk::Button) {
    let target = button.upcast_ref::<gtk::Widget>();
    drain_until(|| {
        window.emit_move_focus(gtk::DirectionType::TabForward);
        GtkWindowExt::focus(window)
            .is_some_and(|focus| &focus == target || focus.is_ancestor(target))
    });
}

pub(super) fn check_icon_buttons(root: &impl IsA<gtk::Widget>) {
    let widget = root.as_ref();
    if !widget.is_mapped() {
        return;
    }
    let icon = widget
        .downcast_ref::<gtk::Button>()
        .and_then(|button| button.icon_name())
        .or_else(|| {
            widget
                .downcast_ref::<gtk::MenuButton>()
                .and_then(gtk::MenuButton::icon_name)
        });
    if let Some(icon) = icon.filter(|icon| !icon.is_empty()) {
        let ancestor_types: Vec<_> = std::iter::successors(widget.parent(), WidgetExt::parent)
            .map(|ancestor| ancestor.type_().name())
            .collect();
        // GTK/libadwaita own these controls. Their tooltips can provide a
        // fallback name without setting the GTK Label property explicitly.
        let is_entry_apply =
            icon == "adw-entry-apply-symbolic" && ancestor_types.contains(&"AdwEntryRow");
        let is_toolkit_control = ancestor_types.iter().any(|name| {
            matches!(
                *name,
                "GtkWindowControls" | "AdwWindowControls" | "AdwToastWidget"
            )
        });
        if !is_toolkit_control && !is_entry_apply {
            assert!(
                gtk::test_accessible_has_property(widget, gtk::AccessibleProperty::Label)
                    && !has_text_property(widget, gtk::AccessibleProperty::Label, ""),
                "missing accessible label on icon button {icon} within {ancestor_types:?}"
            );
        }
        // libadwaita 1.5 ships its toast close button without a tooltip.
        assert!(
            is_toolkit_control
                || widget
                    .tooltip_text()
                    .is_some_and(|tooltip| !tooltip.trim().is_empty()),
            "missing tooltip on icon button {icon} within {ancestor_types:?}"
        );
    }
    let mut child = widget.first_child();
    while let Some(widget) = child {
        check_icon_buttons(&widget);
        child = widget.next_sibling();
    }
}
