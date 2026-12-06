use std::cell::RefCell;
use std::rc::Rc;

use adw::subclass::prelude::*;
use envy::services::document_service::DocumentSession;
use gtk::glib;
use gtk::{CompositeTemplate, TemplateChild};

use crate::{i18n::gettext, ui::editor::EditorView};

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/io/github/oscar503sv/Envy/ui/window.ui")]
    pub struct Window {
        #[template_child]
        pub(super) toast_overlay: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        pub(super) banner: TemplateChild<adw::Banner>,
        #[template_child]
        pub(super) stack: TemplateChild<gtk::Stack>,
        pub(super) session: RefCell<Option<Rc<RefCell<DocumentSession>>>>,
        pub(super) editor: RefCell<Option<EditorView>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Window {
        const NAME: &'static str = "EnvyWindow";
        type Type = super::Window;
        type ParentType = adw::ApplicationWindow;

        fn class_init(class: &mut Self::Class) {
            class.bind_template();
        }

        fn instance_init(instance: &glib::subclass::InitializingObject<Self>) {
            instance.init_template();
        }
    }

    impl ObjectImpl for Window {
        fn constructed(&self) {
            self.parent_constructed();
            let window = self.obj().downgrade();
            self.banner.connect_button_clicked(move |_| {
                if let Some(window) = window.upgrade() {
                    window.acknowledge_warning();
                }
            });
        }
    }
    impl WidgetImpl for Window {}
    impl WindowImpl for Window {}
    impl ApplicationWindowImpl for Window {}
    impl AdwApplicationWindowImpl for Window {}
}

glib::wrapper! {
    pub struct Window(ObjectSubclass<imp::Window>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Buildable,
                    gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl Window {
    pub(crate) fn new(app: &adw::Application) -> Self {
        glib::Object::builder().property("application", app).build()
    }

    pub(crate) fn show_document(&self, session: Rc<RefCell<DocumentSession>>) {
        let editor = EditorView::new(Rc::clone(&session));

        if let Some(previous) = self.imp().editor.borrow_mut().take() {
            self.imp().stack.remove(&previous);
        }
        *self.imp().session.borrow_mut() = Some(session);
        self.imp().stack.add_named(&editor, Some("editor"));
        self.imp().stack.set_visible_child_name("editor");
        *self.imp().editor.borrow_mut() = Some(editor);
        self.refresh_status();
    }

    pub(crate) fn refresh_status(&self) {
        let Some(session) = self.session() else {
            return;
        };
        let session = session.borrow();
        if let Some(editor) = self.imp().editor.borrow().as_ref() {
            editor.refresh_status(&session);
        }

        let banner = &self.imp().banner;
        let warning = session.permission_warning().is_some();
        let (title, button_label) = if warning {
            (
                Some(gettext(
                    "The file was written, but Envy could not verify its permissions or identity. Acknowledge this warning to save again.",
                )),
                Some(gettext("Acknowledge")),
            )
        } else if session.is_conflicted() {
            (
                Some(gettext("The file changed on disk and needs attention.")),
                None,
            )
        } else {
            (None, None)
        };
        banner.set_button_label(button_label);
        if let Some(title) = title {
            banner.set_title(title);
        }
        banner.set_revealed(title.is_some());
    }

    fn acknowledge_warning(&self) {
        if let Some(session) = self.session() {
            session.borrow_mut().acknowledge_post_write_warning();
            self.refresh_status();
        }
    }
}

#[allow(dead_code, reason = "window components are used by later UI tasks")]
impl Window {
    pub(crate) fn toast_overlay(&self) -> &adw::ToastOverlay {
        &self.imp().toast_overlay
    }

    pub(crate) fn banner(&self) -> &adw::Banner {
        &self.imp().banner
    }

    pub(crate) fn stack(&self) -> &gtk::Stack {
        &self.imp().stack
    }

    pub(crate) fn session(&self) -> Option<Rc<RefCell<DocumentSession>>> {
        self.imp().session.borrow().clone()
    }
}

#[cfg(test)]
mod tests {
    use envy::services::storage::{PostWriteFailure, fake::FakeSettings};
    use gtk::prelude::*;

    use super::*;
    use crate::ui::document_status::tests::{edit, open};

    #[test]
    fn window_refreshes_read_only_mode_and_persistent_banners() {
        if adw::init().is_err() {
            // CI sets this under xvfb so a missing display fails instead of
            // silently skipping the only GTK coverage.
            assert!(
                std::env::var_os("ENVY_REQUIRE_DISPLAY").is_none(),
                "ENVY_REQUIRE_DISPLAY is set but GTK could not initialize"
            );
            return;
        }
        assert!(gio::resources_register_include!("envy.gresource").is_ok());

        let window: Window = glib::Object::new();
        let banner = window.banner();
        let (storage, mut session) = open(b"");
        edit(&mut session);
        storage
            .configure(
                session.resource(),
                FakeSettings {
                    post_write_failure: Some(PostWriteFailure::Identity),
                    ..FakeSettings::default()
                },
            )
            .expect("configure verification failure");
        session.save().expect("write with verification warning");
        assert!(session.is_conflicted() && session.permission_warning().is_some());
        let session = Rc::new(RefCell::new(session));

        window.show_document(Rc::clone(&session));
        assert!(banner.is_revealed() && banner.button_label().is_some());
        let status_text = || {
            window
                .imp()
                .editor
                .borrow()
                .as_ref()
                .map(EditorView::status_text)
        };
        assert!(status_text().as_deref() == Some(gettext("Conflict")));
        window.refresh_status();
        assert!(banner.is_revealed() && session.borrow().permission_warning().is_some());

        banner.emit_by_name::<()>("button-clicked", &[]);
        assert!(session.borrow().permission_warning().is_none());
        assert!(banner.is_revealed());
        assert!(banner.button_label().is_none_or(|label| label.is_empty()));
        assert!(banner.title() == gettext("The file changed on disk and needs attention."));

        let bytes = include_bytes!("../../tests/fixtures/invalid-utf8.bin");
        let (storage, protected) = open(bytes);
        window.show_document(Rc::new(RefCell::new(protected)));
        assert!(!banner.is_revealed());
        let editor = window.imp().editor.borrow();
        let editor = editor.as_ref().expect("protected editor");
        assert!(editor.is_read_only());
        assert!(
            editor.status_text() == gettext("Read-only. Structured editing requires valid UTF-8.")
        );
        let pages = editor
            .last_child()
            .and_downcast::<gtk::Stack>()
            .expect("editor pages");
        assert!(pages.visible_child_name().as_deref() == Some("protected"));
        assert!(storage.replace_calls() == 0);
    }
}
