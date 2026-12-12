use adw::prelude::*;
use gtk::glib::{
    self,
    translate::{IntoGlib, ToGlibPtr},
};

pub(super) fn has_text_property(
    widget: &impl IsA<gtk::Accessible>,
    property: gtk::AccessibleProperty,
    expected: &str,
) -> bool {
    assert!(matches!(
        property,
        gtk::AccessibleProperty::Label | gtk::AccessibleProperty::Description
    ));
    let expected = glib::GString::from(expected);
    #[allow(
        unsafe_code,
        reason = "GTK exposes text accessibility test queries as varargs"
    )]
    // SAFETY: Label and Description take one NUL-terminated string. A mismatch
    // returns an owned GLib string, which must not reach test output.
    unsafe {
        let mismatch = gtk::ffi::gtk_test_accessible_check_property(
            widget.as_ref().to_glib_none().0,
            property.into_glib(),
            expected.as_ptr(),
        );
        let matches = mismatch.is_null();
        glib::ffi::g_free(mismatch.cast());
        matches
    }
}

pub(super) fn check_description(widget: &impl IsA<gtk::Accessible>, expected: &str) {
    assert!(
        has_text_property(widget, gtk::AccessibleProperty::Description, expected),
        "accessible description mismatch"
    );
}
