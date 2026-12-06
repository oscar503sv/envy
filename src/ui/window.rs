use std::cell::RefCell;
use std::rc::Rc;

use adw::subclass::prelude::*;
use envy::services::document_service::DocumentSession;
use gtk::glib;
use gtk::{CompositeTemplate, TemplateChild};

use crate::ui::editor::EditorView;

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

    impl ObjectImpl for Window {}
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
