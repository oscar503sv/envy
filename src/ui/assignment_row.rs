//! Recycled GTK widgets for the editor's assignment and read-only rows.

use std::borrow::Cow;

use adw::prelude::*;
use envy::domain::document::NodeId;
use gtk::glib;
use gtk::subclass::prelude::*;
use gtk::{CompositeTemplate, TemplateChild};

use super::editor::{AssignmentRow, RowKind, RowModel};
use crate::i18n::gettext;

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/io/github/oscar503sv/Envy/ui/assignment_row.ui")]
    pub struct EditorRow {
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

    impl ObjectImpl for EditorRow {}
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

    pub(crate) fn bind_model(&self, model: &RowModel) {
        match &model.kind {
            RowKind::Assignment(assignment) => self.show_assignment(assignment),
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

    fn show_assignment(&self, assignment: &AssignmentRow) {
        let Some(value) = assignment.value.as_ref() else {
            self.show_text(
                &format!("{} =", assignment.key.expose()),
                gettext("Value not editable"),
            );
            return;
        };

        self.imp().text_box.set_visible(false);
        self.imp().entry_row.set_visible(true);
        self.imp()
            .entry_row
            .set_title(&gtk_safe(assignment.key.expose()));
        self.imp().entry_row.set_editable(false);
        let text = if assignment.line_count > 1 {
            format!("{} {}", assignment.line_count, gettext("lines"))
        } else {
            value.expose().clone()
        };
        self.imp().entry_row.set_text(&gtk_safe(&text));
    }

    fn show_text(&self, title: &str, status: &str) {
        self.imp().entry_row.set_visible(false);
        self.imp().text_box.set_visible(true);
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
