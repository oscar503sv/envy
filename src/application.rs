use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

use adw::prelude::*;
use envy::infrastructure::project_store::TomlProjectStore;
use envy::services::{
    document_service::SessionError,
    project_service::ProjectService,
    project_store::ProjectStore,
    session_registry::{OpenStatus, SessionKey, SessionRegistry},
    storage::StorageError,
};
use gtk::glib;

use crate::{cli, i18n::gettext, ui::window::Window};

const APP_ID: &str = "io.github.oscar503sv.Envy";

pub(crate) type WindowRegistry = Rc<RefCell<SessionRegistry<WindowHandle>>>;

#[derive(Clone)]
pub(crate) struct WindowHandle {
    pub(crate) id: usize,
    window: glib::WeakRef<Window>,
}

pub(crate) fn reserve_window(sessions: &WindowRegistry, key: &SessionKey) -> OpenStatus<Window> {
    loop {
        let status = sessions.borrow_mut().begin_open(key);
        match status {
            OpenStatus::Reserved => return OpenStatus::Reserved,
            OpenStatus::AlreadyOpening => return OpenStatus::AlreadyOpening,
            OpenStatus::AlreadyOpen(handle) => {
                if let Some(window) = handle
                    .window
                    .upgrade()
                    .filter(|window| !window.is_destroyed())
                {
                    return OpenStatus::AlreadyOpen(window);
                }
                sessions
                    .borrow_mut()
                    .remove_if(key, |current| current.id == handle.id);
            }
        }
    }
}

fn register_window(window: &Window, sessions: &WindowRegistry, key: SessionKey) {
    window.attach_registry(Rc::clone(sessions));
    window.set_registry_key(key.clone());
    sessions.borrow_mut().register(
        key,
        WindowHandle {
            id: window.registry_id(),
            window: window.downgrade(),
        },
    );
}

pub(crate) fn new() -> adw::Application {
    glib::set_application_name(gettext("Envy"));
    new_with_project_store(Arc::new(TomlProjectStore::new()))
}

pub(crate) fn new_with_project_store(store: Arc<dyn ProjectStore>) -> adw::Application {
    let workspace = Arc::new(ProjectService::new(store));
    let app = adw::Application::new(Some(APP_ID), gio::ApplicationFlags::HANDLES_OPEN);

    app.connect_window_removed(|app, _| {
        // Recompute after GTK has removed the closing document from its list.
        let weak = app.downgrade();
        glib::idle_add_local_once(move || {
            if let Some(app) = weak.upgrade() {
                Window::refresh_workspace_modified(&app);
            }
        });
    });

    let quit = gio::SimpleAction::new("quit", None);
    let weak_app = app.downgrade();
    let is_quit_pending = Rc::new(Cell::new(false));
    quit.connect_activate(move |_, _| {
        if let Some(app) = weak_app.upgrade() {
            Window::request_quit(&app, &is_quit_pending);
        }
    });
    app.add_action(&quit);
    app.set_accels_for_action("app.quit", &["<Control>q"]);
    app.set_accels_for_action("window.close", &["<Control>w"]);
    app.set_accels_for_action("win.open", &["<Control>o"]);
    app.set_accels_for_action("win.save", &["<Control>s"]);
    app.set_accels_for_action("win.save-as", &["<Control><Shift>s"]);
    app.set_accels_for_action("win.paste-variables", &["<Control><Shift>v"]);
    app.set_accels_for_action("win.undo", &["<Control>z"]);
    app.set_accels_for_action("win.redo", &["<Control><Shift>z", "<Control>y"]);

    let sessions: WindowRegistry = Rc::default();

    app.connect_activate({
        let sessions = Rc::clone(&sessions);
        let workspace = Arc::clone(&workspace);
        move |app| {
            present_window(app, &sessions, &workspace);
        }
    });
    // GApplication resolves CLI arguments in the invoking process before
    // forwarding their file URIs to the primary instance.
    app.connect_open(move |app, files, _| {
        let app = app.clone();
        let workspace = Arc::clone(&workspace);
        let files = files.to_vec();
        let sessions = Rc::clone(&sessions);
        let hold = app.hold();
        glib::MainContext::default().spawn_local(async move {
            let _hold = hold;
            for file in files {
                open_file(&app, &sessions, &workspace, &file, None).await;
            }
        });
    });
    app
}

