//! Quick Edit editor page: one recycled row per document node.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use adw::prelude::{AdwApplicationWindowExt, AdwDialogExt};
use envy::domain::{
    codec::decode,
    compare::duplicate_occurrence_counts,
    document::{EnvDocument, EnvNode, NodeId, NodeKind},
    error::NodeKindTag,
    redact::Redacted,
    syntax::AssignmentSyntax,
};
use envy::services::{
    document_service::{DocumentSession, SessionError},
    storage::StorageError,
};
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{CompositeTemplate, TemplateChild};

use super::assignment_row::{BoundValue, EditorRow, RowItem};
use super::document_status::DocumentStatus;
use super::key_search::{KeyQuery, match_summary};
use crate::i18n::{gettext, ngettext};

/// The decoded content of one assignment row.
///
/// Derived Debug is safe because the key and value are wrapped in `Redacted`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AssignmentRow {
    pub(crate) key: Redacted<String>,
    pub(crate) value: Option<Redacted<String>>,
    pub(crate) line_count: usize,
    pub(crate) is_export: bool,
}

/// A row's type, mirroring the document node kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RowKind {
    Assignment(AssignmentRow),
    Comment {
        text: Redacted<String>,
    },
    Blank,
    /// Only the first line is kept: an unclosed quote turns the rest of the
    /// file into one Raw node, and every bind would otherwise touch megabytes.
    Raw {
        preview: Redacted<String>,
        line_count: usize,
    },
}

impl RowKind {
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "row kinds are compared in the row-model tests")
    )]
    pub(crate) fn tag(&self) -> NodeKindTag {
        match self {
            Self::Assignment(_) => NodeKindTag::Assignment,
            Self::Comment { .. } => NodeKindTag::Comment,
            Self::Blank => NodeKindTag::Blank,
            Self::Raw { .. } => NodeKindTag::Raw,
        }
    }
}

/// One visible editor row. `id` always matches the source node id.
///
/// Derived Debug is safe because every user-supplied string is redacted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RowModel {
    pub(crate) id: NodeId,
    pub(crate) kind: RowKind,
    /// Live occurrences of this row's key, or 0 when the key is unique.
    pub(crate) duplicate_count: usize,
}

impl RowModel {
    pub(crate) fn is_assignment(&self) -> bool {
        matches!(self.kind, RowKind::Assignment(_))
    }
}

/// Builds the row models for every live node, in document order.
pub(crate) fn rows(document: &EnvDocument) -> Vec<RowModel> {
    let duplicates = duplicate_occurrence_counts(document);
    document
        .nodes()
        .iter()
        .filter(|node| !node.is_removed())
        .map(|node| RowModel {
            id: node.id(),
            kind: row_kind(document, node),
            duplicate_count: duplicates.get(&node.id()).copied().unwrap_or(0),
        })
        .collect()
}

/// Counts the live assignments shown to the user.
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "the counter is verified by the row-model tests")
)]
pub(crate) fn variable_count(document: &EnvDocument) -> usize {
    document
        .nodes()
        .iter()
        .filter(|node| !node.is_removed() && matches!(node.kind(), NodeKind::Assignment(_)))
        .count()
}

/// Counts the distinct keys that appear more than once across `row_models`.
/// Counting once here keeps the summary independent of row recycling.
fn duplicate_key_count(row_models: &[RowModel]) -> usize {
    row_models
        .iter()
        .filter(|row| row.duplicate_count >= 2)
        .filter_map(|row| match &row.kind {
            RowKind::Assignment(assignment) => Some(assignment.key.expose().as_str()),
            _ => None,
        })
        .collect::<HashSet<_>>()
        .len()
}

fn row_kind(document: &EnvDocument, node: &EnvNode) -> RowKind {
    match node.kind() {
        NodeKind::Assignment(syntax) => RowKind::Assignment(assignment_row(document, node, syntax)),
        NodeKind::Comment => RowKind::Comment {
            text: Redacted::new(node_text(document, node)),
        },
        NodeKind::Blank => RowKind::Blank,
        NodeKind::Raw => raw_row(&node_text(document, node)),
    }
}

fn assignment_row(
    document: &EnvDocument,
    node: &EnvNode,
    syntax: &AssignmentSyntax,
) -> AssignmentRow {
    let value = document
        .current_bytes(node)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .and_then(|text| text.get(syntax.value_range.clone()))
        .map(|raw| decode(syntax.quote, raw));
    let line_count = value.as_ref().map_or(0, |value| line_count(value));
    AssignmentRow {
        key: syntax.key.clone(),
        value: value.map(Redacted::new),
        line_count,
        is_export: syntax.is_export,
    }
}

/// CRLF counts as one break, like a lone CR or LF.
fn line_count(value: &str) -> usize {
    let crlf = value.matches("\r\n").count();
    value.split(['\n', '\r']).count().saturating_sub(crlf)
}

fn raw_row(text: &str) -> RowKind {
    let preview = text.split(['\n', '\r']).next().unwrap_or_default();
    let line_count = if preview.len() == text.len() {
        1
    } else {
        text.lines().count().max(2)
    };
    RowKind::Raw {
        preview: Redacted::new(preview.to_owned()),
        line_count,
    }
}

fn node_text(document: &EnvDocument, node: &EnvNode) -> String {
    let text = document
        .current_bytes(node)
        .map(|bytes| match node.terminator() {
            Some(terminator) => bytes.strip_suffix(terminator.as_bytes()).unwrap_or(bytes),
            None => bytes,
        })
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .unwrap_or_default();
    text.to_owned()
}

