use std::{
    fs,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use adw::prelude::*;
use envy::{
    infrastructure::{filesystem::GioDirectoryLister, project_store::TomlProjectStore},
    services::{
        environment_service::{
            CancelFlag, DirectoryEntry, DirectoryLister, DirectoryListing, EntryKind, FolderError,
        },
        project_service::ProjectService,
    },
};
use glib::subclass::prelude::ObjectSubclassIsExt;

use super::{
    Window,
    example_comparison::Availability,
    example_comparison_test::find_row,
    gettext, gio, glib,
    project_temp_dir::TempDir,
    tests::{drain_until, respond},
    workspace_discovery::FolderDiscovery,
    workspace_sidebar::isolated_name,
};
use crate::{application::new_with_project_store, test_support::SENTINEL};

pub(crate) fn check_workspace_situations() {
    let temp = TempDir::new();
    let first = temp.path("project-one");
    let second = temp.path("project-two");
    let backend = first.join("backend");
    let frontend = first.join("frontend");
    for folder in [&first, &second, &backend, &frontend] {
        assert!(fs::create_dir(folder).is_ok());
    }
    let development = first.join(".env.development");
    let other = second.join(".env.other");
    let backend_file = backend.join(".env.backend");
    let frontend_file = frontend.join(".env.frontend");
    let current = first.join(".env");
    let duplicate = backend.join(".env");
    let initial = format!("FEATURE={SENTINEL}_initial\n");
    for file in [
        &development,
        &other,
        &backend_file,
        &frontend_file,
        &current,
        &duplicate,
    ] {
        assert!(fs::write(file, &initial).is_ok());
    }
    assert!(fs::write(first.join(".env.example"), format!("MISSING={SENTINEL}\n")).is_ok());

    let store = Arc::new(TomlProjectStore::with_path(
        temp.path("config/projects.toml"),
    ));
    let projects = ProjectService::new(store.clone());
    let Ok(project) = projects.add_project(&uri(&first)) else {
        panic!("register first project")
    };
    assert!(projects.add_project(&uri(&second)).is_ok());
    let app = new_with_project_store(store);
    app.set_application_id(Some("io.github.oscar503sv.Envy.WorkspaceSituationsTest"));
    app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
    assert!(app.register(gio::Cancellable::NONE).is_ok());
    app.activate();
    let Some(window) = app.active_window().and_downcast::<Window>() else {
        panic!("Workspace window")
    };
    window.set_default_size(900, 650);
    drain_until(|| window.is_workspace_visible() && !window.imp().is_listing.get());

    let expected = format!("FEATURE={SENTINEL}\n");
    select(&window, ".env.development", &development);
    edit_and_save(&window, &development, &expected);
    let Some(active) = window.document() else {
        panic!("active document")
    };
    let key = Window::session_key(&active.session.borrow());
    let released = std::rc::Rc::downgrade(&active);
    drop(active);
    select(&window, ".env.other", &other);
    assert!(released.upgrade().is_none() && window.open_documents().len() == 1);
    assert!(
        window
            .registry()
            .is_some_and(|registry| registry.borrow().lookup(&key).is_none())
    );
    let changed = format!("FEATURE={SENTINEL}_disk\n");
    assert!(fs::write(&development, &changed).is_ok());
    select(&window, ".env.development", &development);
    assert!(window.session().is_some_and(|session| {
        session
            .borrow()
            .document()
            .is_some_and(|document| document.serialize() == changed.as_bytes())
    }));

    let project_id = project.id().to_owned();
    let backend_uri = uri(&backend);
    let frontend_uri = uri(&frontend);
    window.run_workspace_mutation(
        gettext("Service added"),
        move |workspace| {
            workspace.add_service(&project_id, &backend_uri)?;
            workspace.add_service(&project_id, &frontend_uri)?;
            Ok(())
        },
        |_| {},
    );
    let backend_group = wait_for_row(&window, &isolated_name("backend"));
    let frontend_group = wait_for_row(&window, &isolated_name("frontend"));
    let backend_row = wait_for_row(&window, &isolated_name(".env.backend"));
    let frontend_row = wait_for_row(&window, &isolated_name(".env.frontend"));
    assert!(WidgetExt::activate(&backend_group));
    assert!(!backend_row.is_visible() && frontend_row.is_visible());
    assert!(WidgetExt::activate(&backend_group));
    assert!(WidgetExt::activate(&frontend_group));
    assert!(backend_row.is_visible() && !frontend_row.is_visible());
    assert!(WidgetExt::activate(&frontend_group));
    select(&window, ".env.backend", &backend_file);
    edit_and_save(&window, &backend_file, &expected);

    select(&window, ".env", &current);
    activate(&window, "compare-example");
    drain_until(|| window.test_comparison_availability() == Some(Availability::Ready));
    let Some(dialog) = window.test_comparison_dialog() else {
        panic!("comparison dialog")
    };
    assert!(!window.test_comparison_text().join("\n").contains(SENTINEL));
    let Some(missing) = find_row(&dialog, "MISSING") else {
        panic!("missing key row")
    };
    adw::prelude::ActionRowExt::activate(&missing);
    drain_until(|| window.test_confirmation_dialog().is_some());
    let Some(confirmation) = window.test_confirmation_dialog() else {
        panic!("confirmation dialog")
    };
    wait_for_animation();
    respond(confirmation.upcast_ref(), "add");
    drain_until(|| window.visible_dialog().as_ref() == Some(&dialog));
    dialog.close();
    drain_until(|| window.visible_dialog().is_none());
    save(&window, &current, &format!("{initial}MISSING=\n"));

    check_folder_deadline(&window, &backend);
    check_duplicate_close_names(&window, &duplicate);
}

fn check_duplicate_close_names(window: &Window, duplicate: &Path) {
    edit(window);
    let duplicate_uri = uri(duplicate);
    window.open_workspace_file(&duplicate_uri);
    drain_until(|| {
        window
            .session()
            .is_some_and(|session| session.borrow().resource().uri() == duplicate_uri)
    });
    edit(window);
    window.close();
    drain_until(|| window.visible_dialog().is_some());
    let Some(dialog) = window.visible_dialog().and_downcast::<adw::AlertDialog>() else {
        panic!("Workspace close dialog");
    };
    let labels = dialog
        .extra_child()
        .and_downcast::<gtk::ScrolledWindow>()
        .and_then(|scrolled| scrolled.child())
        .and_downcast::<gtk::Viewport>()
        .and_then(|viewport| viewport.child())
        .and_downcast::<gtk::Label>();
    let Some(labels) = labels else {
        panic!("unsaved file list")
    };
    assert!(
        !labels.uses_markup()
            && labels.text()
                == format!(
                    "{}\n{}",
                    isolated_name("project-one/.env"),
                    isolated_name("project-one/backend/.env")
                )
    );
    wait_for_animation();
    respond(dialog.upcast_ref(), "discard");
    drain_until(|| !window.is_visible() && window.visible_dialog().is_none());
}

struct SlowFirstListing {
    uri: String,
    finish: Mutex<Option<mpsc::Receiver<()>>>,
    returned: AtomicBool,
    cancelled: AtomicBool,
}

impl DirectoryLister for SlowFirstListing {
    fn list_children(
        &self,
        uri: &str,
        limit: usize,
        cancel: &CancelFlag,
    ) -> Result<DirectoryListing, FolderError> {
        if uri == self.uri
            && let Some(finish) = self.finish.lock().ok().and_then(|mut finish| finish.take())
        {
            let _ = finish.recv_timeout(Duration::from_secs(10));
            self.cancelled
                .store(cancel.is_cancelled(), Ordering::Release);
            self.returned.store(true, Ordering::Release);
            return Ok(DirectoryListing::new(
                vec![DirectoryEntry::new(
                    ".env.late",
                    format!("{uri}/.env.late"),
                    EntryKind::Regular,
                )],
                false,
            ));
        }
        GioDirectoryLister.list_children(uri, limit, cancel)
    }
}

fn check_folder_deadline(window: &Window, backend: &Path) {
    // Late monitor events from the earlier saves would start another pass and
    // repaint the sidebar under the notice and the focus checks.
    let monitor = window.imp().workspace_monitor.take();
    let quiet = Instant::now();
    drain_until(|| quiet.elapsed() > Duration::from_millis(1500));
    drain_until(|| !window.imp().is_listing.get());
    let (release, finish) = mpsc::channel();
    let lister = Arc::new(SlowFirstListing {
        uri: uri(backend),
        finish: Mutex::new(Some(finish)),
        returned: AtomicBool::new(false),
        cancelled: AtomicBool::new(false),
    });
    let _ = window.imp().listing_cache.take();
    window.imp().folder_discovery.replace(FolderDiscovery {
        lister: lister.clone(),
        deadline: Duration::from_millis(750),
    });
    window.refresh_listing();
    let pending = gettext("Loading…");
    drain_until(|| {
        row(window, &pending).is_some() && row(window, &isolated_name(".env.frontend")).is_some()
    });
    let message = gettext("This folder is not responding.");
    let notice = wait_for_row(window, &message);
    assert!(row(window, &isolated_name(".env.frontend")).is_some());
    let group = wait_for_row(window, &isolated_name("backend"));
    assert!(group.grab_focus());
    let retry = (0..8).find_map(|_| {
        window.emit_move_focus(gtk::DirectionType::TabForward);
        GtkWindowExt::focus(window)
            .and_downcast::<gtk::Button>()
            .filter(|button| {
                button.is_ancestor(&notice)
                    && button.action_name().as_deref() == Some("win.refresh-workspace")
            })
    });
    let Some(retry) = retry else {
        panic!("Tab must reach the folder retry button")
    };
    drain_until(|| !window.imp().is_listing.get());
    assert!(WidgetExt::activate(&retry));
    drain_until(|| window.imp().is_listing.get());
    drain_until(|| !window.imp().is_listing.get());
    assert!(row(window, &message).is_some());
    assert!(row(window, &isolated_name(".env.backend")).is_none());
    assert!(release.send(()).is_ok());
    drain_until(|| lister.returned.load(Ordering::Acquire));
    assert!(lister.cancelled.load(Ordering::Acquire));
    assert!(row(window, &isolated_name(".env.late")).is_none());

    window.refresh_listing();
    drain_until(|| {
        row(window, &isolated_name(".env.backend")).is_some() && row(window, &message).is_none()
    });
    window.imp().workspace_monitor.replace(monitor);
}

fn uri(path: &Path) -> String {
    gio::File::for_path(path).uri().to_string()
}

fn row(window: &Window, title: &str) -> Option<adw::ActionRow> {
    let list = window.imp().workspace_page.borrow().as_ref()?.list();
    (0..)
        .map_while(|index| list.row_at_index(index))
        .filter_map(|row| row.downcast::<adw::ActionRow>().ok())
        .find(|row| row.title() == title)
}

fn wait_for_row(window: &Window, title: &str) -> adw::ActionRow {
    drain_until(|| row(window, title).is_some());
    let Some(row) = row(window, title) else {
        panic!("sidebar row")
    };
    row
}

fn select(window: &Window, name: &str, file: &Path) {
    let row = wait_for_row(window, &isolated_name(name));
    assert!(WidgetExt::activate(&row));
    let uri = uri(file);
    drain_until(|| {
        window
            .session()
            .is_some_and(|session| session.borrow().resource().uri() == uri)
    });
}

fn activate(window: &Window, name: &str) {
    drain_until(|| {
        window
            .lookup_action(name)
            .is_some_and(|action| action.is_enabled())
    });
    gio::prelude::ActionGroupExt::activate_action(window, name, None);
}

fn edit_and_save(window: &Window, file: &Path, expected: &str) {
    edit(window);
    save(window, file, expected);
}

fn edit(window: &Window) {
    let row = || {
        window
            .imp()
            .editor
            .borrow()
            .as_ref()
            .and_then(|editor| editor.test_first_row())
    };
    drain_until(|| row().is_some());
    let Some(row) = row() else {
        panic!("editable variable")
    };
    assert!(row.focus_field());
    row.test_entry().set_text(SENTINEL);
    row.test_entry().emit_by_name::<()>("apply", &[]);
    assert!(
        window
            .session()
            .is_some_and(|session| session.borrow().is_dirty())
    );
}

fn save(window: &Window, file: &Path, expected: &str) {
    activate(window, "save");
    drain_until(|| {
        window
            .session()
            .is_some_and(|session| !session.borrow().is_dirty())
            && fs::read(file).is_ok_and(|bytes| bytes == expected.as_bytes())
    });
}

fn wait_for_animation() {
    let shown = Instant::now();
    drain_until(|| shown.elapsed() > Duration::from_millis(500));
}
