//! The expandable value editor inside a recycled assignment row.

use std::{borrow::Cow, cell::RefCell};

use envy::domain::redact::Redacted;

use gtk::{glib, prelude::*};

use super::{
    assignment_row::{EditorRow, MAX_ROW_TEXT_CHARS, describe_read_only, gtk_safe},
    editor::{AssignmentRow, EditorView},
};
use crate::i18n::{gettext, ngettext};

pub(super) struct MultilineEditor {
    container: gtk::Box,
    toggle: gtk::ToggleButton,
    title: gtk::Label,
    arrow: gtk::Image,
    revealer: gtk::Revealer,
    text: gtk::TextView,
    apply: gtk::Button,
    value: RefCell<Option<Redacted<String>>>,
    summaries: RefCell<(String, String)>,
}

impl MultilineEditor {
    pub(super) fn new(row: &EditorRow) -> Self {
        let container = gtk::Box::new(gtk::Orientation::Vertical, 6);
        container.set_margin_start(12);
        container.set_margin_end(12);
        container.set_margin_top(8);
        container.set_margin_bottom(8);
        container.set_visible(false);

        let title = gtk::Label::new(None);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title.set_hexpand(true);
        title.set_xalign(0.0);
        let arrow = gtk::Image::from_icon_name("pan-end-symbolic");
        let heading = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        heading.append(&title);
        heading.append(&arrow);
        let toggle = gtk::ToggleButton::new();
        toggle.set_child(Some(&heading));
        toggle.add_css_class("flat");

        let text = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .input_hints(gtk::InputHints::PRIVATE | gtk::InputHints::NO_SPELLCHECK)
            .monospace(true)
            .accepts_tab(false)
            .build();
        text.buffer().set_enable_undo(false);
        let scrolled = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .min_content_height(72)
            .max_content_height(240)
            .propagate_natural_height(true)
            .child(&text)
            .build();

        let apply = gtk::Button::with_label(&gettext("Apply"));
        apply.add_css_class("suggested-action");
        apply.set_halign(gtk::Align::End);
        apply.set_sensitive(false);
        let area = gtk::Box::new(gtk::Orientation::Vertical, 6);
        area.append(&scrolled);
        area.append(&apply);

        let revealer = gtk::Revealer::builder()
            .visible(false)
            .transition_type(gtk::RevealerTransitionType::None)
            .child(&area)
            .build();
        container.append(&toggle);
        container.append(&revealer);

        let weak = row.downgrade();
        toggle.connect_toggled(move |toggle| {
            if let Some(row) = weak.upgrade()
                && let Some(multiline) = row.multiline()
            {
                let is_expanded = toggle.is_active();
                if is_expanded == multiline.is_expanded() {
                    return;
                }
                if !toggle.is_sensitive() || (!is_expanded && row.draft().is_some()) {
                    toggle.set_active(multiline.is_expanded());
                    if !is_expanded && let Some(editor) = row.editor() {
                        editor.edit_toast(&gettext(
                            "Apply or discard the edit before collapsing the value",
                        ));
                    }
                    return;
                }
                if let (Some(editor), Some(id)) = (row.editor(), row.id()) {
                    editor.set_expanded(id, is_expanded);
                }
                multiline.show_expanded(is_expanded);
            }
        });
        let weak = row.downgrade();
        apply.connect_clicked(move |_| {
            if let Some(row) = weak.upgrade() {
                // Applying disables the button that may currently own focus.
                row.focus_field();
                row.confirm();
            }
        });
        let weak = row.downgrade();
        text.buffer().connect_changed(move |_| {
            if let Some(row) = weak.upgrade()
                && let Some(multiline) = row.multiline()
            {
                multiline.apply.set_sensitive(row.draft().is_some());
                row.refresh_draft_actions();
            }
        });

        Self {
            container,
            toggle,
            title,
            arrow,
            revealer,
            text,
            apply,
            value: RefCell::default(),
            summaries: RefCell::default(),
        }
    }

    pub(super) fn widget(&self) -> &gtk::Box {
        &self.container
    }

    pub(super) fn reset(&self) {
        self.container.set_visible(false);
        self.value.replace(None);
        self.summaries.replace(Default::default());
        self.show_expanded(false);
        self.title.set_text("");
        self.toggle.reset_property(gtk::AccessibleProperty::Label);
        self.text.reset_property(gtk::AccessibleProperty::Label);
    }

