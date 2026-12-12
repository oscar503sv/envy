//! Comparison panel with a sibling `.env.example` (ENV-T065, D-18).
//!
//! The panel shows keys only. The example is read off the main thread through
//! the normal storage limits, parsed by the regular parser and reduced to a
//! value-free [`ReferenceKeys`] set before it reaches this module. Adding a missing key goes through the editor's normal insertion
//! pipeline with an empty value, so it is a single undoable edit and nothing
//! reaches disk until the user saves.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

use adw::prelude::*;
use envy::{
    domain::{
        compare::{KeyComparison, KeyPresence, ReferenceKeys},
        display_name::is_spoofing_char,
        dotenv_name::{EXAMPLE_FILE_NAME, is_example_name},
    },
    infrastructure::gio_storage::{GioStorage, portal_relative_path},
    services::{
        document_service::DocumentSession,
        example_comparison::{ExampleError, compare_with_example, load_example_keys},
        storage::ResourceRef,
    },
};
use glib::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib};

use super::Window;
use crate::i18n::{gettext, ngettext};
use crate::ui::assignment_row::gtk_safe;

pub(super) const COMPARE_ACTION: &str = "compare-example";
/// A hostile example can hold hundreds of thousands of keys; the list is not
/// virtualized and is rebuilt on every edit, so each section is capped.
pub(super) const MAX_SECTION_ROWS: usize = 500;

/// What the panel currently has to say about the example file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Availability {
    Loading,
    Ready,
    Missing,
    Unreadable(ExampleError),
    /// Inside Flatpak the loose file may not expose its siblings. Offer the
    /// portal folder chooser instead of failing (T054 note).
    PortalChooseFolder,
    /// The chosen folder does not contain a file with the current name.
    PortalFolderMismatch,
    /// The current resource is not a local path, so siblings cannot be read.
    NotLocal,
}

pub(super) struct ExampleComparison {
    dialog: adw::Dialog,
    body: gtk::Box,
    file: gio::File,
    is_portal: bool,
    reference: RefCell<Option<Rc<ReferenceKeys>>>,
    availability: Cell<Availability>,
    chosen_folder: RefCell<Option<gio::File>>,
    load_serial: Cell<u64>,
    revision: Cell<u64>,
    confirmation: RefCell<glib::WeakRef<adw::AlertDialog>>,
    is_confirming: Cell<bool>,
    is_refreshing: Cell<bool>,
    last_comparison: RefCell<KeyComparison>,
}

impl ExampleComparison {
    fn new(file: gio::File) -> Self {
        let (dialog, body) = build_dialog();
        let is_portal = file
            .path()
            .is_some_and(|path| portal_relative_path(&path).is_some());
        Self {
            dialog,
            body,
            file,
            is_portal,
            reference: RefCell::new(None),
            availability: Cell::new(Availability::Loading),
            chosen_folder: RefCell::new(None),
            load_serial: Cell::new(0),
            revision: Cell::new(u64::MAX),
            confirmation: RefCell::new(glib::WeakRef::new()),
            is_confirming: Cell::new(false),
            is_refreshing: Cell::new(false),
            last_comparison: RefCell::new(KeyComparison::default()),
        }
    }

    fn example_resource(&self) -> Option<ResourceRef> {
        if let Some(folder) = self.chosen_folder.borrow().as_ref() {
            return Some(resource_for(&folder.child(EXAMPLE_FILE_NAME)));
        }
        self.file
            .parent()
            .map(|folder| resource_for(&folder.child(EXAMPLE_FILE_NAME)))
    }

    fn start_load(&self, window: &Window, resource: ResourceRef, show_loading: bool) {
        self.is_refreshing.set(true);
        let serial = self.load_serial.get().wrapping_add(1);
        self.load_serial.set(serial);
        if show_loading {
            self.availability.set(Availability::Loading);
            self.reference.replace(None);
            self.rebuild(window);
        }

        let weak = window.downgrade();
        let dialog = self.dialog.downgrade();
        glib::spawn_future_local(async move {
            let storage: Arc<GioStorage> = Arc::new(GioStorage);
            let outcome =
                gio::spawn_blocking(move || load_example_keys(storage.as_ref(), &resource))
                    .await
                    .ok();
            if let (Some(window), Some(dialog)) = (weak.upgrade(), dialog.upgrade()) {
                window.finish_example_load(&dialog, serial, outcome);
            }
        });
    }

