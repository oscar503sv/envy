//! Recycled GTK widgets for the editor's assignment and read-only rows.

use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    rc::Rc,
};

use adw::prelude::*;
use envy::domain::{document::NodeId, redact::Redacted, secrets::is_secret_key};
use gtk::glib;
use gtk::subclass::prelude::*;
use gtk::{CompositeTemplate, TemplateChild};

use super::editor::{AssignmentRow, EditorView, RowKind, RowModel};
use super::multiline_row::{MultilineEditor, can_edit_value, normalize_draft};
use crate::i18n::{gettext, ngettext};

pub(super) struct BoundValue {
    pub(super) id: NodeId,
    pub(super) generation: u64,
    pub(super) confirmed: Redacted<String>,
    pub(super) is_multiline: bool,
    pub(super) is_converting: Cell<bool>,
}

impl BoundValue {
    pub(super) fn is_draft(&self, text: &str) -> bool {
        self.confirmed.expose().as_str() != self.edit_text(text).as_ref()
    }

    pub(super) fn edit_text<'a>(&self, text: &'a str) -> Cow<'a, str> {
        if self.is_multiline {
            normalize_draft(text)
        } else {
            Cow::Borrowed(text)
        }
    }
}

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/io/github/oscar503sv/Envy/ui/assignment_row.ui")]
    pub struct EditorRow {
        pub(super) id: Cell<Option<NodeId>>,
        pub(super) generation: Cell<u64>,
        pub(super) default_hidden: Cell<bool>,
        pub(super) editor: glib::WeakRef<EditorView>,
        pub(super) is_updating_field: Cell<bool>,
        pub(super) is_pressing_button: Cell<bool>,
        pub(super) list_item: glib::WeakRef<gtk::ListItem>,
        pub(super) duplicate_count: Cell<usize>,
        pub(super) value: RefCell<Option<Rc<BoundValue>>>,
        pub(super) multiline: std::cell::OnceCell<MultilineEditor>,
        #[template_child]
        pub(super) content_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub(super) entry_list: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub(super) entry_row: TemplateChild<adw::EntryRow>,
        #[template_child]
        pub(super) text_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub(super) title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) duplicate_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) copy_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub(super) delete_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub(super) reveal_button: TemplateChild<gtk::Button>,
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
            self.entry_row
                .set_input_hints(gtk::InputHints::PRIVATE | gtk::InputHints::NO_SPELLCHECK);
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
                if let Some(row) = weak.upgrade() {
                    if row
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
                    row.sync_draft();
                }
            });

            let row = self.obj();
            // Moving from a value field to its reveal control keeps the draft.
            row.watch_focus(&*row);
            let weak = row.downgrade();
            self.reveal_button.connect_clicked(move |_| {
                if let Some(row) = weak.upgrade() {
                    row.toggle_visibility();
                }
            });
            let multiline = MultilineEditor::new(&row);
            self.content_box.append(multiline.widget());
            let _ = self.multiline.set(multiline);

            row.keep_draft_while_pressing(&self.copy_button);
            row.keep_draft_while_pressing(&self.reveal_button);
            let weak = self.obj().downgrade();
            self.copy_button.connect_clicked(move |button| {
                if let Some(row) = weak.upgrade()
                    && button.is_sensitive()
                    && button.is_visible()
                    && let (Some(editor), Some(id)) = (row.editor(), row.id())
                    && row.imp().generation.get() == editor.generation()
                {
                    editor.copy_value(id);
                }
            });

            let weak = self.obj().downgrade();
            self.delete_button.connect_clicked(move |button| {
                if let Some(row) = weak.upgrade()
                    && button.is_sensitive()
                    && button.is_visible()
                    && let (Some(editor), Some(id)) = (row.editor(), row.id())
                    && row.imp().generation.get() == editor.generation()
                {
                    editor.handle_delete_click(id);
                }
            });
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

    pub(super) fn set_list_item(&self, list_item: &gtk::ListItem) {
        self.imp().list_item.set(Some(list_item));
    }

    pub(super) fn id(&self) -> Option<NodeId> {
        self.imp().id.get()
    }

    pub(super) fn unbind(&self) {
        self.imp().id.set(None);
        self.imp().value.replace(None);
        self.imp().editor.set(None);
        self.imp().duplicate_count.set(0);
        self.imp().duplicate_label.set_visible(false);
        self.imp().duplicate_label.set_text("");
        self.imp().entry_row.set_editable(false);
        self.imp().entry_row.set_show_apply_button(false);
        self.imp().entry_row.set_text("");
        self.imp().entry_row.set_tooltip_text(None);
        self.imp().copy_button.set_visible(false);
        self.imp().delete_button.set_visible(false);
        self.imp().reveal_button.set_visible(false);
        self.set_description(None);
        if let Some(multiline) = self.multiline() {
            multiline.reset();
        }
    }

    pub(crate) fn bind_model(&self, model: &RowModel, editor: &EditorView) {
        self.unbind();
        self.imp().editor.set(Some(editor));
        self.imp().id.set(Some(model.id));
        // The mask reads the count to build the row description, so it must be set first.
        self.imp().duplicate_count.set(model.duplicate_count);
        self.imp().generation.set(editor.generation());
        self.imp()
            .delete_button
            .set_visible(matches!(&model.kind, RowKind::Assignment(_)));
        self.imp()
            .copy_button
            .set_visible(matches!(&model.kind, RowKind::Assignment(row) if row.value.is_some()));
        self.imp()
            .delete_button
            .set_sensitive(!editor.is_read_only());
        match &model.kind {
            RowKind::Assignment(assignment) => {
                self.show_assignment(assignment, editor);
                if let Some((_, text)) = self.draft() {
                    self.set_draft_field(text.expose());
                }
            }
            RowKind::Comment { text } => self.show_text(text.expose(), &gettext("Unmodified")),
            RowKind::Blank => self.show_text(&gettext("Blank line"), &gettext("Unmodified")),
            RowKind::Raw {
                preview,
                line_count,
            } => {
                let status = if *line_count <= 1 {
                    gettext("Syntax not editable")
                } else {
                    ngettext(
                        "Syntax not editable · {count} line",
                        "Syntax not editable · {count} lines",
                        *line_count,
                    )
                    .replace("{count}", &line_count.to_string())
                };
                self.show_text(preview.expose(), &status);
            }
        }
        self.set_duplicate(model.duplicate_count);
    }

    fn set_duplicate(&self, count: usize) {
        let imp = self.imp();
        let label = &*imp.duplicate_label;
        if count < 2 {
            label.set_text("");
            label.set_visible(false);
        } else {
            // Translators: {count} is the number of times the same key is defined.
            label.set_text(&gettext("Duplicate ×{count}").replace("{count}", &count.to_string()));
            label.set_visible(true);
        }
        if !imp.reveal_button.is_visible() {
            self.set_description(row_description(count, false));
        }
    }

    fn set_description(&self, description: Option<String>) {
        if let Some(item) = self.imp().list_item.upgrade() {
            item.set_accessible_description(description.as_deref().unwrap_or_default());
        }
        match description {
            Some(text) => {
                self.update_property(&[gtk::accessible::Property::Description(&text)]);
            }
            None => self.reset_property(gtk::AccessibleProperty::Description),
        }
    }

    fn show_assignment(&self, assignment: &AssignmentRow, editor: &EditorView) {
        let key = assignment.key.expose();
        let default_hidden = is_secret_key(key);
        self.imp().default_hidden.set(default_hidden);
        let is_hidden = self
            .id()
            .is_some_and(|id| editor.is_value_hidden(id, default_hidden));
        let title = if assignment.is_export {
            Cow::Owned(format!("export {key}"))
        } else {
            Cow::Borrowed(key.as_str())
        };
        if assignment.line_count > 1
            && let Some(multiline) = self.multiline()
        {
            self.imp().entry_list.set_visible(false);
            self.imp().text_box.set_visible(false);
            multiline.bind(self, &gtk_safe(&title), assignment, editor, is_hidden);
            self.update_mask(is_hidden);
            return;
        }

        let Some(value) = assignment.value.as_ref() else {
            self.show_text(&format!("{title} ="), &gettext("Value not editable"));
            describe_read_only(&*self.imp().text_box);
            return;
        };

        let entry = &*self.imp().entry_row;
        self.imp().text_box.set_visible(false);
        self.imp().entry_list.set_visible(true);
        let title = gtk_safe(&title);
        entry.set_title(&title);
        entry.set_tooltip_text(Some(&title));
        let is_editable = can_edit_inline(Some(value.expose()), editor.is_read_only());
        entry.set_editable(is_editable);
        self.update_mask(is_hidden);
        entry.set_text(&gtk_safe(value.expose()));
        if is_editable {
            entry
                .upcast_ref::<gtk::Widget>()
                .reset_property(gtk::AccessibleProperty::Description);
            self.bind_value(value);
            entry.set_show_apply_button(true);
        } else {
            describe_read_only(entry.upcast_ref::<gtk::Widget>());
        }
    }

    fn toggle_visibility(&self) {
        let (Some(editor), Some(id)) = (self.editor(), self.id()) else {
            return;
        };
        if !self.imp().reveal_button.is_visible()
            || self.imp().generation.get() != editor.generation()
        {
            return;
        }
        let is_hidden = !editor.is_value_hidden(id, self.imp().default_hidden.get());
        if is_hidden && self.active_multiline().is_some() && self.draft().is_some() {
            editor.edit_toast(&gettext(
                "Apply or discard the edit before hiding the value",
            ));
            return;
        }
        editor.set_value_hidden(id, is_hidden);
        if let Some(multiline) = self.active_multiline() {
            multiline.set_hidden(self, &editor, is_hidden);
        }
        self.update_mask(is_hidden);
    }

    fn update_mask(&self, is_hidden: bool) {
        let imp = self.imp();
        let (icon, label) = if is_hidden {
            ("view-reveal-symbolic", gettext("Show value"))
        } else {
            ("view-conceal-symbolic", gettext("Hide value"))
        };
        imp.reveal_button.set_icon_name(icon);
        imp.reveal_button.set_tooltip_text(Some(&label));
        imp.reveal_button
            .update_property(&[gtk::accessible::Property::Label(&label)]);
        imp.reveal_button.set_visible(true);

        self.set_description(row_description(imp.duplicate_count.get(), is_hidden));
        if imp.text_box.get_visible() {
            let status = if is_hidden {
                gettext("Hidden value")
            } else {
                gettext("Value not editable")
            };
            imp.status_label.set_text(&status);
        }
        if imp.entry_list.get_visible()
            && let Some(text) = imp.entry_row.delegate().and_downcast::<gtk::Text>()
        {
            // The PRIMARY selection is rendered lazily on paste, so a
            // selection made while masked would paste in clear once revealed.
            let cursor = text.position();
            text.select_region(cursor, cursor);
            text.set_visibility(!is_hidden);
            text.set_input_purpose(if is_hidden {
                gtk::InputPurpose::Password
            } else {
                gtk::InputPurpose::FreeForm
            });
            if let Some(description) = row_description(imp.duplicate_count.get(), is_hidden) {
                text.update_property(&[gtk::accessible::Property::Description(&description)]);
            } else {
                text.reset_property(gtk::AccessibleProperty::Description);
            }
        }
    }

    pub(super) fn bind_value(&self, value: &Redacted<String>) {
        if let Some(id) = self.id() {
            let bound = self
                .editor()
                .and_then(|editor| editor.draft(id))
                .map_or_else(
                    || {
                        Rc::new(BoundValue {
                            id,
                            generation: self.imp().generation.get(),
                            confirmed: value.clone(),
                            is_multiline: self.active_multiline().is_some(),
                            is_converting: Cell::new(false),
                        })
                    },
                    |(bound, _)| bound,
                );
            self.imp().value.replace(Some(bound));
        }
    }

    pub(super) fn editor(&self) -> Option<EditorView> {
        self.imp().editor.upgrade()
    }

    pub(super) fn watch_focus(&self, area: &impl IsA<gtk::Widget>) {
        let focus = gtk::EventControllerFocus::new();
        let weak = self.downgrade();
        focus.connect_leave(move |focus| {
            let Some(row) = weak.upgrade() else { return };
            if row
                .editor()
                .and_then(|editor| editor.edit_window())
                .is_some_and(|window| window.is_workspace_visible())
            {
                // GTK emits leave before the new focus reaches the sidebar.
                // A file switch needs the old draft until it can confirm it.
                if let Some((bound, _)) = row.draft() {
                    let row = row.downgrade();
                    let focus = focus.downgrade();
                    glib::idle_add_local_once(move || {
                        if focus.upgrade().is_some_and(|focus| !focus.contains_focus())
                            && let Some(row) = row.upgrade()
                            && row
                                .draft()
                                .is_some_and(|(current, _)| Rc::ptr_eq(&bound, &current))
                        {
                            row.discard_draft_on_blur();
                        }
                    });
                }
            } else if row.imp().is_pressing_button.take() {
                // The list item takes focus when one of the row's own buttons
                // is pressed; give it back so the click acts on the draft.
                let row = row.downgrade();
                glib::idle_add_local_once(move || {
                    if let Some(row) = row.upgrade()
                        && row.draft().is_some()
                    {
                        row.focus_field();
                    }
                });
            } else {
                row.discard_draft_on_blur();
            }
        });
        area.add_controller(focus);
    }

    fn keep_draft_while_pressing(&self, button: &gtk::Button) {
        let press = gtk::GestureClick::new();
        press.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = self.downgrade();
        press.connect_pressed(move |_, _, _, _| {
            let Some(row) = weak.upgrade() else { return };
            row.imp().is_pressing_button.set(true);
            // The focus change, if any, happens while this press is handled.
            let row = row.downgrade();
            glib::idle_add_local_once(move || {
                if let Some(row) = row.upgrade() {
                    row.imp().is_pressing_button.set(false);
                }
            });
        });
        button.add_controller(press);
    }

    fn discard_draft_on_blur(&self) {
        // Switching windows to retrieve a value should preserve the draft.
        if self.is_mapped()
            && self
                .root()
                .and_downcast::<gtk::Window>()
                .is_some_and(|window| window.is_active())
            && let Some(editor) = self.editor()
            && !editor.is_focusing_search()
            && editor.edit_window().is_none_or(|window| {
                !window.is_close_pending()
                    && !window.has_workspace_sidebar_focus()
                    && !window.has_modal_shortcut_block()
            })
            && self.discard_draft()
        {
            editor.edit_toast(&gettext("Edit discarded"));
        }
    }

    pub(super) fn multiline(&self) -> Option<&MultilineEditor> {
        self.imp().multiline.get()
    }

    fn active_multiline(&self) -> Option<&MultilineEditor> {
        self.multiline()
            .filter(|editor| editor.widget().get_visible())
    }

    pub(super) fn focus_field(&self) -> bool {
        self.imp().value.borrow().is_some()
            && self.active_multiline().map_or_else(
                || self.imp().entry_row.grab_focus_without_selecting(),
                MultilineEditor::focus_field,
            )
    }

    pub(super) fn draft(&self) -> Option<(Rc<BoundValue>, Redacted<String>)> {
        let bound = self.imp().value.borrow().clone()?;
        self.editor()?.draft(bound.id)
    }

    pub(super) fn sync_draft(&self) {
        if self.imp().is_updating_field.get() {
            return;
        }
        if let Some(bound) = self.imp().value.borrow().clone()
            && let Some(editor) = self.editor()
        {
            let text = match self.active_multiline() {
                Some(multiline) if multiline.is_expanded() => multiline.text(),
                Some(_) => return,
                None => self.imp().entry_row.text(),
            };
            editor.update_draft(bound, Redacted::new(text.to_string()));
        }
    }

    fn set_draft_field(&self, text: &str) {
        self.imp().is_updating_field.set(true);
        if let Some(multiline) = self.active_multiline() {
            multiline.set_text(text);
        } else {
            self.imp().entry_row.set_text(text);
        }
        self.imp().is_updating_field.set(false);
    }

    pub(super) fn reset_draft_field(&self, bound: &BoundValue) {
        let entry = &self.imp().entry_row;
        if self.active_multiline().is_some() {
            self.set_draft_field(bound.confirmed.expose());
        } else {
            entry.set_show_apply_button(false);
            self.set_draft_field(bound.confirmed.expose());
            entry.set_show_apply_button(true);
        }
    }

    pub(super) fn keep_draft(&self, bound: &BoundValue, text: &str) {
        if self.active_multiline().is_some() {
            return;
        }
        // AdwEntryRow clears its pending indicator before emitting apply.
        let entry = &self.imp().entry_row;
        let position = entry.position();
        self.reset_draft_field(bound);
        self.set_draft_field(text);
        entry.set_position(position);
    }

    pub(super) fn discard_draft(&self) -> bool {
        if let Some((bound, _)) = self.draft()
            && !bound.is_converting.get()
            && let Some(editor) = self.editor()
        {
            editor.clear_draft(&bound);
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
            (gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter, state)
                if state == control && self.active_multiline().is_some() =>
            {
                self.confirm();
                glib::Propagation::Stop
            }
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

    pub(super) fn confirm(&self) -> bool {
        let Some((bound, text)) = self.draft() else {
            return true;
        };
        !bound.is_converting.get()
            && self
                .editor()
                .is_some_and(|editor| editor.confirm_value(&bound, text))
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

    #[cfg(test)]
    pub(super) fn test_duplicate_label(&self) -> &gtk::Label {
        &self.imp().duplicate_label
    }

    #[cfg(test)]
    pub(super) fn test_reveal_button(&self) -> &gtk::Button {
        &self.imp().reveal_button
    }

    /// Stands in for a pointer press on one of the row's buttons.
    #[cfg(test)]
    pub(super) fn test_press_button(&self) {
        self.imp().is_pressing_button.set(true);
    }

    #[cfg(test)]
    pub(super) fn test_copy_button(&self) -> &gtk::Button {
        &self.imp().copy_button
    }

    #[cfg(test)]
    pub(super) fn test_delete_button(&self) -> &gtk::Button {
        &self.imp().delete_button
    }

    fn show_text(&self, title: &str, status: &str) {
        self.imp().entry_list.set_visible(false);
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
    can_edit_value(value, is_read_only) && value.is_some_and(|text| !text.contains('\n'))
}

/// Longer row text is cut: a crafted file with one multi-megabyte line would
/// otherwise stall Pango layout on the main thread.
pub(super) const MAX_ROW_TEXT_CHARS: usize = 2048;

/// GTK takes C strings, so an interior U+0000 (valid UTF-8, kept in Raw nodes
/// by rule C0) panics inside a list factory callback and aborts the process.
pub(super) fn gtk_safe(text: &str) -> Cow<'_, str> {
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

fn row_description(duplicate_count: usize, is_hidden: bool) -> Option<String> {
    let duplicate = (duplicate_count >= 2).then(|| {
        ngettext(
            "Duplicate key, {count} occurrence",
            "Duplicate key, {count} occurrences",
            duplicate_count,
        )
        .replace("{count}", &duplicate_count.to_string())
    });
    let hidden = is_hidden.then(|| gettext("Hidden value"));
    let parts: Vec<String> = duplicate.into_iter().chain(hidden).collect();
    (!parts.is_empty()).then(|| parts.join(". "))
}

pub(super) fn describe_read_only(widget: &impl IsA<gtk::Accessible>) {
    widget.update_property(&[gtk::accessible::Property::Description(&gettext(
        "Value not editable",
    ))]);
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
