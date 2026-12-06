//! Recycled GTK widgets for the editor's assignment and read-only rows.

use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use envy::domain::{document::NodeId, redact::Redacted};
use gtk::glib;
use gtk::subclass::prelude::*;
use gtk::{CompositeTemplate, TemplateChild};

use super::editor::{AssignmentRow, EditorView, RowKind, RowModel};
use crate::i18n::gettext;

pub(super) struct BoundValue {
    pub(super) id: NodeId,
    confirmed: Redacted<String>,
    pub(super) is_converting: Cell<bool>,
}

impl BoundValue {
    fn is_draft(&self, text: &str) -> bool {
        self.confirmed.expose() != text
    }
}

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/io/github/oscar503sv/Envy/ui/assignment_row.ui")]
    pub struct EditorRow {
        pub(super) id: Cell<Option<NodeId>>,
        pub(super) value: RefCell<Option<Rc<BoundValue>>>,
        #[template_child]
        pub(super) entry_row: TemplateChild<adw::EntryRow>,
        #[template_child]
        pub(super) text_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub(super) title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) status_label: TemplateChild<gtk::Label>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for EditorRow {
        const NAME: &'static str = "EnvyEditorRow";
        type Type = super::EditorRow;
        type ParentType = gtk::Box;

        fn class_init(class: &mut Self::Class) {
            class.bind_template();
        }

        fn instance_init(instance: &glib::subclass::InitializingObject<Self>) {
            instance.init_template();
        }
    }

    impl ObjectImpl for EditorRow {
        fn constructed(&self) {
            self.parent_constructed();
            if let Some(delegate) = self.entry_row.delegate() {
                delegate.set_enable_undo(false);
            }

            let weak = self.obj().downgrade();
            self.entry_row.connect_apply(move |_| {
                if let Some(row) = weak.upgrade() {
                    row.confirm();
                }
            });
            let weak = self.obj().downgrade();
            self.entry_row.connect_entry_activated(move |_| {
                if let Some(row) = weak.upgrade() {
                    row.confirm();
                }
            });

            let weak = self.obj().downgrade();
            self.entry_row.connect_changed(move |entry| {
                if let Some(row) = weak.upgrade()
                    && row
                        .imp()
                        .value
                        .borrow()
                        .as_ref()
                        .is_some_and(|bound| !bound.is_draft(entry.text().as_str()))
                    && entry.shows_apply_button()
                {
                    entry.set_show_apply_button(false);
                    entry.set_show_apply_button(true);
                }
            });

            let focus = gtk::EventControllerFocus::new();
            let weak = self.obj().downgrade();
            focus.connect_leave(move |_| {
                // Switching windows (for example, to copy a value from a
                // password manager) does not leave the row; keep the draft.
                if let Some(row) = weak.upgrade()
                    && row
                        .root()
                        .and_downcast::<gtk::Window>()
                        .is_some_and(|window| window.is_active())
                    && row.discard_draft()
                    && let Some(editor) = row.editor()
                {
                    editor.edit_toast(gettext("Edit discarded"));
                }
            });
            self.entry_row.add_controller(focus);
        }
    }
    impl WidgetImpl for EditorRow {}
    impl BoxImpl for EditorRow {}
}