    fn rebuild(&self, window: &Window) {
        if let Some(session) = window.session() {
            self.revision.set(session.borrow().revision());
        }
        clear(&self.body);
        match self.availability.get() {
            Availability::Loading => {
                self.add_status(&gettext("Reading .env.example…"));
            }
            Availability::Ready => self.rebuild_sections(window),
            Availability::Missing => {
                let text = if self.chosen_folder.borrow().is_some() {
                    gettext("The chosen folder does not contain a .env.example file.")
                } else {
                    gettext("There is no .env.example file in this folder.")
                };
                self.add_status(&text);
            }
            Availability::Unreadable(error) => self.add_status(&error_message(error)),
            Availability::PortalChooseFolder => self.add_status(&gettext(
                "Envy cannot access this file's folder inside Flatpak. Choose the folder that contains this file to compare with its .env.example.",
            )),
            Availability::PortalFolderMismatch => self.add_status(&gettext(
                "The chosen folder does not contain this file. Choose the folder that contains it.",
            )),
            Availability::NotLocal => {
                self.add_status(&gettext("Comparison is available for local files only."));
            }
        }
        if self.needs_folder_choice() {
            self.body.append(&self.choose_folder_button(window));
        }
    }

    fn needs_folder_choice(&self) -> bool {
        // A portal file can always be pointed at another folder, even when the
        // first choice has no example or is the wrong one.
        self.is_portal && !matches!(self.availability.get(), Availability::Ready)
    }

    fn rebuild_sections(&self, window: &Window) {
        let reference = self.reference.borrow().clone();
        let Some(reference) = reference else {
            return;
        };
        let Some(session) = window.session() else {
            self.add_status(&gettext("No document is open."));
            return;
        };
        let (comparison, can_add) = {
            let session = session.borrow();
            let Some(document) = session.document() else {
                self.add_status(&gettext("This file cannot be compared."));
                return;
            };
            let can_add =
                !session.is_read_only() && !session.is_protected() && !session.is_saving();
            (compare_with_example(document, &reference), can_add)
        };
        self.last_comparison.replace(comparison.clone());

        self.add_status(&gettext(
            "Keys only. Values from either file are never shown.",
        ));
        self.add_section(window, &gettext("Missing"), &comparison.missing, can_add);
        self.add_section(
            window,
            &gettext("Only in current file"),
            &comparison.only_in_current,
            false,
        );
        self.add_section(window, &gettext("In both"), &comparison.in_both, false);
    }

    fn add_status(&self, text: &str) {
        let label = gtk::Label::new(Some(text));
        label.set_xalign(0.0);
        label.set_wrap(true);
        label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        label.add_css_class("dim-label");
        self.body.append(&label);
    }

    fn add_section(&self, window: &Window, title: &str, entries: &[KeyPresence], can_add: bool) {
        let heading = gtk::Label::new(Some(title));
        heading.set_xalign(0.0);
        heading.add_css_class("heading");
        self.body.append(&heading);

        if entries.is_empty() {
            let none = gtk::Label::new(Some(&gettext("None")));
            none.set_xalign(0.0);
            none.add_css_class("dim-label");
            self.body.append(&none);
            return;
        }

        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("boxed-list");
        for entry in entries.iter().take(MAX_SECTION_ROWS) {
            let row = adw::ActionRow::builder()
                .title(isolated_key(entry.key.expose()))
                .use_markup(false)
                .build();
            if can_add {
                row.set_activatable(true);
                row.add_suffix(&gtk::Image::from_icon_name("list-add-symbolic"));
                let action = gettext("Add this key with an empty value");
                row.set_tooltip_text(Some(&action));
                row.upcast_ref::<gtk::Widget>()
                    .update_property(&[gtk::accessible::Property::Description(&action)]);
                let key = entry.key.expose().clone();
                let weak = window.downgrade();
                row.connect_activated(move |_| {
                    if let Some(window) = weak.upgrade() {
                        window.confirm_example_insert(key.clone());
                    }
                });
            }
            list.append(&row);
        }
        self.body.append(&list);
        let hidden = entries.len().saturating_sub(MAX_SECTION_ROWS);
        if hidden > 0 {
            self.add_status(
                &ngettext(
                    "{count} more key is not shown.",
                    "{count} more keys are not shown.",
                    hidden,
                )
                .replace("{count}", &hidden.to_string()),
            );
        }
    }

