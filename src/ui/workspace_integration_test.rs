use std::{
    fs,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use adw::prelude::*;
use envy::{
    infrastructure::{filesystem::GioDirectoryLister, project_store::TomlProjectStore},
    services::{
        environment_service::{CancelFlag, DirectoryLister, DirectoryListing, FolderError},
        project_service::ProjectService,
    },
};
use glib::subclass::prelude::ObjectSubclassIsExt;

use super::{
    Window, gettext, gio, glib,
    project_temp_dir::TempDir,
    tests::{drain_until, respond},
    workspace_discovery::FolderDiscovery,
    workspace_sidebar::isolated_name,
};
use crate::{application::new_with_project_store, test_support::SENTINEL};

/// Workspace integration coverage: close-dialog disambiguation tiers and
/// refresh coalescing while a listing pass is in flight.
pub(super) fn check_workspace_integration() {
    check_colliding_close_names();
    check_refresh_coalescing();
}

/// Two projects whose roots share a basename produce the same project-relative
/// label, so the close dialog must fall back to full isolated paths; a file in
/// a service folder outside every project root is never rewritten as
/// project-relative.
fn check_colliding_close_names() {
    let temp = TempDir::new();
    let first = temp.path("a/proj");
    let second = temp.path("b/proj");
    let outside = temp.path("outside");
    for folder in [&first, &second, &outside] {
        assert!(fs::create_dir_all(folder).is_ok());
    }
    let initial = format!("FEATURE={SENTINEL}_initial\n");
    let files = [
        first.join(".env"),
        second.join(".env"),
        outside.join(".env"),
    ];
    for file in &files {
        assert!(fs::write(file, &initial).is_ok());
    }

    let store = Arc::new(TomlProjectStore::with_path(
        temp.path("config/projects.toml"),
    ));
    let projects = ProjectService::new(store.clone());
    let Ok(one) = projects.add_project(&uri(&first)) else {
        panic!("register first project")
    };
    assert!(projects.add_service(one.id(), &uri(&outside)).is_ok());
    assert!(projects.add_project(&uri(&second)).is_ok());

    let app = new_with_project_store(store);
    app.set_application_id(Some("io.github.oscar503sv.Envy.Test.CloseNames"));
    app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
    assert!(app.register(gio::Cancellable::NONE).is_ok());
    app.activate();
    let Some(window) = app.active_window().and_downcast::<Window>() else {
        panic!("Workspace window")
    };
    window.set_default_size(900, 650);
    drain_until(|| window.is_workspace_visible() && !window.imp().is_listing.get());

    for file in &files {
        window.open_workspace_file(&uri(file));
        drain_until(|| {
            window
                .session()
                .is_some_and(|session| session.borrow().resource().uri() == uri(file))
        });
        edit(&window);
    }
    assert!(window.open_documents().len() == 3);

    window.close();
    drain_until(|| window.visible_dialog().is_some());
    let Some(dialog) = window.visible_dialog().and_downcast::<adw::AlertDialog>() else {
        panic!("Workspace close dialog")
    };
    assert!(dialog.body() == gettext("3 files have unsaved changes."));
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
    let full_label = |path: &Path| isolated_name(&glib::filename_display_name(path));
    let mut expected: Vec<_> = files.iter().map(|file| full_label(file)).collect();
    expected.sort_unstable();
    assert!(!labels.uses_markup() && labels.text() == expected.join("\n"));
    wait_for_animation();
    respond(dialog.upcast_ref(), "discard");
    drain_until(|| !window.is_visible() && window.visible_dialog().is_none());
    for file in &files {
        assert!(fs::read(file).is_ok_and(|bytes| bytes == initial.as_bytes()));
    }
}

/// Refresh requests that arrive while a pass is in flight coalesce into a
/// single follow-up pass instead of queueing one pass per request.
fn check_refresh_coalescing() {
    let temp = TempDir::new();
    let root = temp.path("proj");
    assert!(fs::create_dir(&root).is_ok());
    assert!(fs::write(root.join(".env"), format!("FEATURE={SENTINEL}\n")).is_ok());

    let store = Arc::new(TomlProjectStore::with_path(
        temp.path("config/projects.toml"),
    ));
    let projects = ProjectService::new(store.clone());
    assert!(projects.add_project(&uri(&root)).is_ok());
    let app = new_with_project_store(store);
    app.set_application_id(Some("io.github.oscar503sv.Envy.Test.RefreshCoalescing"));
    app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
    assert!(app.register(gio::Cancellable::NONE).is_ok());
    app.activate();
    let Some(window) = app.active_window().and_downcast::<Window>() else {
        panic!("Workspace window")
    };
    window.set_default_size(900, 650);
    // The startup pass runs with the default discovery.
    drain_until(|| window.is_workspace_visible() && !window.imp().is_listing.get());

    let (release, gate) = mpsc::channel();
    let lister = Arc::new(GatedCounter {
        uri: uri(&root),
        gate: Mutex::new(Some(gate)),
        started: AtomicBool::new(false),
        calls: AtomicUsize::new(0),
    });
    window.imp().folder_discovery.replace(FolderDiscovery {
        lister: lister.clone(),
        deadline: Duration::from_secs(5),
    });
    window.refresh_listing();
    drain_until(|| lister.started.load(Ordering::Acquire));
    // Both extra requests arrive while the gated pass cannot finish.
    window.refresh_listing();
    window.refresh_listing();
    assert!(release.send(()).is_ok());
    drain_until(|| !window.imp().is_listing.get());
    assert!(lister.calls.load(Ordering::Acquire) == 2);
    window.destroy();
}

struct GatedCounter {
    uri: String,
    gate: Mutex<Option<mpsc::Receiver<()>>>,
    started: AtomicBool,
    calls: AtomicUsize,
}

impl DirectoryLister for GatedCounter {
    fn list_children(
        &self,
        folder_uri: &str,
        limit: usize,
        cancel: &CancelFlag,
    ) -> Result<DirectoryListing, FolderError> {
        if folder_uri == self.uri {
            self.calls.fetch_add(1, Ordering::Release);
            self.started.store(true, Ordering::Release);
            if let Some(gate) = self.gate.lock().ok().and_then(|mut gate| gate.take()) {
                let _ = gate.recv_timeout(Duration::from_secs(10));
            }
        }
        GioDirectoryLister.list_children(folder_uri, limit, cancel)
    }
}

fn uri(path: &Path) -> String {
    gio::File::for_path(path).uri().to_string()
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

fn wait_for_animation() {
    let shown = Instant::now();
    drain_until(|| shown.elapsed() > Duration::from_millis(500));
}
