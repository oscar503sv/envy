use std::{
    cell::{Cell, RefCell},
    future::poll_fn,
    ops::ControlFlow,
    rc::Rc,
    sync::Arc,
    task::Poll,
};

use adw::prelude::*;
use envy::infrastructure::{project_store::TomlProjectStore, state_store::TomlStateStore};
use envy::services::{
    document_service::{DocumentSession, SessionError},
    project_service::ProjectService,
    project_store::ProjectStore,
    session_registry::{OpenStatus, SessionKey, SessionRegistry},
    state_store::StateStore,
    storage::{ResourceRef, StorageError},
};
use gtk::glib;

use crate::{cli, i18n::gettext, ui::window::Window, workspace_state::WorkspaceStateWriter};

const APP_ID: &str = "io.github.oscar503sv.Envy";
const VERSION_OPTION: &str = "version";

pub(crate) type WindowRegistry = Rc<RefCell<SessionRegistry<WindowHandle>>>;

#[derive(Clone)]
pub(crate) struct WindowHandle {
    pub(crate) id: usize,
    window: glib::WeakRef<Window>,
    is_workspace: bool,
}

pub(crate) struct WindowOwner {
    pub(crate) window: Window,
    is_workspace: bool,
}

pub(crate) fn reserve_window(
    sessions: &WindowRegistry,
    key: &SessionKey,
) -> OpenStatus<WindowOwner> {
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
                    return OpenStatus::AlreadyOpen(WindowOwner {
                        window,
                        is_workspace: handle.is_workspace,
                    });
                }
                sessions
                    .borrow_mut()
                    .remove_if(key, |current| current.id == handle.id);
            }
        }
    }
}

pub(crate) struct OpenReservation {
    registry: WindowRegistry,
    pub(crate) key: SessionKey,
}

impl OpenReservation {
    pub(crate) fn register(&self, window: &Window, is_workspace: bool) {
        self.registry.borrow_mut().register(
            self.key.clone(),
            WindowHandle {
                id: window.registry_id(),
                window: window.downgrade(),
                is_workspace,
            },
        );
    }
}

impl Drop for OpenReservation {
    fn drop(&mut self) {
        self.registry.borrow_mut().cancel_open(&self.key);
    }
}

pub(crate) enum OpenResult {
    Document(Box<DocumentSession>, OpenReservation),
    Occupied(WindowOwner, SessionKey),
    Symlink(OpenReservation),
    Failed(SessionError),
}

async fn wait_for_window(
    registry: &WindowRegistry,
    key: &SessionKey,
) -> Result<OpenReservation, WindowOwner> {
    poll_fn(|cx| match reserve_window(registry, key) {
        OpenStatus::AlreadyOpen(owner) => Poll::Ready(Err(owner)),
        OpenStatus::Reserved => Poll::Ready(Ok(OpenReservation {
            registry: Rc::clone(registry),
            key: key.clone(),
        })),
        OpenStatus::AlreadyOpening => {
            registry.borrow_mut().wait_for_open(key, cx.waker());
            Poll::Pending
        }
    })
    .await
}

pub(crate) async fn open_registered(
    registry: &WindowRegistry,
    resource: &ResourceRef,
) -> OpenResult {
    let key = SessionKey::new(resource, cli::probe_identity(resource).await.ok());
    let mut reservation = match wait_for_window(registry, &key).await {
        Ok(reservation) => reservation,
        Err(owner) => return OpenResult::Occupied(owner, key),
    };
    let session = match cli::open_resource(resource.clone()).await {
        Ok(session) => session,
        Err(SessionError::Storage(StorageError::Symlink)) => {
            return OpenResult::Symlink(reservation);
        }
        Err(error) => return OpenResult::Failed(error),
    };
    let opened_key = Window::session_key(&session);
    if opened_key != key {
        drop(reservation);
        reservation = match wait_for_window(registry, &opened_key).await {
            Ok(reservation) => reservation,
            Err(owner) => return OpenResult::Occupied(owner, opened_key),
        };
    }
    OpenResult::Document(Box::new(session), reservation)
}

pub(crate) fn new() -> adw::Application {
    glib::set_application_name(&gettext("Envy"));
    new_with_stores(
        Arc::new(TomlProjectStore::new()),
        Some(Arc::new(TomlStateStore::new())),
    )
}

