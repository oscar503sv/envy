use std::{
    fs,
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use adw::prelude::*;
use envy::{
    domain::project::{Catalog, Project},
    infrastructure::{project_store::TomlProjectStore, state_store::TomlStateStore},
    services::{
        project_store::ProjectStore,
        state_store::{StateStore, StateWriteError, WorkspaceState},
    },
};
use glib::subclass::prelude::ObjectSubclassIsExt;

use super::{
    Arc, Window, gettext, gio, glib, project_temp_dir::TempDir, tests::drain_until,
    workspace_narrow_test::find_widget,
};
use crate::{application::new_with_stores, test_support::SENTINEL};

#[allow(clippy::expect_used, reason = "GTK setup uses fixed failure messages")]
pub(super) fn check_workspace_restore() {
    let temp = TempDir::new();
    let catalog = Arc::new(TomlProjectStore::with_path(
        temp.path("config/projects.toml"),
    ));
    let store = Arc::new(TestStateStore {
        file: TomlStateStore::with_path(temp.path("state/state.toml")),
        did_load: AtomicBool::new(false),
        write_gate: Mutex::new(None),
        is_waiting: AtomicBool::new(false),
    });
    let (app, window) = launch(&catalog, &store);
    drain_until(|| !window.imp().is_listing.get());
    assert!(window.is_welcome());
    let welcome = window
        .stack()
        .visible_child()
        .and_downcast::<adw::StatusPage>()
        .expect("welcome page");
    for (label, action) in [("Open File…", "open"), ("Add Project…", "add-project")] {
        let button = button(&welcome, label);
        assert!(button.action_name().as_deref() == Some(format!("win.{action}").as_str()));
        assert!(
            window
                .lookup_action(action)
                .is_some_and(|action| action.is_enabled())
        );
    }
    window.destroy();
    drop(app);

    let root = temp.path(&format!("{SENTINEL} folder\u{200b}"));
    assert!(fs::create_dir(&root).is_ok());
    let project = Catalog::with_projects(vec![Project::new("project", "Project", uri(&root))]);
    assert!(catalog.save(&project).is_ok());
    let (app, window) = launch(&catalog, &store);
    drain_until(|| window.is_workspace_visible());
    let content = window.workspace_content().expect("Workspace content");
    let page = visible_status(&content);
    assert!(page.title() == gettext("No Environment Files"));
    assert!(button(&page, "Open File…").action_name().as_deref() == Some("win.open"));
    let add = button(&page, "Add Service Folder…");
    assert!(add.action_name().as_deref() == Some("win.add-service"));
    assert!(
        add.action_target_value()
            .and_then(|target| target.get::<String>())
            .as_deref()
            == Some("project")
    );
    let notice = row(&window, &gettext("No .env files found")).expect("empty notice");
    let subtitle = notice.subtitle().expect("empty notice location");
    assert!(subtitle.starts_with('\u{2068}') && subtitle.ends_with('\u{2069}'));
    assert!(subtitle.contains(&format!("{SENTINEL} folder\u{fffd}")));
    assert!(notice.tooltip_text().is_some());

    assert!(fs::remove_dir(&root).is_ok());
    window.refresh_listing();
    let message = gettext("Folder access was removed or the folder is missing.");
    drain_until(|| row(&window, &message).is_some());
    let notice = row(&window, &message).expect("missing folder notice");
    let choose = find_widget::<gtk::Button>(&notice, |button| {
        button.action_name().as_deref() == Some("win.relocate-project")
    })
    .expect("choose folder button");
    assert!(choose.is_sensitive() && choose.halign() == gtk::Align::Start);
    assert!(
        choose
            .action_target_value()
            .and_then(|target| target.get::<String>())
            .as_deref()
            == Some("project")
    );
    assert!(notice.title_lines() == 0);
    assert!(super::a11y_test_support::has_text_property(
        notice.upcast_ref::<gtk::Widget>(),
        gtk::AccessibleProperty::Label,
        &message,
    ));
    assert!(super::a11y_test_support::has_text_property(
        &choose,
        gtk::AccessibleProperty::Label,
        &gettext("Choose Folder…"),
    ));
    assert!(!notice.is_activatable() && !notice.is_selectable());
    assert!(notice.child_focus(gtk::DirectionType::TabForward));
    assert!(GtkWindowExt::focus(&window).as_ref() == Some(choose.upcast_ref()));
    assert!(visible_status(&content).title() == gettext("Select a file"));
    assert!(fs::create_dir(&root).is_ok());

    let first = root.join(".env");
    let second = root.join(".env.other");
    for path in [&first, &second] {
        assert!(fs::write(path, b"FEATURE=enabled\n").is_ok());
    }
    assert!(WidgetExt::activate_action(&window, "win.refresh-workspace", None).is_ok());
    let second_title = "\u{2068}.env.other\u{2069}";
    drain_until(|| row(&window, second_title).is_some());
    let selected = row(&window, second_title).expect("second file row");
    assert!(WidgetExt::activate(&selected));
    let last_uri = uri(&second);
    drain_until(|| shows(&window, &last_uri) && store.has_uri(&last_uri));
    window.destroy();
    drop(app);

    let (app, window) = launch(&catalog, &store);
    drain_until(|| shows(&window, &last_uri));
    let list = window
        .imp()
        .workspace_page
        .borrow()
        .as_ref()
        .expect("Workspace page")
        .list();
    assert!(
        window
            .imp()
            .workspace_page
            .borrow()
            .as_ref()
            .is_some_and(|page| { page.split.is_collapsed() && page.split.shows_content() })
    );
    assert!(
        list.selected_row().as_ref()
            == row(&window, second_title)
                .as_ref()
                .map(|row| row.upcast_ref())
    );
    drain_until(|| {
        window
            .imp()
            .workspace_state
            .borrow()
            .as_ref()
            .is_some_and(|writer| writer.pending_write().is_none())
    });
    window.destroy();
    drop(app);

    assert!(fs::remove_file(&second).is_ok());
    store.did_load.store(false, Ordering::SeqCst);
    let (app, window) = launch(&catalog, &store);
    drain_until(|| store.did_load.load(Ordering::SeqCst));
    let content = window.workspace_content().expect("Workspace content");
    assert!(visible_status(&content).title() == gettext("Select a file"));
    assert!(content.child_by_name("file-status").is_none());
    let list = window
        .imp()
        .workspace_page
        .borrow()
        .as_ref()
        .expect("Workspace page")
        .list();
    assert!(
        window
            .imp()
            .workspace_page
            .borrow()
            .as_ref()
            .is_some_and(|page| { page.split.is_collapsed() && !page.split.shows_content() })
    );
    assert!(list.selected_row().is_none());
    assert!(window.session().is_none());

    let (release, gate) = mpsc::channel();
    *store.write_gate.lock().expect("state write gate") = Some(gate);
    window.open_workspace_file(&uri(&first));
    drain_until(|| shows(&window, &uri(&first)) && store.is_waiting.load(Ordering::Acquire));
    let writer = window.workspace_state_writer().expect("state writer");
    assert!(writer.test_has_application_hold());
    let closed = Instant::now();
    window.close();
    drain_until(|| app.windows().is_empty());
    drain_until(|| !writer.test_has_application_hold());
    assert!(closed.elapsed() >= crate::workspace_state::STATE_WRITE_TIMEOUT);
    assert!(writer.pending_write().is_some());
    assert!(release.send(()).is_ok());
    drain_until(|| writer.pending_write().is_none());
}

struct TestStateStore {
    file: TomlStateStore,
    did_load: AtomicBool,
    write_gate: Mutex<Option<mpsc::Receiver<()>>>,
    is_waiting: AtomicBool,
}

impl TestStateStore {
    fn has_uri(&self, uri: &str) -> bool {
        self.file
            .load()
            .is_some_and(|state| state.last_file() == Some(uri))
    }
}

impl StateStore for TestStateStore {
    fn load(&self) -> Option<WorkspaceState> {
        let state = self.file.load();
        self.did_load.store(true, Ordering::SeqCst);
        state
    }

    fn save(&self, state: &WorkspaceState) -> Result<(), StateWriteError> {
        if let Some(gate) = self.write_gate.lock().map_err(|_| StateWriteError)?.take() {
            self.is_waiting.store(true, Ordering::Release);
            gate.recv_timeout(Duration::from_secs(8))
                .map_err(|_| StateWriteError)?;
        }
        self.file.save(state)
    }
}

fn uri(path: &Path) -> String {
    gio::File::for_path(path).uri().to_string()
}

fn shows(window: &Window, uri: &str) -> bool {
    window
        .session()
        .is_some_and(|session| session.borrow().resource().uri() == uri)
        && window
            .workspace_content()
            .is_some_and(|content| content.visible_child_name().as_deref() == Some("editor"))
}

fn launch(
    catalog: &Arc<TomlProjectStore>,
    state: &Arc<TestStateStore>,
) -> (adw::Application, Window) {
    let app = new_with_stores(catalog.clone(), Some(state.clone()));
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    app.set_application_id(Some(&format!(
        "io.github.oscar503sv.Envy.WorkspaceRestoreTest.Run{id}"
    )));
    app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
    assert!(app.register(gio::Cancellable::NONE).is_ok());
    app.connect_window_added(|_, window| window.set_default_size(360, 480));
    app.activate();
    let Some(window) = app
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<Window>().ok())
    else {
        panic!("Workspace window should exist");
    };
    (app, window)
}

fn row(window: &Window, title: &str) -> Option<adw::ActionRow> {
    let list = window.imp().workspace_page.borrow().as_ref()?.list();
    (0..)
        .map_while(|index| list.row_at_index(index))
        .filter_map(|row| row.downcast::<adw::ActionRow>().ok())
        .find(|row| row.title() == title)
}

fn button(widget: &impl IsA<gtk::Widget>, label: &str) -> gtk::Button {
    fn find(widget: &gtk::Widget, label: &str) -> Option<gtk::Button> {
        if let Some(button) = widget.downcast_ref::<gtk::Button>()
            && button.label().as_deref() == Some(label)
        {
            return Some(button.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            if let Some(button) = find(&widget, label) {
                return Some(button);
            }
            child = widget.next_sibling();
        }
        None
    }
    let Some(button) = find(widget.as_ref(), &gettext(label)) else {
        panic!("action button should exist");
    };
    button
}

fn visible_status(content: &gtk::Stack) -> adw::StatusPage {
    let Some(page) = content.visible_child().and_downcast::<adw::StatusPage>() else {
        panic!("status page should be visible");
    };
    page
}
