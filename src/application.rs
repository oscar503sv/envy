use adw::prelude::*;

use crate::i18n::gettext;
use crate::ui::window::Window;

const APP_ID: &str = "io.github.oscar503sv.Envy";

pub(crate) fn new() -> adw::Application {
    let app = adw::Application::new(Some(APP_ID), gio::ApplicationFlags::HANDLES_OPEN);
    gtk::glib::set_application_name(gettext("Envy"));
    app.connect_activate(present_window);
    // ENV-T034 will open the files and ENV-T035 will assign document windows.
    app.connect_open(|app, _, _| present_window(app));
    app
}

fn present_window(app: &adw::Application) {
    let window = app
        .active_window()
        .unwrap_or_else(|| Window::new(app).upcast());
    window.present();
}
