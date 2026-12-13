//! Workspace action handlers and dialogs.

use std::{
    ffi::OsStr,
    fs,
    io::ErrorKind,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Component, Path},
};

use adw::prelude::*;
use envy::{
    domain::project::CatalogError,
    infrastructure::gio_storage::document_portal_host_path,
    services::{
        project_service::{InvalidName, ProjectServiceError, validate_name},
        project_store::ProjectStoreError,
    },
};
use glib::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib};

use super::{Arc, ProjectService, Window, gettext};

const CONFIRM: &str = "confirm";
const CANCEL: &str = "cancel";

enum Target {
    Project(String),
    Service(String, String),
}

enum FolderOperation {
    AddProject,
    AddService(String),
    Relocate(Target),
}

impl Window {
    pub(crate) fn attach_workspace(&self, workspace: Arc<ProjectService>) {
        self.imp().workspace.replace(Some(workspace));
        self.install_environment_label_action();
        self.install_workspace_action("add-project", None, |window, _| {
            window.choose_folder(FolderOperation::AddProject)
        });
        self.install_workspace_action(
            "add-service",
            Some(glib::VariantTy::STRING),
            |window, arg| {
                if let Some(id) = arg.and_then(glib::Variant::get::<String>) {
                    window.choose_folder(FolderOperation::AddService(id));
                }
            },
        );
        for (name, parameter, handler) in [
            (
                "rename-project",
                glib::VariantTy::STRING,
                Self::prompt_rename as fn(&Self, Target),
            ),
            (
                "remove-project",
                glib::VariantTy::STRING,
                Self::prompt_remove,
            ),
            (
                "rename-service",
                <(String, String)>::static_variant_type().as_ref(),
                Self::prompt_rename,
            ),
            (
                "remove-service",
                <(String, String)>::static_variant_type().as_ref(),
                Self::prompt_remove,
            ),
            (
                "relocate-project",
                glib::VariantTy::STRING,
                Self::prompt_relocate,
            ),
            (
                "relocate-service",
                <(String, String)>::static_variant_type().as_ref(),
                Self::prompt_relocate,
            ),
        ] {
            self.install_workspace_action(name, Some(parameter), move |window, argument| {
                let Some(argument) = argument else { return };
                if let Some(id) = argument.get::<String>() {
                    handler(window, Target::Project(id));
                } else if let Some((project, service)) = argument.get::<(String, String)>() {
                    handler(window, Target::Service(project, service));
                }
            });
        }
    }

    pub(crate) fn workspace(&self) -> Option<Arc<ProjectService>> {
        self.imp().workspace.borrow().clone()
    }

    fn install_workspace_action(
        &self,
        name: &str,
        parameter: Option<&glib::VariantTy>,
        handler: impl Fn(&Self, Option<&glib::Variant>) + 'static,
    ) {
        let action = gio::SimpleAction::new(name, parameter);
        let window = self.downgrade();
        action.connect_activate(move |_, argument| {
            if let Some(window) = window.upgrade() {
                handler(&window, argument);
            }
        });
        self.add_action(&action);
    }

    fn prompt_relocate(&self, target: Target) {
        self.choose_folder(FolderOperation::Relocate(target));
    }

    fn choose_folder(&self, operation: FolderOperation) {
        let chooser = gtk::FileDialog::builder()
            .title(match &operation {
                FolderOperation::AddProject => gettext("Add Project"),
                FolderOperation::AddService(_) => gettext("Add Service Folder"),
                FolderOperation::Relocate(_) => gettext("Choose Folder"),
            })
            .modal(true)
            .build();
        let window = self.downgrade();
        chooser.select_folder(Some(self), gio::Cancellable::NONE, move |selected| {
            let Some(window) = window.upgrade().filter(|window| !window.is_destroyed()) else { return };
            let file = match selected {
                Ok(file) => file,
                Err(error) if error.matches(gtk::DialogError::Dismissed)
                    || error.matches(gtk::DialogError::Cancelled) => return,
                Err(_) => {
                    window.toast(&gettext("The folder dialog could not be opened."));
                    return;
                }
            };
            let Some(path) = file.path() else {
                window.toast(&error_message(ProjectServiceError::InvalidFolder));
                return;
            };
            let weak = window.downgrade();
            glib::spawn_future_local(async move {
                let result = gio::spawn_blocking(move || inspect_folder(&path)).await;
                let Some(window) = weak.upgrade().filter(|window| !window.is_destroyed()) else { return };
                match result {
                    Ok(Ok((true, uri))) => {
                        let dialog = confirmation(
                            &gettext("Add this folder?"),
                            Some(&gettext("This folder is your home folder or the root of a mounted filesystem.")),
                            &gettext("Add"),
                            adw::ResponseAppearance::Suggested,
                        );
                        present_confirmation(&window, &dialog, move |window| window.save_folder(operation, uri));
                    }
                    Ok(Ok((false, uri))) => window.save_folder(operation, uri),
                    _ => window.toast(&error_message(ProjectServiceError::InvalidFolder)),
                }
            });
        });
    }

