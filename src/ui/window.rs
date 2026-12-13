use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use adw::subclass::prelude::*;
use envy::services::{document_service::DocumentSession, project_service::ProjectService};
use gtk::glib;
use gtk::{CompositeTemplate, TemplateChild, gio};

use crate::{application::WindowRegistry, i18n::gettext, ui::editor::EditorView};

#[path = "close_guard.rs"]
mod close_guard;

#[path = "conflict_view.rs"]
mod conflict_view;

#[path = "symlink_notice.rs"]
mod symlink_notice;

#[path = "welcome.rs"]
mod welcome;

#[path = "environment_labels.rs"]
mod environment_labels;

#[cfg(test)]
#[path = "a11y_test_support.rs"]
mod a11y_test_support;

#[cfg(test)]
#[path = "accessibility_test.rs"]
mod accessibility_test;

#[cfg(test)]
#[path = "environment_labels_test.rs"]
mod environment_labels_test;

#[path = "workspace.rs"]
mod workspace;

#[path = "workspace_sidebar.rs"]
mod workspace_sidebar;

#[cfg(test)]
#[path = "workspace_sidebar_test.rs"]
mod workspace_sidebar_test;

#[cfg(test)]
#[path = "duplicate_keys_test.rs"]
mod duplicate_keys_test;

#[path = "workspace_discovery.rs"]
mod workspace_discovery;

#[path = "workspace_view.rs"]
mod workspace_view;

#[path = "workspace_sessions.rs"]
mod workspace_sessions;

#[cfg(test)]
#[path = "workspace_sessions_test.rs"]
mod workspace_sessions_test;

#[cfg(test)]
#[path = "workspace_situations_test.rs"]
mod workspace_situations_test;

#[cfg(test)]
#[path = "workspace_integration_test.rs"]
mod workspace_integration_test;

#[cfg(test)]
#[path = "workspace_restore_test.rs"]
mod workspace_restore_test;

#[cfg(test)]
#[path = "workspace_narrow_test.rs"]
mod workspace_narrow_test;

#[cfg(test)]
#[path = "drafts_test.rs"]
mod drafts_test;
#[cfg(test)]
#[path = "shortcuts_test.rs"]
mod shortcuts_test;

#[path = "window_shortcuts.rs"]
mod shortcuts;

#[path = "workspace_close.rs"]
mod workspace_close;

#[path = "example_comparison.rs"]
mod example_comparison;

#[cfg(test)]
#[path = "example_comparison_test.rs"]
mod example_comparison_test;

#[path = "paste_dialog.rs"]
mod paste_dialog;

#[path = "window_save.rs"]
mod save;

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/io/github/oscar503sv/Envy/ui/window.ui")]
    pub struct Window {
        #[template_child]
        pub(super) window_toolbar: TemplateChild<adw::ToolbarView>,
        #[template_child]
        pub(super) window_header: TemplateChild<adw::HeaderBar>,
        #[template_child]
        pub(super) window_document_menu: TemplateChild<gtk::MenuButton>,
        #[template_child]
        pub(super) document_status: TemplateChild<gtk::Box>,
        #[template_child]
        pub(super) toast_overlay: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        pub(super) banner: TemplateChild<adw::Banner>,
        #[template_child]
        pub(super) stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub(super) save_status: TemplateChild<gtk::Label>,
        pub(super) workspace: RefCell<Option<Arc<ProjectService>>>,
        pub(super) workspace_page: RefCell<Option<workspace_sidebar::WorkspacePage>>,
        pub(super) workspace_dirty_keys:
            RefCell<std::collections::HashSet<envy::services::session_registry::SessionKey>>,
        pub(super) workspace_sessions: workspace_sessions::WorkspaceSessions,
        pub(super) workspace_state:
            RefCell<Option<Rc<crate::workspace_state::WorkspaceStateWriter>>>,
        pub(super) should_restore_workspace: Cell<bool>,
        pub(super) is_setting_environment: Cell<bool>,
        pub(super) is_listing: Cell<bool>,
        pub(super) should_relist: Cell<bool>,
        pub(super) listing_cancel: RefCell<Vec<envy::services::environment_service::CancelFlag>>,
        pub(super) listing_generation: Cell<u64>,
        pub(super) last_listing_started: Cell<Option<std::time::Instant>>,
        pub(super) listing_cache: RefCell<
            std::collections::HashMap<String, envy::services::environment_service::FolderListing>,
        >,
        #[cfg(test)]
        pub(super) folder_discovery: RefCell<super::workspace_discovery::FolderDiscovery>,
        pub(super) workspace_monitor:
            RefCell<Option<envy::infrastructure::directory_monitor::DirectoryMonitor>>,
        pub(super) registry: RefCell<Option<WindowRegistry>>,
        pub(super) registry_key: RefCell<Option<envy::services::session_registry::SessionKey>>,
        pub(super) registry_id: Cell<usize>,
        pub(super) wait_for_save_toast: RefCell<Option<adw::Toast>>,
        pub(super) link: RefCell<Option<(gio::File, envy::services::storage::ResourceRef)>>,
        pub(super) is_close_pending: Cell<bool>,
        pub(super) is_close_save_waiting: Cell<bool>,
        pub(super) is_paste_pending: Cell<bool>,
        pub(super) is_choosing_file: Cell<bool>,
        pub(super) is_choosing_example_folder: Cell<bool>,
        pub(super) is_opening_add_variable: Cell<bool>,
        pub(super) is_choosing_destination: Cell<bool>,
        pub(super) is_destroyed: Cell<bool>,
        pub(super) document: RefCell<Option<Rc<conflict_view::ExternalState>>>,
        pub(super) editor: RefCell<Option<EditorView>>,
        pub(super) comparison: RefCell<Option<example_comparison::ExampleComparison>>,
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
            self.obj().install_save_actions();
            self.obj().install_external_actions();
            self.obj().install_history_actions();
            self.obj().install_copy_actions();
            self.obj().install_paste_action();
            self.obj().install_open_action();
            self.obj().install_welcome();
            self.obj().install_shortcut_actions();
            self.obj().install_example_comparison_action();
            let window = self.obj().downgrade();
            self.banner.connect_button_clicked(move |_| {
                if let Some(window) = window.upgrade() {
                    window.activate_external_banner();
                }
            });
        }
    }
    impl WidgetImpl for Window {}
    impl WindowImpl for Window {
        fn close_request(&self) -> glib::Propagation {
            if self.obj().has_modal_shortcut_block() || self.obj().guard_close() {
                glib::Propagation::Stop
            } else {
                self.parent_close_request()
            }
        }
    }
    impl ApplicationWindowImpl for Window {}
    impl AdwApplicationWindowImpl for Window {}
}

