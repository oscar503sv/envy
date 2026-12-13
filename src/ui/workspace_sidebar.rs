use std::collections::{HashMap, HashSet};

use adw::prelude::*;
use envy::{
    domain::{
        display_name::is_spoofing_char,
        environment::{EnvironmentLabel, infer_from_file_name},
        project::Project,
    },
    services::{
        environment_service::{FolderError, FolderListing, ProjectListing},
        session_registry::SessionKey,
    },
};
use gtk::{gio, glib};

use super::{
    environment_labels::{EnvironmentBadge, fill_environment_menu, label_text},
    gettext,
};

const SELECT_FILE_PAGE: &str = "select-file";
const EMPTY_PAGE: &str = "no-environment-files";
pub(super) const FILE_STATUS_PAGE: &str = "file-status";

pub(super) struct WorkspacePage {
    pub(super) split: adw::NavigationSplitView,
    pub(super) content: gtk::Stack,
    pub(super) editor_toolbar: adw::ToolbarView,
    environment_badge: EnvironmentBadge,
    environment_menu: gio::Menu,
    environment_menu_state: Option<bool>,
    list: gtk::ListBox,
    add_project: gtk::Button,
    add_service: gtk::Button,
    rows: Vec<Row>,
    project_roots: Vec<std::path::PathBuf>,
    collapsed: HashSet<RowKey>,
    selection: Option<(String, Option<SessionKey>)>,
}

#[derive(Clone, Eq, Hash, PartialEq)]
enum RowKey {
    Project(String),
    Service(String, String),
    File(Box<RowKey>, String),
}

enum RowKind {
    Group(gtk::Image),
    File {
        uri: String,
        key: SessionKey,
        is_symlink: bool,
        project_id: String,
        environment: EnvironmentLabel,
        manual_label: Option<EnvironmentLabel>,
    },
    Notice,
    FolderAction,
}

struct Row {
    widget: adw::ActionRow,
    key: Option<RowKey>,
    parent: Option<RowKey>,
    kind: RowKind,
    action: Option<gtk::Widget>,
}

impl WorkspacePage {
    pub(super) fn new(
        document_menu: Option<&gio::MenuModel>,
        on_activate: impl Fn(&gtk::ListBoxRow) + 'static,
    ) -> Self {
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Single)
            .build();
        list.add_css_class("navigation-sidebar");
        list.update_property(&[gtk::accessible::Property::Label(&gettext(
            "Workspace files",
        ))]);
        list.connect_row_activated(move |_, row| on_activate(row));

