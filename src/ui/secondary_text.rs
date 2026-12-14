//! Contrast of secondary text outside high contrast mode.

use gtk::gdk;

const STYLESHEET: &str = "/io/github/oscar503sv/Envy/secondary-text.css";

/// libadwaita dims secondary text to 55 % opacity, which leaves caption-sized
/// text below the WCAG AA ratio of 4.5:1 in the light style. High contrast mode
/// already raises that opacity, so the override only applies while it is off.
/// `@media (prefers-contrast)` would need GTK 4.20; this works on 4.14.
pub(crate) fn install() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_resource(STYLESHEET);
    let manager = adw::StyleManager::for_display(&display);
    let apply = move |manager: &adw::StyleManager| {
        gtk::style_context_remove_provider_for_display(&display, &provider);
        if !manager.is_high_contrast() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    };
    apply(&manager);
    manager.connect_high_contrast_notify(apply);
}