    fn save_folder(&self, operation: FolderOperation, uri: String) {
        let success = match &operation {
            FolderOperation::AddProject => gettext("Project added"),
            FolderOperation::AddService(_) => gettext("Service added"),
            FolderOperation::Relocate(_) => gettext("Folder changed"),
        };
        self.run_workspace_mutation(
            success,
            move |workspace| match operation {
                FolderOperation::AddProject => workspace.add_project(&uri).map(|_| ()),
                FolderOperation::AddService(id) => workspace.add_service(&id, &uri).map(|_| ()),
                FolderOperation::Relocate(Target::Project(id)) => {
                    workspace.relocate_project(&id, &uri)
                }
                FolderOperation::Relocate(Target::Service(project, service)) => {
                    workspace.relocate_service(&project, &service, &uri)
                }
            },
            |_| {},
        );
    }

    fn prompt_remove(&self, target: Target) {
        let (heading, success) = match &target {
            Target::Project(_) => (gettext("Remove Project?"), gettext("Project removed")),
            Target::Service(..) => (gettext("Remove Service?"), gettext("Service removed")),
        };
        let dialog = confirmation(
            &heading,
            Some(&gettext("The folder and its files stay on disk.")),
            &gettext("Remove"),
            adw::ResponseAppearance::Destructive,
        );
        present_confirmation(self, &dialog, move |window| {
            window.run_workspace_mutation(
                success,
                move |workspace| match target {
                    Target::Project(id) => workspace.remove_project(&id),
                    Target::Service(project, service) => {
                        workspace.remove_service(&project, &service)
                    }
                },
                |_| {},
            );
        });
    }

    fn prompt_rename(&self, target: Target) {
        let Some(workspace) = self.workspace() else {
            return;
        };
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || {
                let projects = workspace.projects()?;
                let name = target.name(&projects)?;
                Ok((target, name))
            })
            .await;
            let Some(window) = weak.upgrade().filter(|window| !window.is_destroyed()) else {
                return;
            };
            match result {
                Ok(Ok((target, name))) => window.show_rename(target, &name),
                Ok(Err(error)) => window.toast(&error_message(error)),
                Err(_) => window.toast(&gettext("The Workspace operation failed.")),
            }
        });
    }

    fn show_rename(&self, target: Target, name: &str) {
        let (heading, success) = match &target {
            Target::Project(_) => (gettext("Rename Project"), gettext("Project renamed")),
            Target::Service(..) => (gettext("Rename Service"), gettext("Service renamed")),
        };
        let dialog = confirmation(
            &heading,
            None,
            &gettext("Rename"),
            adw::ResponseAppearance::Suggested,
        );
        // Older catalogs accepted NULs, which cannot be passed to GTK text widgets.
        let name = name.replace('\0', "�");
        let entry = gtk::Entry::builder()
            .text(&name)
            .activates_default(true)
            .build();
        // D-13: dialogs keep no undo history of their own.
        entry.set_enable_undo(false);
        let label = gtk::Label::with_mnemonic(&gettext("_Name"));
        label.set_xalign(0.0);
        label.set_mnemonic_widget(Some(&entry));
        let error = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .accessible_role(gtk::AccessibleRole::Alert)
            .build();
        error.add_css_class("error");
        entry.update_relation(&[
            gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()]),
            gtk::accessible::Relation::DescribedBy(&[error.upcast_ref()]),
        ]);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
        content.append(&label);
        content.append(&entry);
        content.append(&error);
        dialog.set_extra_child(Some(&content));
        dialog.set_default_response(Some(CONFIRM));
        dialog.set_focus(Some(&entry));
        update_name_feedback(&dialog, &entry, &error);
        let weak_dialog = dialog.downgrade();
        entry.connect_changed(move |entry| {
            if let Some(dialog) = weak_dialog.upgrade() {
                update_name_feedback(&dialog, entry, &error);
            }
        });
        present_confirmation(self, &dialog, move |window| {
            let name = entry.text().to_string();
            window.run_workspace_mutation(
                success,
                move |workspace| match target {
                    Target::Project(id) => workspace.rename_project(&id, &name),
                    Target::Service(project, service) => {
                        workspace.rename_service(&project, &service, &name)
                    }
                },
                |_| {},
            );
        });
    }

    pub(super) fn run_workspace_mutation(
        &self,
        success: String,
        operation: impl FnOnce(&ProjectService) -> Result<(), ProjectServiceError> + Send + 'static,
        on_finished: impl FnOnce(&Self) + 'static,
    ) {
        let Some(workspace) = self.workspace() else {
            return;
        };
        let weak = self.downgrade();
        let app = self.application().map(|app| app.downgrade());
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || operation(&workspace)).await;
            let window = weak.upgrade().filter(|window| !window.is_destroyed());
            if let Some(window) = &window {
                on_finished(window);
                window.refresh_environment_labels();
            }
            let saved = matches!(result, Ok(Ok(())));
            if let Some(app) = app.and_then(|app| app.upgrade()) {
                for window in app
                    .windows()
                    .into_iter()
                    .filter_map(|window| window.downcast::<Self>().ok())
                {
                    if saved {
                        window.refresh_listing();
                    } else {
                        window.refresh_environment_labels();
                    }
                }
            }
            let message = match result {
                Ok(Ok(())) => success,
                Ok(Err(error)) => error_message(error),
                Err(_) => gettext("The Workspace operation failed."),
            };
            if let Some(window) = window {
                window.toast(&message);
            }
        });
    }
}