        let sidebar_header = adw::HeaderBar::new();
        let add = header_button(
            "list-add-symbolic",
            &gettext("Add Project…"),
            "win.add-project",
        );
        sidebar_header.pack_start(&add);
        let refresh = header_button(
            "view-refresh-symbolic",
            &gettext("Refresh"),
            "win.refresh-workspace",
        );
        sidebar_header.pack_end(&refresh);

        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list)
            .build();
        let sidebar = adw::ToolbarView::new();
        sidebar.add_top_bar(&sidebar_header);
        let details = gtk::Button::with_label(&gettext("View Workspace Details"));
        details.set_visible(false);
        let sidebar_body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        sidebar_body.append(&scroll);
        sidebar_body.append(&details);
        sidebar.set_content(Some(&sidebar_body));

        let content = gtk::Stack::new();
        let placeholder = adw::StatusPage::builder()
            .icon_name("text-x-generic-symbolic")
            .title(gettext("Select a file"))
            .build();
        content.add_named(&placeholder, Some(SELECT_FILE_PAGE));

        let empty = adw::StatusPage::builder()
            .icon_name("text-x-generic-symbolic")
            .title(gettext("No Environment Files"))
            .description(gettext("Envy looks for .env, .env.* and *.env files at the top level of each project folder and its service folders."))
            .build();
        let actions = gtk::Box::new(gtk::Orientation::Vertical, 12);
        actions.set_halign(gtk::Align::Center);
        let add_service = gtk::Button::with_label(&gettext("Add Service Folder…"));
        add_service.add_css_class("pill");
        actions.append(&add_service);
        let open = gtk::Button::with_label(&gettext("Open File…"));
        open.add_css_class("pill");
        open.set_action_name(Some("win.open"));
        actions.append(&open);
        empty.set_child(Some(&actions));
        content.add_named(&empty, Some(EMPTY_PAGE));

        let editor_header = adw::HeaderBar::new();
        editor_header.set_show_back_button(false);
        let back = header_button(
            "go-previous-symbolic",
            &gettext("Back to Workspace files"),
            "win.navigate-back",
        );
        editor_header.pack_start(&back);
        let save = gtk::Button::with_label(&gettext("Save"));
        save.set_action_name(Some("win.save"));
        save.set_tooltip_text(Some(&gettext("Save")));
        save.update_property(&[gtk::accessible::Property::Label(&gettext("Save"))]);
        editor_header.pack_start(&save);
        let menu = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .tooltip_text(gettext("Document actions"))
            .build();
        let workspace_menu = gio::Menu::new();
        let environment_menu = gio::Menu::new();
        if let Some(document_menu) = document_menu {
            workspace_menu.append_section(None, document_menu);
        }
        workspace_menu.append_section(None, &environment_menu);
        menu.set_menu_model(Some(&workspace_menu));
        menu.update_property(&[gtk::accessible::Property::Label(&gettext(
            "Document actions",
        ))]);
        editor_header.pack_end(&menu);

        let editor_toolbar = adw::ToolbarView::new();
        editor_toolbar.add_top_bar(&editor_header);
        let environment_badge = EnvironmentBadge::new();
        environment_badge.widget.set_visible(false);
        editor_toolbar.add_top_bar(&environment_badge.widget);
        editor_toolbar.set_content(Some(&content));

        let sidebar_page = adw::NavigationPage::new(&sidebar, &gettext("Workspace"));
        let editor_page = adw::NavigationPage::new(&editor_toolbar, &gettext("Envy"));
        let split = adw::NavigationSplitView::builder()
            .sidebar_width_fraction(0.32)
            .sidebar(&sidebar_page)
            .content(&editor_page)
            .build();
        split
            .bind_property("collapsed", &back, "visible")
            .sync_create()
            .build();
        for (header, property) in [
            (&sidebar_header, "show-end-title-buttons"),
            (&editor_header, "show-start-title-buttons"),
        ] {
            split
                .bind_property("collapsed", header, property)
                .sync_create()
                .build();
        }

        let weak_split = split.downgrade();
        details.connect_clicked(move |_| {
            if let Some(split) = weak_split.upgrade() {
                split.set_show_content(true);
            }
        });
        let weak_details = details.downgrade();
        let weak_content = content.downgrade();
        let weak_editor = editor_page.downgrade();
        split.connect_collapsed_notify(move |split| {
            if split.is_collapsed() {
                // libadwaita 1.6+ binds Escape on the internal navigation view.
                if let Some(view) = weak_editor
                    .upgrade()
                    .and_then(|page| page.ancestor(adw::NavigationView::static_type()))
                    .and_downcast::<adw::NavigationView>()
                {
                    view.set_pop_on_escape(false);
                }
                save.set_icon_name("document-save-symbolic");
            } else {
                save.set_label(&gettext("Save"));
            }
            if let (Some(details), Some(content)) = (weak_details.upgrade(), weak_content.upgrade())
            {
                update_details_button(&details, &content, split);
            }
        });
        let weak_split = split.downgrade();
        content.connect_visible_child_name_notify(move |content| {
            if let Some(split) = weak_split.upgrade() {
                update_details_button(&details, content, &split);
            }
        });

        let weak_split = split.downgrade();
        let weak_list = list.downgrade();
        sidebar_page.connect_shown(move |_| {
            if weak_split
                .upgrade()
                .is_some_and(|split| split.is_collapsed())
                && let Some(row) = weak_list.upgrade().and_then(|list| list.selected_row())
            {
                row.grab_focus();
            }
        });
        let weak_split = split.downgrade();
        let weak_content = content.downgrade();
        editor_page.connect_shown(move |_| {
            if weak_split
                .upgrade()
                .is_some_and(|split| split.is_collapsed())
                && let Some(content) = weak_content.upgrade()
            {
                content.child_focus(gtk::DirectionType::TabForward);
            }
        });

        Self {
            split,
            content,
            editor_toolbar,
            environment_badge,
            environment_menu,
            environment_menu_state: None,
            list,
            add_project: add,
            add_service,
            rows: Vec::new(),
            project_roots: Vec::new(),
            collapsed: HashSet::new(),
            selection: None,
        }
    }

    pub(super) fn focus_initial_action(&self) {
        if self.selection.is_none() {
            self.list.unselect_all();
        }
        if self.add_project.is_mapped() {
            self.add_project.grab_focus();
            return;
        }
        // The page becomes visible before it is mapped, and libadwaita 1.5
        // drops a focus grab on an unmapped button.
        let handler = std::rc::Rc::new(std::cell::Cell::new(None));
        let pending = std::rc::Rc::clone(&handler);
        let id = self.add_project.connect_map(move |button| {
            button.grab_focus();
            if let Some(id) = pending.take() {
                button.disconnect(id);
            }
        });
        handler.set(Some(id));
    }

    pub(super) fn list(&self) -> gtk::ListBox {
        self.list.clone()
    }

    #[cfg(test)]
    pub(super) fn add_project_button(&self) -> gtk::Button {
        self.add_project.clone()
    }

    pub(super) fn render(
        &mut self,
        listing: Result<Vec<(Project, ProjectListing)>, &str>,
        dirty: &HashSet<SessionKey>,
        focus: Option<&gtk::Widget>,
    ) {
        let selected = self
            .list
            .selected_row()
            .and_then(|row| self.key_for(&row).cloned());
        let focused = focus.and_then(|focus| {
            self.rows.iter().find_map(|row| {
                if focus != row.widget.upcast_ref::<gtk::Widget>()
                    && !focus.is_ancestor(&row.widget)
                {
                    return None;
                }
                let is_action = row
                    .action
                    .as_ref()
                    .is_some_and(|action| focus == action || focus.is_ancestor(action));
                Some((row.key.clone(), row.parent.clone(), is_action))
            })
        });

        self.list.remove_all();
        self.rows.clear();
        self.project_roots.clear();
        let (is_fully_listed, only_project) = match &listing {
            Ok(projects) if projects.is_empty() => {
                self.add_notice(None, 0, &gettext("No projects"));
                (false, None)
            }
            Ok(projects) => {
                for (project, listing) in projects {
                    self.project_roots
                        .extend(gio::File::for_uri(project.uri()).path());
                    self.add_project(project, listing);
                }
                let only_project = match projects.as_slice() {
                    [(project, _)] => Some(project.id()),
                    _ => None,
                };
                // A folder that could not be listed may hold files, so the
                // Workspace is only "empty" when every folder was read.
                let is_fully_listed = projects.iter().all(|(_, listing)| {
                    std::iter::once(listing.root())
                        .chain(listing.services().iter().map(|service| service.folder()))
                        .all(|folder| folder.error().is_none())
                });
                (is_fully_listed, only_project)
            }
            Err(message) => {
                self.add_notice(None, 0, message);
                (false, None)
            }
        };

        let is_empty = is_fully_listed
            && !self
                .rows
                .iter()
                .any(|row| matches!(row.kind, RowKind::File { .. }));
        self.update_placeholder(is_empty, only_project);
        self.refresh_visibility();
        self.refresh_modified(dirty);
        if self.selection.is_some() {
            self.sync_selection(false);
        } else if let Some(row) = self.visible_row(selected.as_ref()) {
            self.list.select_row(Some(row));
        }
        if let Some((key, parent, is_action)) = focused {
            let equivalent = self.rows.iter().find(|row| {
                row.widget.is_visible()
                    && (key
                        .as_ref()
                        .is_some_and(|key| row.key.as_ref() == Some(key))
                        || (key.is_none()
                            && row.parent == parent
                            && matches!(row.kind, RowKind::FolderAction)))
            });
            if let Some(row) = equivalent {
                if is_action && row.action.as_ref().is_some_and(WidgetExt::grab_focus) {
                    return;
                }
                if row.widget.grab_focus() {
                    return;
                }
            }
            if let Some(group) = self.visible_row(parent.as_ref()) {
                group.grab_focus();
            } else {
                self.add_project.grab_focus();
            }
        }
    }

    fn update_placeholder(&self, is_empty: bool, only_project: Option<&str>) {
        if let Some(project) = only_project {
            self.add_service
                .set_action_target_value(Some(&project.to_variant()));
            self.add_service.set_action_name(Some("win.add-service"));
        }
        self.add_service.set_visible(only_project.is_some());
        if matches!(
            self.content.visible_child_name().as_deref(),
            Some(SELECT_FILE_PAGE | EMPTY_PAGE)
        ) {
            self.content.set_visible_child_name(if is_empty {
                EMPTY_PAGE
            } else {
                SELECT_FILE_PAGE
            });
        }
    }

    pub(super) fn relative_document_path(
        &self,
        path: &std::path::Path,
    ) -> Option<std::path::PathBuf> {
        let root = self
            .project_roots
            .iter()
            .filter(|root| path.starts_with(root))
            .max_by_key(|root| root.components().count())?;
        let relative = path.strip_prefix(root).ok()?;
        Some(std::path::Path::new(root.file_name()?).join(relative))
    }

    pub(super) fn has_selected_file(&self) -> bool {
        self.selection.is_some()
            || self
                .list
                .selected_row()
                .and_then(|row| self.key_for(&row))
                .is_some_and(|key| matches!(key, RowKey::File(..)))
    }

    pub(super) fn listed_uri(&self, uri: &str, key: Option<&SessionKey>) -> Option<&str> {
        self.rows
            .iter()
            .filter_map(|row| match &row.kind {
                RowKind::File {
                    uri: row_uri,
                    key: row_key,
                    ..
                } if row_uri == uri || Some(row_key) == key => Some(row_uri.as_str()),
                _ => None,
            })
            .min_by_key(|row_uri| *row_uri != uri)
    }

    pub(super) fn environment_row(
        &self,
        uri: &str,
        key: Option<&SessionKey>,
    ) -> Option<(&str, &str, EnvironmentLabel, Option<EnvironmentLabel>)> {
        let selected_uri = self
            .selection
            .as_ref()
            .and_then(|(selected, selected_key)| {
                (key.is_some() && key == selected_key.as_ref()).then_some(selected.as_str())
            });
        self.rows
            .iter()
            .filter_map(|row| match &row.kind {
                RowKind::File {
                    uri: row_uri,
                    project_id,
                    environment,
                    manual_label,
                    ..
                } if row_uri == uri || Some(row_uri.as_str()) == selected_uri => Some((
                    row,
                    (
                        project_id.as_str(),
                        row_uri.as_str(),
                        *environment,
                        *manual_label,
                    ),
                )),
                _ => None,
            })
            .min_by_key(|(row, (_, row_uri, _, _))| {
                (
                    Some(*row_uri) != selected_uri,
                    self.list.selected_row().as_ref() != Some(row.widget.upcast_ref()),
                )
            })
            .map(|(_, environment)| environment)
    }

    pub(super) fn update_environment(
        &mut self,
        label: Option<EnvironmentLabel>,
        menu_state: Option<bool>,
    ) {
        if let Some(label) = label {
            self.environment_badge.set_label(label);
        }
        self.environment_badge.widget.set_visible(label.is_some());
        if menu_state != self.environment_menu_state {
            self.environment_menu_state = menu_state;
            fill_environment_menu(&self.environment_menu, menu_state);
        }
    }

    /// Shown until the first listing arrives, so a slow or hung folder does
    /// not look like an empty Workspace.
    pub(super) fn show_loading(&mut self) {
        self.list.remove_all();
        self.rows.clear();
        self.add_notice(None, 0, &gettext("Loading…"));
    }

    pub(super) fn handle_horizontal_key(&mut self, row: &gtk::ListBoxRow, is_left: bool) -> bool {
        let Some(entry) = usize::try_from(row.index())
            .ok()
            .and_then(|index| self.rows.get(index))
        else {
            return false;
        };
        if matches!(entry.kind, RowKind::Group(_))
            && let Some(key) = &entry.key
            && self.collapsed.contains(key) != is_left
        {
            self.toggle_group(key.clone());
            return true;
        }
        is_left
            && self
                .visible_row(entry.parent.as_ref())
                .is_some_and(WidgetExt::grab_focus)
    }

    fn toggle_group(&mut self, key: RowKey) {
        if !self.collapsed.remove(&key) {
            self.collapsed.insert(key);
        }
        self.refresh_visibility();
        if self.selection.is_some() {
            self.sync_selection(false);
        }
    }

    pub(super) fn activate(&mut self, row: &gtk::ListBoxRow) -> Option<String> {
        let index = usize::try_from(row.index()).ok()?;
        let entry = self.rows.get(index)?;
        match &entry.kind {
            RowKind::Group(_) => {
                self.toggle_group(entry.key.clone()?);
                None
            }
            RowKind::File { uri, .. } => Some(uri.clone()),
            RowKind::Notice | RowKind::FolderAction => None,
        }
    }

    pub(super) fn refresh_modified(&self, dirty: &HashSet<SessionKey>) {
        for row in &self.rows {
            if let RowKind::File {
                key,
                is_symlink,
                environment,
                ..
            } = &row.kind
            {
                let subtitle = match (dirty.contains(key), is_symlink) {
                    (true, true) => gettext("Modified · Symbolic link"),
                    (true, false) => gettext("Modified"),
                    (false, true) => gettext("Symbolic link"),
                    (false, false) => String::new(),
                };
                row.widget.set_subtitle(&subtitle);
                let mut description =
                    gettext("Environment: {label}").replace("{label}", &label_text(*environment));
                if !subtitle.is_empty() {
                    description.push_str(". ");
                    description.push_str(&subtitle);
                }
                row.widget
                    .upcast_ref::<gtk::Widget>()
                    .update_property(&[gtk::accessible::Property::Description(&description)]);
            }
        }
    }

    pub(super) fn clear_file_selection(&mut self) {
        self.selection = None;
        self.list.unselect_all();
        self.content.set_visible_child_name(SELECT_FILE_PAGE);
        if let Some(status) = self.content.child_by_name(FILE_STATUS_PAGE) {
            self.content.remove(&status);
        }
    }

    pub(super) fn select_file(&mut self, uri: &str, key: Option<&SessionKey>, reveal: bool) {
        self.selection = Some((uri.to_owned(), key.cloned()));
        self.sync_selection(reveal);
    }

    pub(super) fn sync_selection(&mut self, reveal: bool) {
        let Some((uri, key)) = &self.selection else {
            self.list.unselect_all();
            return;
        };
        let candidates = self.rows.iter().filter_map(|row| match &row.kind {
            RowKind::File {
                uri: row_uri,
                key: row_key,
                ..
            } => {
                let by_uri = row_uri == uri;
                (by_uri || Some(row_key) == key.as_ref()).then_some((!by_uri, row))
            }
            _ => None,
        });
        let Some((_, row)) = candidates.min_by_key(|(is_alias, row)| {
            (
                *is_alias,
                !row.widget.is_visible(),
                self.list.selected_row().as_ref() != Some(row.widget.upcast_ref()),
            )
        }) else {
            self.list.unselect_all();
            return;
        };
        let widget = row.widget.clone();
        if reveal && let Some(parent) = &row.parent {
            self.collapsed.remove(parent);
            if let RowKey::Service(project, _) = parent {
                self.collapsed.remove(&RowKey::Project(project.clone()));
            }
            self.refresh_visibility();
        }
        self.list.select_row(widget.is_visible().then_some(&widget));
    }

    pub(super) fn has_sidebar_focus(&self, focus: &gtk::Widget) -> bool {
        self.split.sidebar().is_some_and(|sidebar| {
            focus == sidebar.upcast_ref::<gtk::Widget>() || focus.is_ancestor(&sidebar)
        })
    }

    fn add_project(&mut self, project: &Project, listing: &ProjectListing) {
        let key = RowKey::Project(project.id().to_owned());
        // Catalog validation guarantees that IDs can safely identify action targets.
        let target = project.id().to_variant();
        self.add_group(
            key.clone(),
            None,
            project.name(),
            &target,
            &gettext("Project actions"),
            &[
                (&gettext("Add Service Folder…"), "win.add-service"),
                (&gettext("Rename Project…"), "win.rename-project"),
                (&gettext("Change Folder…"), "win.relocate-project"),
                (&gettext("Remove Project…"), "win.remove-project"),
            ],
        );
        self.add_folder(project, &key, 1, listing.root());
        if std::iter::once(listing.root())
            .chain(listing.services().iter().map(|service| service.folder()))
            .all(|folder| {
                folder.error().is_none() && !folder.is_truncated() && folder.entries().is_empty()
            })
        {
            let row = self.add_notice(Some(key.clone()), 1, &gettext("No .env files found"));
            let folder = gio::File::for_uri(project.uri());
            let path = folder.path().map_or_else(
                || folder.parse_name().to_string(),
                |path| glib::filename_display_name(&path).to_string(),
            );
            row.set_subtitle(&isolated_name(&path));
            row.set_tooltip_text(Some(&gettext(
                "Envy looks only at the top level of the project folder and its service folders.",
            )));
        }
        for service in project.services() {
            let service_key = RowKey::Service(project.id().to_owned(), service.id().to_owned());
            let target = (project.id(), service.id()).to_variant();
            self.add_group(
                service_key.clone(),
                Some(key.clone()),
                service.name(),
                &target,
                &gettext("Service actions"),
                &[
                    (&gettext("Rename Service…"), "win.rename-service"),
                    (&gettext("Change Folder…"), "win.relocate-service"),
                    (&gettext("Remove Service…"), "win.remove-service"),
                ],
            );
            if let Some(folder) = listing.service(service.id()) {
                self.add_folder(project, &service_key, 2, folder);
            }
        }
    }

    fn add_group(
        &mut self,
        key: RowKey,
        parent: Option<RowKey>,
        name: &str,
        target: &glib::Variant,
        menu_label: &str,
        actions: &[(&str, &str)],
    ) {
        let title = isolated_name(name);
        let widget = make_row(&title, i32::from(parent.is_some()));
        let arrow = gtk::Image::new();
        widget.add_prefix(&arrow);

        let menu = gio::Menu::new();
        for (label, action) in actions {
            let item = gio::MenuItem::new(Some(label), None);
            item.set_action_and_target_value(Some(action), Some(target));
            menu.append_item(&item);
        }
        let button = gtk::MenuButton::builder()
            .icon_name("view-more-symbolic")
            .tooltip_text(menu_label)
            .menu_model(&menu)
            .valign(gtk::Align::Center)
            .build();
        let accessible_label = format!("{menu_label}: {title}");
        button.update_property(&[gtk::accessible::Property::Label(&accessible_label)]);
        button.add_css_class("flat");
        widget.add_suffix(&button);

        self.append(Row {
            widget,
            key: Some(key),
            parent,
            kind: RowKind::Group(arrow),
            action: Some(button.upcast()),
        });
    }

    fn add_folder(
        &mut self,
        project: &Project,
        parent: &RowKey,
        depth: i32,
        folder: &FolderListing,
    ) {
        if let Some(error) = folder.error() {
            let message = match error {
                FolderError::Pending => {
                    self.add_notice(Some(parent.clone()), depth, &gettext("Loading…"));
                    return;
                }
                FolderError::TimedOut => gettext("This folder is not responding."),
                FolderError::Missing => {
                    gettext("Folder access was removed or the folder is missing.")
                }
                FolderError::PermissionDenied => {
                    gettext("Permission to list this folder was denied.")
                }
                FolderError::NotADirectory => gettext("This location is no longer a folder."),
                _ => gettext("This folder is unavailable."),
            };
            let row = self.add_notice(Some(parent.clone()), depth, &message);
            row.remove_css_class("dim-label");
            let (label, action, target) = match folder_error_action(error) {
                FolderErrorAction::ChooseFolder => match parent {
                    RowKey::Project(id) => (
                        gettext("Choose Folder…"),
                        "win.relocate-project",
                        Some(id.to_variant()),
                    ),
                    RowKey::Service(project, service) => (
                        gettext("Choose Folder…"),
                        "win.relocate-service",
                        Some((project, service).to_variant()),
                    ),
                    RowKey::File(..) => return,
                },
                FolderErrorAction::TryAgain => {
                    (gettext("Try Again"), "win.refresh-workspace", None)
                }
            };
            let button = gtk::Button::builder()
                .label(&label)
                .halign(gtk::Align::Start)
                .build();
            button.set_action_target_value(target.as_ref());
            button.set_action_name(Some(action));
            button.update_property(&[gtk::accessible::Property::Label(&label)]);
            // A narrow sidebar leaves no room for the message and the button
            // side by side, so the message spans the row and the button sits
            // below it. The row keeps its title for lookups and accessibility.
            let text = gtk::Label::builder()
                .label(&message)
                .wrap(true)
                .wrap_mode(gtk::pango::WrapMode::WordChar)
                .xalign(0.0)
                .accessible_role(gtk::AccessibleRole::Presentation)
                .build();
            let content = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(6)
                .margin_top(8)
                .margin_bottom(8)
                .margin_start(12)
                .margin_end(12)
                .build();
            content.append(&text);
            content.append(&button);
            row.set_child(Some(&content));
            if let Some(entry) = self.rows.last_mut() {
                entry.kind = RowKind::FolderAction;
                entry.action = Some(button.upcast());
            }
        }
        for file in folder.entries() {
            let uri = file.uri().to_owned();
            let manual_label = project.environment_label(&uri);
            let environment = manual_label.unwrap_or_else(|| infer_from_file_name(file.name()));
            let badge = EnvironmentBadge::new();
            badge.set_label(environment);
            let widget = make_row(&isolated_name(file.name()), depth);
            widget.add_suffix(&badge.widget);
            self.append(Row {
                widget,
                key: Some(RowKey::File(Box::new(parent.clone()), uri.clone())),
                parent: Some(parent.clone()),
                action: None,
                kind: RowKind::File {
                    uri,
                    key: file.session_key(),
                    is_symlink: file.is_symlink(),
                    project_id: project.id().to_owned(),
                    environment,
                    manual_label,
                },
            });
        }
        if folder.is_truncated() {
            self.add_notice(
                Some(parent.clone()),
                depth,
                &gettext(
                    "Some files could not be listed because this folder has too many entries.",
                ),
            );
        }
    }

    fn add_notice(&mut self, parent: Option<RowKey>, depth: i32, message: &str) -> adw::ActionRow {
        let widget = make_row(message, depth);
        widget.set_title_lines(0);
        widget
            .upcast_ref::<gtk::Widget>()
            .update_property(&[gtk::accessible::Property::Label(message)]);
        widget.set_activatable(false);
        widget.set_selectable(false);
        widget.set_focusable(false);
        widget.add_css_class("dim-label");
        self.append(Row {
            widget: widget.clone(),
            key: None,
            parent,
            kind: RowKind::Notice,
            action: None,
        });
        widget
    }

    fn append(&mut self, row: Row) {
        self.list.append(&row.widget);
        self.rows.push(row);
    }

    fn refresh_visibility(&mut self) {
        let mut groups = HashMap::new();
        for row in &self.rows {
            let is_visible = row
                .parent
                .as_ref()
                .is_none_or(|parent| groups.get(parent).copied().unwrap_or(false));
            row.widget.set_visible(is_visible);
            if let (RowKind::Group(arrow), Some(key)) = (&row.kind, &row.key) {
                let is_expanded = !self.collapsed.contains(key);
                groups.insert(key, is_visible && is_expanded);
                arrow.set_icon_name(Some(if is_expanded {
                    "pan-down-symbolic"
                } else {
                    "pan-end-symbolic"
                }));
                row.widget
                    .upcast_ref::<gtk::Widget>()
                    .update_state(&[gtk::accessible::State::Expanded(Some(is_expanded))]);
            }
        }
        self.collapsed.retain(|key| groups.contains_key(key));
    }

    fn key_for(&self, row: &gtk::ListBoxRow) -> Option<&RowKey> {
        self.rows
            .get(usize::try_from(row.index()).ok()?)?
            .key
            .as_ref()
    }

    fn visible_row(&self, key: Option<&RowKey>) -> Option<&adw::ActionRow> {
        let key = key?;
        self.rows.iter().find_map(|row| {
            (row.key.as_ref() == Some(key) && row.widget.is_visible()).then_some(&row.widget)
        })
    }
}