#[cfg(test)]
pub(crate) fn new_with_project_store(store: Arc<dyn ProjectStore>) -> adw::Application {
    new_with_stores(store, None)
}

pub(crate) fn new_with_stores(
    store: Arc<dyn ProjectStore>,
    state: Option<Arc<dyn StateStore>>,
) -> adw::Application {
    let workspace = Arc::new(ProjectService::new(store));
    let state = state.map(|store| Rc::new(WorkspaceStateWriter::new(store)));
    let app = adw::Application::new(Some(APP_ID), gio::ApplicationFlags::HANDLES_OPEN);
    app.set_option_context_parameter_string(Some(&gettext("[FILE…]")));
    app.set_option_context_summary(Some(&gettext("Edit .env files.")));
    app.add_main_option(
        VERSION_OPTION,
        glib::Char(0),
        glib::OptionFlags::NONE,
        glib::OptionArg::None,
        &gettext("Show the version and exit"),
        None,
    );
    app.connect_handle_local_options(|_, options| {
        if options.contains(VERSION_OPTION) {
            cli::print_version();
            ControlFlow::Break(glib::ExitCode::SUCCESS)
        } else {
            ControlFlow::Continue(())
        }
    });
    // GTK is only initialized once the application starts up.
    app.connect_startup(|_| {
        gtk::Window::set_default_icon_name(APP_ID);
        crate::ui::secondary_text::install();
    });

    let close_state = state.clone();
    app.connect_window_removed(move |app, _| {
        // Recompute after GTK has removed the closing document from its list.
        let weak = app.downgrade();
        let state = close_state.clone();
        glib::idle_add_local_once(move || {
            if let Some(app) = weak.upgrade() {
                Window::refresh_workspace_modified(&app);
                if app.windows().is_empty()
                    && let Some(state) = state
                {
                    state.bound_hold_after_last_window(app.upcast_ref());
                }
            }
        });
    });

    let quit = gio::SimpleAction::new("quit", None);
    let weak_app = app.downgrade();
    let is_quit_pending = Rc::new(Cell::new(false));
    let quit_state = state.clone();
    quit.connect_activate(move |_, _| {
        if let Some(app) = weak_app.upgrade()
            && !app
                .active_window()
                .and_downcast::<Window>()
                .is_some_and(|window| window.has_modal_shortcut_block())
        {
            Window::request_quit(&app, &is_quit_pending, quit_state.clone());
        }
    });
    app.add_action(&quit);
    app.set_accels_for_action("app.quit", &["<Control>q"]);
    app.set_accels_for_action("window.close", &["<Control>w"]);
    app.set_accels_for_action("win.open", &["<Control>o"]);
    app.set_accels_for_action("win.search", &["<Control>f"]);
    app.set_accels_for_action("win.add-variable", &["<Control>n"]);
    app.set_accels_for_action("win.refresh-workspace", &["<Control>r", "F5"]);
    app.set_accels_for_action("win.navigate-back", &["<Alt>Left"]);
    app.set_accels_for_action("win.save", &["<Control>s"]);
    app.set_accels_for_action("win.save-as", &["<Control><Shift>s"]);
    app.set_accels_for_action("win.paste-variables", &["<Control><Shift>v"]);
    app.set_accels_for_action("win.undo", &["<Control>z"]);
    app.set_accels_for_action("win.redo", &["<Control><Shift>z", "<Control>y"]);

    let sessions: WindowRegistry = Rc::default();

    app.connect_activate({
        let sessions = Rc::clone(&sessions);
        let workspace = Arc::clone(&workspace);
        let state = state.clone();
        move |app| {
            present_window(app, &sessions, &workspace, state.as_ref(), true);
        }
    });
    // GApplication resolves CLI arguments in the invoking process before
    // forwarding their file URIs to the primary instance.
    app.connect_open(move |app, files, _| {
        let app = app.clone();
        let workspace = Arc::clone(&workspace);
        let state = state.clone();
        let files = files.to_vec();
        let sessions = Rc::clone(&sessions);
        let hold = app.hold();
        glib::MainContext::default().spawn_local(async move {
            let _hold = hold;
            let mut errors = Vec::new();
            for file in files {
                if let Err(error) = try_open_file(&app, &sessions, &workspace, &file, None).await {
                    errors.push(error);
                }
            }
            if let Some((title, body)) = cli::open_error_summary(errors) {
                let window = error_window(&app, &sessions, &workspace, None, state.as_ref());
                show_open_error(&window, &title, &body);
            }
        });
    });
    app
}

