use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Arc,
};

use adw::{prelude::*, subclass::prelude::ObjectSubclassIsExt};
use envy::{
    domain::{
        document::{EnvDocument, NodeId},
        edit::EditCommand,
        parser::parse,
        paste::{MAX_PASTE_BYTES, PasteDecision, PasteEntry, PastePlan},
        redact::Redacted,
    },
    services::document_service::DocumentSession,
};
use gtk::{gdk, gio, glib};

use super::Window;
use crate::i18n::{gettext, ngettext};

const ACTION: &str = "paste-variables";
const MAX_PREVIEW_ROWS: usize = 200;
const MAX_WARNING_LINES: usize = 12;
const MAX_PREVIEW_CHARS: usize = 256;
// Each option is a widget row; a key repeated thousands of times would stall the dialog.
const MAX_REPLACE_TARGETS: usize = 100;
const CLIPBOARD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const TEXT_FORMATS: &[&str] = &["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"];

type Session = Rc<RefCell<DocumentSession>>;

enum ClipboardError {
    Empty,
    NonText,
    TooLarge,
    Read,
}

impl ClipboardError {
    fn message(self) -> String {
        match self {
            Self::Empty => gettext("The clipboard is empty"),
            Self::NonText => gettext("The clipboard does not contain text"),
            Self::TooLarge => gettext("Clipboard text exceeds the 1 MiB paste limit"),
            Self::Read => gettext("The clipboard could not be read"),
        }
    }
}

async fn read_clipboard(clipboard: gdk::Clipboard) -> Result<Redacted<String>, ClipboardError> {
    let formats = clipboard.formats();
    if formats.mime_types().is_empty() && formats.types().is_empty() {
        return Err(ClipboardError::Empty);
    }
    if !formats.contains_type(String::static_type())
        && !TEXT_FORMATS
            .iter()
            .any(|mime| formats.contain_mime_type(mime))
    {
        return Err(ClipboardError::NonText);
    }

    // read_text_future buffers the entire transfer before returning.
    let (stream, _) = clipboard
        .read_future(TEXT_FORMATS, glib::Priority::DEFAULT)
        .await
        .map_err(|_| ClipboardError::Read)?;
    read_bounded(&stream).await
}

async fn read_bounded(stream: &gio::InputStream) -> Result<Redacted<String>, ClipboardError> {
    let bytes = read_capped(stream).await;
    let _ = stream.close_future(glib::Priority::DEFAULT).await;
    let bytes = bytes?;
    if bytes.is_empty() {
        return Err(ClipboardError::Empty);
    }
    String::from_utf8(bytes)
        .map(Redacted::new)
        .map_err(|_| ClipboardError::NonText)
}

async fn read_capped(stream: &gio::InputStream) -> Result<Vec<u8>, ClipboardError> {
    let mut bytes = Vec::new();
    loop {
        let chunk = stream
            .read_bytes_future(
                (MAX_PASTE_BYTES + 1 - bytes.len()).min(64 * 1024),
                glib::Priority::DEFAULT,
            )
            .await
            .map_err(|_| ClipboardError::Read)?;
        if chunk.is_empty() {
            break;
        }
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_PASTE_BYTES {
            return Err(ClipboardError::TooLarge);
        }
    }
    Ok(bytes)
}

struct PreviewRow {
    line: usize,
    key: Redacted<String>,
    value: Redacted<String>,
    occurrences: Arc<[NodeId]>,
    is_repeated: bool,
}

impl PreviewRow {
    fn new(entry: &PasteEntry) -> Self {
        Self {
            line: entry.line,
            key: Redacted::new(truncate(entry.key.expose())),
            value: preview_value(entry.assignment.expose()),
            occurrences: Arc::clone(&entry.occurrences),
            is_repeated: entry.is_duplicate_in_paste,
        }
    }