impl Target {
    fn name(
        &self,
        projects: &[envy::domain::project::Project],
    ) -> Result<String, ProjectServiceError> {
        let (project_id, service_id) = match self {
            Self::Project(project) => (project, None),
            Self::Service(project, service) => (project, Some(service)),
        };
        let project = projects
            .iter()
            .find(|project| project.id() == project_id)
            .ok_or(ProjectServiceError::NotFound)?;
        match service_id {
            None => Ok(project.name().to_owned()),
            Some(id) => project
                .services()
                .iter()
                .find(|service| service.id() == id)
                .map(|service| service.name().to_owned())
                .ok_or(ProjectServiceError::NotFound),
        }
    }
}

/// Returns whether the folder needs the D-19.9 confirmation and the URI to
/// register.
///
/// Outside the document portal the resolved path is registered, so the folder
/// that was checked is the folder that is stored and a link to an already
/// registered folder is caught as a duplicate. Portal paths are kept as they
/// are because they are the persistent reference (D-19.2).
fn inspect_folder(path: &Path) -> std::io::Result<(bool, String)> {
    let canonical = fs::canonicalize(path)?;
    // The filesystem root is never a valid project folder, so reject it before
    // asking about broad folders.
    if canonical.parent().is_none() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let folder = fs::metadata(&canonical)?;
    if !folder.is_dir() {
        return Err(ErrorKind::NotADirectory.into());
    }
    if is_portal_path(path) {
        let host_path = document_portal_host_path(path);
        let needs_confirmation =
            portal_folder_needs_confirmation(host_path.as_deref(), &glib::home_dir());
        return Ok((
            needs_confirmation,
            gio::File::for_path(path).uri().to_string(),
        ));
    }
    let uri = gio::File::for_path(&canonical).uri().to_string();
    if fs::metadata(glib::home_dir())
        .is_ok_and(|home| home.dev() == folder.dev() && home.ino() == folder.ino())
    {
        return Ok((true, uri));
    }
    let needs_confirmation = match canonical.parent() {
        Some(parent) => fs::metadata(parent)?.dev() != folder.dev(),
        None => false,
    };
    Ok((needs_confirmation, uri))
}

fn portal_folder_needs_confirmation(host_path: Option<&[u8]>, home: &Path) -> bool {
    let Some(mut bytes) = host_path else {
        return true;
    };
    while let Some(rest) = bytes.strip_suffix(&[0]) {
        bytes = rest;
    }
    let path = Path::new(OsStr::from_bytes(bytes));
    // The portal stores resolved paths; anything else cannot be compared
    // reliably, so it gets the cautious answer.
    if !path.is_absolute()
        || bytes.contains(&0)
        || path
            .components()
            .any(|component| !matches!(component, Component::RootDir | Component::Normal(_)))
    {
        return true;
    }
    if path == home
        || home
            .strip_prefix("/")
            .is_ok_and(|relative| path == Path::new("/var").join(relative))
    {
        return true;
    }
    [("/run/media", 2), ("/media", 2), ("/mnt", 1)]
        .into_iter()
        .any(|(root, depth)| {
            path.strip_prefix(root).is_ok_and(|relative| {
                let components = relative.components();
                components.clone().count() == depth
                    && components
                        .into_iter()
                        .all(|component| matches!(component, Component::Normal(_)))
            })
        })
}

fn is_portal_path(path: &Path) -> bool {
    path.starts_with(glib::user_runtime_dir().join("doc"))
}

fn confirmation(
    heading: &str,
    body: Option<&str>,
    label: &str,
    appearance: adw::ResponseAppearance,
) -> adw::AlertDialog {
    let dialog = adw::AlertDialog::new(Some(heading), body);
    dialog.add_responses(&[(CANCEL, &gettext("Cancel")), (CONFIRM, label)]);
    dialog.set_close_response(CANCEL);
    dialog.set_default_response(Some(CANCEL));
    dialog.set_response_appearance(CONFIRM, appearance);
    dialog
}