glib::wrapper! {
    pub struct Window(ObjectSubclass<imp::Window>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable,
                    gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl Window {
    pub(crate) fn new(app: &adw::Application) -> Self {
        glib::Object::builder().property("application", app).build()
    }

    pub(crate) fn show_document(&self, session: Rc<RefCell<DocumentSession>>) {
        self.show_document_state(Rc::new(conflict_view::ExternalState::new(session)));
    }

    fn show_document_state(&self, document: Rc<conflict_view::ExternalState>) {
        let session = Rc::clone(&document.session);
        self.imp().document.replace(Some(document));
        let workspace_content = self.workspace_content();
        let content = workspace_content.as_ref().unwrap_or_else(|| self.stack());
        let previous = self.imp().editor.borrow().clone();
        if let Some(editor) = previous {
            editor.bind_session(Some(session));
        } else {
            let editor = EditorView::new(session);
            content.add_named(&editor, Some("editor"));
            self.imp().editor.replace(Some(editor));
        }
        content.set_visible_child_name("editor");
        self.refresh_status();
    }

    /// Announces a status change to screen readers when an assistive
    /// technology backend can deliver it.
    pub(super) fn announce_status(
        &self,
        message: &str,
        priority: gtk::AccessibleAnnouncementPriority,
    ) {
        // Without an accessibility bus GTK falls back to its test context,
        // which has no announce implementation, and GTK calls it unchecked.
        // With GTK_A11Y=none there is no context at all, which the binding's
        // `at_context()` does not allow for.
        #[allow(
            unsafe_code,
            reason = "gtk4-rs assumes the accessible context is never NULL"
        )]
        // SAFETY: the window is a live GtkAccessible. GTK returns a new
        // reference or NULL, and the Option conversion takes ownership of it.
        let context: Option<gtk::ATContext> = unsafe {
            glib::translate::from_glib_full(gtk::ffi::gtk_accessible_get_at_context(
                glib::translate::ToGlibPtr::to_glib_none(self.upcast_ref::<gtk::Accessible>()).0,
            ))
        };
        if context.is_none_or(|context| context.type_().name() == "GtkTestATContext") {
            return;
        }
        self.announce(message, priority);
    }

    pub(crate) fn refresh_status(&self) {
        let document = self.document();
        let session = document.as_ref().map(|document| document.session.borrow());
        self.refresh_save_status(session.as_deref());
        self.update_environment_labels(session.as_deref());
        self.refresh_history_actions(session.as_deref());
        self.refresh_shortcut_actions(session.as_deref());
        self.refresh_copy_actions(session.as_deref());
        self.refresh_paste_action(session.as_deref());
        if let (Some(session), Some(document)) = (session, document.as_ref()) {
            if let Some(editor) = self.imp().editor.borrow().as_ref() {
                editor.refresh_status(&session);
            }
            self.sync_monitor(document, &session);
            self.refresh_external_banner(&session);
            self.refresh_registry_key(document, &session);
        } else {
            self.banner().set_revealed(false);
        }
        self.refresh_example_comparison();
        self.publish_workspace_dirty_state();
        self.resume_workspace_redirect();
    }

    fn install_history_actions(&self) {
        for (name, is_redo) in [("undo", false), ("redo", true)] {
            let action = gio::SimpleAction::new(name, None);
            action.set_enabled(false);
            let window = self.downgrade();
            action.connect_activate(move |_, _| {
                if let Some(window) = window.upgrade()
                    && !window.has_modal_shortcut_block()
                    && let Some(editor) = window.imp().editor.borrow().clone()
                {
                    editor.activate_history(is_redo);
                }
            });
            self.add_action(&action);
        }
        self.connect_visible_dialog_notify(|window| {
            window.refresh_modal_actions();
            window.resume_workspace_redirect();
        });
    }

    fn refresh_history_actions(&self, session: Option<&DocumentSession>) {
        let session = session.filter(|session| {
            !self.has_modal_shortcut_block()
                && !session.is_read_only()
                && !session.is_protected()
                && !session.is_saving()
        });
        for (name, enabled) in [
            ("undo", session.is_some_and(DocumentSession::can_undo)),
            ("redo", session.is_some_and(DocumentSession::can_redo)),
        ] {
            if let Some(action) = self.lookup_action(name).and_downcast::<gio::SimpleAction>() {
                action.set_enabled(enabled);
            }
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
        self.document().map(|document| Rc::clone(&document.session))
    }

    fn document(&self) -> Option<Rc<conflict_view::ExternalState>> {
        self.imp().document.borrow().clone()
    }

    pub(crate) fn registry(&self) -> Option<WindowRegistry> {
        self.imp().registry.borrow().clone()
    }
}

#[cfg(test)]
#[path = "../../tests/common/project_temp_dir.rs"]
mod project_temp_dir;

#[cfg(test)]
mod tests {
    use adw::prelude::{AdwApplicationWindowExt, AdwDialogExt, AlertDialogExt, EntryRowExt};
    use envy::services::storage::{PostWriteFailure, fake::FakeSettings};
    use gtk::prelude::*;

    use super::*;
    use crate::ui::add_variable;
    use crate::ui::document_status::tests::{edit, open};

    // Ignored by default so a run without a display reports it as ignored,
    // never as passed; CI runs it with `--ignored` under xvfb.
    #[test]
    #[ignore = "needs a display: run with `--ignored` under xvfb or a desktop session"]
    fn window_refreshes_read_only_mode_and_persistent_banners() {
        // The test only runs on request, so a missing display is a failure.
        assert!(adw::init().is_ok(), "GTK could not initialize: no display");
        assert!(gio::resources_register_include!("envy.gresource").is_ok());
        shortcuts_test::check_shortcuts();
        drafts_test::check_recycled_drafts();
        drafts_test::check_history_and_copy();
        drafts_test::check_copy_click_keeps_draft();
        drafts_test::check_replaced_symlink_notice();
        check_welcome();
        check_workspace_actions();
        accessibility_test::check_accessibility();
        duplicate_keys_test::check_duplicate_keys();
        workspace_restore_test::check_workspace_restore();
        environment_labels_test::check_environment_labels();
        workspace_narrow_test::check_workspace_narrow_extras();
        workspace_sessions_test::check_workspace_sessions();
        workspace_situations_test::check_workspace_situations();
        workspace_integration_test::check_workspace_integration();
        check_situation_a();
        check_situation_d();
        check_chosen_symlink_target();
        check_external_requests_during_permission_warning();

        let window: Window = glib::Object::new();
        let banner = window.banner();
        let is_enabled = |action| {
            window
                .lookup_action(action)
                .is_some_and(|action| action.is_enabled())
        };
        assert!(!is_enabled("save") && !is_enabled("save-as"));
        let (clean_storage, clean) = open(b"");
        let clean = Rc::new(RefCell::new(clean));
        window.show_document(Rc::clone(&clean));
        assert!(!is_enabled("save") && is_enabled("save-as"));
        gio::prelude::ActionGroupExt::activate_action(&window, "save", None);
        assert!(clean_storage.replace_calls() == 0);
        edit(&mut clean.borrow_mut());
        window.refresh_status();
        assert!(is_enabled("save"));
        gio::prelude::ActionGroupExt::activate_action(&window, "save", None);
        assert!(clean.borrow().is_saving());
        assert!(!is_enabled("save") && !is_enabled("save-as"));
        assert!(window.imp().save_status.get_visible());
        assert!(window.imp().save_status.label() == gettext("Saving…"));
        glib::MainContext::default().block_on(async {
            for _ in 0..200 {
                if !clean.borrow().is_saving() {
                    return;
                }
                glib::timeout_future(std::time::Duration::from_millis(10)).await;
            }
            panic!("save did not complete");
        });
        assert!(!clean.borrow().is_dirty() && clean_storage.replace_calls() == 1);
        assert!(!is_enabled("save") && !window.imp().save_status.get_visible());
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
        assert!(status_text().as_deref() == Some(&gettext("Conflict")));
        window.refresh_status();
        assert!(banner.is_revealed() && session.borrow().permission_warning().is_some());

        banner.emit_by_name::<()>("button-clicked", &[]);
        assert!(session.borrow().permission_warning().is_none());
        assert!(banner.is_revealed());
        assert!(banner.button_label().as_deref() == Some(&gettext("Resolve…")));
        assert!(banner.title() == gettext("The file changed on disk and you have unsaved changes"));
        assert!(window.imp().save_status.get_visible());
        assert!(window.imp().save_status.label() == gettext("File permissions may have changed."));

        let bytes = include_bytes!("../../tests/fixtures/invalid-utf8.bin");
        let (storage, protected) = open(bytes);
        window.show_document(Rc::new(RefCell::new(protected)));
        assert!(!banner.is_revealed());
        let editor = window
            .imp()
            .editor
            .borrow()
            .clone()
            .expect("protected editor");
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
        check_inline_value_editing(&window);
        // libadwaita 1.5 under xvfb never finishes closing a dialog, and a
        // closing dialog keeps the rest of its window unfocusable.
        let window: Window = glib::Object::new();
        check_multiline_value_editing(&window);
        check_secret_masking();
        check_external_changes();
        check_add_variable();
        check_delete_variable();
        check_copy();
        check_paste_dialog();
        check_undo_redo();
        check_symlink_notice();
        check_close_guard();
        check_quit_guard();
    }

    pub(super) fn quick_edit_app(catalog: &std::path::Path, id: &str) -> adw::Application {
        use envy::infrastructure::project_store::TomlProjectStore;

        let app = crate::application::new_with_project_store(Arc::new(
            TomlProjectStore::with_path(catalog),
        ));
        app.set_application_id(Some(id));
        app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
        assert!(app.register(gio::Cancellable::NONE).is_ok());
        app
    }

    pub(super) fn open_quick_edit(app: &adw::Application, path: &std::path::Path) -> Window {
        app.open(&[gio::File::for_path(path)], "");
        drain_until(|| app.active_window().is_some());
        app.active_window()
            .and_downcast::<Window>()
            .expect("opened window")
    }

    fn check_situation_a() {
        use crate::test_support::SENTINEL;
        use std::fs;

        let temp = project_temp_dir::TempDir::new();
        let catalog = temp.path("config/projects.toml");
        let path = temp.path(".env");
        let before =
            format!("# {SENTINEL}\r\nOTHER=keep\r\nDATABASE_URL='old' # intact\r\nLAST=keep");
        assert!(fs::write(&path, before.as_bytes()).is_ok());
        let app = quick_edit_app(&catalog, "io.github.oscar503sv.Envy.TestSituationA");
        let window = open_quick_edit(&app, &path);
        let session = window.session().expect("opened document");
        let editor = window.imp().editor.borrow().clone().expect("editor");
        editor.test_set_search("DATABASE_URL");
        drain_until(|| {
            editor
                .test_row(2)
                .is_some_and(|row| row.test_entry().text() == "old")
        });
        assert!(editor.test_row(1).is_none() && editor.test_row(3).is_none());
        let row = editor.test_row(2).expect("search result");
        row.test_activate(SENTINEL);
        assert!(session.borrow().is_dirty());

        gio::prelude::ActionGroupExt::activate_action(&window, "save", None);
        drain_until(|| !session.borrow().is_dirty() && !window.is_save_active());
        let after = before.replace("'old'", &format!("'{SENTINEL}'"));
        assert!(fs::read(&path).is_ok_and(|bytes| bytes == after.as_bytes()));
        assert!(!catalog.exists());

        let registry = window.registry().expect("window registry");
        let workspace = window.workspace().expect("workspace service");
        let dest = temp.path("copy.env");
        assert!(fs::write(&dest, SENTINEL).is_ok());
        let file = gio::File::for_path(&dest);
        let resource = crate::cli::resource_for(&file).expect("local destination");
        window.imp().is_choosing_destination.set(true);
        let context = glib::MainContext::default();
        assert!(context.block_on(window.save_selected_destination(
            &session,
            registry.clone(),
            resource
        )));
        window.imp().is_choosing_destination.set(false);
        window.resume_pending_observation();
        assert!(window.visible_dialog().is_none());
        assert!(fs::read(&dest).is_ok_and(|bytes| bytes == after.as_bytes()));
        assert!(fs::read(&path).is_ok_and(|bytes| bytes == after.as_bytes()));

        let alias = temp.path("alias.env");
        assert!(fs::hard_link(&dest, &alias).is_ok());
        assert!(context.block_on(crate::application::open_file(
            &app,
            &registry,
            &workspace,
            &gio::File::for_path(&alias),
            None,
        )));
        assert!(app.windows().len() == 1);
        assert!(context.block_on(crate::application::open_file(
            &app,
            &registry,
            &workspace,
            &gio::File::for_path(&path),
            None,
        )));
        assert!(app.windows().len() == 2);
        for window in app.windows() {
            window.destroy();
        }
        assert!(!catalog.exists());
    }

    fn check_situation_d() {
        use crate::test_support::SENTINEL;
        use std::{fs, os::unix::fs::symlink};

        let temp = project_temp_dir::TempDir::new();
        let path = temp.path(".env");
        let updated = format!("DATABASE_URL={SENTINEL}-external\n");
        let local = format!("{SENTINEL}-local");
        let changed_again = format!("DATABASE_URL={SENTINEL}-external-again\n");
        assert!(fs::write(&path, b"DATABASE_URL=before\n").is_ok());
        let app = quick_edit_app(
            &temp.path("projects.toml"),
            "io.github.oscar503sv.Envy.TestSituationD",
        );
        let window = open_quick_edit(&app, &path);
        let session = window.session().expect("opened document");
        let bytes = || session.borrow().document().expect("document").serialize();
        assert!(fs::write(&path, &updated).is_ok());
        drain_until(|| bytes() == updated.as_bytes());
        assert!(!session.borrow().is_dirty() && !window.banner().is_revealed());

        let editor = window.imp().editor.borrow().clone().expect("editor");
        drain_until(|| editor.test_first_row().is_some());
        editor
            .test_first_row()
            .expect("assignment")
            .test_activate(&local);
        assert!(session.borrow().is_dirty());
        let edited = bytes();
        assert!(fs::write(&path, &changed_again).is_ok());
        drain_until(|| session.borrow().is_conflicted() && window.banner().is_revealed());
        assert!(window.banner().button_label().as_deref() == Some(&gettext("Resolve…")));
        assert!(bytes() == edited);
        assert!(fs::read(&path).is_ok_and(|bytes| bytes == changed_again.as_bytes()));

        let renamed = temp.path("renamed.env");
        assert!(fs::rename(&path, &renamed).is_ok());
        assert!(symlink(&renamed, &path).is_ok());
        drain_until(|| {
            window.banner().title() == gettext("The file was replaced by a symbolic link")
        });
        window.refresh_status();
        assert!(window.banner().is_revealed() && bytes() == edited);
        assert!(window.banner().button_label().as_deref() == Some(&gettext("Save As…")));
        assert!(fs::read(&renamed).is_ok_and(|bytes| bytes == changed_again.as_bytes()));
        window.destroy();
    }

    fn check_chosen_symlink_target() {
        use crate::test_support::SENTINEL;
        use std::{fs, os::unix::fs::symlink};

        let temp = project_temp_dir::TempDir::new();
        let path = temp.path("target.env");
        assert!(fs::write(&path, format!("VALUE={SENTINEL}\n")).is_ok());
        let app = quick_edit_app(
            &temp.path("projects.toml"),
            "io.github.oscar503sv.Envy.TestSymlink",
        );
        let context = glib::MainContext::default();
        for succeeds in [false, true] {
            let link = temp.path(if succeeds { "good.env" } else { "bad.env" });
            assert!(symlink(&path, &link).is_ok());
            let notice = open_quick_edit(&app, &link);
            assert!(notice.session().is_none() && notice.notice_resource().is_some());
            let registry = notice.registry().expect("registry");
            let workspace = notice.workspace().expect("workspace");
            let selected = if succeeds {
                path.clone()
            } else {
                temp.path("missing.env")
            };
            context.block_on(notice.open_chosen_target(
                &app,
                &registry,
                &workspace,
                &gio::File::for_path(selected),
            ));
            if succeeds {
                assert!(notice.is_destroyed() && app.windows().len() == 1);
                let window = app
                    .active_window()
                    .and_downcast::<Window>()
                    .expect("target editor");
                assert!(window.session().is_some());
                window.destroy();
            } else {
                assert!(notice.is_visible() && !notice.is_destroyed());
                respond(&notice.visible_dialog().expect("open error"), "close");
                notice.destroy();
            }
        }
    }

    fn check_external_requests_during_permission_warning() {
        fn has_label(widget: &gtk::Widget, text: &str) -> bool {
            if widget
                .downcast_ref::<gtk::Label>()
                .is_some_and(|label| label.text() == text)
            {
                return true;
            }
            let mut child = widget.first_child();
            while let Some(widget) = child {
                if has_label(&widget, text) {
                    return true;
                }
                child = widget.next_sibling();
            }
            false
        }

        for request in ["reload", "continue", "discard"] {
            let (storage, mut session) = open(b"");
            edit(&mut session);
            assert!(
                storage
                    .configure(
                        session.resource(),
                        FakeSettings {
                            post_write_failure: Some(PostWriteFailure::Mode),
                            ..FakeSettings::default()
                        }
                    )
                    .is_ok()
            );
            assert!(session.save().is_ok());

            let window: Window = glib::Object::new();
            window.show_opened_document(session);
            window.present();
            window.test_request_external_action(request);
            drain_until(|| {
                has_label(
                    window.toast_overlay().upcast_ref(),
                    &gettext("Acknowledge the verification warning before continuing."),
                )
            });
            assert!(window.banner().button_label().as_deref() == Some(&gettext("Acknowledge")));
            window.destroy();
        }
    }

    fn check_close_guard() {
        use std::sync::Arc;

        use envy::services::storage::{DocumentStorage, StorageError, fake::FakeStorage};

        use crate::test_support::SENTINEL;

        fn mount(is_dirty: bool) -> (Window, Arc<FakeStorage>, Rc<RefCell<DocumentSession>>) {
            let window: Window = glib::Object::new();
            let (storage, mut session) = open(b"FEATURE=original\n");
            if is_dirty {
                edit(&mut session);
            }
            let session = Rc::new(RefCell::new(session));
            window.show_document(Rc::clone(&session));
            window.present();
            (window, storage, session)
        }

        fn alert(window: &Window, heading: &str) -> adw::AlertDialog {
            drain_until(|| window.visible_dialog().is_some());
            let alert = window
                .visible_dialog()
                .and_downcast::<adw::AlertDialog>()
                .expect("alert");
            assert!(alert.heading().as_deref() == Some(heading));
            alert
        }

        fn set_draft(window: &Window, text: &str) {
            let editor = window.imp().editor.borrow().clone().expect("editor");
            drain_until(|| editor.test_first_row().is_some());
            let row = editor.test_first_row().expect("assignment");
            row.focus_field();
            row.test_entry().set_text(text);
            assert!(window.has_open_draft());
        }

        let (window, _, _) = mount(false);
        window.close();
        assert!(!window.is_visible() && window.visible_dialog().is_none());

        for response in ["cancel", "discard", "save"] {
            let (window, storage, session) = mount(true);
            window.close();
            let dialog = alert(&window, "Save changes?");
            assert!(dialog.default_response().as_deref() == Some("cancel"));
            assert!(dialog.close_response() == "cancel");
            assert!(dialog.response_appearance("discard") == adw::ResponseAppearance::Destructive);
            assert!(dialog.response_appearance("save") == adw::ResponseAppearance::Suggested);
            respond(dialog.upcast_ref(), response);
            drain_until(|| !window.is_close_pending());
            assert!(window.is_visible() == (response == "cancel"));
            assert!(session.borrow().is_dirty() == (response != "save"));
            assert!(storage.replace_calls() == usize::from(response == "save"));
            window.destroy();
        }

        let (window, storage, session) = mount(true);
        storage
            .configure(
                session.borrow().resource(),
                FakeSettings {
                    write_error: Some(StorageError::PermissionDenied),
                    ..FakeSettings::default()
                },
            )
            .expect("set write failure");
        window.close();
        respond(alert(&window, "Save changes?").upcast_ref(), "save");
        drain_until(|| !window.is_close_pending());
        assert!(window.is_visible() && session.borrow().is_dirty());
        window.destroy();

        let (window, storage, session) = mount(true);
        let mut settings = FakeSettings::default();
        settings.capabilities.is_writable = false;
        storage
            .configure(session.borrow().resource(), settings)
            .expect("set read-only");
        assert!(session.borrow_mut().refresh_external().is_ok());
        window.refresh_status();
        window.close();
        let dialog = alert(&window, "Save changes?");
        assert!(dialog.response_label("save") == gettext("Save As…"));
        respond(dialog.upcast_ref(), "cancel");
        drain_until(|| !window.is_close_pending());
        assert!(window.is_visible() && session.borrow().is_dirty());
        window.destroy();

        let (window, storage, session) = mount(false);
        set_draft(&window, SENTINEL);
        assert!(!session.borrow().is_dirty());
        window.close();
        respond(alert(&window, "Save changes?").upcast_ref(), "save");
        drain_until(|| !window.is_close_pending());
        let expected = format!("FEATURE={SENTINEL}\n");
        assert!(!window.is_visible() && !session.borrow().is_dirty());
        assert!(
            storage
                .read(session.borrow().resource())
                .expect("read saved file")
                .bytes
                .expose()
                == expected.as_bytes()
        );

        let (window, storage, session) = mount(false);
        set_draft(&window, SENTINEL);
        gio::prelude::ActionGroupExt::activate_action(&window, "save", None);
        assert!(window.is_save_active());
        window.close();
        let wait_toast = window
            .imp()
            .wait_for_save_toast
            .borrow()
            .clone()
            .expect("wait toast");
        window.close();
        assert!(window.imp().wait_for_save_toast.borrow().as_ref() == Some(&wait_toast));
        assert!(wait_toast.title().as_deref() == Some(&gettext("Wait for the save to finish")));
        assert!(window.is_visible() && window.visible_dialog().is_none());
        drain_until(|| !window.is_save_active());
        assert!(window.is_visible() && !session.borrow().is_dirty());
        assert!(
            storage
                .read(session.borrow().resource())
                .expect("read saved file")
                .bytes
                .expose()
                == expected.as_bytes()
        );
        window.destroy();

        let (window, storage, session) = mount(true);
        let draft = format!(" {SENTINEL}");
        set_draft(&window, &draft);
        gio::prelude::ActionGroupExt::activate_action(&window, "save", None);
        let dialog = alert(&window, "Convert Value to Double Quotes?");
        assert!(!window.is_save_active() && session.borrow().is_dirty());
        assert!(window.has_open_draft() && storage.replace_calls() == 0);
        respond(dialog.upcast_ref(), "cancel");
        window.destroy();
    }

    fn check_quit_guard() {
        let app = adw::Application::builder()
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        assert!(app.register(gio::Cancellable::NONE).is_ok());
        let windows = [Window::new(&app), Window::new(&app)];
        for window in &windows {
            let (_, mut session) = open(b"");
            edit(&mut session);
            window.show_document(Rc::new(RefCell::new(session)));
            window.present();
        }
        let is_quit_pending = Rc::new(Cell::new(false));
        let [prompt_window, other_window] = &windows;
        prompt_window.close();
        drain_until(|| {
            prompt_window
                .visible_dialog()
                .is_some_and(|dialog| dialog.is_mapped())
        });
        let dialog = prompt_window.visible_dialog().expect("close prompt");
        let shown = std::time::Instant::now();
        other_window.present();
        drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
        Window::request_quit(&app, &is_quit_pending, None);
        // The compositor can refuse activation of the window Envy presented.
        // Check which prompt the application kept without depending on activation.
        assert!(!is_quit_pending.get());
        assert!(prompt_window.visible_dialog().as_ref() == Some(&dialog));
        assert!(other_window.visible_dialog().is_none());
        assert!(prompt_window.is_close_pending() && !other_window.is_close_pending());
        respond(&dialog, "cancel");
        drain_until(|| {
            !prompt_window.is_close_pending() && prompt_window.visible_dialog().is_none()
        });
        for window in &windows {
            window.destroy();
        }

        let windows = [Window::new(&app), Window::new(&app)];
        for window in &windows {
            let (_, mut session) = open(b"");
            edit(&mut session);
            window.show_opened_document(session);
            window.present();
        }
        Window::request_quit(&app, &is_quit_pending, None);
        for response in ["discard", "cancel"] {
            let current_dialog = || {
                windows
                    .iter()
                    .find(|window| window.is_close_pending())?
                    .visible_dialog()
            };
            drain_until(|| current_dialog().is_some_and(|dialog| dialog.is_mapped()));
            let shown = std::time::Instant::now();
            drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
            respond(&current_dialog().expect("quit prompt"), response);
            drain_until(|| {
                windows
                    .iter()
                    .filter(|window| window.is_close_pending())
                    .count()
                    == usize::from(response == "discard")
            });
        }
        drain_until(|| !is_quit_pending.get());
        for window in &windows {
            assert!(window.is_visible());
            assert!(
                window
                    .session()
                    .is_some_and(|session| session.borrow().is_dirty())
            );
            window.destroy();
        }
    }

    /// Exercises the welcome page and the document it takes over.
    fn check_welcome() {
        let window: Window = glib::Object::new();
        window.present();
        assert!(window.is_welcome());

        let stack = window.stack();
        let page = stack
            .child_by_name(welcome::PAGE)
            .and_downcast::<adw::StatusPage>()
            .expect("welcome status page");
        assert!(page.title() == gettext("Envy"));
        let description = page.description().expect("welcome description");
        assert!(description.as_str() == "Open a .env file to start editing.");
        let button = page
            .child()
            .and_then(|actions| actions.first_child())
            .and_downcast::<gtk::Button>()
            .expect("open button");
        assert!(button.label().as_deref() == Some(&gettext("Open File…")));
        assert!(button.has_css_class("suggested-action") && button.has_css_class("pill"));
        assert!(button.action_name().as_deref() == Some("win.open"));
        assert!(
            window
                .lookup_action("open")
                .is_some_and(|action| action.is_enabled())
        );

        let (_, session) = open(b"A=1\n");
        window.show_opened_document(session);
        assert!(!window.is_welcome());
        assert!(stack.visible_child_name().as_deref() == Some("editor"));
        window.destroy();
    }

    fn check_workspace_actions() {
        use crate::test_support::SENTINEL;
        use envy::infrastructure::project_store::TomlProjectStore;
        use envy::services::project_store::ProjectStore;

        let temp = project_temp_dir::TempDir::new();
        let catalog_path = temp.path("config/projects.toml");
        let folder = temp.path(SENTINEL);
        assert!(std::fs::create_dir(&folder).is_ok());
        let file = folder.join(".env");
        assert!(std::fs::write(&file, SENTINEL).is_ok());

        let store = Arc::new(TomlProjectStore::with_path(&catalog_path));
        let service = ProjectService::new(store.clone());
        let uri = gio::File::for_path(&folder).uri();
        let project = service.add_project(&uri).expect("seed project");
        let id = project.id();
        let app = crate::application::new_with_project_store(store);
        app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
        assert!(app.register(gio::Cancellable::NONE).is_ok());
        app.activate();
        let window = app
            .active_window()
            .and_downcast::<Window>()
            .expect("workspace window");
        drain_until(|| window.is_workspace_visible());

        for (name, variant_type) in [
            ("add-project", None),
            ("rename-project", Some("s")),
            ("remove-project", Some("s")),
            ("add-service", Some("s")),
            ("rename-service", Some("(ss)")),
            ("remove-service", Some("(ss)")),
        ] {
            let action = window.lookup_action(name).expect("workspace action");
            assert!(
                action
                    .parameter_type()
                    .as_deref()
                    .map(glib::VariantTy::as_str)
                    == variant_type
            );
        }
        let page = window
            .stack()
            .child_by_name(welcome::PAGE)
            .and_downcast::<adw::StatusPage>()
            .expect("welcome page");
        let add = page
            .child()
            .and_then(|actions| actions.last_child())
            .and_downcast::<gtk::Button>()
            .expect("add project button");
        assert!(add.label().as_deref() == Some(&gettext("Add Project…")));
        assert!(add.action_name().as_deref() == Some("win.add-project"));
        assert!(add.is_sensitive() && add.has_css_class("pill"));

        gio::prelude::ActionGroupExt::activate_action(
            &window,
            "remove-project",
            Some(&id.to_variant()),
        );
        let dialog = window.visible_dialog().expect("remove prompt");
        let alert = dialog
            .downcast_ref::<adw::AlertDialog>()
            .expect("alert dialog");
        assert!(alert.body() == gettext("The folder and its files stay on disk."));
        assert!(alert.response_appearance("confirm") == adw::ResponseAppearance::Destructive);
        respond(&dialog, "confirm");
        let removed = Rc::new(Cell::new(false));
        let pending = removed.clone();
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || {
                let observer = TomlProjectStore::with_path(&catalog_path);
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
                while std::time::Instant::now() < deadline {
                    if observer
                        .load()
                        .is_ok_and(|loaded| loaded.catalog().projects().is_empty())
                    {
                        return true;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                false
            })
            .await;
            pending.set(result.is_ok_and(|is_removed| is_removed));
        });
        drain_until(|| removed.get());
        drain_until(|| window.is_welcome());
        assert!(std::fs::read(&file).is_ok_and(|bytes| bytes == SENTINEL.as_bytes()));
        window.destroy();
    }

    fn check_secret_masking() {
        use super::a11y_test_support::check_description;
        use crate::test_support::SENTINEL;

        fn check_ui_text(widget: &gtk::Widget) {
            assert!(
                !widget
                    .tooltip_text()
                    .is_some_and(|text| text.contains(SENTINEL))
            );
            if let Some(label) = widget.downcast_ref::<gtk::Label>() {
                assert!(!label.label().contains(SENTINEL));
            }
            let mut next = widget.first_child();
            while let Some(child) = next {
                check_ui_text(&child);
                next = child.next_sibling();
            }
        }

        let window: Window = glib::Object::new();
        window.present();
        let multiline_value = format!("{SENTINEL}\nsecond");
        let source =
            format!("DATABASE_PASSWORD={SENTINEL}\nDEBUG=1\nAPI_TOKEN=\"{multiline_value}\"\n");
        let (_, session) = open(source.as_bytes());
        let session = Rc::new(RefCell::new(session));
        window.show_document(Rc::clone(&session));
        let editor = window.imp().editor.borrow().clone().expect("editor");
        drain_until(|| editor.test_row(2).is_some());
        let row = |position| editor.test_row(position).expect("assignment row");
        let delegate = |position| {
            row(position)
                .test_entry()
                .delegate()
                .and_downcast::<gtk::Text>()
                .expect("text delegate")
        };

        assert!(!delegate(0).is_visible());
        assert!(delegate(0).input_purpose() == gtk::InputPurpose::Password);
        assert!(!delegate(0).enables_undo());
        delegate(0).select_region(0, -1);
        row(0).test_reveal_button().emit_clicked();
        assert!(delegate(0).selection_bounds().is_none());
        assert!(delegate(0).input_purpose() == gtk::InputPurpose::FreeForm);
        row(0).test_reveal_button().emit_clicked();
        assert!(!delegate(0).is_visible());
        check_description(&row(0), &gettext("Hidden value"));
        check_description(&delegate(0), &gettext("Hidden value"));
        assert!(delegate(1).is_visible());
        assert!(
            row(0).test_reveal_button().tooltip_text().as_deref() == Some(&gettext("Show value"))
        );
        assert!(row(0).test_reveal_button().is_focusable());
        check_ui_text(editor.upcast_ref());

        let draft = format!("{SENTINEL}-draft");
        delegate(0).set_text(&draft);
        row(0).test_reveal_button().emit_clicked();
        assert!(delegate(0).is_visible());
        assert!(delegate(0).text() == draft);
        assert!(
            row(0).test_reveal_button().tooltip_text().as_deref() == Some(&gettext("Hide value"))
        );
        row(0).test_reveal_button().emit_clicked();
        assert!(!delegate(0).is_visible());
        assert!(delegate(0).text() == draft);
        assert!(row(0).discard_draft());
        row(0).test_reveal_button().emit_clicked();
        row(1).test_reveal_button().emit_clicked();

        editor.rebuild_rows(session.borrow().document());
        drain_until(|| editor.test_row(2).is_some());
        assert!(delegate(0).is_visible());
        assert!(!delegate(1).is_visible());

        let multiline_row = row(2);
        let multiline = multiline_row.multiline().expect("multiline editor");
        assert!(multiline.text().is_empty());
        assert!(!multiline.test_toggle().is_sensitive());
        multiline.test_toggle().set_active(true);
        assert!(!multiline.test_toggle().is_active());
        assert!(multiline.text().is_empty());
        multiline_row.test_reveal_button().emit_clicked();
        assert!(multiline.text().is_empty());
        multiline.test_toggle().set_active(true);
        assert!(multiline.text() == multiline_value);
        multiline.set_text(&draft);
        multiline_row.test_reveal_button().emit_clicked();
        assert!(multiline.text() == draft);
        assert!(multiline_row.discard_draft());
        multiline.test_toggle().set_active(false);
        assert!(multiline.text().is_empty());
        multiline.test_toggle().set_active(true);
        assert!(multiline.text() == multiline_value);
        multiline_row.test_reveal_button().emit_clicked();
        assert!(multiline.text().is_empty());
        assert!(!multiline.test_toggle().is_active());
        row(0).test_reveal_button().emit_clicked();
        check_ui_text(editor.upcast_ref());

        let debug_id = row(1).id().expect("assignment id");
        assert!(editor.delete_assignment(debug_id).is_some());
        assert!(!editor.is_value_hidden(debug_id, false));
        window.destroy();
    }

    fn check_undo_redo() {
        use glib::translate::IntoGlib;
        use gtk::gdk::{Key, ModifierType};

        use crate::test_support::SENTINEL;

        let window: Window = glib::Object::new();
        window.present();
        let (storage, session) = open(b"A=1\n");
        let session = Rc::new(RefCell::new(session));
        window.show_document(Rc::clone(&session));
        let editor = window.imp().editor.borrow().clone().expect("editor");
        let action = |name| window.lookup_action(name).expect("history action");
        let undo = action("undo");
        let redo = action("redo");
        assert!(!undo.is_enabled() && !redo.is_enabled());

        let row = || editor.test_first_row().expect("assignment row");
        let set_value = |value| {
            let row = row();
            row.test_entry().set_text(value);
            let (bound, draft) = row.draft().expect("value draft");
            editor.confirm_value(&bound, draft);
        };
        set_value(SENTINEL);
        let id = row().id().expect("assignment id");
        editor.select_visible(Some(id));
        assert!(row().focus_field());
        undo.activate(None);
        drain_ui_events();
        assert!(row().test_entry().text() == "1");
        assert!(editor.selected_id() == Some(id));
        assert!(
            gtk::prelude::RootExt::focus(&window)
                .is_some_and(|field| field.is_ancestor(row().test_entry()))
        );
        assert!(editor.status_text() == gettext("Unchanged"));
        row().test_entry().set_text("draft");
        let revision = session.borrow().revision();
        redo.activate(None);
        assert!(session.borrow().revision() == revision);
        assert!(row().test_entry().text() == "draft");
        assert!(row().discard_draft());
        redo.activate(None);
        drain_ui_events();
        assert!(row().test_entry().text() == SENTINEL);
        assert!(editor.status_text() == gettext("Modified"));

        assert!(row().focus_field());
        row().test_entry().set_text("draft");
        let revision = session.borrow().revision();
        let keys = editor
            .observe_controllers()
            .iter::<glib::Object>()
            .filter_map(Result::ok)
            .find_map(|controller| controller.downcast::<gtk::EventControllerKey>().ok())
            .expect("editor capture controller");
        assert!(keys.propagation_phase() == gtk::PropagationPhase::Capture);
        let emit_key = |key: Key, modifiers: ModifierType| {
            keys.emit_by_name::<bool>("key-pressed", &[&key.into_glib(), &0u32, &modifiers])
        };
        assert!(emit_key(
            Key::Z,
            ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK
        ));
        assert!(emit_key(Key::y, ModifierType::CONTROL_MASK));
        assert!(row().test_entry().text() == "draft");
        assert!(emit_key(Key::z, ModifierType::CONTROL_MASK));
        assert!(row().test_entry().text() == SENTINEL);
        assert!(!emit_key(Key::z, ModifierType::CONTROL_MASK));
        assert!(session.borrow().revision() == revision);
        row().test_entry().set_text("draft");
        undo.activate(None);
        assert!(row().test_entry().text() == SENTINEL);
        assert!(session.borrow().revision() == revision);

        editor.insert_variable("NEW_KEY", SENTINEL);
        let added = editor.selected_id().expect("added selection");
        editor.set_expanded(added, true);
        assert!(editor.test_row(1).is_some());
        undo.activate(None);
        assert!(editor.test_row(1).is_none() && !editor.is_expanded(added));
        assert!(editor.selected_id() == Some(id));

        let deletion_revision = editor.delete_assignment(id).expect("deletion revision");
        assert!(editor.test_first_row().is_none());
        undo.activate(None);
        assert!(row().id() == Some(id));
        let revision = session.borrow().revision();
        editor.undo_delete(deletion_revision);
        assert!(session.borrow().revision() == revision);
        redo.activate(None);
        assert!(editor.test_first_row().is_none());
        let revision = session.borrow().revision();
        editor.undo_delete(deletion_revision);
        assert!(session.borrow().revision() == revision);
        undo.activate(None);

        action("save").activate(None);
        assert!(session.borrow().is_saving());
        assert!(!undo.is_enabled() && !redo.is_enabled());
        drain_until(|| !session.borrow().is_saving());
        assert!(storage.replace_calls() == 1);
        set_value("2");
        undo.activate(None);
        assert!(row().test_entry().text() == SENTINEL);
        assert!(editor.status_text() == gettext("Unchanged"));
        undo.activate(None);
        assert!(row().test_entry().text() == "1");
        assert!(editor.status_text() == gettext("Modified"));
        redo.activate(None);
        redo.activate(None);
        undo.activate(None);
        assert!(undo.is_enabled() && redo.is_enabled());

        let mut settings = FakeSettings::default();
        settings.capabilities.is_writable = false;
        assert!(
            storage
                .configure(session.borrow().resource(), settings)
                .is_ok()
        );
        assert!(session.borrow_mut().refresh_external().is_ok());
        window.refresh_status();
        assert!(session.borrow().can_undo() && session.borrow().can_redo());
        assert!(!undo.is_enabled() && !redo.is_enabled());
        assert!(
            storage
                .configure(session.borrow().resource(), FakeSettings::default())
                .is_ok()
        );
        assert!(session.borrow_mut().refresh_external().is_ok());
        window.refresh_status();
        assert!(undo.is_enabled() && redo.is_enabled());

        editor.open_add_variable();
        drain_until(|| window.visible_dialog().is_some());
        assert!(!undo.is_enabled() && !redo.is_enabled());
        respond(&window.visible_dialog().expect("modal dialog"), "cancel");
        window.destroy();
    }

    fn check_external_changes() {
        use envy::{
            domain::redact::Redacted,
            services::storage::{
                DocumentStorage,
                fake::{FakeStorage, snapshot_from_bytes},
            },
        };
        use std::sync::Arc;

        const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

        fn mount(bytes: &[u8]) -> (Window, Arc<FakeStorage>, Rc<RefCell<DocumentSession>>) {
            let (storage, session) = open(bytes);
            let window: Window = glib::Object::new();
            let session = Rc::new(RefCell::new(session));
            window.show_document(Rc::clone(&session));
            window.present();
            (window, storage, session)
        }

        fn alert(window: &Window, heading: &str) -> adw::AlertDialog {
            let matching_dialog = || {
                window
                    .visible_dialog()
                    .and_downcast::<adw::AlertDialog>()
                    .filter(|dialog| dialog.heading().as_deref() == Some(heading))
            };
            drain_until(|| matching_dialog().is_some());
            matching_dialog().expect("expected alert dialog")
        }

        fn assert_no_value(widget: &gtk::Widget) {
            if let Some(label) = widget.downcast_ref::<gtk::Label>() {
                assert!(!label.label().contains(SENTINEL));
            }
            let mut child = widget.first_child();
            while let Some(widget) = child {
                assert_no_value(&widget);
                child = widget.next_sibling();
            }
        }

        let (window, storage, session) = mount(b"OLD=before\n");
        let editor = window.imp().editor.borrow().clone().expect("editor");
        drain_until(|| editor.test_first_row().is_some());
        let old_row = editor.test_first_row().expect("old row");
        old_row.test_entry().set_text(SENTINEL);
        let (bound, draft) = old_row.draft().expect("draft");
        storage
            .set_snapshot(
                session.borrow().resource(),
                Some(snapshot_from_bytes(b"NEW=after\n".to_vec())),
            )
            .expect("set external snapshot");
        window.test_monitor_observation();
        drain_until(|| window.banner().is_revealed());
        assert!(window.banner().button_label().as_deref() == Some(&gettext("Reload")));
        assert!(
            old_row
                .draft()
                .is_some_and(|(_, draft)| draft.expose() == SENTINEL)
        );
        window.banner().emit_by_name::<()>("button-clicked", &[]);
        drain_until(|| {
            editor
                .test_first_row()
                .is_some_and(|row| row.test_entry().text() == "after")
        });
        assert!(!window.banner().is_revealed());
        editor.confirm_value(&bound, draft);
        assert!(!session.borrow().is_dirty());
        assert!(
            session
                .borrow()
                .document()
                .is_some_and(|doc| doc.serialize() == b"NEW=after\n")
        );
        window.destroy();

        for response in [
            "review",
            "cancel discard",
            "confirm discard",
            "stale discard",
        ] {
            let original = format!("FEATURE={SENTINEL}\n");
            let (window, storage, session) = mount(original.as_bytes());
            // Insert a different local key so the sentinel appears only as a value.
            assert!(
                session
                    .borrow_mut()
                    .apply(envy::domain::history::EditRequest::InsertAssignment {
                        key: Redacted::new("LOCAL"),
                        value: Redacted::new(SENTINEL),
                        policy: envy::domain::edit::ConversionPolicy::Reject,
                    })
                    .is_ok()
            );
            storage
                .set_snapshot(
                    session.borrow().resource(),
                    Some(snapshot_from_bytes(b"FEATURE=external\n".to_vec())),
                )
                .expect("set external snapshot");
            window.observe_after_save();
            drain_until(|| window.banner().is_revealed());
            assert!(
                window.banner().title()
                    == gettext("The file changed on disk and you have unsaved changes")
            );
            window.observe_after_save();
            drain_until(|| !window.test_is_observing());
            assert!(window.banner().is_revealed());
            window.banner().emit_by_name::<()>("button-clicked", &[]);
            let resolve = alert(&window, &gettext("File Changed on Disk"));
            if response == "review" {
                respond(resolve.upcast_ref(), "review");
                let review = alert(&window, &gettext("Review Changes"));
                assert_no_value(review.upcast_ref());
                let label = review
                    .extra_child()
                    .and_downcast::<gtk::ScrolledWindow>()
                    .and_then(|scroll| scroll.child())
                    .and_downcast::<gtk::Viewport>()
                    .and_then(|viewport| viewport.child())
                    .and_downcast::<gtk::Label>()
                    .expect("review summary");
                assert!(label.label().contains("FEATURE") && label.label().contains("LOCAL"));
                respond(review.upcast_ref(), "close");
                assert!(session.borrow().is_dirty() && window.banner().is_revealed());
            } else {
                respond(resolve.upcast_ref(), "discard");
                let confirm = alert(&window, &gettext("Reload and Discard?"));
                assert!(session.borrow().is_dirty() && window.banner().is_revealed());
                if response == "confirm discard" {
                    respond(confirm.upcast_ref(), "discard");
                    drain_until(|| !window.banner().is_revealed());
                    assert!(!session.borrow().is_dirty());
                    assert!(
                        session
                            .borrow()
                            .document()
                            .is_some_and(|doc| doc.serialize() == b"FEATURE=external\n")
                    );
                } else if response == "stale discard" {
                    respond(confirm.upcast_ref(), "discard");
                    let context = glib::MainContext::default();
                    for _ in 0..100 {
                        if window.test_is_observing() {
                            break;
                        }
                        context.iteration(false);
                    }
                    assert!(window.test_is_observing());
                    edit(&mut session.borrow_mut());
                    let revision = session.borrow().revision();
                    drain_until(|| !window.test_is_observing());
                    assert!(session.borrow().revision() == revision);
                    assert!(session.borrow().is_dirty() && window.banner().is_revealed());
                } else {
                    respond(confirm.upcast_ref(), "cancel");
                    assert!(session.borrow().is_dirty() && window.banner().is_revealed());
                }
            }
            window.destroy();
        }

        let (window, storage, session) = mount(b"");
        edit(&mut session.borrow_mut());
        window.refresh_status();
        window.observe_after_save();
        window.save_document();
        assert!(window.has_deferred_save() && window.is_save_active());
        assert!(!session.borrow().is_saving());
        assert!(window.imp().save_status.get_visible());
        assert!(window.imp().save_status.label() == gettext("Saving…"));
        assert!(window.imp().close_request() == glib::Propagation::Stop);

        let (replacement_storage, mut replacement) = open(b"");
        edit(&mut replacement);
        let replacement = Rc::new(RefCell::new(replacement));
        window.show_document(Rc::clone(&replacement));
        assert!(!window.is_save_active());
        drain_until(|| !window.test_is_observing());
        assert!(replacement.borrow().is_dirty());
        assert!(storage.replace_calls() == 0 && replacement_storage.replace_calls() == 0);
        window.destroy();

        let (window, storage, session) = mount(b"");
        edit(&mut session.borrow_mut());
        window.refresh_status();
        window.observe_after_save();
        window.save_document();
        assert!(window.has_deferred_save());
        window.destroy();
        assert!(window.is_destroyed());
        assert!(!window.has_deferred_save());
        drain_until(|| !window.test_is_observing());
        assert!(storage.replace_calls() == 0);

        let (window, storage, session) = mount(b"FEATURE=original\n");
        edit(&mut session.borrow_mut());
        let mut disk = storage.read(session.borrow().resource()).expect("baseline");
        disk.version.etag = Some(Redacted::new(SENTINEL.to_owned()));
        storage
            .set_snapshot(session.borrow().resource(), Some(disk.clone()))
            .expect("change metadata");
        window.observe_after_save();
        drain_until(|| window.banner().button_label().as_deref() == Some(&gettext("Continue")));
        window.banner().emit_by_name::<()>("button-clicked", &[]);
        drain_until(|| !window.banner().is_revealed());
        assert!(session.borrow().baseline() == &disk.version);
        assert!(session.borrow().is_dirty() && session.borrow().can_undo());
        assert!(storage.replace_calls() == 0);
        window.destroy();
    }

    fn check_inline_value_editing(window: &Window) {
        const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";
        use gtk::gdk::{Key, ModifierType};

        let source = format!("DEBUG=true\r\n# {SENTINEL}\r\n");
        let (storage, session) = open(source.as_bytes());
        let session = Rc::new(RefCell::new(session));
        // Dialogs would otherwise close on the frame clock, which a headless
        // or unfocused test window may never advance.
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_enable_animations(false);
        }
        window.show_document(Rc::clone(&session));
        window.present();

        let editor = window.imp().editor.borrow().clone().expect("editor");
        let row = editor.test_first_row().expect("assignment row");
        let entry = row.test_entry();
        assert!(entry.is_editable() && entry.shows_apply_button());
        assert!(
            entry
                .delegate()
                .is_some_and(|delegate| !delegate.enables_undo())
        );
        assert!(row.focus_field());

        entry.set_text(SENTINEL);
        assert!(row.handle_key(Key::Escape, ModifierType::empty()) == glib::Propagation::Stop);
        assert!(entry.text() == "true");
        entry.set_text(SENTINEL);
        assert!(
            row.handle_key(
                Key::z,
                ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK
            ) == glib::Propagation::Stop
        );
        assert!(row.handle_key(Key::y, ModifierType::CONTROL_MASK) == glib::Propagation::Stop);
        assert!(entry.text() == SENTINEL);
        assert!(row.handle_key(Key::z, ModifierType::CONTROL_MASK) == glib::Propagation::Stop);
        assert!(entry.text() == "true");
        assert!(row.handle_key(Key::z, ModifierType::CONTROL_MASK) == glib::Propagation::Proceed);
        assert!(!session.borrow().can_undo());

        let conversion_draft = format!(" {SENTINEL}");
        let delegate = entry.delegate().expect("editable delegate");
        entry.set_text(&conversion_draft);
        for _ in 0..2 {
            delegate.emit_by_name::<()>("activate", &[]);
            drain_ui_events();
            let dialog = window.visible_dialog().expect("conversion dialog");
            assert!(entry.text() == conversion_draft);
            assert!(!session.borrow().is_dirty() && !session.borrow().can_undo());
            // libadwaita 1.5 does not close a dialog answered while it is still animating in.
            let shown = std::time::Instant::now();
            drain_until(|| shown.elapsed() > std::time::Duration::from_millis(500));
            respond(&dialog, "cancel");
            drain_until(|| !row.test_is_converting() && window.visible_dialog().is_none());
            assert!(entry.text() == conversion_draft);
            assert!(row.focus_field());
        }

        row.test_activate("false");
        let expected = format!("DEBUG=false\r\n# {SENTINEL}\r\n");
        assert!(session.borrow().document().expect("document").serialize() == expected.as_bytes());
        assert!(editor.status_text() == gettext("Modified"));
        let row = editor.test_first_row().expect("refreshed assignment row");
        assert!(row.test_entry().text() == "false");
        let focus = gtk::prelude::RootExt::focus(window).expect("focused widget");
        assert!(focus.is_ancestor(row.test_entry()));
        row.test_entry().set_text(SENTINEL);
        gtk::prelude::RootExt::set_focus(window, None::<&gtk::Widget>);
        // Headless displays may never activate the window; an inactive window
        // must keep the draft, an active one must discard it.
        if window.is_active() {
            assert!(row.test_entry().text() == "false");
        } else {
            assert!(row.test_entry().text() == SENTINEL);
            assert!(row.discard_draft());
            assert!(row.test_entry().text() == "false");
        }

        assert!(session.borrow_mut().undo() == Ok(true));
        assert!(!session.borrow().can_undo());

        let row = editor
            .test_first_row()
            .expect("assignment row before conversion");
        row.test_activate(&conversion_draft);
        drain_ui_events();
        let dialog = window.visible_dialog().expect("conversion dialog");
        respond(&dialog, "convert");
        let converted = format!("DEBUG=\"{conversion_draft}\"\r\n# {SENTINEL}\r\n");
        drain_until(|| {
            session.borrow().document().expect("document").serialize() == converted.as_bytes()
        });
        assert!(session.borrow_mut().undo() == Ok(true));
        assert!(!session.borrow().can_undo());

        let mut settings = FakeSettings::default();
        settings.capabilities.is_writable = false;
        storage
            .configure(session.borrow().resource(), settings)
            .expect("set read-only");
        assert!(session.borrow_mut().refresh_external().is_ok());
        window.refresh_status();
        assert!(editor.is_read_only());
        let row = editor.test_first_row().expect("read-only assignment row");
        assert!(!row.test_entry().is_editable());
        assert!(!row.test_entry().shows_apply_button());
    }

    fn check_multiline_value_editing(window: &Window) {
        use gtk::gdk::{Key, ModifierType};

        const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";
        let (storage, session) = open(b"NOTE=\"first\nsecond\"\nAFTER=1\n");
        let session = Rc::new(RefCell::new(session));
        window.show_document(Rc::clone(&session));
        window.present();
        let editor = window.imp().editor.borrow().clone().expect("editor");
        let row = editor.test_first_row().expect("multiline assignment");
        let multiline = row.multiline().expect("multiline editor");
        assert!(!multiline.test_toggle().is_active());
        multiline.test_toggle().set_active(true);
        drain_until(|| row.focus_field());
        assert!(multiline.test_text_view().is_editable());
        assert!(!multiline.test_text_view().buffer().enables_undo());
        let scrolled = multiline
            .test_text_view()
            .ancestor(gtk::ScrolledWindow::static_type())
            .and_downcast::<gtk::ScrolledWindow>()
            .expect("value scroller");
        assert!((1..=240).contains(&scrolled.max_content_height()));
        assert!(scrolled.propagates_natural_height());

        assert!(!multiline.test_apply().is_sensitive());
        multiline.set_text("first\r\nsecond");
        assert!(!multiline.test_apply().is_sensitive());
        let draft = format!("{SENTINEL}\r\nsecond\rthird");
        multiline.set_text(&draft);
        assert!(multiline.test_apply().is_sensitive());
        assert!(multiline.test_apply().grab_focus());
        assert!(multiline.test_apply().is_sensitive());
        multiline.test_apply().emit_clicked();
        let normalized = format!("{SENTINEL}\nsecond\nthird");
        let expected = format!("NOTE=\"{normalized}\"\nAFTER=1\n");
        assert!(session.borrow().document().expect("document").serialize() == expected.as_bytes());
        assert!(editor.status_text() == gettext("Modified"));

        let row = editor
            .test_first_row()
            .expect("refreshed multiline assignment");
        let multiline = row.multiline().expect("multiline editor");
        assert!(multiline.test_toggle().is_active());
        assert!(multiline.text() == normalized);
        let focus = gtk::prelude::RootExt::focus(window).expect("focused widget");
        assert!(
            focus == *multiline.test_text_view() || focus.is_ancestor(multiline.test_text_view())
        );
        multiline.set_text(SENTINEL);
        assert!(row.handle_key(Key::Escape, ModifierType::empty()) == glib::Propagation::Stop);
        assert!(multiline.text() == normalized);
        assert!(!multiline.test_apply().is_sensitive());

        let scrolled = multiline
            .test_text_view()
            .ancestor(gtk::ScrolledWindow::static_type())
            .and_downcast::<gtk::ScrolledWindow>()
            .expect("refreshed value scroller");
        let long_draft = format!("{SENTINEL}\n{}", "row\n".repeat(100));
        multiline.set_text(&long_draft);
        drain_until(|| {
            let adjustment = scrolled.vadjustment();
            adjustment.page_size() > 0.0 && adjustment.upper() > adjustment.page_size()
        });
        assert!((1..=240).contains(&scrolled.height()));
        let control = ModifierType::CONTROL_MASK;
        assert!(
            row.handle_key(Key::z, control | ModifierType::SHIFT_MASK) == glib::Propagation::Stop
        );
        assert!(row.handle_key(Key::y, control) == glib::Propagation::Stop);
        assert!(multiline.text() == long_draft);
        assert!(row.handle_key(Key::z, control) == glib::Propagation::Stop);
        assert!(multiline.text() == normalized);
        assert!(row.handle_key(Key::z, control) == glib::Propagation::Proceed);

        multiline.set_text(SENTINEL);
        gtk::prelude::RootExt::set_focus(window, None::<&gtk::Widget>);
        if window.is_active() {
            assert!(multiline.text() == normalized);
        } else {
            assert!(multiline.text() == SENTINEL);
            assert!(row.discard_draft());
        }
        assert!(session.borrow_mut().undo() == Ok(true));
        assert!(!session.borrow().can_undo());

        let mut settings = FakeSettings::default();
        settings.capabilities.is_writable = false;
        storage
            .configure(session.borrow().resource(), settings)
            .expect("set read-only");
        assert!(session.borrow_mut().refresh_external().is_ok());
        window.refresh_status();
        let row = editor
            .test_first_row()
            .expect("read-only multiline assignment");
        let multiline = row.multiline().expect("multiline editor");
        assert!(multiline.test_toggle().is_active());
        assert!(!multiline.test_text_view().is_editable());
        assert!(!multiline.test_text_view().is_cursor_visible());
        assert!(!multiline.test_apply().is_visible());

        let source = format!("NOTE='{SENTINEL}\nsecond'\nAFTER=1\n");
        let (_, session) = open(source.as_bytes());
        let session = Rc::new(RefCell::new(session));
        window.show_document(Rc::clone(&session));
        let editor = window.imp().editor.borrow().clone().expect("editor");
        let row = editor
            .test_first_row()
            .expect("single-quoted multiline assignment");
        let multiline = row.multiline().expect("multiline editor");
        multiline.test_toggle().set_active(true);
        assert!(row.focus_field());
        let draft = format!("{SENTINEL}\nsecond's");
        multiline.set_text(&draft);
        assert!(row.handle_key(Key::Return, ModifierType::CONTROL_MASK) == glib::Propagation::Stop);
        drain_ui_events();
        let dialog = window.visible_dialog().expect("conversion dialog");
        assert!(multiline.text() == draft);
        assert!(!session.borrow().can_undo());
        respond(&dialog, "convert");
        let expected = format!("NOTE=\"{draft}\"\nAFTER=1\n");
        drain_until(|| {
            session.borrow().document().expect("document").serialize() == expected.as_bytes()
        });
        assert!(session.borrow_mut().undo() == Ok(true));
        assert!(!session.borrow().can_undo());
    }

    /// Exercises the Add Variable dialog and the insert action it runs.
    fn check_add_variable() {
        const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

        let window: Window = glib::Object::new();
        window.present();
        let (_, session) = open(b"A=1\nB=2\n");
        let session = Rc::new(RefCell::new(session));
        window.show_document(Rc::clone(&session));
        let editor = window.imp().editor.borrow().clone().expect("editor");

        editor.test_set_search("A");
        drain_ui_events();
        assert!(editor.test_row(1).is_none());
        editor.open_add_variable();
        drain_until(|| window.visible_dialog().is_some());
        let dialog = window.visible_dialog().expect("add variable dialog");
        let alert = dialog
            .downcast_ref::<adw::AlertDialog>()
            .expect("alert dialog");
        let key = add_variable::test_widget(&dialog, add_variable::KEY_ENTRY)
            .and_then(|widget| widget.downcast::<gtk::Entry>().ok())
            .expect("key entry");
        let value = add_variable::test_widget(&dialog, add_variable::VALUE_ENTRY)
            .and_then(|widget| widget.downcast::<gtk::Entry>().ok())
            .expect("value entry");
        let error =
            add_variable::test_widget(&dialog, add_variable::ERROR_LABEL).expect("error label");
        let warning = add_variable::test_widget(&dialog, add_variable::WARNING_LABEL)
            .expect("duplicate warning");

        assert!(!error.is_visible() && !warning.is_visible());
        assert!(!alert.is_response_enabled("add"));

        key.set_text("1INVALID");
        assert!(error.is_visible() && !warning.is_visible());
        assert!(!alert.is_response_enabled("add"));

        key.set_text("A");
        assert!(!error.is_visible() && warning.is_visible());
        assert!(alert.is_response_enabled("add"));

        key.set_text("NEW_KEY");
        value.set_text(SENTINEL);
        assert!(!error.is_visible() && !warning.is_visible());
        assert!(alert.is_response_enabled("add"));

        respond(&dialog, "add");
        let expected = format!("A=1\nB=2\nNEW_KEY={SENTINEL}\n");
        drain_until(|| {
            session.borrow().document().expect("document").serialize() == expected.as_bytes()
        });
        assert!(session.borrow().can_undo());
        assert!(editor.status_text() == gettext("Modified"));
        assert!(key.text().is_empty() && value.text().is_empty());
        let added = session
            .borrow()
            .document()
            .and_then(|doc| doc.nodes().last())
            .map(|node| node.id());
        assert!(added.is_some() && editor.selected_id() == added);
        window.destroy();
    }

    /// Exercises deleting one duplicate occurrence and the toast undo.
    fn check_delete_variable() {
        let window: Window = glib::Object::new();
        window.present();
        let source = "A=1\nB=2\nA=3\n# note\n";
        let (storage, session) = open(source.as_bytes());
        let session = Rc::new(RefCell::new(session));
        window.show_document(Rc::clone(&session));
        let editor = window.imp().editor.borrow().clone().expect("editor");

        let comment = editor.test_row(3).expect("comment row");
        assert!(!comment.test_delete_button().is_visible());
        let duplicate = editor.test_row(2).expect("second duplicate row");
        let button = duplicate.test_delete_button();
        assert!(button.is_visible() && button.is_sensitive());
        let id = duplicate.id().expect("row id");

        assert!(duplicate.is_realized());
        button.emit_clicked();
        let revision = session.borrow().revision();
        button.emit_clicked();
        assert!(session.borrow().revision() == revision);
        assert!(
            session.borrow().document().expect("document").serialize() == b"A=1\nB=2\n# note\n"
        );
        assert!(editor.status_text() == gettext("Modified"));

        editor.undo_delete(revision);
        assert!(session.borrow().document().expect("document").serialize() == source.as_bytes());

        // A later edit invalidates the toast action, which must do nothing.
        let revision = editor.delete_assignment(id).expect("removal applied");
        edit(&mut session.borrow_mut());
        let after_other_edit = session.borrow().document().expect("document").serialize();
        editor.undo_delete(revision);
        assert!(session.borrow().document().expect("document").serialize() == after_other_edit);

        let node = editor
            .test_row(0)
            .and_then(|row| row.id())
            .expect("assignment row");
        let revision = editor.delete_assignment(node).expect("removal applied");
        let after_delete = session.borrow().document().expect("document").serialize();
        let mut settings = FakeSettings::default();
        settings.capabilities.is_writable = false;
        storage
            .configure(session.borrow().resource(), settings)
            .expect("set read-only");
        assert!(session.borrow_mut().refresh_external().is_ok());
        assert!(session.borrow().revision() == revision);
        editor.undo_delete(revision);
        assert!(session.borrow().document().expect("document").serialize() == after_delete);
        window.refresh_status();
        assert!(editor.is_read_only());
        let read_only = editor.test_row(0).expect("read-only assignment row");
        assert!(!read_only.test_delete_button().is_sensitive());
        editor.open_add_variable();
        assert!(window.visible_dialog().is_none());
        window.destroy();
    }

    /// Exercises copying one value and the current document bytes.
    fn check_copy() {
        const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

        let window: Window = glib::Object::new();
        window.present();
        let is_enabled = |action: &str| {
            window
                .lookup_action(action)
                .is_some_and(|action| action.is_enabled())
        };
        assert!(!is_enabled("copy-document"));

        let source = format!("# note\r\nDEBUG=\"{SENTINEL}\"\r\nKEY: value\r\n");
        let (_, session) = open(source.as_bytes());
        let session = Rc::new(RefCell::new(session));
        window.show_document(Rc::clone(&session));
        assert!(is_enabled("copy-document"));

        let editor = window.imp().editor.borrow().clone().expect("editor");
        let comment = editor.test_row(0).expect("comment row");
        assert!(!comment.test_copy_button().is_visible());
        let raw = editor.test_row(2).expect("raw row");
        assert!(!raw.test_copy_button().is_visible());

        let row = editor.test_row(1).expect("assignment row");
        let button = row.test_copy_button();
        assert!(button.is_visible() && button.is_sensitive());
        button.emit_clicked();
        let clipboard = window.clipboard();
        assert!(read_clipboard(&clipboard).as_deref() == Some(SENTINEL));

        row.test_activate("changed");
        let serialized = session.borrow().document().expect("document").serialize();
        assert!(is_enabled("copy-document"));
        window
            .lookup_action("copy-document")
            .expect("copy action")
            .activate(None);
        let text = read_clipboard(&clipboard).expect("document on the clipboard");
        assert!(serialized == text.as_bytes());
        assert!(text.contains("# note") && text.contains("KEY: value"));
        assert!(text.contains("changed") && !text.contains(SENTINEL));
        assert!(text.contains("\r\n"));

        clipboard.set_text("before");
        let nul = format!("A=1\nRAW\0{SENTINEL}\nB=2\n");
        let (_, with_nul) = open(nul.as_bytes());
        window.show_document(Rc::new(RefCell::new(with_nul)));
        window
            .lookup_action("copy-document")
            .expect("copy action")
            .activate(None);
        assert!(read_clipboard(&clipboard).as_deref() == Some("before"));

        let bytes = include_bytes!("../../tests/fixtures/invalid-utf8.bin");
        let (_, protected) = open(bytes);
        window.show_document(Rc::new(RefCell::new(protected)));
        assert!(!is_enabled("copy-document"));
        window.destroy();
    }

    /// Exercises the symlink notice directly, without a real link or dialog.
    fn check_paste_dialog() {
        use crate::test_support::SENTINEL;
        use crate::ui::add_variable::test_widget;

        const ORIGINAL: &[u8] = b"FEATURE=original\n";

        fn mount_document(bytes: &[u8]) -> (Window, Rc<RefCell<DocumentSession>>) {
            let window: Window = glib::Object::new();
            window.present();
            let (_, session) = open(bytes);
            let session = Rc::new(RefCell::new(session));
            window.show_document(Rc::clone(&session));
            (window, session)
        }

        fn mount() -> (Window, Rc<RefCell<DocumentSession>>) {
            mount_document(ORIGINAL)
        }

        fn enabled(window: &Window) -> bool {
            window
                .lookup_action("paste-variables")
                .is_some_and(|action| action.is_enabled())
        }

        fn has_label(root: &gtk::Widget, text: &str) -> bool {
            if root
                .downcast_ref::<gtk::Label>()
                .is_some_and(|label| label.text().contains(text))
            {
                return true;
            }
            let mut child = root.first_child();
            while let Some(widget) = child {
                if has_label(&widget, text) {
                    return true;
                }
                child = widget.next_sibling();
            }
            false
        }

        fn preview(window: &Window, text: String) -> adw::Dialog {
            window.preview_paste_text(text);
            drain_until(|| window.visible_dialog().is_some());
            window.visible_dialog().expect("paste preview")
        }

        let window: Window = glib::Object::new();
        window.present();
        assert!(!enabled(&window));
        let (storage, session) = open(ORIGINAL);
        let mut settings = FakeSettings::default();
        settings.capabilities.is_writable = false;
        assert!(storage.configure(session.resource(), settings).is_ok());
        let session = Rc::new(RefCell::new(session));
        assert!(session.borrow_mut().refresh_external().is_ok());
        window.show_document(session);
        assert!(!enabled(&window));
        window.destroy();

        let (window, session) = mount();
        assert!(enabled(&window));
        let assignments = format!("ALPHA={SENTINEL}\nNOTE=\"{SENTINEL}\n{SENTINEL} tail\"\n");
        let dialog = preview(&window, assignments.clone());
        assert!(!enabled(&window));
        assert!(has_label(dialog.upcast_ref(), "ALPHA"));
        assert!(has_label(dialog.upcast_ref(), "NOTE"));
        assert!(has_label(dialog.upcast_ref(), "Hidden value"));
        assert!(!has_label(dialog.upcast_ref(), SENTINEL));
        let show = test_widget(&dialog, "envy-paste-show-values")
            .and_downcast::<adw::SwitchRow>()
            .expect("show values switch");
        assert!(!show.is_active());
        show.set_active(true);
        assert!(has_label(dialog.upcast_ref(), SENTINEL));
        assert!(has_label(dialog.upcast_ref(), &format!("{SENTINEL}…")));
        assert!(!has_label(dialog.upcast_ref(), " tail"));
        show.set_active(false);
        assert!(!has_label(dialog.upcast_ref(), SENTINEL));

        respond(&dialog, "apply");
        let mut expected = ORIGINAL.to_vec();
        expected.extend_from_slice(assignments.as_bytes());
        drain_until(|| session.borrow().document().expect("document").serialize() == expected);
        // A fresh window can dispatch the undo action while the old dialog closes.
        window.destroy();
        let window: Window = glib::Object::new();
        window.present();
        window.show_document(Rc::clone(&session));
        gio::prelude::ActionGroupExt::activate_action(&window, "undo", None);
        assert!(session.borrow().document().expect("document").serialize() == ORIGINAL);
        assert!(!session.borrow().can_undo());
        window.destroy();

        let (window, session) = mount();
        window.preview_paste_stream(vec![b'A'; envy::domain::paste::MAX_PASTE_BYTES + 1]);
        drain_until(|| enabled(&window));
        assert!(window.visible_dialog().is_none());

        window.preview_paste_stream(format!("ALPHA={SENTINEL}\n").into_bytes());
        drain_until(|| window.visible_dialog().is_some());
        let dialog = window.visible_dialog().expect("stream preview");
        assert!(has_label(dialog.upcast_ref(), "ALPHA"));
        assert!(!has_label(dialog.upcast_ref(), SENTINEL));
        respond(&dialog, "cancel");
        drain_ui_events();
        assert!(session.borrow().document().expect("document").serialize() == ORIGINAL);
        assert!(!session.borrow().can_undo());
        window.destroy();

        fn decision(dialog: &adw::Dialog, line: usize) -> gtk::DropDown {
            test_widget(dialog, &format!("envy-paste-decision-{line}"))
                .and_downcast::<gtk::DropDown>()
                .expect("row decision")
        }

        fn can_apply(dialog: &adw::Dialog) -> bool {
            dialog
                .downcast_ref::<adw::AlertDialog>()
                .expect("alert")
                .is_response_enabled("apply")
        }

        fn bytes(session: &Rc<RefCell<DocumentSession>>) -> Vec<u8> {
            session.borrow().document().expect("document").serialize()
        }

        let single = b"# heading\nFEATURE=original\nOTHER=keep\n";
        let assignment = format!("FEATURE={SENTINEL}\n");
        for (choice, expected) in [
            (
                1,
                format!("# heading\nFEATURE=original\nOTHER=keep\n{assignment}"),
            ),
            (2, format!("# heading\n{assignment}OTHER=keep\n")),
        ] {
            let (window, session) = mount_document(single);
            let dialog = preview(&window, assignment.clone());
            assert!(has_label(dialog.upcast_ref(), "Existing key (1)"));
            let control = decision(&dialog, 1);
            assert_eq!(control.selected(), 0);
            assert!(!can_apply(&dialog));
            let options = control
                .model()
                .and_downcast::<gtk::StringList>()
                .expect("options");
            assert!(options.string(2).as_deref() == Some("Replace occurrence 1 of 1 (line 2)"));
            control.set_selected(choice);
            assert!(can_apply(&dialog));
            respond(&dialog, "apply");
            drain_until(|| bytes(&session) == expected.as_bytes());
            window.destroy();

            let window: Window = glib::Object::new();
            window.present();
            window.show_document(Rc::clone(&session));
            gio::prelude::ActionGroupExt::activate_action(&window, "undo", None);
            assert!(bytes(&session) == single);
            assert!(!session.borrow().can_undo());
            window.destroy();
        }

        let multiple = b"FEATURE=first\nNOTE='multi\nline'\nFEATURE=second\n";
        let (window, session) = mount_document(multiple);
        let dialog = preview(&window, assignment.clone());
        let control = decision(&dialog, 1);
        assert_eq!(control.selected(), 0);
        assert!(!can_apply(&dialog));
        let options = control
            .model()
            .and_downcast::<gtk::StringList>()
            .expect("options");
        assert!(options.string(2).as_deref() == Some("Replace occurrence 1 of 2 (line 1)"));
        assert!(options.string(3).as_deref() == Some("Replace occurrence 2 of 2 (line 4)"));
        control.set_selected(3);
        assert!(can_apply(&dialog));
        respond(&dialog, "apply");
        let expected = format!("FEATURE=first\nNOTE='multi\nline'\n{assignment}");
        drain_until(|| bytes(&session) == expected.as_bytes());
        window.destroy();

        let (window, session) = mount();
        let dialog = preview(&window, assignment.repeat(2));
        let first = decision(&dialog, 1);
        let second = decision(&dialog, 2);
        first.set_selected(2);
        assert!(!can_apply(&dialog));
        second.set_selected(2);
        let conflict = test_widget(&dialog, "envy-paste-replacement-conflict")
            .and_downcast::<gtk::Label>()
            .expect("replacement conflict");
        assert!(conflict.is_visible());
        assert!(conflict.text() == "Two pasted variables replace the same line");
        assert!(!can_apply(&dialog));
        assert_eq!(first.selected(), 2);
        assert_eq!(second.selected(), 2);
        second.set_selected(1);
        assert!(!conflict.is_visible());
        assert!(can_apply(&dialog));
        respond(&dialog, "cancel");
        drain_ui_events();
        assert!(bytes(&session) == ORIGINAL);
        assert!(!session.borrow().can_undo());
        window.destroy();

        let (window, session) = mount();
        let valid = format!("ALPHA={SENTINEL}\n");
        let dialog = preview(&window, format!("{valid}invalid\n"));
        assert!(has_label(dialog.upcast_ref(), "Line 2 cannot be read"));
        let partial = test_widget(&dialog, "envy-paste-confirm-partial")
            .and_downcast::<gtk::CheckButton>()
            .expect("partial confirmation");
        assert!(!partial.is_active());
        assert!(!can_apply(&dialog));
        partial.set_active(true);
        assert!(can_apply(&dialog));
        partial.set_active(false);
        assert!(!can_apply(&dialog));
        partial.set_active(true);
        respond(&dialog, "apply");
        let mut expected = ORIGINAL.to_vec();
        expected.extend_from_slice(valid.as_bytes());
        drain_until(|| bytes(&session) == expected);
        window.destroy();

        let new_assignments = valid.repeat(200);
        for (last, is_enabled) in [(&assignment, false), (&valid, true)] {
            let (window, session) = mount();
            let dialog = preview(&window, format!("{new_assignments}{last}"));
            assert!(can_apply(&dialog) == is_enabled);
            assert!(has_label(dialog.upcast_ref(), "Additional assignments: 1"));
            assert!(
                has_label(
                    dialog.upcast_ref(),
                    "Paste fewer variables to choose how to handle existing keys"
                ) != is_enabled
            );
            respond(&dialog, "cancel");
            drain_ui_events();
            assert!(bytes(&session) == ORIGINAL);
            window.destroy();
        }

        fn longest_label(root: &gtk::Widget) -> usize {
            let own = root
                .downcast_ref::<gtk::Label>()
                .map_or(0, |label| label.text().chars().count());
            let mut longest = own;
            let mut child = root.first_child();
            while let Some(widget) = child {
                longest = longest.max(longest_label(&widget));
                child = widget.next_sibling();
            }
            longest
        }

        let (window, _session) = mount();
        let long = format!("{}={}\n", "K".repeat(5000), "v".repeat(5000));
        let dialog = preview(&window, long);
        let show = test_widget(&dialog, "envy-paste-show-values")
            .and_downcast::<adw::SwitchRow>()
            .expect("show values switch");
        show.set_active(true);
        assert!(longest_label(dialog.upcast_ref()) < 300);
        respond(&dialog, "cancel");
        window.destroy();

        // An open draft is confirmed before the paste, never dropped by the rebuild.
        let (window, session) = mount();
        let editor = window.imp().editor.borrow().clone().expect("editor");
        drain_until(|| editor.test_first_row().is_some());
        let row = editor.test_first_row().expect("assignment");
        row.focus_field();
        row.test_entry().set_text("drafted");
        assert!(window.has_open_draft());
        let dialog = preview(&window, format!("ALPHA={SENTINEL}\n"));
        assert!(!window.has_open_draft());
        respond(&dialog, "apply");
        let expected = format!("FEATURE=drafted\nALPHA={SENTINEL}\n").into_bytes();
        drain_until(|| session.borrow().document().expect("document").serialize() == expected);
        window.destroy();

        let (window, session) = mount();
        let dialog = preview(&window, format!("ALPHA={SENTINEL}\n"));
        edit(&mut session.borrow_mut());
        let edited = session.borrow().document().expect("document").serialize();
        respond(&dialog, "apply");
        drain_ui_events();
        assert!(session.borrow().document().expect("document").serialize() == edited);
        window.destroy();
    }

    fn check_symlink_notice() {
        const SENTINEL: &str = "ENVY_TEST_SENTINEL_9F2C";

        let window: Window = glib::Object::new();
        window.present();
        let link = gio::File::for_uri(&format!("file:///{SENTINEL}/link.env"));
        let resource = envy::services::storage::ResourceRef::from_uri(link.uri().as_str());
        window.show_symlink_notice(&link, resource.clone());
        assert!(window.notice_resource().as_ref() == Some(&resource));

        let stack = window.stack();
        assert!(stack.visible_child_name().as_deref() == Some("symlink-notice"));
        let page = stack
            .child_by_name("symlink-notice")
            .and_downcast::<adw::StatusPage>()
            .expect("symlink status page");
        assert!(page.is_visible());
        let title = page.title();
        let description = page.description().expect("status page description");
        assert!(title.as_str() == gettext("Symbolic link"));
        assert!(
            description.as_str()
                == gettext(
                    "This file is a symbolic link. Envy does not edit links directly. Choose the file it points to."
                )
        );
        assert!(!title.contains(SENTINEL) && !description.contains(SENTINEL));
        assert!(!title.contains('/') && !description.contains('/'));
        let button = page
            .child()
            .and_downcast::<gtk::Button>()
            .expect("choose target button");
        assert!(button.label().as_deref() == Some(&gettext("Choose Target…")));

        let is_enabled = |action: &str| {
            window
                .lookup_action(action)
                .is_some_and(|action| action.is_enabled())
        };
        assert!(window.session().is_none() && window.imp().editor.borrow().is_none());
        assert!(!is_enabled("save") && !is_enabled("save-as"));
        assert!(!is_enabled("undo") && !is_enabled("redo"));
        window.destroy();
    }

    /// Answers like a button click. Closing through `close()` emits the
    /// response only after the close animation, which a headless display
    /// running libadwaita 1.5 may never finish.
    pub(super) fn respond(dialog: &adw::Dialog, response: &str) {
        dialog
            .downcast_ref::<adw::AlertDialog>()
            .expect("alert dialog")
            .emit_by_name::<()>("response", &[&response]);
        dialog.force_close();
    }

    /// Sets nothing and only reads what an explicit action put on the clipboard.
    pub(super) fn read_clipboard(clipboard: &gtk::gdk::Clipboard) -> Option<String> {
        let done = Rc::new(Cell::new(false));
        let text = Rc::new(RefCell::new(None));
        let finished = Rc::clone(&done);
        let result = Rc::clone(&text);
        let future = clipboard.read_text_future();
        glib::spawn_future_local(async move {
            if let Ok(value) = future.await {
                *result.borrow_mut() = value.map(|text| text.to_string());
            }
            finished.set(true);
        });
        drain_until(|| done.get());
        text.borrow().clone()
    }

    /// Dialog close animations run on the frame clock, so on a slow headless
    /// display one pass over pending events is not enough.
    #[track_caller]
    pub(super) fn drain_until(mut is_done: impl FnMut() -> bool) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            drain_ui_events();
            if is_done() {
                drain_ui_events();
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("UI condition not reached before the deadline");
    }

    fn drain_ui_events() {
        let context = glib::MainContext::default();
        for _ in 0..100 {
            if !context.iteration(false) {
                break;
            }
        }
    }
}