    fn choose_folder_button(&self, window: &Window) -> gtk::Button {
        let button = gtk::Button::with_label(&gettext("Choose Folder…"));
        button.add_css_class("pill");
        let weak = window.downgrade();
        button.connect_clicked(move |_| {
            if let Some(window) = weak.upgrade() {
                window.choose_example_folder();
            }
        });
        button
    }

    #[cfg(test)]
    fn body_text(&self) -> Vec<String> {
        let mut texts = Vec::new();
        collect_labels(self.body.upcast_ref(), &mut texts);
        texts
    }

    #[cfg(test)]
    fn section_keys(&self) -> (Vec<String>, Vec<String>, Vec<String>) {
        let comparison = self.last_comparison.borrow();
        let keys = |entries: &[KeyPresence]| {
            entries
                .iter()
                .map(|entry| entry.key.expose().clone())
                .collect()
        };
        (
            keys(&comparison.missing),
            keys(&comparison.only_in_current),
            keys(&comparison.in_both),
        )
    }
}

impl Window {
    pub(super) fn install_example_comparison_action(&self) {
        let action = gio::SimpleAction::new(COMPARE_ACTION, None);
        action.set_enabled(false);
        let weak = self.downgrade();
        action.connect_activate(move |_, _| {
            if let Some(window) = weak.upgrade() {
                window.open_example_comparison();
            }
        });
        self.add_action(&action);
    }

    pub(super) fn open_example_comparison(&self) {
        if let Some(state) = self.imp().comparison.borrow().as_ref() {
            state.dialog.present(Some(self));
            return;
        }
        let Some(session) = self.session() else {
            return;
        };
        let resource = session.borrow().resource().clone();
        let file = gio::File::for_uri(resource.uri());
        if !self.compareable_name(&file) {
            return;
        }
        let is_local = file.has_uri_scheme("file") && file.path().is_some();
        let state = ExampleComparison::new(file.clone());
        let dialog = state.dialog.clone();
        let weak = self.downgrade();
        dialog.connect_closed(move |_| {
            if let Some(window) = weak.upgrade() {
                window.imp().comparison.replace(None);
            }
        });
        self.imp().comparison.replace(Some(state));
        dialog.present(Some(self));

        if !is_local {
            if let Some(state) = self.imp().comparison.borrow().as_ref() {
                state.availability.set(Availability::NotLocal);
                state.rebuild(self);
            }
            return;
        }
        self.start_example_load();
    }

    /// Refreshes an open panel after edits, undo or a reload. Cheap enough to
    /// call from every status refresh; only a new session revision rebuilds.
    pub(super) fn refresh_example_comparison(&self) {
        let Some(session) = self.session() else {
            self.close_example_comparison();
            return;
        };
        let (revision, file) = {
            let session = session.borrow();
            (
                session.revision(),
                gio::File::for_uri(session.resource().uri()),
            )
        };
        let mut should_close = false;
        {
            let comparison = self.imp().comparison.borrow();
            let Some(state) = comparison.as_ref() else {
                return;
            };
            if !state.dialog.is_visible() {
                return;
            }
            if !file.equal(&state.file) {
                // The panel belongs to the document it was opened for.
                should_close = true;
            } else if state.revision.get() != revision {
                state.rebuild(self);
            }
        }
        if should_close {
            self.close_example_comparison();
        }
    }