    fn widget(self) -> (gtk::Box, gtk::Label, Redacted<String>) {
        let row = gtk::Box::new(gtk::Orientation::Vertical, 3);
        let key = label(self.key.expose());
        key.add_css_class("heading");
        row.append(&key);
        let mut tags = vec![gettext("Line {line}").replace("{line}", &self.line.to_string())];
        tags.push(if self.occurrences.is_empty() {
            gettext("New")
        } else {
            gettext("Existing key ({count})")
                .replace("{count}", &self.occurrences.len().to_string())
        });
        if self.is_repeated {
            tags.push(gettext("Repeated in paste"));
        }
        row.append(&label(&tags.join(" · ")));
        let value = label(&gettext("Hidden value"));
        value.set_ellipsize(gtk::pango::EllipsizeMode::End);
        value.set_wrap(false);
        row.append(&value);
        (row, value, self.value)
    }
}

fn preview_value(assignment: &[u8]) -> Redacted<String> {
    let value = parse(assignment.to_vec()).ok().and_then(|document| {
        let node = document.nodes().first()?;
        let envy::domain::document::NodeKind::Assignment(syntax) = node.kind() else {
            return None;
        };
        let value = std::str::from_utf8(assignment.get(syntax.value_range.clone())?).ok()?;
        let mut lines = value.splitn(2, ['\r', '\n']);
        let line = lines.next()?;
        let mut first = truncate(line).replace('\0', "�");
        if lines.next().is_some() && !first.ends_with('…') {
            first.push('…');
        }
        Some(first)
    });
    Redacted::new(value.unwrap_or_default())
}

/// Pango lays out a whole paragraph even when it ellipsizes, so a hostile
/// clipboard with a huge key or value would freeze the dialog.
fn truncate(text: &str) -> String {
    let mut chars = text.chars();
    let mut shown: String = chars.by_ref().take(MAX_PREVIEW_CHARS).collect();
    if chars.next().is_some() {
        shown.push('…');
    }
    shown
}

#[derive(Default)]
struct PasteChoices {
    decisions: HashMap<usize, Option<PasteDecision>>,
    is_partial_confirmed: bool,
}

struct ConfirmedPaste {
    decisions: Vec<(usize, PasteDecision)>,
    is_partial_confirmed: bool,
}

impl PasteChoices {
    fn has_repeated_replacement(&self) -> bool {
        let mut replacements = HashSet::new();
        self.decisions.values().any(|decision| {
            matches!(decision, Some(PasteDecision::ReplaceOccurrence(id)) if !replacements.insert(id))
        })
    }

    fn confirm(&self) -> Option<ConfirmedPaste> {
        let decisions = self
            .decisions
            .iter()
            .map(|(&line, &decision)| Some((line, decision?)))
            .collect::<Option<Vec<_>>>()?;
        Some(ConfirmedPaste {
            decisions,
            is_partial_confirmed: self.is_partial_confirmed,
        })
    }
}

struct ChoiceControls {
    choices: Rc<RefCell<PasteChoices>>,
    dialog: glib::WeakRef<adw::AlertDialog>,
    conflict: gtk::Label,
    has_entries: bool,
    needs_partial_confirmation: bool,
    has_hidden_choices: bool,
}

impl ChoiceControls {
    fn refresh(&self) {
        let choices = self.choices.borrow();
        let has_conflict = choices.has_repeated_replacement();
        self.conflict.set_visible(has_conflict);
        if let Some(dialog) = self.dialog.upgrade() {
            dialog.set_response_enabled(
                "apply",
                self.has_entries
                    && !has_conflict
                    && !self.has_hidden_choices
                    && (!self.needs_partial_confirmation || choices.is_partial_confirmed)
                    && choices.decisions.values().all(Option::is_some),
            );
        }
    }