fn present_confirmation(
    window: &Window,
    dialog: &adw::AlertDialog,
    on_confirm: impl FnOnce(&Window) + 'static,
) {
    let weak = window.downgrade();
    let on_confirm = std::cell::Cell::new(Some(on_confirm));
    dialog.connect_response(None, move |dialog, response| {
        if let Some(on_confirm) = on_confirm.take()
            && response == CONFIRM
            && dialog.is_response_enabled(CONFIRM)
            && let Some(window) = weak.upgrade().filter(|window| !window.is_destroyed())
        {
            on_confirm(&window);
        }
    });
    dialog.present(Some(window));
}

fn update_name_feedback(dialog: &adw::AlertDialog, entry: &gtk::Entry, error: &gtk::Label) {
    let message = validate_name(entry.text().as_str()).err().map(name_error);
    dialog.set_response_enabled(CONFIRM, message.is_none());
    error.set_label(message.as_deref().unwrap_or_default());
    error.set_visible(message.is_some());
    entry.update_state(&[gtk::accessible::State::Invalid(if message.is_some() {
        gtk::AccessibleInvalidState::True
    } else {
        gtk::AccessibleInvalidState::False
    })]);
}

fn name_error(error: InvalidName) -> String {
    match error {
        InvalidName::Empty => gettext("Enter a name."),
        InvalidName::ControlCharacter => {
            gettext("The name must not contain control or invisible formatting characters.")
        }
        InvalidName::TooLong => gettext("Use 120 characters or fewer."),
    }
}

pub(super) fn error_message(error: ProjectServiceError) -> String {
    match error {
        ProjectServiceError::NotFound => gettext("This Workspace entry no longer exists."),
        ProjectServiceError::AlreadyRegistered => gettext("This folder is already registered."),
        ProjectServiceError::InvalidName(error) => name_error(error),
        ProjectServiceError::InvalidFolder => gettext("Choose a valid local folder."),
        ProjectServiceError::Store(ProjectStoreError::Catalog(
            CatalogError::UnsupportedSchemaVersion { .. },
        )) => gettext("The Workspace catalog was saved by a newer version of Envy."),
        ProjectServiceError::Store(ProjectStoreError::Symlink) => {
            gettext("The Workspace catalog is a symbolic link.")
        }
        ProjectServiceError::Store(ProjectStoreError::Write(ErrorKind::NotADirectory)) => {
            gettext("The configuration folder is a symbolic link or is not a folder.")
        }
        ProjectServiceError::Store(
            ProjectStoreError::ReadOnly
            | ProjectStoreError::Read(_)
            | ProjectStoreError::TooLarge
            | ProjectStoreError::Catalog(_),
        ) => gettext("The Workspace catalog could not be opened for editing and is read-only."),
        ProjectServiceError::Store(_) => gettext("The Workspace catalog could not be saved."),
    }
}

#[cfg(test)]
mod tests {
    use super::portal_folder_needs_confirmation;
    use std::path::Path;

    #[test]
    fn confirms_for_portal_home_and_exact_mount_roots() {
        let home = Path::new("/home/ENVY_TEST_SENTINEL_9F2C");
        for path in [
            b"/home/ENVY_TEST_SENTINEL_9F2C".as_slice(),
            b"/var/home/ENVY_TEST_SENTINEL_9F2C",
            b"/run/media/ENVY_TEST_SENTINEL_9F2C/drive",
            b"/media/ENVY_TEST_SENTINEL_9F2C/drive",
            b"/mnt/drive\xff",
            b"/mnt/drive\0\0",
            b"/mnt/..",
            b"/home/ENVY_TEST_SENTINEL_9F2C/project/..",
            b"relative/drive",
        ] {
            assert!(portal_folder_needs_confirmation(Some(path), home));
        }
        assert!(portal_folder_needs_confirmation(None, home));
    }

    #[test]
    fn skips_confirmation_for_other_portal_paths() {
        let home = Path::new("/home/ENVY_TEST_SENTINEL_9F2C");
        for path in [
            b"/home/ENVY_TEST_SENTINEL_9F2C/project".as_slice(),
            b"/run/media/ENVY_TEST_SENTINEL_9F2C",
            b"/run/media/ENVY_TEST_SENTINEL_9F2C/drive/project",
            b"/media/ENVY_TEST_SENTINEL_9F2C",
            b"/media/ENVY_TEST_SENTINEL_9F2C/drive/project",
            b"/mnt",
            b"/mnt/drive/project",
            b"/mnt-extra/drive",
            b"/work/project",
        ] {
            assert!(!portal_folder_needs_confirmation(Some(path), home));
        }
    }
}
