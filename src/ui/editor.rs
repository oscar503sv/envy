//! Quick Edit editor page: one recycled row per document node.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use envy::domain::{
    codec::decode,
    document::{EnvDocument, EnvNode, NodeId, NodeKind},
    error::NodeKindTag,
    redact::Redacted,
    syntax::AssignmentSyntax,
};
use envy::services::document_service::DocumentSession;
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{CompositeTemplate, TemplateChild};

use super::assignment_row::{EditorRow, RowItem};
use super::document_status::DocumentStatus;
use crate::i18n::gettext;

/// The decoded content of one assignment row.
///
/// Derived Debug is safe because the key and value are wrapped in `Redacted`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AssignmentRow {
    pub(crate) key: Redacted<String>,
    pub(crate) value: Option<Redacted<String>>,
    pub(crate) line_count: usize,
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
}

impl RowModel {
    pub(crate) fn is_assignment(&self) -> bool {
        matches!(self.kind, RowKind::Assignment(_))
    }

    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "editability is asserted by the row-model tests")
    )]
    pub(crate) fn is_editable(&self) -> bool {
        matches!(&self.kind, RowKind::Assignment(assignment) if assignment.value.is_some())
    }
}

/// Builds the row models for every live node, in document order.
pub(crate) fn rows(document: &EnvDocument) -> Vec<RowModel> {
    document
        .nodes()
        .iter()
        .filter(|node| !node.is_removed())
        .map(|node| RowModel {
            id: node.id(),
            kind: row_kind(document, node),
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
    let line_count = value.as_ref().map_or(0, |value| value.split('\n').count());
    AssignmentRow {
        key: syntax.key.clone(),
        value: value.map(Redacted::new),
        line_count,
    }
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
        pub(super) status_icon: TemplateChild<gtk::Image>,
        #[template_child]
        pub(super) status_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) scrolled: TemplateChild<gtk::ScrolledWindow>,
        #[template_child]
        pub(super) list_view: TemplateChild<gtk::ListView>,
        pub(super) store: RefCell<Option<gio::ListStore>>,
        pub(super) session: RefCell<Option<Rc<RefCell<DocumentSession>>>>,
        pub(super) is_read_only: Cell<bool>,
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
            let selection = gtk::SingleSelection::new(Some(store.clone()));
            selection.set_autoselect(false);
            selection.set_can_unselect(true);
            self.list_view.set_model(Some(&selection));

            let factory = gtk::SignalListItemFactory::new();
            factory.connect_setup(|_, list_item| {
                let Some(list_item) = list_item.downcast_ref::<gtk::ListItem>() else {
                    return;
                };
                list_item.set_child(Some(&EditorRow::new()));
            });
            factory.connect_bind(|_, list_item| {
                let Some(list_item) = list_item.downcast_ref::<gtk::ListItem>() else {
                    return;
                };
                let Some(item) = list_item.item().and_downcast::<RowItem>() else {
                    return;
                };
                let Some(row) = list_item.child().and_downcast::<EditorRow>() else {
                    return;
                };
                item.with_model(|model| row.bind_model(model));
            });
            self.list_view.set_factory(Some(&factory));
            *self.store.borrow_mut() = Some(store);
        }
    }

    impl WidgetImpl for EditorView {}
    impl BoxImpl for EditorView {}
}

glib::wrapper! {
    pub struct EditorView(ObjectSubclass<imp::EditorView>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl EditorView {
    /// Builds the view for the session's current document, or the protected
    /// status page when the session cannot be edited structurally.
    pub(crate) fn new(session: Rc<RefCell<DocumentSession>>) -> Self {
        let view: Self = glib::Object::new();
        *view.imp().session.borrow_mut() = Some(Rc::clone(&session));

        let session = session.borrow();
        if let Some(document) = session.document() {
            view.apply_rows(&rows(document));
        }
        view.refresh_status(&session);
        view
    }

    pub(super) fn refresh_status(&self, session: &DocumentSession) {
        let is_protected = session.is_protected();
        let is_read_only = session.is_read_only() || is_protected;
        self.imp().is_read_only.set(is_read_only);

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
            DocumentStatus::ReadOnly => (
                gettext("Read-only. This file cannot be edited."),
                "changes-prevent-symbolic",
            ),
            DocumentStatus::Unavailable => (
                gettext("File unavailable. Editing is disabled."),
                "dialog-error-symbolic",
            ),
        };
        self.imp().status_label.set_text(label);
        self.imp().status_icon.set_icon_name(Some(icon));
        self.show_page(if is_protected { "protected" } else { "editor" });
    }

    #[allow(dead_code, reason = "editing actions will check this restriction")]
    pub(crate) fn is_read_only(&self) -> bool {
        self.imp().is_read_only.get()
    }

    #[cfg(test)]
    pub(super) fn status_text(&self) -> glib::GString {
        self.imp().status_label.text()
    }

    /// Rebuilds the rows in place, keeping the scroll offset and selection.
    #[allow(
        dead_code,
        reason = "document refreshes are wired by later editor tasks"
    )]
    pub(crate) fn refresh(&self, document: &EnvDocument) {
        let adjustment = self.imp().scrolled.vadjustment();
        let previous_scroll = adjustment.value();
        let had_focus = self.imp().list_view.has_focus();
        let selected = self.selected_id();

        let row_models = rows(document);
        self.apply_rows(&row_models);

        if let Some(id) = selected
            && let Some(position) = row_models.iter().position(|row| row.id == id)
            && let Some(selection) = self
                .imp()
                .list_view
                .model()
                .and_downcast::<gtk::SingleSelection>()
        {
            selection.set_selected(u32::try_from(position).unwrap_or(gtk::INVALID_LIST_POSITION));
        }

        glib::idle_add_local_once(move || adjustment.set_value(previous_scroll));

        if had_focus {
            self.imp().list_view.grab_focus();
        }
    }

    fn apply_rows(&self, row_models: &[RowModel]) {
        let count = row_models.iter().filter(|row| row.is_assignment()).count();
        self.imp()
            .counter_label
            .set_text(&format!("{}: {count}", gettext("Variables")));

        let items: Vec<RowItem> = row_models.iter().map(RowItem::from_model).collect();
        if let Some(store) = self.imp().store.borrow().as_ref() {
            store.splice(0, store.n_items(), &items);
        }
    }

    fn show_page(&self, name: &str) {
        self.imp().stack.set_visible_child_name(name);
    }

    #[allow(dead_code, reason = "refreshes restore selection by node id")]
    fn selected_id(&self) -> Option<NodeId> {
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
            .store
            .borrow()
            .as_ref()?
            .item(position)
            .and_downcast::<RowItem>()?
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
                    assert!(
                        assignment.key.expose() == syntax.key.expose(),
                        "fixture {name}: key"
                    );
                }
                RowKind::Comment { .. } => saw_comment = true,
                RowKind::Blank => {}
                RowKind::Raw { .. } => saw_raw = true,
            }
            if !model.is_assignment() {
                assert!(!model.is_editable(), "fixture {name}: read-only row");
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
