//! Envy binary: hosts the GTK UI.

mod application;
mod cli;
mod i18n;
#[cfg(test)]
mod test_support;
mod ui;
mod workspace_state;

use std::io::Write;
use std::panic::{self, Location};

use gio::prelude::*;
use gtk::glib;

use i18n::gettext;

#[allow(
    unsafe_code,
    reason = "initializes the locale before GTK or other threads"
)]
fn main() -> glib::ExitCode {
    // SAFETY: No GTK initialization or threads have been started.
    unsafe { i18n::init() };
    panic::set_hook(Box::new(|info| write_panic_location(info.location())));

    if gio::resources_register_include!("envy.gresource").is_err() {
        return glib::ExitCode::FAILURE;
    }
    application::new().run()
}

#[allow(
    clippy::disallowed_methods,
    reason = "the panic hook emits only a fixed message and a source location"
)]
fn write_panic_location(location: Option<&Location<'_>>) {
    let _ = std::io::stderr()
        .lock()
        .write_all(format_panic_location(location).as_bytes());
}

fn format_panic_location(location: Option<&Location<'_>>) -> String {
    match location {
        Some(location) => {
            let source = location
                .file()
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(location.file());
            // Translators: {source} and {line} identify a location in Envy's source code.
            gettext("Envy encountered a panic at {source}:{line}\n")
                .replace("{line}", &location.line().to_string())
                .replace("{source}", source)
        }
        None => gettext("Envy encountered a panic\n"),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        process::Command,
        sync::{Arc, OnceLock},
    };

    use super::*;

    #[test]
    fn panic_line_omits_payload() {
        const CHILD_FLAG: &str = "ENVY_TEST_PANIC_HOOK_CHILD";
        if std::env::var_os(CHILD_FLAG).is_none() {
            let executable = std::env::current_exe().expect("test executable");
            let output = Command::new(executable)
                .args(["--exact", "tests::panic_line_omits_payload"])
                .env(CHILD_FLAG, "1")
                .output()
                .expect("isolated panic hook test");
            assert!(output.status.success());
            return;
        }

        const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

        let line = Arc::new(OnceLock::new());
        let captured = Arc::clone(&line);
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let _ = captured.set(format_panic_location(info.location()));
        }));
        let expected_line = line!() + 1;
        let result = panic::catch_unwind(|| panic::panic_any(SENTINEL));
        panic::set_hook(previous);

        assert!(result.is_err());
        let output = line.get().expect("panic hook ran");
        assert!(!output.contains(SENTINEL));
        assert!(*output == format!("Envy encountered a panic at main.rs:{expected_line}\n"));
    }
}