    fn dropdown(
        self: &Rc<Self>,
        line: usize,
        key: &str,
        options: &DecisionOptions,
    ) -> gtk::DropDown {
        let control = gtk::DropDown::builder()
            .model(&options.labels)
            .selected(0)
            .build();
        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(|_, item| {
            if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
                item.set_child(Some(&label("")));
            }
        });
        factory.connect_bind(|_, item| {
            if let Some(item) = item.downcast_ref::<gtk::ListItem>()
                && let Some(label) = item.child().and_downcast::<gtk::Label>()
                && let Some(choice) = item.item().and_downcast::<gtk::StringObject>()
            {
                label.set_label(&choice.string());
            }
        });
        control.set_factory(Some(&factory));
        control.set_widget_name(&format!("envy-paste-decision-{line}"));
        // Screen readers move between dropdowns without the visual row context.
        let title = gettext("Action for {key}, pasted line {line}")
            .replace("{key}", key)
            .replace("{line}", &line.to_string());
        control.update_property(&[gtk::accessible::Property::Label(&title)]);
        self.choices.borrow_mut().decisions.insert(line, None);
        let controls = Rc::clone(self);
        let targets = Rc::clone(&options.targets);
        control.connect_selected_notify(move |control| {
            let decision = match control.selected() {
                0 => None,
                1 => Some(PasteDecision::Add),
                selected => usize::try_from(selected)
                    .ok()
                    .and_then(|selected| selected.checked_sub(2))
                    .and_then(|index| targets.get(index))
                    .copied()
                    .map(PasteDecision::ReplaceOccurrence),
            };
            controls
                .choices
                .borrow_mut()
                .decisions
                .insert(line, decision);
            controls.refresh();
        });
        control
    }
}

/// Labels and replacement targets built in one pass, so a skipped occurrence
/// can never shift an occurrence label onto a different node.
struct DecisionOptions {
    labels: gtk::StringList,
    targets: Rc<[NodeId]>,
}

fn decision_options(occurrences: &[NodeId], lines: &HashMap<NodeId, usize>) -> DecisionOptions {
    let labels = gtk::StringList::new(&[&gettext("Choose…"), &gettext("Add as new")]);
    let mut targets = Vec::new();
    for (index, id) in occurrences.iter().take(MAX_REPLACE_TARGETS).enumerate() {
        if let Some(line) = lines.get(id) {
            labels.append(
                &gettext("Replace occurrence {occurrence} of {total} (line {line})")
                    .replace("{occurrence}", &(index + 1).to_string())
                    .replace("{total}", &occurrences.len().to_string())
                    .replace("{line}", &line.to_string()),
            );
            targets.push(*id);
        }
    }
    DecisionOptions {
        labels,
        targets: targets.into(),
    }
}

struct Preview {
    rows: Vec<PreviewRow>,
    added: usize,
    existing: usize,
    ignored: usize,
    invalid: usize,
    invalid_sample: Vec<usize>,
    occurrence_lines: HashMap<NodeId, usize>,
    has_hidden_choices: bool,
}

impl Preview {
    fn new(document: &EnvDocument, text: &str) -> Option<Self> {
        let plan = PastePlan::new(document, text).ok()?;
        let added = plan
            .entries()
            .iter()
            .filter(|entry| entry.decision == Some(PasteDecision::Add))
            .count();
        let needs_choices = plan
            .entries()
            .iter()
            .take(MAX_PREVIEW_ROWS)
            .any(|entry| entry.decision.is_none());
        Some(Self {
            occurrence_lines: if needs_choices {
                document.node_lines().collect()
            } else {
                HashMap::new()
            },
            has_hidden_choices: plan
                .entries()
                .iter()
                .skip(MAX_PREVIEW_ROWS)
                .any(|entry| entry.decision.is_none()),
            rows: plan
                .entries()
                .iter()
                .take(MAX_PREVIEW_ROWS)
                .map(PreviewRow::new)
                .collect(),
            added,
            existing: plan.entries().len() - added,
            ignored: plan.ignored_lines(),
            invalid: plan.invalid_lines().len(),
            invalid_sample: plan
                .invalid_lines()
                .iter()
                .take(MAX_WARNING_LINES)
                .copied()
                .collect(),
        })
    }