    fn close_example_comparison(&self) {
        let (dialog, confirmation) = self
            .imp()
            .comparison
            .borrow()
            .as_ref()
            .map(|state| {
                (
                    Some(state.dialog.clone()),
                    state.confirmation.borrow().upgrade(),
                )
            })
            .unwrap_or_default();
        if let Some(confirmation) = confirmation {
            confirmation.force_close();
        }
        if let Some(dialog) = dialog {
            dialog.close();
        }
    }

    fn start_example_load(&self) {
        let comparison = self.imp().comparison.borrow();
        let Some(state) = comparison.as_ref() else {
            return;
        };
        let Some(resource) = state.example_resource() else {
            state.availability.set(Availability::NotLocal);
            state.rebuild(self);
            return;
        };
        state.start_load(self, resource, true);
    }

    pub(super) fn reload_visible_example(&self) {
        let comparison = self.imp().comparison.borrow();
        if let Some(state) = comparison.as_ref()
            && state.dialog.is_visible()
            && !state.is_confirming.get()
            && !state.is_refreshing.get()
            && !self.imp().is_choosing_example_folder.get()
            && !matches!(
                state.availability.get(),
                Availability::NotLocal | Availability::Loading
            )
            && let Some(resource) = state.example_resource()
        {
            state.start_load(self, resource, false);
        }
    }

    fn finish_example_load(
        &self,
        dialog: &adw::Dialog,
        serial: u64,
        outcome: Option<Result<ReferenceKeys, ExampleError>>,
    ) {
        let comparison = self.imp().comparison.borrow();
        let Some(state) = comparison.as_ref() else {
            return;
        };
        if state.dialog != *dialog || state.load_serial.get() != serial {
            return;
        }
        state.is_refreshing.set(false);
        let (availability, reference) = match outcome {
            Some(Ok(keys)) => (Availability::Ready, Some(Rc::new(keys))),
            Some(Err(error)) if state.is_portal && error.may_need_folder_access() => {
                (Availability::PortalChooseFolder, None)
            }
            Some(Err(ExampleError::Missing)) => (Availability::Missing, None),
            Some(Err(error)) => (Availability::Unreadable(error), None),
            None => (Availability::Unreadable(ExampleError::Unavailable), None),
        };
        if availability == state.availability.get() && *state.reference.borrow() == reference {
            return;
        }
        state.reference.replace(reference);
        state.availability.set(availability);
        state.rebuild(self);
    }

    fn confirm_example_insert(&self, key: String) {
        // The answer must apply to the document the panel showed, at the
        // revision where the key was missing.
        let Some(target) = self.session().map(|session| {
            let session = session.borrow();
            (session.resource().uri().to_owned(), session.revision())
        }) else {
            return;
        };
        // One question at a time, so a double activation cannot stack two
        // confirmations for the same key.
        let is_confirming = self
            .imp()
            .comparison
            .borrow()
            .as_ref()
            .is_none_or(|state| state.is_confirming.replace(true));
        if is_confirming {
            return;
        }
        let heading =
            gettext("Add {key} with an empty value?").replace("{key}", &isolated_key(&key));
        let dialog = adw::AlertDialog::new(
            Some(&heading),
            Some(&gettext(
                "The key is added to the document without saving. Undo restores the previous file.",
            )),
        );
        dialog.add_responses(&[("cancel", &gettext("Cancel")), ("add", &gettext("Add"))]);
        dialog.set_default_response(Some("add"));
        dialog.set_close_response("cancel");
        dialog.set_response_appearance("add", adw::ResponseAppearance::Suggested);
        if let Some(state) = self.imp().comparison.borrow().as_ref() {
            state.confirmation.replace(dialog.downgrade());
        }
        let weak = self.downgrade();
        dialog.connect_response(None, move |_, response| {
            if response == "add"
                && let Some(window) = weak.upgrade()
            {
                window.insert_example_key(&key, &target);
            }
        });
        // `closed` also fires after a forced close, which emits no response.
        let weak = self.downgrade();
        dialog.connect_closed(move |_| {
            if let Some(window) = weak.upgrade()
                && let Some(state) = window.imp().comparison.borrow().as_ref()
            {
                state.is_confirming.set(false);
            }
        });
        dialog.present(Some(self));
    }