/// Whether a live assignment already uses `key`. Duplicate keys are allowed
/// (D-39); the add dialog only warns about them.
pub(super) fn has_assignment_key(document: &EnvDocument, key: &str) -> bool {
    document.nodes().iter().any(|node| {
        !node.is_removed()
            && matches!(node.kind(), NodeKind::Assignment(syntax) if syntax.key.expose() == key)
    })
}

type Draft = (Rc<BoundValue>, Redacted<String>);

#[derive(Default)]
struct Drafts(HashMap<NodeId, Draft>);

impl Drafts {
    fn update(&mut self, bound: Rc<BoundValue>, text: Redacted<String>) {
        if bound.is_draft(text.expose()) {
            self.0.insert(bound.id, (bound, text));
        } else {
            self.0.remove(&bound.id);
        }
    }
}

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/io/github/oscar503sv/Envy/ui/editor.ui")]
    pub struct EditorView {
        #[template_child]
        pub(super) stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub(super) root_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub(super) counter_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) duplicate_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) status_icon: TemplateChild<gtk::Image>,
        #[template_child]
        pub(super) status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) scrolled: TemplateChild<gtk::ScrolledWindow>,
        #[template_child]
        pub(super) list_view: TemplateChild<gtk::ListView>,
        #[template_child]
        pub(super) search_bar: TemplateChild<gtk::SearchBar>,
        #[template_child]
        pub(super) search_entry: TemplateChild<gtk::SearchEntry>,
        #[template_child]
        pub(super) search_counter: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) close_search: TemplateChild<gtk::Button>,
        pub(super) is_focusing_search: Cell<bool>,
        pub(super) pre_search_focus: glib::WeakRef<gtk::Widget>,
        pub(super) store: RefCell<Option<gio::ListStore>>,
        pub(super) filter: RefCell<Option<gtk::CustomFilter>>,
        pub(super) filter_model: RefCell<Option<gtk::FilterListModel>>,
        pub(super) query: RefCell<Option<Rc<RefCell<KeyQuery>>>>,
        pub(super) session: RefCell<Option<Rc<RefCell<DocumentSession>>>>,
        pub(super) is_read_only: Cell<bool>,
        pub(super) generation: Cell<u64>,
        pub(super) conversion: RefCell<glib::WeakRef<adw::AlertDialog>>,
        pub(super) deletion_toast: RefCell<glib::WeakRef<adw::Toast>>,
        pub(super) last_delete_click: Cell<Option<std::time::Instant>>,
        pub(super) drafts: RefCell<Drafts>,
        pub(super) expanded: RefCell<HashSet<NodeId>>,
        pub(super) value_visibility: RefCell<HashMap<NodeId, bool>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for EditorView {
        const NAME: &'static str = "EnvyEditorView";
        type Type = super::EditorView;
        type ParentType = gtk::Box;

        fn class_init(class: &mut Self::Class) {
            class.bind_template();
        }

        fn instance_init(instance: &glib::subclass::InitializingObject<Self>) {
            instance.init_template();
        }
    }

    impl ObjectImpl for EditorView {
        fn constructed(&self) {
            self.parent_constructed();

            let store = gio::ListStore::new::<RowItem>();
            let query = Rc::new(RefCell::new(KeyQuery::default()));
            *self.query.borrow_mut() = Some(Rc::clone(&query));

            // Filtering only reads the rows already in memory: no query ever
            // reaches storage, so there is nothing to debounce.
            let filter = gtk::CustomFilter::new(move |object| {
                let Some(item) = object.downcast_ref::<RowItem>() else {
                    return false;
                };
                let mut is_match = false;
                item.with_model(|model| is_match = query.borrow().matches(model));
                is_match
            });
            let filter_model = gtk::FilterListModel::new(Some(store.clone()), Some(filter.clone()));

            let selection = gtk::SingleSelection::new(Some(filter_model.clone()));
            selection.set_autoselect(false);
            selection.set_can_unselect(true);
            self.list_view.set_model(Some(&selection));

            let factory = gtk::SignalListItemFactory::new();
            factory.connect_setup(|_, list_item| {
                let Some(list_item) = list_item.downcast_ref::<gtk::ListItem>() else {
                    return;
                };
                let row = EditorRow::new();
                row.set_list_item(list_item);
                list_item.set_child(Some(&row));
            });
            let weak = self.obj().downgrade();
            factory.connect_bind(move |_, list_item| {
                let Some(list_item) = list_item.downcast_ref::<gtk::ListItem>() else {
                    return;
                };
                let Some(item) = list_item.item().and_downcast::<RowItem>() else {
                    return;
                };
                let Some(row) = list_item.child().and_downcast::<EditorRow>() else {
                    return;
                };
                if let Some(view) = weak.upgrade() {
                    item.with_model(|model| row.bind_model(model, &view));
                }
            });
            factory.connect_unbind(|_, list_item| {
                if let Some(row) = list_item
                    .downcast_ref::<gtk::ListItem>()
                    .and_then(|item| item.child())
                    .and_downcast::<EditorRow>()
                {
                    row.unbind();
                }
            });
            self.list_view.set_factory(Some(&factory));

            *self.store.borrow_mut() = Some(store);
            *self.filter.borrow_mut() = Some(filter);
            *self.filter_model.borrow_mut() = Some(filter_model.clone());

            let weak = self.obj().downgrade();
            filter_model.connect_items_changed(move |_, _, _, _| {
                if let Some(view) = weak.upgrade() {
                    view.update_search_counter();
                }
            });

            // D-13 keeps one history; a local query undo would make Ctrl+Z
            // depend on whether the document has history.
            if let Some(delegate) = self.search_entry.delegate() {
                delegate.set_enable_undo(false);
            }

            // GtkSearchEntry's "search-changed" is delayed for I/O-backed
            // searches; filtering in memory is cheap and should feel immediate.
            let weak = self.obj().downgrade();
            self.search_entry.connect_changed(move |entry| {
                if let Some(view) = weak.upgrade() {
                    view.apply_search_query(&entry.text());
                }
            });

            let bar = self.search_bar.downgrade();
            self.close_search.connect_clicked(move |_| {
                if let Some(bar) = bar.upgrade() {
                    bar.set_search_mode(false);
                }
            });

            let weak = self.obj().downgrade();
            self.search_bar
                .connect_search_mode_enabled_notify(move |bar| {
                    if bar.is_search_mode() {
                        return;
                    }
                    if let Some(view) = weak.upgrade() {
                        view.imp().search_entry.set_text("");
                        if let Some(field) = view.imp().pre_search_focus.upgrade()
                            && field.is_mapped()
                        {
                            field.grab_focus();
                        }
                        view.imp().pre_search_focus.set(None);
                        view.imp().is_focusing_search.set(false);
                    }
                });

            let weak = self.obj().downgrade();
            self.search_entry.connect_map(move |_| {
                if let Some(view) = weak.upgrade() {
                    view.focus_search_entry();
                }
            });

            // GtkSearchBar's own Escape capture only works when its child is a
            // GtkSearchEntry; the counter shares that bar, so close explicitly.
            let weak = self.obj().downgrade();
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            keys.connect_key_pressed(move |_, keyval, _, modifiers| {
                let Some(view) = weak.upgrade() else {
                    return glib::Propagation::Proceed;
                };
                if keyval == gtk::gdk::Key::Escape && view.imp().search_bar.is_search_mode() {
                    view.imp().search_bar.set_search_mode(false);
                    return glib::Propagation::Stop;
                }
                view.focused_row()
                    .map_or(glib::Propagation::Proceed, |row| {
                        row.handle_key(keyval, modifiers)
                    })
            });
            self.obj().add_controller(keys);
        }
    }

    impl WidgetImpl for EditorView {}
    impl BoxImpl for EditorView {}
}

