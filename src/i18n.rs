use std::path::{Path, PathBuf};

use gettextrs::{LocaleCategory, bind_textdomain_codeset, bindtextdomain, setlocale, textdomain};

pub(crate) use gettextrs::gettext;

const DOMAIN: &str = "envy";

/// Call before starting threads or initializing GTK.
#[allow(unsafe_code, reason = "initializes the process locale at startup")]
pub(crate) unsafe fn init() {
    // SAFETY: The caller guarantees single-threaded startup.
    if unsafe { setlocale(LocaleCategory::LcAll, "") }.is_none() {
        return;
    }
    if let Some(directory) = locale_directory() {
        let _ = bind_catalog(&directory);
    }
}

pub(crate) fn bind_catalog(directory: &Path) -> std::io::Result<()> {
    bind_textdomain_codeset(DOMAIN, "UTF-8")?;
    bindtextdomain(DOMAIN, directory)?;
    textdomain(DOMAIN)?;
    Ok(())
}

fn locale_directory() -> Option<PathBuf> {
    if let Some(directory) = option_env!("ENVY_LOCALEDIR") {
        return Some(PathBuf::from(directory));
    }

    let executable = std::env::current_exe().ok()?;
    Some(executable.parent()?.parent()?.join("share/locale"))
}

pub(crate) fn ngettext(singular: &str, plural: &str, count: usize) -> String {
    gettextrs::ngettext(singular, plural, u32::try_from(count).unwrap_or(u32::MAX))
}