    fn dialog(self) -> (adw::AlertDialog, Rc<RefCell<PasteChoices>>) {
        let dialog = adw::AlertDialog::new(Some(&gettext("Paste Variables")), None);
        dialog.add_responses(&[("cancel", &gettext("Cancel")), ("apply", &gettext("Apply"))]);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        dialog.set_response_appearance("apply", adw::ResponseAppearance::Suggested);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
        let conflict = label(&gettext("Two pasted variables replace the same line"));
        conflict.set_widget_name("envy-paste-replacement-conflict");
        let controls = Rc::new(ChoiceControls {
            choices: Rc::default(),
            dialog: dialog.downgrade(),
            conflict,
            has_entries: !self.rows.is_empty(),
            needs_partial_confirmation: self.invalid > 0,
            has_hidden_choices: self.has_hidden_choices,
        });
        let summary = gettext("Assignments to add: {add}\nExisting keys: {existing}\nIgnored comment and blank lines: {ignored}\nInvalid lines: {invalid}")
            .replace("{add}", &self.added.to_string())
            .replace("{existing}", &self.existing.to_string())
            .replace("{ignored}", &self.ignored.to_string())
            .replace("{invalid}", &self.invalid.to_string());
        content.append(&label(&summary));
        if self.invalid > 0 {
            let mut lines = self
                .invalid_sample
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            if self.invalid > self.invalid_sample.len() {
                lines.push_str(", …");
            }
            let warning = ngettext(
                // Translators: {lines} is a list of line numbers.
                "Line {lines} cannot be read",
                "Lines {lines} cannot be read",
                self.invalid,
            );
            content.append(&label(&warning.replace("{lines}", &lines)));
            let partial = gtk::CheckButton::new();
            let confirmation = gettext("Insert only the valid assignments");
            partial.set_child(Some(&label(&confirmation)));
            partial.update_property(&[gtk::accessible::Property::Label(&confirmation)]);
            partial.set_widget_name("envy-paste-confirm-partial");
            let controls = Rc::clone(&controls);
            partial.connect_toggled(move |partial| {
                controls.choices.borrow_mut().is_partial_confirmed = partial.is_active();
                controls.refresh();
            });
            content.append(&partial);
        }
        if self.has_hidden_choices {
            content.append(&label(&gettext(
                "Paste fewer variables to choose how to handle existing keys",
            )));
        }
        if self.rows.is_empty() {
            content.append(&label(&gettext("There are no assignments to paste")));
        }
        content.append(&controls.conflict);

        if !self.rows.is_empty() {
            let show = adw::SwitchRow::new();
            show.set_title(&gettext("Show values"));
            show.set_widget_name("envy-paste-show-values");
            let group = adw::PreferencesGroup::new();
            group.add(&show);
            content.append(&group);

            let list = gtk::Box::new(gtk::Orientation::Vertical, 12);
            let more = self.added + self.existing - self.rows.len();
            let mut values = Vec::new();
            // Repeated pasted keys share the same list of replacement targets.
            let mut models = HashMap::new();
            for preview in self.rows {
                let choice = preview.occurrences.first().map(|&id| {
                    let options = models.entry(id).or_insert_with(|| {
                        decision_options(&preview.occurrences, &self.occurrence_lines)
                    });
                    controls.dropdown(preview.line, preview.key.expose(), options)
                });
                let (row, value_label, value) = preview.widget();
                if let Some(choice) = choice {
                    row.append(&choice);
                }
                list.append(&row);
                values.push((value_label, value));
            }
            if more > 0 {
                content.append(&label(
                    &gettext("Additional assignments: {count}")
                        .replace("{count}", &more.to_string()),
                ));
            }
            let hidden = gettext("Hidden value");
            show.connect_active_notify(move |show| {
                for (label, value) in &values {
                    label.set_label(if show.is_active() {
                        value.expose()
                    } else {
                        &hidden
                    });
                }
            });

            let scroll = gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Never)
                .min_content_height(120)
                .max_content_height(240)
                .propagate_natural_height(true)
                .focusable(true)
                .child(&list)
                .build();
            scroll.update_property(&[gtk::accessible::Property::Label(&gettext(
                "Pasted assignments",
            ))]);
            content.append(&scroll);
        }
        dialog.set_extra_child(Some(&content));
        controls.refresh();
        (dialog, Rc::clone(&controls.choices))
    }
}

