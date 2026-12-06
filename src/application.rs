use std::{cell::RefCell, rc::Rc};

use adw::prelude::*;
use gtk::glib;

use crate::{cli, i18n::gettext, ui::window::Window};

const APP_ID: &str = "io.github.oscar503sv.Envy";

pub(crate) fn new() -> adw::Application {
    let app = adw::Application::new(Some(APP_ID), gio::ApplicationFlags::HANDLES_OPEN);
    gtk::glib::set_application_name(gettext("Envy"));

    let quit = gio::SimpleAction::new("quit", None);
    let weak_app = app.downgrade();
    quit.connect_activate(move |_, _| {
        if let Some(app) = weak_app.upgrade() {
            app.quit();
        }
    });
    app.add_action(&quit);
    app.set_accels_for_action("app.quit", &["<Control>q"]);
    app.set_accels_for_action("window.close", &["<Control>w"]);

    app.connect_activate(|app| {
        present_window(app);
    });
    // GApplication resolves CLI arguments in the invoking process before
    // forwarding their file URIs to the primary instance.
    app.connect_open(|app, files, _| {
        let app = app.clone();
        let files = files.to_vec();
        let hold = app.hold();
        glib::MainContext::default().spawn_local(async move {
            let _hold = hold;
            for file in files {
                match cli::open(&file).await {
                    Ok(session) => {
                        let window = Window::new(&app);
                        if let Some(path) = file.path() {
                            window.set_title(Some(&glib::filename_display_basename(path)));
                        }
                        window.show_document(Rc::new(RefCell::new(session)));
                        window.present();
                    }
                    Err(error) => show_open_error(&present_window(&app), error),
                }
            }
        });
    });
    app
}

fn present_window(app: &adw::Application) -> gtk::Window {
    let window = app
        .active_window()
        .unwrap_or_else(|| Window::new(app).upcast());
    window.present();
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