    pub(super) fn bind(
        &self,
        row: &EditorRow,
        title: &str,
        assignment: &AssignmentRow,
        editor: &EditorView,
        is_hidden: bool,
    ) {
        self.summaries.replace((
            format!(
                "{title} · {}",
                ngettext("{count} line", "{count} lines", assignment.line_count)
                    .replace("{count}", &assignment.line_count.to_string())
            ),
            format!("{title} · {}", gettext("Hidden value")),
        ));
        let value = assignment.value.as_ref();
        let text = value.map(|value| value.expose().as_str());
        self.value.replace(
            value
                .filter(|value| value.expose().chars().nth(MAX_ROW_TEXT_CHARS).is_none())
                .cloned(),
        );
        self.container.set_visible(true);

        let is_editable = can_edit_value(text, editor.is_read_only());
        self.text.set_editable(is_editable);
        self.text.set_cursor_visible(is_editable);
        self.apply.set_visible(is_editable);
        self.text
            .update_property(&[gtk::accessible::Property::Label(title)]);
        if is_editable {
            self.text
                .reset_property(gtk::AccessibleProperty::Description);
        } else {
            describe_read_only(&self.text);
        }

        if is_editable && let Some(value) = value {
            row.bind_value(value);
        }
        self.set_hidden(row, editor, is_hidden);
    }

    pub(super) fn set_hidden(&self, row: &EditorRow, editor: &EditorView, is_hidden: bool) {
        let summaries = self.summaries.borrow();
        let summary = if is_hidden {
            &summaries.1
        } else {
            &summaries.0
        };
        self.title.set_text(summary);
        self.toggle
            .update_property(&[gtk::accessible::Property::Label(summary)]);
        if is_hidden {
            self.toggle
                .set_tooltip_text(Some(&gettext("Show the value to edit it")));
        } else {
            self.toggle.set_tooltip_text(Some(summary));
        }
        let can_expand = !is_hidden && self.value.borrow().is_some();
        self.toggle.set_sensitive(can_expand);
        self.arrow.set_visible(can_expand);
        self.show_expanded(can_expand && row.id().is_some_and(|id| editor.is_expanded(id)));
    }

    pub(super) fn is_expanded(&self) -> bool {
        self.revealer.reveals_child()
    }

    fn show_expanded(&self, is_expanded: bool) {
        self.revealer.set_reveal_child(is_expanded);
        self.revealer.set_visible(is_expanded);
        if is_expanded {
            if let Some(value) = self.value.borrow().as_ref() {
                self.set_text(&gtk_safe(value.expose()));
            }
        } else {
            self.set_text("");
        }
        self.toggle
            .update_state(&[gtk::accessible::State::Expanded(Some(is_expanded))]);
        self.arrow.set_icon_name(Some(if is_expanded {
            "pan-down-symbolic"
        } else {
            "pan-end-symbolic"
        }));
        self.toggle.set_active(is_expanded);
        self.apply.set_sensitive(false);
    }

    pub(super) fn focus_field(&self) -> bool {
        self.revealer.reveals_child() && self.text.grab_focus()
    }

    pub(super) fn text(&self) -> glib::GString {
        let buffer = self.text.buffer();
        let (start, end) = buffer.bounds();
        buffer.text(&start, &end, true)
    }

    pub(super) fn set_text(&self, text: &str) {
        self.text.buffer().set_text(text);
    }

    #[cfg(test)]
    pub(super) fn test_toggle(&self) -> &gtk::ToggleButton {
        &self.toggle
    }

    #[cfg(test)]
    pub(super) fn test_apply(&self) -> &gtk::Button {
        &self.apply
    }

    #[cfg(test)]
    pub(super) fn test_text_view(&self) -> &gtk::TextView {
        &self.text
    }
}

pub(super) fn can_edit_value(value: Option<&str>, is_read_only: bool) -> bool {
    !is_read_only
        && value.is_some_and(|text| {
            // GTK treats a decoded escaped CR as a paragraph break.
            !text.contains('\r') && matches!(gtk_safe(text), Cow::Borrowed(_))
        })
}

pub(super) fn normalize_draft(text: &str) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

