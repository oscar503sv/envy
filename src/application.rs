use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use envy::services::{
    document_service::SessionError,
    session_registry::{OpenStatus, SessionRegistry},
    storage::StorageError,
};
use gtk::glib;

use crate::{cli, i18n::gettext, ui::window::Window};

const APP_ID: &str = "io.github.oscar503sv.Envy";

pub(crate) type WindowRegistry = Rc<RefCell<SessionRegistry<glib::WeakRef<Window>>>>;

pub(crate) fn new() -> adw::Application {
    let app = adw::Application::new(Some(APP_ID), gio::ApplicationFlags::HANDLES_OPEN);
    gtk::glib::set_application_name(gettext("Envy"));

    let quit = gio::SimpleAction::new("quit", None);
    let weak_app = app.downgrade();
    quit.connect_activate(move |action, _| {
        if let Some(app) = weak_app.upgrade() {
            Window::request_quit(&app, action);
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
        move |app| {
            present_window(app, &sessions);
        }
    });
    // GApplication resolves CLI arguments in the invoking process before
    // forwarding their file URIs to the primary instance.
    app.connect_open(move |app, files, _| {
        let app = app.clone();
        let files = files.to_vec();
        let sessions = Rc::clone(&sessions);
        let hold = app.hold();
        glib::MainContext::default().spawn_local(async move {
            let _hold = hold;
            for file in files {
                open_file(&app, &sessions, &file, None).await;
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
    file: &gio::File,
    target: Option<&Window>,
) {
    let resource = match cli::resource_for(file) {
        Ok(resource) => resource,
        Err(error) => {
            show_open_error(&error_window(app, sessions, target), error);
            return;
        }
    };

    loop {
        let status = sessions.borrow_mut().begin_open(&resource);
        match status {
            OpenStatus::AlreadyOpen(window) => {
                if let Some(window) = window.upgrade() {
                    window.present();
                    return;
                }
                // A destroyed window normally removes its own entry. A dead
                // handle without one means shutdown skipped the signal, so
                // treat the document as not open and try again.
                sessions.borrow_mut().remove(&resource);
            }
            OpenStatus::AlreadyOpening => return,
            OpenStatus::Reserved => break,
        }
    }

    match cli::open_resource(resource.clone()).await {
        Ok(session) => {
            let window = document_window(app, target);
            sessions.borrow_mut().register(resource, window.downgrade());
            window.attach_registry(Rc::clone(sessions));
            window.show_opened_document(session);
            window.present();
        }
        // A link never reads its target on open. Show a notice with no content
        // and let the user pick the file explicitly.
        Err(SessionError::Storage(StorageError::Symlink)) => {
            let window = document_window(app, target);
            sessions
                .borrow_mut()
                .register(resource.clone(), window.downgrade());
            window.attach_registry(Rc::clone(sessions));
            window.show_symlink_notice(file, resource);
            window.present();
        }
        Err(error) => {
            sessions.borrow_mut().cancel_open(&resource);
            show_open_error(&error_window(app, sessions, target), error);
        }
    }
}

/// A welcome window takes the document it just opened; any other target keeps
/// its current content and the document lands in a new window.
fn document_window(app: &adw::Application, target: Option<&Window>) -> Window {
    match target.filter(|window| window.is_welcome()) {
        Some(window) => window.clone(),
        None => Window::new(app),
    }
}

/// The window that started the open carries its error unless it was closed
/// meanwhile.
fn error_window(
    app: &adw::Application,
    sessions: &WindowRegistry,
    target: Option<&Window>,
) -> gtk::Window {
    match target.filter(|window| !window.is_destroyed()) {
        Some(window) => window.clone().upcast(),
        None => present_window(app, sessions),
    }
}

fn present_window(app: &adw::Application, sessions: &WindowRegistry) -> gtk::Window {
    let existing = app.active_window().or_else(|| {
        app.windows().into_iter().find(|window| {
            window
                .downcast_ref::<Window>()
                .is_some_and(Window::is_welcome)
        })
    });
    if let Some(window) = existing {
        window.present();
        return window;
    }
    let window = Window::new(app);
    window.attach_registry(Rc::clone(sessions));
    window.present();
    window.upcast()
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