    fn insert_example_key(&self, key: &str, target: &(String, u64)) {
        let is_current = self.session().is_some_and(|session| {
            let session = session.borrow();
            session.resource().uri() == target.0 && session.revision() == target.1
        });
        if !is_current {
            self.toast(&gettext(
                "The document changed. Review the comparison before adding the key.",
            ));
            return;
        }
        let Some(editor) = self.imp().editor.borrow().clone() else {
            return;
        };
        // The normal pipeline marks the document modified and records one
        // undo step; nothing is written to disk.
        editor.insert_variable(key, "");
    }

    fn choose_example_folder(&self) {
        if self.imp().is_choosing_example_folder.get() {
            return;
        }
        self.imp().is_choosing_example_folder.set(true);
        self.refresh_modal_actions();
        let chooser = gtk::FileDialog::builder()
            .title(gettext("Choose Folder"))
            .modal(true)
            .build();
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let Some(window) = weak.upgrade().filter(|window| !window.is_destroyed()) else {
                return;
            };
            let selected = chooser.select_folder_future(Some(&window)).await;
            if window.is_destroyed() {
                return;
            }
            window.imp().is_choosing_example_folder.set(false);
            window.refresh_modal_actions();
            match selected {
                Ok(folder) => window.apply_example_folder(&folder),
                Err(error)
                    if error.matches(gtk::DialogError::Dismissed)
                        || error.matches(gtk::DialogError::Cancelled) => {}
                Err(_) => window.toast(&gettext("The folder dialog could not be opened.")),
            }
        });
    }

    fn apply_example_folder(&self, folder: &gio::File) {
        let Some(file) = self
            .imp()
            .comparison
            .borrow()
            .as_ref()
            .map(|state| state.file.clone())
        else {
            return;
        };
        let folder = folder.clone();
        let weak = self.downgrade();
        // The chosen folder may sit on the portal FUSE mount, so the probe
        // stays off the main loop.
        glib::spawn_future_local(async move {
            let probe = folder.clone();
            let contains =
                gio::spawn_blocking(move || folder_contains_current_file(&file, &probe)).await;
            if let Some(window) = weak.upgrade().filter(|window| !window.is_destroyed()) {
                window.finish_example_folder(&folder, contains.unwrap_or(false));
            }
        });
    }

    fn finish_example_folder(&self, folder: &gio::File, contains_current_file: bool) {
        let comparison = self.imp().comparison.borrow();
        let Some(state) = comparison.as_ref() else {
            return;
        };
        if !contains_current_file {
            state.availability.set(Availability::PortalFolderMismatch);
            state.rebuild(self);
            return;
        }
        state.chosen_folder.replace(Some(folder.clone()));
        let resource = resource_for(&folder.child(EXAMPLE_FILE_NAME));
        state.start_load(self, resource, true);
    }

    fn compareable_name(&self, file: &gio::File) -> bool {
        let Some(name) = file.basename() else {
            return false;
        };
        let is_example = name
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(is_example_name);
        !is_example
    }

    #[cfg(test)]
    pub(super) fn test_comparison_available(&self, session: Option<&DocumentSession>) -> bool {
        can_compare(session)
    }

    #[cfg(test)]
    pub(super) fn test_comparison_dialog(&self) -> Option<adw::Dialog> {
        self.imp()
            .comparison
            .borrow()
            .as_ref()
            .map(|state| state.dialog.clone())
    }

    #[cfg(test)]
    pub(super) fn test_comparison_text(&self) -> Vec<String> {
        self.imp()
            .comparison
            .borrow()
            .as_ref()
            .map(ExampleComparison::body_text)
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub(super) fn test_comparison_availability(&self) -> Option<Availability> {
        self.imp()
            .comparison
            .borrow()
            .as_ref()
            .map(|state| state.availability.get())
    }

    #[cfg(test)]
    pub(super) fn test_confirmation_dialog(&self) -> Option<adw::AlertDialog> {
        self.imp()
            .comparison
            .borrow()
            .as_ref()
            .and_then(|state| state.confirmation.borrow().upgrade())
    }

    #[cfg(test)]
    pub(super) fn test_apply_example_folder(&self, folder: &gio::File) {
        self.apply_example_folder(folder);
    }

    #[cfg(test)]
    pub(super) fn test_comparison_sections(&self) -> (Vec<String>, Vec<String>, Vec<String>) {
        self.imp()
            .comparison
            .borrow()
            .as_ref()
            .map(ExampleComparison::section_keys)
            .unwrap_or_default()
    }
}