#[cfg(test)]
mod tests {
    use envy::domain::{
        codec::decode,
        document::NodeKind,
        edit::{ConversionPolicy, SetValueOutcome, set_value},
        parser::parse,
        syntax::QuoteStyle,
    };

    use super::*;

    const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

    #[test]
    fn multiline_editing_requires_a_short_gtk_safe_value_without_cr() {
        let normal = format!("{SENTINEL}\n{SENTINEL}");
        assert!(can_edit_value(Some(&normal), false));
        assert!(!can_edit_value(Some(&normal), true));
        assert!(!can_edit_value(None, false));
        let escaped_cr = decode(QuoteStyle::Double, &format!("{normal}\\r"));
        assert!(!can_edit_value(Some(&escaped_cr), false));
        assert!(!can_edit_value(Some(&format!("{normal}\0")), false));
        assert!(!can_edit_value(
            Some(&normal.repeat(MAX_ROW_TEXT_CHARS)),
            false
        ));
        let at_limit = "a\n".repeat(MAX_ROW_TEXT_CHARS / 2);
        assert!(at_limit.chars().count() == MAX_ROW_TEXT_CHARS);
        assert!(can_edit_value(Some(&at_limit), false));
        let over_limit = format!("{at_limit}b");
        assert!(!can_edit_value(Some(&over_limit), false));
    }

    #[test]
    fn draft_line_endings_normalize_to_lf() {
        let mixed = format!("{SENTINEL}\r\n\r{SENTINEL}\n\r");
        let lf = format!("{SENTINEL}\n\n{SENTINEL}\n\n");
        assert!(normalize_draft(&mixed) == lf);
        assert!(matches!(normalize_draft(&lf), Cow::Borrowed(_)));
    }

    #[test]
    fn normalized_multiline_values_round_trip_with_identical_bytes() {
        let crlf = format!("NOTE=\"{SENTINEL}\r\n{SENTINEL}\"\r\nAFTER=1\r\n");
        for source in [
            include_bytes!("../../tests/fixtures/quoted-multiline.env").as_slice(),
            include_bytes!("../../tests/fixtures/only-cr.env").as_slice(),
            crlf.as_bytes(),
        ] {
            let mut document = parse(source.to_vec()).expect("valid fixture");
            let ids: Vec<_> = document
                .nodes()
                .iter()
                .filter_map(|node| {
                    matches!(node.kind(), NodeKind::Assignment(syntax) if syntax.is_multiline)
                        .then_some(node.id())
                })
                .collect();
            assert!(!ids.is_empty());
            for id in ids {
                let node = document.node(id).expect("assignment node");
                let NodeKind::Assignment(syntax) = node.kind() else {
                    panic!("expected an assignment");
                };
                let bytes = document.current_bytes(node).expect("node bytes");
                let raw = std::str::from_utf8(bytes)
                    .ok()
                    .and_then(|text| text.get(syntax.value_range.clone()))
                    .expect("valid value range");
                let display = decode(syntax.quote, raw);
                let outcome = set_value(
                    &mut document,
                    id,
                    &normalize_draft(&display),
                    ConversionPolicy::Reject,
                );
                assert!(outcome == Ok(SetValueOutcome::Unchanged));
                assert!(document.serialize() == source);
            }
        }
    }

    #[test]
    fn changed_multiline_value_preserves_crlf_and_surrounding_bytes() {
        let original =
            format!("# {SENTINEL}\r\nexport NOTE = \"first\r\nsecond\" # keep\r\nAFTER=1\r\n");
        let mut document = parse(original.into_bytes()).expect("valid document");
        let node = document
            .nodes()
            .iter()
            .find(|node| matches!(node.kind(), NodeKind::Assignment(syntax) if syntax.is_multiline))
            .expect("multiline assignment");
        let id = node.id();
        let draft = format!("{SENTINEL}\r\nsecond\rthird");
        let result = set_value(
            &mut document,
            id,
            &normalize_draft(&draft),
            ConversionPolicy::Reject,
        );
        assert!(matches!(result, Ok(SetValueOutcome::Applied(_))));
        let expected = format!(
            "# {SENTINEL}\r\nexport NOTE = \"{SENTINEL}\r\nsecond\r\nthird\" # keep\r\nAFTER=1\r\n"
        );
        assert!(document.serialize() == expected.as_bytes());
    }
}