fn update_details_button(
    details: &gtk::Button,
    content: &gtk::Stack,
    split: &adw::NavigationSplitView,
) {
    details.set_visible(
        split.is_collapsed()
            && matches!(
                content.visible_child_name().as_deref(),
                Some(SELECT_FILE_PAGE | EMPTY_PAGE | FILE_STATUS_PAGE)
            ),
    );
}

fn header_button(icon: &str, label: &str, action: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(icon);
    button.set_action_name(Some(action));
    button.set_tooltip_text(Some(label));
    button.update_property(&[gtk::accessible::Property::Label(label)]);
    button
}

#[derive(PartialEq, Eq)]
enum FolderErrorAction {
    ChooseFolder,
    TryAgain,
}

fn folder_error_action(error: FolderError) -> FolderErrorAction {
    match error {
        FolderError::Missing | FolderError::NotADirectory | FolderError::PermissionDenied => {
            FolderErrorAction::ChooseFolder
        }
        _ => FolderErrorAction::TryAgain,
    }
}

fn make_row(title: &str, depth: i32) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .margin_start(depth * 16)
        .activatable(true)
        .focusable(true)
        .build();
    row.set_use_markup(false);
    row.set_use_underline(false);
    // Names may be long; one line keeps every row the same height.
    row.set_title_lines(1);
    row.set_subtitle_lines(1);
    row.set_title(title);
    row
}

pub(super) fn isolated_name(name: &str) -> String {
    // Embedded direction controls could end or override the outer isolate, and
    // invisible characters could make two rows look identical.
    let name = name.replace(is_spoofing_char, "\u{fffd}");
    format!("\u{2068}{name}\u{2069}")
}

#[cfg(test)]
mod folder_error_tests {
    use super::{FolderError, FolderErrorAction, folder_error_action};

    #[test]
    fn offers_relocation_for_folders_that_cannot_be_retried() {
        for error in [
            FolderError::Missing,
            FolderError::NotADirectory,
            FolderError::PermissionDenied,
        ] {
            assert!(folder_error_action(error) == FolderErrorAction::ChooseFolder);
        }
        for error in [
            FolderError::TimedOut,
            FolderError::Unavailable,
            FolderError::Cancelled,
        ] {
            assert!(folder_error_action(error) == FolderErrorAction::TryAgain);
        }
    }
}