#[cfg(test)]
pub(super) fn test_folder_contains_current_file(file: &gio::File, folder: &gio::File) -> bool {
    folder_contains_current_file(file, folder)
}

/// Whether the document menu entry is enabled.
///
/// Any file except the template itself gets the entry: whether a readable
/// `.env.example` exists is only known after reading it, so clicking opens an
/// explanatory panel when it is missing or unreadable (D-18) instead of
/// leaving a permanently dead menu item.
pub(super) fn can_compare(session: Option<&DocumentSession>) -> bool {
    let Some(session) = session else {
        return false;
    };
    let file = gio::File::for_uri(session.resource().uri());
    let Some(name) = file.basename() else {
        return false;
    };
    let is_example = name
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(is_example_name);
    !is_example
}

fn build_dialog() -> (adw::Dialog, gtk::Box) {
    let dialog = adw::Dialog::builder()
        .title(gettext("Compare with .env.example"))
        .content_width(420)
        .content_height(520)
        .build();
    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    let title = adw::WindowTitle::new(&gettext("Compare with .env.example"), "");
    header.set_title_widget(Some(&title));
    toolbar.add_top_bar(&header);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.set_margin_start(12);
    body.set_margin_end(12);
    body.set_margin_top(12);
    body.set_margin_bottom(12);
    let scrolled = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&body)
        .build();
    toolbar.set_content(Some(&scrolled));
    dialog.set_child(Some(&toolbar));
    (dialog, body)
}

fn resource_for(file: &gio::File) -> ResourceRef {
    ResourceRef::from_uri(file.uri())
}

fn folder_contains_current_file(file: &gio::File, folder: &gio::File) -> bool {
    let Some(name) = file.basename() else {
        return false;
    };
    // Inside the portal the loose file is a synthetic single-file view, so its
    // real folder cannot be derived. A file with the same name in the chosen
    // folder is the simple, testable stand-in for «the same folder».
    let candidate = folder.child(name.as_path());
    candidate
        .query_info(
            "standard::type,standard::is-symlink",
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            gio::Cancellable::NONE,
        )
        .is_ok_and(|info| !info.is_symlink() && info.file_type() == gio::FileType::Regular)
}

/// Isolates a key so direction controls cannot reorder the surrounding text,
/// and reuses the editor's GTK sanitizing rules. Never markup.
pub(super) fn isolated_key(key: &str) -> String {
    let safe = gtk_safe(key).replace(is_spoofing_char, "\u{fffd}");
    format!("\u{2068}{safe}\u{2069}")
}

fn clear(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn error_message(error: ExampleError) -> String {
    match error {
        ExampleError::Missing => gettext("There is no .env.example file in this folder."),
        ExampleError::PermissionDenied => gettext("The .env.example file cannot be read."),
        ExampleError::Symlink => {
            gettext("The .env.example file is a symbolic link, so it is not read.")
        }
        ExampleError::NotRegularFile => {
            gettext("The .env.example path is not a regular file, so it is not read.")
        }
        ExampleError::TooLarge => gettext("The .env.example file is too large to compare."),
        ExampleError::InvalidUtf8 => {
            gettext("The .env.example file is not valid UTF-8, so it cannot be compared.")
        }
        ExampleError::Unavailable => gettext("The .env.example file could not be read."),
        _ => gettext("The .env.example file could not be read."),
    }
}

#[cfg(test)]
fn collect_labels(widget: &gtk::Widget, texts: &mut Vec<String>) {
    if let Some(label) = widget.downcast_ref::<gtk::Label>() {
        texts.push(label.text().to_string());
    }
    if let Some(row) = widget.downcast_ref::<adw::ActionRow>() {
        texts.push(row.title().to_string());
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        collect_labels(&next, texts);
        child = next.next_sibling();
    }
}