/// Opens `file` into `target` when that window still has no document, or into
/// a new window otherwise. Any failure reuses the window that started the
/// open so repeated errors never stack empty windows.
pub(crate) async fn open_file(
    app: &adw::Application,
    sessions: &WindowRegistry,
    workspace: &Arc<ProjectService>,
    file: &gio::File,
    target: Option<&Window>,
) -> bool {
    let resource = match cli::resource_for(file) {
        Ok(resource) => resource,
        Err(error) => {
            show_open_error(&error_window(app, sessions, workspace, target), error);
            return false;
        }
    };

    let key = SessionKey::new(&resource, cli::probe_identity(&resource).await.ok());
    match reserve_window(sessions, &key) {
        OpenStatus::AlreadyOpen(window) => {
            window.present();
            return window.session().is_some();
        }
        OpenStatus::AlreadyOpening => return false,
        OpenStatus::Reserved => {}
    }

    match cli::open_resource(resource.clone()).await {
        Ok(session) => {
            let opened_key = Window::session_key(&session);
            if opened_key != key {
                sessions.borrow_mut().cancel_open(&key);
                match reserve_window(sessions, &opened_key) {
                    OpenStatus::AlreadyOpen(window) => {
                        window.present();
                        return window.session().is_some();
                    }
                    OpenStatus::AlreadyOpening => return false,
                    OpenStatus::Reserved => {}
                }
            }

            let window = document_window(app, workspace, target);
            register_window(&window, sessions, opened_key);
            window.show_opened_document(session);
            window.present();
            true
        }
        // A link never reads its target on open. Show a notice with no content
        // and let the user pick the file explicitly.
        Err(SessionError::Storage(StorageError::Symlink)) => {
            let window = document_window(app, workspace, target);
            register_window(&window, sessions, key);
            window.show_symlink_notice(file, resource);
            window.present();
            false
        }
        Err(error) => {
            sessions.borrow_mut().cancel_open(&key);
            show_open_error(&error_window(app, sessions, workspace, target), error);
            false
        }
    }
}

/// A welcome window takes the document it just opened; any other target keeps
/// its current content and the document lands in a new window.
fn document_window(
    app: &adw::Application,
    workspace: &Arc<ProjectService>,
    target: Option<&Window>,
) -> Window {
    match target.filter(|window| window.is_welcome()) {
        Some(window) => window.clone(),
        None => workspace_window(app, workspace),
    }
}

/// The window that started the open carries its error unless it was closed
/// meanwhile.
fn error_window(
    app: &adw::Application,
    sessions: &WindowRegistry,
    workspace: &Arc<ProjectService>,
    target: Option<&Window>,
) -> gtk::Window {
    match target.filter(|window| !window.is_destroyed()) {
        Some(window) => window.clone().upcast(),
        None => present_window(app, sessions, workspace),
    }
}

fn present_window(
    app: &adw::Application,
    sessions: &WindowRegistry,
    workspace: &Arc<ProjectService>,
) -> gtk::Window {
    let existing = app
        .windows()
        .into_iter()
        .find(|window| {
            window
                .downcast_ref::<Window>()
                .is_some_and(|window| window.is_welcome() || window.is_workspace_visible())
        })
        .or_else(|| app.active_window());
    if let Some(window) = existing {
        window.present();
        return window;
    }
    let window = workspace_window(app, workspace);
    window.attach_registry(Rc::clone(sessions));
    window.install_workspace_page();
    window.present();
    window.upcast()
}

fn workspace_window(app: &adw::Application, workspace: &Arc<ProjectService>) -> Window {
    let window = Window::new(app);
    window.attach_workspace(Arc::clone(workspace));
    window
}

fn show_open_error(window: &gtk::Window, error: envy::services::document_service::SessionError) {
    let dialog = adw::AlertDialog::new(
        Some(gettext("Could Not Open File")),
        Some(cli::open_error_message(error)),
    );
    dialog.add_response("close", gettext("Close"));
    dialog.set_default_response(Some("close"));
    dialog.set_close_response("close");
    dialog.present(Some(window));
}
