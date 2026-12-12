//! A custom harness keeps locale initialization on the only thread.

#[path = "../src/i18n.rs"]
#[allow(
    dead_code,
    reason = "the harness supplies a temporary catalog directory"
)]
mod i18n;
#[path = "common/project_temp_dir.rs"]
mod project_temp_dir;

use std::{fs, path::Path, process::Command};

fn main() {
    if let Some(directory) = std::env::var_os("ENVY_TEST_LOCALE_DIRECTORY") {
        let expects_spanish = std::env::var_os("ENVY_TEST_EXPECT_ENGLISH").is_none();
        verify_catalog(Path::new(&directory), expects_spanish);
        return;
    }

    let directory = project_temp_dir::TempDir::new();
    let messages = directory.path("es/LC_MESSAGES");
    assert!(fs::create_dir_all(&messages).is_ok());
    let compiled = Command::new("msgfmt")
        .args(["--check", "-o"])
        .arg(messages.join("envy.mo"))
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/po/es.po"))
        .status();
    assert!(
        compiled.is_ok_and(|status| status.success()),
        "msgfmt must compile the Spanish catalog"
    );

    let executable = std::env::current_exe();
    assert!(executable.is_ok(), "the test executable must be available");
    let Ok(executable) = executable else { return };
    let catalog = directory.path("");

    // GNU gettext disables LANGUAGE under C and, on some versions, C.UTF-8.
    let spanish = &[("LC_ALL", "es_ES.UTF-8"), ("LANGUAGE", "es")];
    spawn_scenario(&executable, &catalog, spanish, false);
    // A C locale must ignore even an available catalog.
    let c_locale = &[("LC_ALL", "C")];
    spawn_scenario(&executable, &catalog, c_locale, true);
    // A missing catalog file falls back to the source language.
    let missing = project_temp_dir::TempDir::new();
    assert!(fs::create_dir_all(missing.path("es/LC_MESSAGES")).is_ok());
    spawn_scenario(&executable, &missing.path(""), spanish, true);
    // An uninstalled language must not pick up the locale's catalog.
    let unknown_language = &[("LC_ALL", "es_ES.UTF-8"), ("LANGUAGE", "xx")];
    spawn_scenario(&executable, &catalog, unknown_language, true);
}

fn spawn_scenario(
    executable: &Path,
    directory: &Path,
    environment: &[(&str, &str)],
    expects_english: bool,
) {
    let mut command = Command::new(executable);
    command.env("ENVY_TEST_LOCALE_DIRECTORY", directory);
    if expects_english {
        command.env("ENVY_TEST_EXPECT_ENGLISH", "1");
        // LANGUAGE would override the scenario's locale selection.
        command.env_remove("LANGUAGE");
    }
    for (key, value) in environment {
        command.env(key, value);
    }
    let verified = command.status();
    assert!(
        verified.is_ok_and(|status| status.success()),
        "locale fallback smoke test failed for {environment:?}"
    );
}

#[allow(
    unsafe_code,
    reason = "the custom harness runs before starting any threads"
)]
fn verify_catalog(directory: &Path, expects_spanish: bool) {
    // SAFETY: This child process runs a single thread and sets the locale once.
    let locale = unsafe { gettextrs::setlocale(gettextrs::LocaleCategory::LcAll, "") };
    assert!(
        locale.is_some(),
        "install the es_ES.UTF-8 locale before running this test"
    );
    assert!(i18n::bind_catalog(directory).is_ok());
    let saved = if expects_spanish { "Guardar" } else { "Save" };
    assert!(i18n::gettext("Save") == saved);
    let two_lines = if expects_spanish {
        "{count} líneas"
    } else {
        "{count} lines"
    };
    assert!(i18n::ngettext("{count} line", "{count} lines", 2) == two_lines);
}