fn label(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .build()
}

fn can_paste(session: &DocumentSession) -> bool {
    !session.is_read_only()
        && !session.is_protected()
        && !session.is_saving()
        && session.document().is_some()
}

impl Window {
    pub(super) fn install_paste_action(&self) {
        let action = gio::SimpleAction::new(ACTION, None);
        action.set_enabled(false);
        let window = self.downgrade();
        action.connect_activate(move |_, _| {
            if let Some(window) = window.upgrade() {
                let clipboard = window.clipboard();
                // A clipboard owner that never finishes the transfer must not
                // leave the action disabled; dropping the read cancels it.
                window.begin_paste(async move {
                    glib::future_with_timeout(CLIPBOARD_TIMEOUT, read_clipboard(clipboard))
                        .await
                        .unwrap_or(Err(ClipboardError::Read))
                });
            }
        });
        self.add_action(&action);
    }

    pub(super) fn refresh_paste_action(&self, session: Option<&DocumentSession>) {
        if let Some(action) = self
            .lookup_action(ACTION)
            .and_downcast::<gio::SimpleAction>()
        {
            action.set_enabled(
                !self.imp().is_paste_pending.get()
                    && !self.has_modal_shortcut_block()
                    && session.is_some_and(can_paste),
            );
        }
    }

    fn set_paste_pending(&self, pending: bool) {
        self.imp().is_paste_pending.set(pending);
        let session = self.session();
        let session = session.as_ref().map(|session| session.borrow());
        self.refresh_paste_action(session.as_deref());
        self.resume_workspace_redirect();
    }

    fn current_paste_session(&self, original: &Session) -> bool {
        self.is_visible()
            && !self.is_destroyed()
            // The paste dialog may still be closing here, so only a destination
            // chooser blocks applying it.
            && !self.imp().is_choosing_destination.get()
            && self
                .session()
                .is_some_and(|current| Rc::ptr_eq(&current, original))
            && can_paste(&original.borrow())
    }

    fn begin_paste(
        &self,
        read: impl Future<Output = Result<Redacted<String>, ClipboardError>> + 'static,
    ) {
        let Some(session) = self
            .session()
            .filter(|session| self.current_paste_session(session))
        else {
            return;
        };
        if self.has_modal_shortcut_block() || self.imp().is_paste_pending.get() {
            return;
        }
        // Rebuilding the rows after Apply would drop an open draft silently (D-42).
        let editor = self.imp().editor.borrow().clone();
        if !editor.is_none_or(|editor| editor.confirm_open_drafts()) {
            self.toast(&gettext("Finish editing the value before pasting."));
            return;
        }
        self.set_paste_pending(true);
        let window = self.downgrade();
        let weak_session = Rc::downgrade(&session);
        drop(session);
        glib::spawn_future_local(async move {
            let text = read.await;
            let Some(current) = window.upgrade() else {
                return;
            };
            let Some(session) = weak_session.upgrade() else {
                current.set_paste_pending(false);
                return;
            };
            if !current.current_paste_session(&session) || current.visible_dialog().is_some() {
                current.set_paste_pending(false);
                return;
            }
            let text = match text {
                Ok(text) => text,
                Err(error) => {
                    current.set_paste_pending(false);
                    current.toast(&error.message());
                    return;
                }
            };
            let (Some(document), revision) = paste_snapshot(&session) else {
                current.set_paste_pending(false);
                return;
            };
            drop(current);
            let preview =
                gio::spawn_blocking(move || (Preview::new(&document, text.expose()), text)).await;
            let Some(current) = window.upgrade() else {
                return;
            };
            current.set_paste_pending(false);
            if !current.current_paste_session(&session) || current.visible_dialog().is_some() {
                return;
            }
            if session.borrow().revision() != revision {
                current.toast(&gettext(
                    "The document changed. Paste again to refresh the preview.",
                ));
                return;
            }
            let Ok((Some(preview), text)) = preview else {
                current.toast(&gettext("The paste preview could not be created"));
                return;
            };
            let (dialog, choices) = preview.dialog();
            let response = dialog.clone().choose_future(Some(&current));
            drop(current);
            if response.await == "apply"
                && dialog.is_response_enabled("apply")
                && let Some(confirmed) = choices.borrow().confirm()
                && let Some(current) = window.upgrade()
            {
                current.confirm_paste(&session, revision, text, confirmed, &dialog);
            }
        });
    }