glib::wrapper! {
    pub struct EditorRow(ObjectSubclass<imp::EditorRow>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl EditorRow {
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }

    pub(super) fn id(&self) -> Option<NodeId> {
        self.imp().id.get()
    }

    pub(super) fn unbind(&self) {
        self.imp().id.set(None);
        self.imp().value.replace(None);
        self.imp().entry_row.set_editable(false);
        self.imp().entry_row.set_show_apply_button(false);
        self.imp().entry_row.set_text("");
    }

    pub(crate) fn bind_model(&self, model: &RowModel, is_read_only: bool) {
        self.unbind();
        self.imp().id.set(Some(model.id));
        match &model.kind {
            RowKind::Assignment(assignment) => {
                self.show_assignment(model.id, assignment, is_read_only);
            }
            RowKind::Comment { text } => self.show_text(text.expose(), gettext("Unmodified")),
            RowKind::Blank => self.show_text(gettext("Blank line"), gettext("Unmodified")),
            RowKind::Raw {
                preview,
                line_count,
            } => {
                let status = if *line_count <= 1 {
                    gettext("Syntax not editable").to_owned()
                } else {
                    format!(
                        "{} · {} {}",
                        gettext("Syntax not editable"),
                        line_count,
                        gettext("lines")
                    )
                };
                self.show_text(preview.expose(), &status);
            }
        }
    }

    fn show_assignment(&self, id: NodeId, assignment: &AssignmentRow, is_read_only: bool) {
        let key = assignment.key.expose();
        let title = if assignment.is_export {
            Cow::Owned(format!("export {key}"))
        } else {
            Cow::Borrowed(key.as_str())
        };
        let Some(value) = assignment.value.as_ref() else {
            self.show_text(&format!("{title} ="), gettext("Value not editable"));
            self.describe_read_only(&*self.imp().text_box);
            return;
        };

        let entry = &*self.imp().entry_row;
        self.imp().text_box.set_visible(false);
        entry.set_visible(true);
        entry.set_title(&gtk_safe(&title));
        let is_editable = can_edit_inline(Some(value.expose()), is_read_only);
        entry.set_editable(is_editable);
        entry.set_show_apply_button(false);
        let text = if assignment.line_count > 1 {
            Cow::Owned(format!("{} {}", assignment.line_count, gettext("lines")))
        } else {
            gtk_safe(value.expose())
        };
        entry.set_text(&text);
        if is_editable {
            entry
                .upcast_ref::<gtk::Widget>()
                .reset_property(gtk::AccessibleProperty::Description);
            self.imp().value.replace(Some(Rc::new(BoundValue {
                id,
                confirmed: value.clone(),
                is_converting: Cell::new(false),
            })));
            entry.set_show_apply_button(true);
        } else {
            self.describe_read_only(entry.upcast_ref::<gtk::Widget>());
        }
    }

    fn describe_read_only(&self, widget: &impl IsA<gtk::Accessible>) {
        widget.update_property(&[gtk::accessible::Property::Description(gettext(
            "Value not editable",
        ))]);
    }

    fn editor(&self) -> Option<EditorView> {
        self.ancestor(EditorView::static_type()).and_downcast()
    }

    pub(super) fn focus_field(&self) -> bool {
        self.imp().value.borrow().is_some() && self.imp().entry_row.grab_focus_without_selecting()
    }

    pub(super) fn draft(&self) -> Option<(Rc<BoundValue>, Redacted<glib::GString>)> {
        let bound = self.imp().value.borrow().clone()?;
        let text = self.imp().entry_row.text();
        bound
            .is_draft(text.as_str())
            .then(|| (bound, Redacted::new(text)))
    }

    pub(super) fn clear_draft(&self, bound: &BoundValue) {
        let entry = &self.imp().entry_row;
        entry.set_show_apply_button(false);
        entry.set_text(bound.confirmed.expose());
        entry.set_show_apply_button(true);
    }

    pub(super) fn keep_draft(&self, bound: &BoundValue, text: &str) {
        // AdwEntryRow clears its pending indicator before emitting apply.
        let entry = &self.imp().entry_row;
        let position = entry.position();
        self.clear_draft(bound);
        entry.set_text(text);
        entry.set_position(position);
    }

    pub(super) fn discard_draft(&self) -> bool {
        if let Some((bound, _)) = self.draft()
            && !bound.is_converting.get()
        {
            self.clear_draft(&bound);
            return true;
        }
        false
    }

    pub(super) fn handle_key(
        &self,
        key: gtk::gdk::Key,
        modifiers: gtk::gdk::ModifierType,
    ) -> glib::Propagation {
        let control = gtk::gdk::ModifierType::CONTROL_MASK;
        let shift = gtk::gdk::ModifierType::SHIFT_MASK;
        let modifiers = modifiers & gtk::accelerator_get_default_mod_mask();
        match (key.to_lower(), modifiers) {
            (gtk::gdk::Key::Escape, _) if self.discard_draft() => glib::Propagation::Stop,
            (gtk::gdk::Key::z, state) if state == control && self.discard_draft() => {
                glib::Propagation::Stop
            }
            (gtk::gdk::Key::y, state) if state == control && self.draft().is_some() => {
                glib::Propagation::Stop
            }
            (gtk::gdk::Key::z, state) if state == control | shift && self.draft().is_some() => {
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    }

    fn confirm(&self) {
        if let Some(editor) = self.editor()
            && let Some((bound, text)) = self.draft()
            && !bound.is_converting.get()
        {
            editor.confirm_value(self, &bound, text);
        }
    }

    #[cfg(test)]
    pub(super) fn test_activate(&self, text: &str) {
        let entry = &self.imp().entry_row;
        entry.set_text(text);
        entry.emit_by_name::<()>("entry-activated", &[]);
    }

    #[cfg(test)]
    pub(super) fn test_is_converting(&self) -> bool {
        self.imp()
            .value
            .borrow()
            .as_ref()
            .is_some_and(|bound| bound.is_converting.get())
    }

    #[cfg(test)]
    pub(super) fn test_entry(&self) -> &adw::EntryRow {
        &self.imp().entry_row
    }

    fn show_text(&self, title: &str, status: &str) {
        self.imp().entry_row.set_visible(false);
        self.imp().text_box.set_visible(true);
        self.imp()
            .text_box
            .reset_property(gtk::AccessibleProperty::Description);
        self.imp().title_label.set_text(&gtk_safe(title));
        self.imp().status_label.set_text(status);
    }
}

mod item_imp {
    use super::*;

    #[derive(Default)]
    pub struct RowItem {
        pub(super) model: std::cell::RefCell<Option<RowModel>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for RowItem {
        const NAME: &'static str = "EnvyEditorRowItem";
        type Type = super::RowItem;
        type ParentType = glib::Object;
    }

    impl ObjectImpl for RowItem {}
}

glib::wrapper! {
    pub struct RowItem(ObjectSubclass<item_imp::RowItem>);
}

impl RowItem {
    pub(crate) fn from_model(model: &RowModel) -> Self {
        let item: Self = glib::Object::new();
        *item.imp().model.borrow_mut() = Some(model.clone());
        item
    }

    /// Borrows instead of cloning: binds run on every scroll recycle.
    pub(crate) fn with_model(&self, f: impl FnOnce(&RowModel)) {
        if let Some(model) = self.imp().model.borrow().as_ref() {
            f(model);
        }
    }

    pub(crate) fn id(&self) -> Option<NodeId> {
        self.imp().model.borrow().as_ref().map(|model| model.id)
    }
}

fn can_edit_inline(value: Option<&str>, is_read_only: bool) -> bool {
    !is_read_only
        && value.is_some_and(|text| {
            !text.contains(['\n', '\r']) && matches!(gtk_safe(text), Cow::Borrowed(_))
        })
}

/// Longer row text is cut: a crafted file with one multi-megabyte line would
/// otherwise stall Pango layout on the main thread.
const MAX_ROW_TEXT_CHARS: usize = 2048;

/// GTK takes C strings, so an interior U+0000 (valid UTF-8, kept in Raw nodes
/// by rule C0) panics inside a list factory callback and aborts the process.
fn gtk_safe(text: &str) -> Cow<'_, str> {
    let cut = text
        .char_indices()
        .nth(MAX_ROW_TEXT_CHARS)
        .map(|(index, _)| index);
    let visible = cut.and_then(|index| text.get(..index)).unwrap_or(text);
    if cut.is_none() && !visible.contains('\0') {
        return Cow::Borrowed(text);
    }
    let mut safe = visible.replace('\0', "\u{FFFD}");
    if cut.is_some() {
        safe.push('…');
    }
    Cow::Owned(safe)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use envy::domain::parser::parse;

    use super::super::editor::rows;
    use super::*;

    #[test]
    fn inline_editing_requires_a_short_gtk_safe_single_line_value() {
        const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

        assert!(can_edit_inline(Some(SENTINEL), false));
        assert!(can_edit_inline(Some(""), false));
        assert!(!can_edit_inline(Some(SENTINEL), true));
        assert!(!can_edit_inline(None, false));
        for invalid in ['\n', '\r', '\0'] {
            assert!(!can_edit_inline(
                Some(&format!("{SENTINEL}{invalid}")),
                false
            ));
        }
        assert!(!can_edit_inline(
            Some(&SENTINEL.repeat(MAX_ROW_TEXT_CHARS)),
            false,
        ));
    }

    #[test]
    fn gtk_safe_replaces_interior_nul() {
        assert!(gtk_safe("a\0b") == "a\u{FFFD}b");
        assert!(matches!(gtk_safe("plain"), Cow::Borrowed("plain")));
    }

    #[test]
    fn gtk_safe_truncates_long_text_on_a_char_boundary() {
        let long = "é".repeat(MAX_ROW_TEXT_CHARS + 10);
        let safe = gtk_safe(&long);
        assert!(safe.chars().count() == MAX_ROW_TEXT_CHARS + 1);
        assert!(safe.ends_with('…'));
        let exact = "a".repeat(MAX_ROW_TEXT_CHARS);
        assert!(matches!(gtk_safe(&exact), Cow::Borrowed(_)));
    }

    #[test]
    fn unknown_syntax_fixture_previews_are_gtk_safe() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("unknown-syntax.env");
        let bytes = std::fs::read(path).expect("fixture is readable");
        let document = parse(bytes).expect("fixture is valid UTF-8");

        let mut saw_nul = false;
        for model in rows(&document) {
            let texts: Vec<&str> = match &model.kind {
                RowKind::Raw { preview, .. } => vec![preview.expose()],
                RowKind::Comment { text } => vec![text.expose()],
                RowKind::Assignment(row) => {
                    let mut texts = vec![row.key.expose().as_str()];
                    texts.extend(row.value.as_ref().map(|value| value.expose().as_str()));
                    texts
                }
                RowKind::Blank => Vec::new(),
            };
            for text in texts {
                saw_nul |= text.contains('\0');
                assert!(
                    !gtk_safe(text).contains('\0'),
                    "row text reaches GTK without NUL"
                );
            }
        }
        assert!(saw_nul, "fixture exercises rule C0");
    }
}