pub(crate) enum OpenOutcome {
    Document,
    Notice(Window),
    Unchanged,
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
    matches!(
        open_file_with_outcome(app, sessions, workspace, file, target).await,
        OpenOutcome::Document
    )
}

pub(crate) async fn open_file_with_outcome(
    app: &adw::Application,
    sessions: &WindowRegistry,
    workspace: &Arc<ProjectService>,
    file: &gio::File,
    target: Option<&Window>,
) -> OpenOutcome {
    let state = target.and_then(Window::workspace_state_writer);
    match try_open_file(app, sessions, workspace, file, target).await {
        Ok(outcome) => outcome,
        Err(error) => {
            let window = error_window(app, sessions, workspace, target, state.as_ref());
            show_open_error(
                &window,
                &gettext("Could Not Open File"),
                &cli::open_error_message(error),
            );
            OpenOutcome::Unchanged
        }
    }
}

async fn try_open_file(
    app: &adw::Application,
    sessions: &WindowRegistry,
    workspace: &Arc<ProjectService>,
    file: &gio::File,
    target: Option<&Window>,
) -> Result<OpenOutcome, SessionError> {
    let resource = cli::resource_for(file)?;

    match open_registered(sessions, &resource).await {
        OpenResult::Occupied(owner, key) => {
            owner.window.present();
            if owner.is_workspace {
                if owner.window.request_workspace_session(&key, resource.uri()) {
                    return Ok(OpenOutcome::Document);
                }
                return Ok(if owner.window.notice_resource().is_some() {
                    OpenOutcome::Notice(owner.window)
                } else {
                    OpenOutcome::Unchanged
                });
            }
            if owner.window.session().is_some() {
                Ok(OpenOutcome::Document)
            } else {
                Ok(OpenOutcome::Notice(owner.window))
            }
        }
        OpenResult::Document(session, reservation) => {
            let window = document_window(app, workspace, target);
            window.attach_registry(Rc::clone(sessions));
            window.set_registry_key(reservation.key.clone());
            reservation.register(&window, false);
            window.show_opened_document(*session);
            window.present();
            Ok(OpenOutcome::Document)
        }
        // A link never reads its target on open. Show a notice with no content
        // and let the user pick the file explicitly.
        OpenResult::Symlink(reservation) => {
            let window = document_window(app, workspace, target);
            window.attach_registry(Rc::clone(sessions));
            window.set_registry_key(reservation.key.clone());
            reservation.register(&window, false);
            window.show_symlink_notice(file, resource);
            window.present();
            Ok(OpenOutcome::Notice(window))
        }
        OpenResult::Failed(error) => Err(error),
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
    state: Option<&Rc<WorkspaceStateWriter>>,
) -> gtk::Window {
    match target.filter(|window| !window.is_destroyed()) {
        Some(window) => window.clone().upcast(),
        None => present_window(app, sessions, workspace, state, false),
    }
}

fn present_window(
    app: &adw::Application,
    sessions: &WindowRegistry,
    workspace: &Arc<ProjectService>,
    state: Option<&Rc<WorkspaceStateWriter>>,
    should_restore: bool,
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
    window.attach_workspace_state(state.cloned(), should_restore);
    window.install_workspace_page();
    window.present();
    window.upcast()
}

fn workspace_window(app: &adw::Application, workspace: &Arc<ProjectService>) -> Window {
    let window = Window::new(app);
    window.attach_workspace(Arc::clone(workspace));
    window
}

fn show_open_error(window: &gtk::Window, title: &str, body: &str) {
    let dialog = adw::AlertDialog::new(Some(title), Some(body));
    dialog.add_response("close", &gettext("Close"));
    dialog.set_default_response(Some("close"));
    dialog.set_close_response("close");
    dialog.present(Some(window));
}