glib::wrapper! {
    pub struct EditorView(ObjectSubclass<imp::EditorView>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl EditorView {
    /// Builds the view for the session's current document, or the protected
    /// status page when the session cannot be edited structurally.
    pub(crate) fn new(session: Rc<RefCell<DocumentSession>>) -> Self {
        let view: Self = glib::Object::new();
        view.bind_session(Some(session));
        view
    }

    pub(super) fn bind_session(&self, session: Option<Rc<RefCell<DocumentSession>>>) {
        self.discard_open_drafts();
        self.dismiss_deletion_toast();
        self.imp().last_delete_click.set(None);
        self.imp().search_bar.set_search_mode(false);
        self.imp().session.replace(session.clone());
        if let Some(session) = session {
            let session = session.borrow();
            self.imp()
                .is_read_only
                .set(session.is_read_only() || session.is_protected());
            self.reload_document(&session);
            self.refresh_status(&session);
        } else {
            self.rebuild_rows(None);
            self.show_page("protected");
        }
        self.imp().scrolled.vadjustment().set_value(0.0);
    }

    pub(super) fn refresh_status(&self, session: &DocumentSession) {
        let is_protected = session.is_protected();
        let is_read_only = session.is_read_only() || is_protected;
        let was_read_only = self.imp().is_read_only.replace(is_read_only);
        if self.generation() != session.generation() {
            self.reload_document(session);
        } else if was_read_only != is_read_only
            && let Some(document) = session.document()
        {
            self.discard_open_drafts();
            self.rebuild_rows(Some(document));
        }

        let (label, icon) = match DocumentStatus::from_session(session) {
            DocumentStatus::Unchanged => (gettext("Unchanged"), "object-select-symbolic"),
            DocumentStatus::Modified => (gettext("Modified"), "document-edit-symbolic"),
            DocumentStatus::Conflict if is_protected => (
                gettext("Conflict. Structured editing requires valid UTF-8."),
                "dialog-warning-symbolic",
            ),
            DocumentStatus::Conflict if is_read_only => (
                gettext("Conflict. This file is read-only."),
                "dialog-warning-symbolic",
            ),
            DocumentStatus::Conflict => (gettext("Conflict"), "dialog-warning-symbolic"),
            DocumentStatus::ReadOnly if is_protected => (
                gettext("Read-only. Structured editing requires valid UTF-8."),
                "changes-prevent-symbolic",
            ),
            DocumentStatus::ReadOnly
                if session.last_observation_error() == Some(StorageError::Symlink) =>
            {
                (
                    gettext(
                        "Read-only. This file is a symbolic link. Choose Save As to save a copy.",
                    ),
                    "changes-prevent-symbolic",
                )
            }
            DocumentStatus::ReadOnly => (
                gettext("Read-only. File permissions prevent editing."),
                "changes-prevent-symbolic",
            ),
            DocumentStatus::Unavailable => (
                gettext("File unavailable. Editing is disabled."),
                "dialog-error-symbolic",
            ),
        };
        self.imp().status_label.set_text(&label);
        self.imp().status_icon.set_icon_name(Some(icon));
        self.show_page(if is_protected { "protected" } else { "editor" });
    }

    pub(super) fn generation(&self) -> u64 {
        self.imp().generation.get()
    }

    pub(super) fn track_conversion(&self, dialog: &adw::AlertDialog) {
        self.imp().conversion.replace(dialog.downgrade());
    }

    pub(super) fn draft(&self, id: NodeId) -> Option<Draft> {
        self.imp().drafts.borrow().0.get(&id).cloned()
    }

    pub(super) fn update_draft(&self, bound: Rc<BoundValue>, text: Redacted<String>) {
        if bound.generation == self.generation() {
            self.imp().drafts.borrow_mut().update(bound, text);
            if let Some(window) = self.edit_window() {
                window.refresh_draft_save_action();
            }
        }
    }

    pub(super) fn clear_draft(&self, bound: &BoundValue) {
        self.imp().drafts.borrow_mut().0.remove(&bound.id);
        if let Some(row) = self.realized_row(bound.id) {
            row.reset_draft_field(bound);
        }
        if let Some(window) = self.edit_window() {
            window.refresh_draft_save_action();
        }
    }

    pub(super) fn draft_snapshot(&self) -> Vec<(NodeId, Redacted<String>)> {
        let mut snapshot: Vec<_> = self
            .imp()
            .drafts
            .borrow()
            .0
            .iter()
            .map(|(&id, (_, text))| (id, text.clone()))
            .collect();
        snapshot.sort_unstable_by_key(|(id, _)| *id);
        snapshot
    }

    pub(super) fn has_open_draft(&self) -> bool {
        !self.imp().drafts.borrow().0.is_empty()
    }

    pub(super) fn confirm_open_drafts(&self) -> bool {
        let mut ids = {
            let drafts = self.imp().drafts.borrow();
            if drafts
                .0
                .values()
                .any(|(bound, _)| bound.is_converting.get())
            {
                return false;
            }
            drafts.0.keys().copied().collect::<Vec<_>>()
        };
        let focused = self.focused_row().and_then(|row| row.id());
        ids.sort_unstable_by_key(|&id| (Some(id) != focused, id));
        ids.into_iter().all(|id| {
            self.draft(id).is_none_or(|(bound, text)| {
                !bound.is_converting.get() && self.confirm_value(&bound, text)
            })
        }) && !self.has_open_draft()
    }

    fn discard_open_drafts(&self) {
        let drafts = self.imp().drafts.take();
        let had_drafts = !drafts.0.is_empty();
        for (bound, _) in drafts.0.into_values() {
            if let Some(row) = self.realized_row(bound.id) {
                row.reset_draft_field(&bound);
            }
        }
        let conversion = self.imp().conversion.take().upgrade();
        if let Some(dialog) = conversion {
            dialog.force_close();
        }
        if had_drafts {
            if let Some(window) = self.edit_window() {
                window.refresh_draft_save_action();
            }
            self.edit_toast(&gettext("Edit discarded"));
        }
    }

    fn reload_document(&self, session: &DocumentSession) {
        self.discard_open_drafts();
        self.imp().generation.set(session.generation());
        self.imp().expanded.borrow_mut().clear();
        self.imp().value_visibility.borrow_mut().clear();
        self.select_visible(None);
        let adjustment = self.imp().scrolled.vadjustment();
        let offset = adjustment.value();
        self.rebuild_rows(session.document());
        adjustment.set_value(offset);
    }

    pub(crate) fn is_read_only(&self) -> bool {
        self.imp().is_read_only.get()
    }

    pub(super) fn is_editor_page_visible(&self) -> bool {
        self.imp().stack.visible_child_name().as_deref() == Some("editor")
    }

    #[cfg(test)]
    pub(super) fn status_text(&self) -> glib::GString {
        self.imp().status_label.text()
    }

    pub(super) fn session(&self) -> Option<Rc<RefCell<DocumentSession>>> {
        self.imp().session.borrow().clone()
    }

    fn list_focus(&self) -> Option<gtk::Widget> {
        let focus = self.root()?.focus()?;
        let list = &*self.imp().list_view;
        (focus == *list || focus.is_ancestor(list)).then_some(focus)
    }

    fn focused_row(&self) -> Option<EditorRow> {
        let focus = self.list_focus()?;
        focus.ancestor(EditorRow::static_type()).and_downcast()
    }

    pub(super) fn activate_history(&self, is_redo: bool) {
        let focused = self.focused_row();
        // Application accelerators can run before the editor's capture controller.
        if let Some(row) = &focused {
            let control = gtk::gdk::ModifierType::CONTROL_MASK;
            let key = if is_redo {
                gtk::gdk::Key::y
            } else {
                gtk::gdk::Key::z
            };
            if row.handle_key(key, control) == glib::Propagation::Stop {
                return;
            }
        }
        let Some(session) = self.session() else {
            return;
        };
        {
            let session = session.borrow();
            if session.is_read_only() || session.is_protected() || session.is_saving() {
                return;
            }
        }
        if self.replay_history(&session, is_redo).is_err() {
            let message = if is_redo {
                gettext("The edit could not be redone")
            } else {
                gettext("The edit could not be undone")
            };
            self.edit_toast(&message);
        }
    }

    pub(super) fn replay_history(
        &self,
        session: &RefCell<DocumentSession>,
        is_redo: bool,
    ) -> Result<(), SessionError> {
        let focused = self.focused_row();
        let selected = self.selected_id().or_else(|| focused.as_ref()?.id());
        let neighbor = selected.and_then(|id| self.adjacent_id(id));
        let scroll = self.scroll_value();
        let changed = {
            let mut session = session.borrow_mut();
            if is_redo {
                session.redo()
            } else {
                session.undo()
            }
        }?;
        if changed {
            self.rebuild_rows(session.borrow().document());
            let selected = selected
                .filter(|&id| self.filtered_position(id).is_some())
                .or(neighbor);
            self.select_visible(selected);
            if focused.is_some() {
                self.focus_row_when_realized(selected);
            }
            self.restore_scroll(scroll);
            if let Some(window) = self.edit_window() {
                window.refresh_status();
            }
        }
        Ok(())
    }

    /// Refreshes the row affected by a SetValue while keeping selection and focus.
    pub(super) fn refresh(&self, document: &EnvDocument, edited_id: NodeId) {
        let Some(node) = document.node(edited_id) else {
            return;
        };
        let Some(store) = self.imp().store.borrow().clone() else {
            return;
        };
        let Some(position) = (0..store.n_items()).find(|&position| {
            store
                .item(position)
                .and_downcast::<RowItem>()
                .and_then(|item| item.id())
                == Some(edited_id)
        }) else {
            return;
        };

        let had_focus = self.list_focus().is_some();
        let focused_id = self.focused_row().and_then(|row| row.id());
        let selected = self.selected_id();
        // Only values change here, so the key's occurrence count and the summary stay valid.
        let mut duplicate_count = 0;
        if let Some(item) = store.item(position).and_downcast::<RowItem>() {
            item.with_model(|model| duplicate_count = model.duplicate_count);
        }
        let updated = RowItem::from_model(&RowModel {
            id: edited_id,
            kind: row_kind(document, node),
            duplicate_count,
        });
        store.splice(position, 1, &[updated]);
        self.select_visible(selected);

        if had_focus {
            let list = &*self.imp().list_view;
            let id = focused_id.or(selected).unwrap_or(edited_id);
            if let Some(position) = self.filtered_position(id) {
                list.scroll_to(position, gtk::ListScrollFlags::FOCUS, None);
                if let Some(row) = self.realized_row(id) {
                    row.focus_field();
                }
            } else {
                list.grab_focus();
            }
        }
    }

    pub(super) fn realized_row(&self, id: NodeId) -> Option<EditorRow> {
        let mut child = self.imp().list_view.first_child();
        while let Some(widget) = child {
            if let Some(row) = widget.first_child().and_downcast::<EditorRow>()
                && row.id() == Some(id)
            {
                return Some(row);
            }
            child = widget.next_sibling();
        }
        None
    }

    /// Rebuilds every row from the session document. Inserts and removals
    /// change the node list, so a single-item refresh would reuse stale ids.
    pub(super) fn rebuild_rows(&self, document: Option<&EnvDocument>) {
        let models = document.map(rows).unwrap_or_default();
        // A draft typed over a value that has since changed (undo, paste,
        // removal) would overwrite that change when confirmed.
        let values: HashMap<NodeId, &Redacted<String>> = models
            .iter()
            .filter_map(|model| match &model.kind {
                RowKind::Assignment(assignment) => {
                    assignment.value.as_ref().map(|value| (model.id, value))
                }
                _ => None,
            })
            .collect();
        let has_stale_draft = {
            let mut drafts = self.imp().drafts.borrow_mut();
            let before = drafts.0.len();
            drafts
                .0
                .retain(|id, (bound, _)| values.get(id) == Some(&&bound.confirmed));
            drafts.0.len() != before
        };
        self.apply_rows(&models);
        if has_stale_draft {
            if let Some(window) = self.edit_window() {
                window.refresh_draft_save_action();
            }
            self.edit_toast(&gettext("Edit discarded"));
        }
    }

    pub(super) fn track_deletion_toast(&self, toast: &adw::Toast) {
        self.dismiss_deletion_toast();
        *self.imp().deletion_toast.borrow_mut() = toast.downgrade();
    }

    pub(super) fn dismiss_deletion_toast(&self) {
        if let Some(toast) = self.imp().deletion_toast.take().upgrade() {
            toast.dismiss();
        }
    }

    pub(super) fn handle_delete_click(&self, id: NodeId) {
        let now = std::time::Instant::now();
        let interval = self.settings().gtk_double_click_time().unsigned_abs();
        // A rebuild can put a different row under the same pointer.
        if self.imp().last_delete_click.get().is_some_and(|last| {
            now.duration_since(last) < std::time::Duration::from_millis(u64::from(interval))
        }) {
            return;
        }
        if self.delete_assignment(id).is_some() {
            self.imp().last_delete_click.set(Some(now));
        }
    }

    /// Selects a row by identity, scrolls it into view and focuses its value.
    pub(super) fn reveal_added_row(&self, id: NodeId) {
        self.imp().search_entry.set_text("");
        self.reveal_row(id);
    }

    pub(super) fn reveal_row(&self, id: NodeId) {
        self.select_visible(Some(id));
        if let Some(position) = self.filtered_position(id) {
            self.imp()
                .list_view
                .scroll_to(position, gtk::ListScrollFlags::FOCUS, None);
        }
        let weak = self.downgrade();
        glib::idle_add_local_once(move || {
            if let Some(view) = weak.upgrade()
                && let Some(row) = view.realized_row(id)
            {
                row.focus_field();
            }
        });
    }

    /// The row that should keep the selection after `id` disappears: the one
    /// above it when possible, otherwise the one below.
    pub(super) fn adjacent_id(&self, id: NodeId) -> Option<NodeId> {
        let index = self.filtered_position(id)?;
        let model = self.imp().filter_model.borrow();
        let model = model.as_ref()?;
        index
            .checked_sub(1)
            .and_then(|previous| model.item(previous))
            .or_else(|| model.item(index + 1))
            .and_downcast::<RowItem>()?
            .id()
    }

    pub(super) fn scroll_value(&self) -> f64 {
        self.imp().scrolled.vadjustment().value()
    }

    /// Restores the scroll offset after a rebuild. GTK updates the adjustment
    /// on the next layout pass, so the value is applied from an idle callback.
    pub(super) fn restore_scroll(&self, value: f64) {
        let weak = self.downgrade();
        glib::idle_add_local_once(move || {
            if let Some(view) = weak.upgrade() {
                let adjustment = view.imp().scrolled.vadjustment();
                let upper = (adjustment.upper() - adjustment.page_size()).max(adjustment.lower());
                adjustment.set_value(value.clamp(adjustment.lower(), upper));
            }
        });
    }

    pub(super) fn has_row_focus(&self) -> bool {
        self.list_focus().is_some()
    }

    pub(super) fn focus_row_when_realized(&self, id: Option<NodeId>) {
        let Some(id) = id else {
            return;
        };
        let weak = self.downgrade();
        glib::idle_add_local_once(move || {
            if let Some(view) = weak.upgrade()
                && let Some(row) = view.realized_row(id)
            {
                row.focus_field();
            }
        });
    }

    #[cfg(test)]
    pub(super) fn test_duplicate_label(&self) -> &gtk::Label {
        &self.imp().duplicate_label
    }

    #[cfg(test)]
    pub(super) fn test_scroll_to(&self, position: u32) {
        self.imp().list_view.scroll_to(
            position,
            gtk::ListScrollFlags::FOCUS | gtk::ListScrollFlags::SELECT,
            None,
        );
    }

    #[cfg(test)]
    pub(super) fn test_first_row(&self) -> Option<EditorRow> {
        let id = self
            .imp()
            .store
            .borrow()
            .as_ref()?
            .item(0)
            .and_downcast::<RowItem>()?
            .id()?;
        self.realized_row(id)
    }

    #[cfg(test)]
    pub(super) fn test_row(&self, position: u32) -> Option<EditorRow> {
        let id = self
            .imp()
            .store
            .borrow()
            .as_ref()?
            .item(position)
            .and_downcast::<RowItem>()?
            .id()?;
        self.realized_row(id)
    }

    /// Shows the search bar and puts the caret in the query field.
    pub(super) fn open_search(&self) {
        if !self.is_editor_page_visible()
            || self
                .edit_window()
                .is_some_and(|window| window.visible_dialog().is_some())
        {
            return;
        }
        if let Some(focus) = self.list_focus() {
            self.imp().pre_search_focus.set(Some(&focus));
        }
        self.imp().is_focusing_search.set(true);
        self.imp().search_bar.set_search_mode(true);
        let weak = self.downgrade();
        glib::idle_add_local_once(move || {
            if let Some(view) = weak.upgrade() {
                view.focus_search_entry();
            }
        });
    }

    fn focus_search_entry(&self) {
        let entry = &*self.imp().search_entry;
        if !self.is_focusing_search() || !entry.is_mapped() {
            return;
        }
        entry.grab_focus();
        entry.select_region(0, -1);
        // Workspace rows check blur in an idle callback after focus moves.
        let weak = self.downgrade();
        glib::idle_add_local_once(move || {
            if let Some(view) = weak.upgrade() {
                view.imp().is_focusing_search.set(false);
            }
        });
    }

    #[cfg(test)]
    pub(super) fn test_set_search(&self, text: &str) {
        self.open_search();
        self.imp().search_entry.set_text(text);
    }

    pub(super) fn is_focusing_search(&self) -> bool {
        self.imp().is_focusing_search.get()
    }

    #[cfg(test)]
    pub(super) fn search_has_focus(&self) -> bool {
        let entry = &*self.imp().search_entry;
        self.root()
            .and_then(|root| root.focus())
            .is_some_and(|focus| focus == *entry || focus.is_ancestor(entry))
    }

    #[cfg(test)]
    pub(super) fn is_searching(&self) -> bool {
        self.imp().search_bar.is_search_mode()
    }

    fn apply_search_query(&self, text: &str) {
        // A filtered-out row can be recycled. Keep the draft until the user
        // changes the query, then apply the normal visible discard behavior.
        if !text.is_empty() {
            self.discard_open_drafts();
        }
        let selected = self.selected_id();
        if let Some(query) = self.imp().query.borrow().as_ref() {
            *query.borrow_mut() = KeyQuery::new(text);
        }
        if let Some(filter) = self.imp().filter.borrow().as_ref() {
            filter.changed(gtk::FilterChange::Different);
        }
        self.select_visible(selected);
        self.update_search_counter();
    }

    fn update_search_counter(&self) {
        let is_searching = self
            .imp()
            .query
            .borrow()
            .as_ref()
            .is_some_and(|query| query.borrow().is_active());
        if !is_searching {
            self.imp().search_counter.set_visible(false);
            self.imp().search_counter.set_text("");
            return;
        }

        let matches = self
            .imp()
            .filter_model
            .borrow()
            .as_ref()
            .map_or(0, |model| model.n_items());
        let summary = match_summary(matches as usize);
        self.imp().search_counter.set_text(&summary);
        self.imp().search_counter.set_visible(true);
    }

    pub(super) fn is_expanded(&self, id: NodeId) -> bool {
        self.imp().expanded.borrow().contains(&id)
    }

    pub(super) fn set_expanded(&self, id: NodeId, is_expanded: bool) {
        let mut expanded = self.imp().expanded.borrow_mut();
        if is_expanded {
            expanded.insert(id);
        } else {
            expanded.remove(&id);
        }
    }

    pub(super) fn is_value_hidden(&self, id: NodeId, default_hidden: bool) -> bool {
        self.imp()
            .value_visibility
            .borrow()
            .get(&id)
            .copied()
            .unwrap_or(default_hidden)
    }

    pub(super) fn set_value_hidden(&self, id: NodeId, is_hidden: bool) {
        self.imp()
            .value_visibility
            .borrow_mut()
            .insert(id, is_hidden);
    }

    fn apply_rows(&self, row_models: &[RowModel]) {
        if !self.imp().expanded.borrow().is_empty()
            || !self.imp().value_visibility.borrow().is_empty()
        {
            let ids: HashSet<_> = row_models.iter().map(|row| row.id).collect();
            self.imp()
                .expanded
                .borrow_mut()
                .retain(|id| ids.contains(id));
            self.imp()
                .value_visibility
                .borrow_mut()
                .retain(|id, _| ids.contains(id));
        }
        let count = row_models.iter().filter(|row| row.is_assignment()).count();
        self.imp().counter_label.set_text(
            &ngettext("Variable: {count}", "Variables: {count}", count)
                .replace("{count}", &count.to_string()),
        );
        self.update_duplicate_summary(duplicate_key_count(row_models));

        let items: Vec<RowItem> = row_models.iter().map(RowItem::from_model).collect();
        if let Some(store) = self.imp().store.borrow().as_ref() {
            store.splice(0, store.n_items(), &items);
        }
    }

    fn update_duplicate_summary(&self, count: usize) {
        let label = &*self.imp().duplicate_label;
        if count == 0 {
            label.set_text("");
            label.set_visible(false);
            return;
        }
        let summary = ngettext(
            "{count} key is defined more than once",
            "{count} keys are defined more than once",
            count,
        )
        .replace("{count}", &count.to_string());
        label.set_text(&summary);
        label.set_visible(true);
    }

    fn show_page(&self, name: &str) {
        self.imp().stack.set_visible_child_name(name);
    }

    /// Position of a node id inside the filtered model, which is what the list
    /// view and the selection index use.
    fn filtered_position(&self, id: NodeId) -> Option<u32> {
        let filter_model = self.imp().filter_model.borrow();
        let model = filter_model.as_ref()?;
        (0..model.n_items()).find(|&position| {
            model
                .item(position)
                .and_downcast::<RowItem>()
                .and_then(|item| item.id())
                == Some(id)
        })
    }

    /// Restores a selection by identity. A row the active query hides, or one
    /// the document removed, clears the selection instead of leaving it on
    /// whichever row now occupies the old index.
    pub(super) fn select_visible(&self, id: Option<NodeId>) {
        let Some(selection) = self
            .imp()
            .list_view
            .model()
            .and_downcast::<gtk::SingleSelection>()
        else {
            return;
        };
        let position = id
            .and_then(|id| self.filtered_position(id))
            .unwrap_or(gtk::INVALID_LIST_POSITION);
        selection.set_selected(position);
    }

    pub(super) fn selected_id(&self) -> Option<NodeId> {
        let selection = self
            .imp()
            .list_view
            .model()?
            .downcast::<gtk::SingleSelection>()
            .ok()?;
        let position = selection.selected();
        if position == gtk::INVALID_LIST_POSITION {
            return None;
        }
        self.imp()
            .filter_model
            .borrow()
            .as_ref()?
            .item(position)?
            .downcast::<RowItem>()
            .ok()?
            .id()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use envy::domain::parser::parse;

    use super::*;
    use envy::domain::document::NodeKind;

    const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

    fn fixture_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
    }

    fn expected_tag(kind: &NodeKind) -> NodeKindTag {
        match kind {
            NodeKind::Assignment(_) => NodeKindTag::Assignment,
            NodeKind::Comment => NodeKindTag::Comment,
            NodeKind::Blank => NodeKindTag::Blank,
            NodeKind::Raw => NodeKindTag::Raw,
        }
    }

    fn check_fixture(name: &str, bytes: &[u8]) -> (bool, bool) {
        let document = parse(bytes.to_vec()).expect("fixture is valid UTF-8");
        let models = rows(&document);
        let live: Vec<_> = document
            .nodes()
            .iter()
            .filter(|node| !node.is_removed())
            .collect();

        assert!(models.len() == live.len(), "fixture {name}: row count");
        let mut saw_comment = false;
        let mut saw_raw = false;
        for (model, node) in models.iter().zip(live.iter()) {
            assert!(model.id == node.id(), "fixture {name}: row id");
            let tag = model.kind.tag();
            assert!(tag == expected_tag(node.kind()), "fixture {name}: row kind");
            match &model.kind {
                RowKind::Assignment(assignment) => {
                    assert!(assignment.value.is_some(), "fixture {name}: value");
                    let NodeKind::Assignment(syntax) = node.kind() else {
                        panic!("assignment row for a non-assignment node");
                    };
                    assert!(assignment.is_export == syntax.is_export);
                    assert!(
                        assignment.key.expose() == syntax.key.expose(),
                        "fixture {name}: key"
                    );
                }
                RowKind::Comment { .. } => saw_comment = true,
                RowKind::Blank => {}
                RowKind::Raw { .. } => saw_raw = true,
            }
        }

        let expected_count = live
            .iter()
            .filter(|node| matches!(node.kind(), NodeKind::Assignment(_)))
            .count();
        assert!(
            variable_count(&document) == expected_count,
            "fixture {name}: variable counter"
        );
        assert!(
            variable_count(&document) == models.iter().filter(|row| row.is_assignment()).count(),
            "fixture {name}: counter matches rows"
        );
        (saw_comment, saw_raw)
    }

    #[test]
    fn line_count_treats_crlf_as_one_break() {
        assert!(line_count("") == 1);
        assert!(line_count("a\r\nb") == 2);
        assert!(line_count("a\rb\nc") == 3);
        assert!(line_count("a\r\n\r\n") == 3);
    }

    #[test]
    fn every_env_fixture_maps_nodes_to_rows() {
        let mut paths: Vec<PathBuf> = fs::read_dir(fixture_dir())
            .expect("fixtures directory")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension == "env")
            })
            .collect();
        paths.sort();
        assert!(!paths.is_empty(), "no .env fixtures found");

        let mut saw_comment = false;
        let mut saw_raw = false;
        for path in paths {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let bytes = fs::read(&path).expect("fixture is readable");
            let (comment, raw) = check_fixture(name, &bytes);
            saw_comment |= comment;
            saw_raw |= raw;
        }
        assert!(saw_comment, "the corpus should exercise comment rows");
        assert!(saw_raw, "the corpus should exercise raw rows");
    }

    #[test]
    fn duplicate_keys_are_separate_rows() {
        let bytes =
            fs::read(fixture_dir().join("duplicate-keys.env")).expect("fixture is readable");
        let document = parse(bytes).expect("fixture is valid UTF-8");
        let models = rows(&document);

        assert!(models.len() == 5);
        let repeated = models
            .iter()
            .filter(|row| {
                matches!(&row.kind, RowKind::Assignment(assignment) if assignment.key.expose() == "A")
            })
            .count();
        assert!(repeated == 3);
        assert!(variable_count(&document) == 4);
    }

    #[test]
    fn duplicate_rows_expose_their_live_occurrence_counts() {
        let bytes =
            fs::read(fixture_dir().join("duplicate-keys.env")).expect("fixture is readable");
        let document = parse(bytes).expect("fixture is valid UTF-8");
        let models = rows(&document);

        let counted: Vec<usize> = models
            .iter()
            .filter(|row| row.duplicate_count >= 2)
            .map(|row| row.duplicate_count)
            .collect();
        assert!(counted == [3, 3, 3]);
        assert!(duplicate_key_count(&models) == 1);
        let unique = models
            .iter()
            .find(|row| matches!(&row.kind, RowKind::Assignment(a) if a.key.expose() == "B"))
            .expect("unique assignment");
        assert!(unique.duplicate_count == 0);
    }

    #[test]
    fn duplicate_detection_matches_live_assignments_only() {
        let bytes =
            fs::read(fixture_dir().join("duplicate-keys.env")).expect("fixture is readable");
        let document = parse(bytes).expect("fixture is valid UTF-8");
        assert!(has_assignment_key(&document, "A"));
        assert!(has_assignment_key(&document, "B"));
        assert!(!has_assignment_key(&document, "a"));
        assert!(!has_assignment_key(&document, ""));
        // A removed node no longer counts as an existing key.
        let mut document = parse(b"A=1\nA=2\n".to_vec()).expect("synthetic fixture");
        let node_id = document.nodes().first().expect("first node").id();
        envy::domain::edit::remove_assignment(&mut document, node_id).expect("remove first");
        assert!(has_assignment_key(&document, "A"));
        let node_id = document.nodes().last().expect("last node").id();
        envy::domain::edit::remove_assignment(&mut document, node_id).expect("remove last");
        assert!(!has_assignment_key(&document, "A"));
    }

    #[test]
    fn multiline_value_exposes_a_line_count() {
        let bytes =
            fs::read(fixture_dir().join("quoted-multiline.env")).expect("fixture is readable");
        let document = parse(bytes).expect("fixture is valid UTF-8");
        let models = rows(&document);
        let assignment = models
            .iter()
            .find_map(|row| match &row.kind {
                RowKind::Assignment(assignment) if assignment.key.expose() == "SINGLE" => {
                    Some(assignment)
                }
                _ => None,
            })
            .expect("SINGLE assignment");
        assert!(assignment.line_count == 4);
    }

    #[test]
    fn empty_fixture_has_no_rows() {
        let bytes = fs::read(fixture_dir().join("empty.env")).expect("fixture is readable");
        let document = parse(bytes).expect("fixture is valid UTF-8");
        assert!(rows(&document).is_empty());
        assert!(variable_count(&document) == 0);
    }

    #[test]
    fn invalid_utf8_fixture_cannot_become_a_document() {
        let bytes = fs::read(fixture_dir().join("invalid-utf8.bin")).expect("fixture is readable");
        assert!(parse(bytes).is_err());
    }

    #[test]
    fn row_models_keep_the_sentinel_out_of_debug_output() {
        let source = format!("{SENTINEL}={SENTINEL}\n").into_bytes();
        let document = parse(source).expect("synthetic fixture is valid UTF-8");
        let models = rows(&document);

        assert!(models.len() == 1);
        let RowKind::Assignment(assignment) = &models[0].kind else {
            panic!("expected an assignment row");
        };
        assert!(assignment.key.expose() == SENTINEL);
        assert!(
            assignment
                .value
                .as_ref()
                .is_some_and(|value| value.expose() == SENTINEL)
        );
        assert!(!format!("{models:?}").contains(SENTINEL));
    }
}

#[cfg(test)]
mod draft_tests {
    use super::*;
    use envy::domain::parser::parse;

    #[test]
    fn stores_independent_drafts_and_removes_reverted_text() {
        let document = parse(b"FIRST=baseline\nSECOND=baseline\n".to_vec()).expect("document");
        let mut ids = document.nodes().iter().map(EnvNode::id);
        let first = ids.next().expect("first assignment");
        let second = ids.next().expect("second assignment");
        let bind = |id| {
            Rc::new(BoundValue {
                id,
                generation: 0,
                confirmed: Redacted::new(String::from("baseline")),
                is_multiline: false,
                is_converting: Cell::new(false),
            })
        };
        let mut drafts = Drafts::default();
        let text = || Redacted::new(String::from(crate::test_support::SENTINEL));
        drafts.update(bind(first), text());
        drafts.update(bind(second), text());
        drafts.update(bind(first), Redacted::new(String::from("baseline")));
        assert!(!drafts.0.contains_key(&first));
        assert!(
            drafts
                .0
                .get(&second)
                .is_some_and(|(_, stored)| *stored == text())
        );
    }
}