    fn confirm_paste(
        &self,
        session: &Session,
        revision: u64,
        text: Redacted<String>,
        confirmed: ConfirmedPaste,
        dialog: &adw::AlertDialog,
    ) {
        if !self.paste_still_current(session, revision)
            || self
                .visible_dialog()
                .is_some_and(|visible| visible != *dialog.upcast_ref::<adw::Dialog>())
        {
            return;
        }
        let (Some(document), _) = paste_snapshot(session) else {
            return;
        };
        self.set_paste_pending(true);
        let window = self.downgrade();
        let session = Rc::clone(session);
        glib::spawn_future_local(async move {
            let ConfirmedPaste {
                decisions,
                is_partial_confirmed,
            } = confirmed;
            let staged = gio::spawn_blocking(move || {
                let mut plan = PastePlan::new(&document, text.expose())?;
                for (line, decision) in decisions {
                    plan.decide(line, decision)?;
                }
                if is_partial_confirmed {
                    plan.confirm_partial();
                }
                plan.finish()
            })
            .await;
            let Some(window) = window.upgrade() else {
                return;
            };
            window.set_paste_pending(false);
            if !window.paste_still_current(&session, revision) {
                return;
            }
            let commands = staged
                .ok()
                .and_then(Result::ok)
                .and_then(|paste| session.borrow_mut().apply_paste(paste).ok());
            let Some(commands) = commands else {
                window.toast(&gettext("The variables could not be pasted"));
                return;
            };
            let Some(EditCommand::Batch(commands)) = commands else {
                window.toast(&gettext("No variables changed"));
                return;
            };
            let mut added = 0;
            let mut replaced = 0;
            for command in commands {
                match command {
                    EditCommand::InsertAssignment { .. } => added += 1,
                    EditCommand::SetValue { .. } => replaced += 1,
                    _ => {}
                }
            }
            if let Some(editor) = window.imp().editor.borrow().as_ref() {
                let selected = editor.selected_id();
                let scroll = editor.scroll_value();
                editor.rebuild_rows(session.borrow().document());
                editor.select_visible(selected);
                editor.restore_scroll(scroll);
            }
            window.refresh_status();
            window.toast(
                &gettext("{added} added, {replaced} replaced")
                    .replace("{added}", &added.to_string())
                    .replace("{replaced}", &replaced.to_string()),
            );
        });
    }

    fn paste_still_current(&self, session: &Session, revision: u64) -> bool {
        if !self.is_visible() || self.is_destroyed() {
            return false;
        }
        if !self.current_paste_session(session) {
            self.toast(&gettext("This file can no longer be edited"));
            return false;
        }
        if session.borrow().revision() != revision {
            self.toast(&gettext(
                "The document changed. Paste again to refresh the preview.",
            ));
            return false;
        }
        true
    }

    #[cfg(test)]
    pub(super) fn preview_paste_text(&self, text: String) {
        self.begin_paste(async { Ok(Redacted::new(text)) });
    }

    /// Runs the bounded clipboard reader over in-memory bytes, so tests never
    /// touch the desktop clipboard.
    #[cfg(test)]
    pub(super) fn preview_paste_stream(&self, bytes: Vec<u8>) {
        let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(bytes));
        self.begin_paste(async move { read_bounded(stream.upcast_ref()).await });
    }
}

fn paste_snapshot(session: &Session) -> (Option<EnvDocument>, u64) {
    let session = session.borrow();
    (session.document().cloned(), session.revision())
}
