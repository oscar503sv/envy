use std::{
    collections::HashSet,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use adw::prelude::*;
use envy::{
    domain::project::Project,
    infrastructure::{directory_monitor::DirectoryMonitor, filesystem::GioDirectoryLister},
    services::{
        environment_service::{
            CancelFlag, DirectoryLister, EnvironmentService, FolderError, FolderListing,
            ProjectListing,
        },
        session_registry::SessionKey,
        storage::ResourceRef,
    },
};
use glib::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib};

use super::{Window, gettext, welcome, workspace::error_message, workspace_sidebar::WorkspacePage};
use crate::{
    cli, ui::workspace_refresh::install_refresh_action, workspace_state::WorkspaceStateWriter,
};

pub(super) const PAGE: &str = "workspace";
/// Spacing between chained listing passes, which bounds the work a folder
/// with constant activity can cause.
const MIN_RELIST_INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);
/// Each watch costs an inotify slot shared with every other app of the user.
const MAX_WATCHED_FOLDERS: usize = 256;

const FOLDER_DEADLINE: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub(super) struct FolderDiscovery {
    pub(super) lister: Arc<dyn DirectoryLister>,
    pub(super) deadline: Duration,
}

impl Default for FolderDiscovery {
    fn default() -> Self {
        Self {
            lister: Arc::new(GioDirectoryLister),
            deadline: FOLDER_DEADLINE,
        }
    }
}

impl FolderDiscovery {
    async fn list(&self, uri: String, cancel: CancelFlag) -> FolderListing {
        let lister = self.lister.clone();
        let worker_cancel = cancel.clone();
        let listing = gio::spawn_blocking(move || {
            EnvironmentService::new(lister.as_ref()).discover_folder(&uri, &worker_cancel)
        });
        match glib::future_with_timeout(self.deadline, listing).await {
            Ok(Ok(listing)) => listing,
            Ok(Err(_)) => FolderListing::Failed(FolderError::Unavailable),
            Err(_) => {
                cancel.cancel();
                FolderListing::Failed(FolderError::TimedOut)
            }
        }
    }
}

fn folder_uris(projects: &[Project]) -> impl Iterator<Item = &str> {
    projects.iter().flat_map(|project| {
        std::iter::once(project.uri()).chain(project.services().iter().map(|service| service.uri()))
    })
}

impl Window {
    pub(crate) fn attach_workspace_state(
        &self,
        state: Option<Rc<WorkspaceStateWriter>>,
        should_restore: bool,
    ) {
        self.imp()
            .should_restore_workspace
            .set(should_restore && state.is_some());
        self.imp().workspace_state.replace(state);
    }

    pub(crate) fn workspace_state_writer(&self) -> Option<Rc<WorkspaceStateWriter>> {
        self.imp().workspace_state.borrow().clone()
    }

    fn restore_workspace(&self) {
        if !self.imp().should_restore_workspace.replace(false)
            || !self.is_workspace_visible()
            || self.has_workspace_selection()
        {
            return;
        }
        let Some(store) = self.workspace_state_writer().map(|writer| writer.store()) else {
            return;
        };
        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            let Ok(Some(state)) = gio::spawn_blocking(move || store.load()).await else {
                return;
            };
            let Some(uri) = state.last_file() else {
                return;
            };
            let listed_as = |window: &Window, key: Option<&SessionKey>| {
                window
                    .imp()
                    .workspace_page
                    .borrow()
                    .as_ref()
                    .and_then(|page| page.listed_uri(uri, key).map(str::to_owned))
            };
            let alive = || weak.upgrade().filter(|window| !window.is_destroyed());
            let Some(window) = alive() else {
                return;
            };
            // Probing touches the disk, so only do it for a URI that is not
            // listed verbatim (another path to a listed file).
            let mut listed = listed_as(&window, None);
            drop(window);
            if listed.is_none() {
                let resource = ResourceRef::from_uri(uri);
                let key = SessionKey::new(&resource, cli::probe_identity(&resource).await.ok());
                let Some(window) = alive() else {
                    return;
                };
                listed = listed_as(&window, Some(&key));
            }
            let Some(window) = alive() else {
                return;
            };
            if let Some(listed) = listed {
                window.open_workspace_selection(&listed, true);
            }
        });
    }

    pub(crate) fn install_workspace_page(&self) {
        let weak = self.downgrade();
        let menu = self.imp().window_document_menu.menu_model();
        let mut page = WorkspacePage::new(menu.as_ref(), move |row| {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let uri = window
                .imp()
                .workspace_page
                .borrow_mut()
                .as_mut()
                .and_then(|page| page.activate(row));
            if let Some(uri) = uri {
                window.open_workspace_file(&uri);
            }
        });
        self.install_sidebar_keys(&page.list());
        for property in ["collapsed", "show-content"] {
            let weak = self.downgrade();
            page.split
                .connect_notify_local(Some(property), move |_, _| {
                    if let Some(window) = weak.upgrade() {
                        window.refresh_shortcut_visibility();
                    }
                });
        }
        let weak = self.downgrade();
        page.content.connect_visible_child_name_notify(move |_| {
            if let Some(window) = weak.upgrade() {
                window.refresh_shortcut_visibility();
            }
        });
        let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            600.0,
            adw::LengthUnit::Sp,
        ));
        breakpoint.add_setters(&[(&page.split, "collapsed", true)]);
        self.add_breakpoint(breakpoint);
        page.show_loading();
        self.stack().add_named(&page.split, Some(PAGE));
        self.imp().workspace_page.replace(Some(page));
        let weak = self.downgrade();
        self.stack().connect_visible_child_name_notify(move |_| {
            if let Some(window) = weak.upgrade() {
                window.place_document_status();
            }
        });

        let weak = self.downgrade();
        install_refresh_action(self, move || {
            if let Some(window) = weak.upgrade() {
                window.refresh_listing();
            }
        });
        self.refresh_shortcut_visibility();
        let weak = self.downgrade();
        self.imp()
            .workspace_monitor
            .replace(Some(DirectoryMonitor::new(
                Vec::<String>::new(),
                move |_| {
                    if let Some(window) = weak.upgrade() {
                        window.refresh_listing();
                    }
                },
            )));
        self.connect_destroy(|window| {
            for cancel in window.imp().listing_cancel.take() {
                cancel.cancel();
            }
            window.imp().workspace_monitor.take();
        });
        self.refresh_listing();
    }

    fn install_sidebar_keys(&self, list: &gtk::ListBox) {
        use gtk::gdk::Key;

        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = self.downgrade();
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            if !matches!(key, Key::Left | Key::Right)
                || modifiers.intersects(gtk::accelerator_get_default_mod_mask())
            {
                return glib::Propagation::Proceed;
            }
            let Some(window) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            // Tree views mirror the arrows in right-to-left locales.
            let collapse_key = if window.direction() == gtk::TextDirection::Rtl {
                Key::Right
            } else {
                Key::Left
            };
            let Some(row) = GtkWindowExt::focus(&window).and_then(|focus| {
                focus
                    .clone()
                    .downcast::<gtk::ListBoxRow>()
                    .ok()
                    .or_else(|| {
                        focus
                            .ancestor(gtk::ListBoxRow::static_type())
                            .and_downcast()
                    })
            }) else {
                return glib::Propagation::Proceed;
            };
            if window
                .imp()
                .workspace_page
                .borrow_mut()
                .as_mut()
                .is_some_and(|page| {
                    row.parent().as_ref() == Some(page.list().upcast_ref())
                        && page.handle_horizontal_key(&row, key == collapse_key)
                })
            {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        list.add_controller(keys);
    }

    fn place_document_status(&self) {
        let imp = self.imp();
        let page = imp.workspace_page.borrow();
        let Some(page) = page.as_ref() else {
            return;
        };
        let is_workspace = self.is_workspace_visible();
        imp.window_header.set_visible(!is_workspace);
        // Move the widgets together so their state and signal handlers follow the document.
        if is_workspace {
            if !imp.document_status.is_ancestor(&*imp.window_toolbar) {
                return;
            }
            imp.window_toolbar.remove(&*imp.document_status);
            page.editor_toolbar.add_top_bar(&*imp.document_status);
            page.focus_initial_action();
        } else if imp.document_status.is_ancestor(&page.editor_toolbar) {
            page.editor_toolbar.remove(&*imp.document_status);
            imp.window_toolbar.add_top_bar(&*imp.document_status);
        }
    }

    pub(super) fn set_workspace_document_title(&self, title: &str) {
        if let Some(page) = self.imp().workspace_page.borrow().as_ref()
            && let Some(content) = page.split.content()
        {
            content.set_title(title);
        }
    }

    pub(crate) fn is_workspace_visible(&self) -> bool {
        self.stack().visible_child_name().as_deref() == Some(PAGE)
    }

    /// Coalesces requests received during a pass into one follow-up pass.
    pub(crate) fn refresh_listing(&self) {
        if self.imp().workspace_page.borrow().is_none() {
            return;
        }
        let Some(workspace) = self.workspace() else {
            return;
        };
        if self.imp().is_listing.replace(true) {
            self.imp().should_relist.set(true);
            return;
        }

        let weak = self.downgrade();
        glib::spawn_future_local(async move {
            loop {
                let Some(window) = weak.upgrade().filter(|window| !window.is_destroyed()) else {
                    return;
                };
                let wait = window
                    .imp()
                    .last_listing_started
                    .get()
                    .and_then(|started| MIN_RELIST_INTERVAL.checked_sub(started.elapsed()));
                drop(window);
                if let Some(wait) = wait {
                    glib::timeout_future(wait).await;
                }
                let Some(window) = weak.upgrade().filter(|window| !window.is_destroyed()) else {
                    return;
                };
                window.imp().last_listing_started.set(Some(Instant::now()));
                window.imp().should_relist.set(false);
                drop(window);
                let workspace = workspace.clone();
                let projects = gio::spawn_blocking(move || workspace.projects()).await;
                let Some(window) = weak.upgrade().filter(|window| !window.is_destroyed()) else {
                    return;
                };
                match projects {
                    Ok(Ok(projects)) => {
                        let jobs = window.start_folder_listings(projects);
                        drop(window);
                        for job in jobs {
                            let _ = job.await;
                        }
                    }
                    result => {
                        let message = match result {
                            Ok(Err(error)) => error_message(error),
                            _ => gettext("The Workspace could not be listed."),
                        };
                        window.paint_listing(Err(message));
                    }
                }
                let Some(window) = weak.upgrade().filter(|window| !window.is_destroyed()) else {
                    return;
                };
                window.imp().listing_cancel.take();
                if !window.imp().should_relist.get() {
                    window.imp().is_listing.set(false);
                    return;
                }
            }
        });
    }

    fn start_folder_listings(&self, projects: Vec<Project>) -> Vec<glib::JoinHandle<()>> {
        #[cfg(test)]
        let discovery = self.imp().folder_discovery.borrow().clone();
        #[cfg(not(test))]
        let discovery = FolderDiscovery::default();

        let counter = &self.imp().listing_generation;
        let generation = counter.get().wrapping_add(1);
        counter.set(generation);
        let folders: HashSet<_> = folder_uris(&projects).collect();
        self.imp()
            .listing_cache
            .borrow_mut()
            .retain(|uri, _| folders.contains(uri.as_str()));
        let uris: Vec<_> = folders.into_iter().map(str::to_owned).collect();
        let projects = Rc::new(projects);
        if uris.is_empty() {
            self.publish_folder_listings(&projects, true);
            return Vec::new();
        }

        let remaining = Rc::new(super::Cell::new(uris.len()));
        let paint_queued = Rc::new(super::Cell::new(false));
        uris.into_iter()
            .map(|uri| {
                let cancel = CancelFlag::new();
                self.imp().listing_cancel.borrow_mut().push(cancel.clone());
                let weak = self.downgrade();
                let discovery = discovery.clone();
                let projects = projects.clone();
                let remaining = remaining.clone();
                let paint_queued = paint_queued.clone();
                glib::spawn_future_local(async move {
                    let listing = discovery.list(uri.clone(), cancel).await;
                    let Some(window) = weak.upgrade().filter(|window| {
                        !window.is_destroyed()
                            && window.imp().listing_generation.get() == generation
                    }) else {
                        return;
                    };
                    window.imp().listing_cache.borrow_mut().insert(uri, listing);
                    remaining.set(remaining.get() - 1);
                    if remaining.get() == 0 {
                        paint_queued.set(false);
                        window.publish_folder_listings(&projects, true);
                    } else if !paint_queued.replace(true) {
                        // A burst of fast results needs only one sidebar rebuild.
                        glib::idle_add_local_once(move || {
                            if paint_queued.replace(false)
                                && let Some(window) = weak.upgrade().filter(|window| {
                                    !window.is_destroyed()
                                        && window.imp().listing_generation.get() == generation
                                })
                            {
                                window.publish_folder_listings(&projects, false);
                            }
                        });
                    }
                })
            })
            .collect()
    }

    fn publish_folder_listings(&self, projects: &[Project], is_finished: bool) {
        let cache = self.imp().listing_cache.borrow();
        let listing: Vec<_> = projects
            .iter()
            .map(|project| {
                let listing = ProjectListing::from_folders(project, |uri| {
                    cache
                        .get(uri)
                        .cloned()
                        .unwrap_or(FolderListing::Failed(FolderError::Pending))
                });
                (project.clone(), listing)
            })
            .collect();
        drop(cache);
        if is_finished && let Some(monitor) = self.imp().workspace_monitor.borrow().as_ref() {
            monitor.set_folders(watched_folders(&listing));
        }
        self.paint_listing(Ok(listing));
        if is_finished {
            self.restore_workspace();
        }
    }

    fn paint_listing(&self, listing: Result<Vec<(Project, ProjectListing)>, &'static str>) {
        let has_workspace = !listing.as_ref().is_ok_and(Vec::is_empty);
        let focus = GtkWindowExt::focus(self);
        if let Some(page) = self.imp().workspace_page.borrow_mut().as_mut() {
            page.render(listing, &self.dirty_workspace_keys(), focus.as_ref());
        }
        if has_workspace && self.is_welcome() {
            self.stack().set_visible_child_name(PAGE);
        } else if !has_workspace
            && self.is_workspace_visible()
            && self.open_documents().is_empty()
            && self.imp().link.borrow().is_none()
        {
            self.stack().set_visible_child_name(welcome::PAGE);
        }
        self.refresh_environment_labels();
    }

    pub(super) fn publish_workspace_dirty_state(&self) {
        let dirty = self
            .open_documents()
            .iter()
            .filter_map(|document| {
                let session = document.session.borrow();
                session.is_dirty().then(|| Self::session_key(&session))
            })
            .collect();
        if *self.imp().workspace_dirty_keys.borrow() != dirty {
            self.imp().workspace_dirty_keys.replace(dirty);
            if let Some(app) = self.application() {
                Self::refresh_workspace_modified(&app);
            }
        }
    }

    pub(crate) fn refresh_workspace_modified(app: &impl IsA<gtk::Application>) {
        let windows: Vec<_> = app
            .windows()
            .into_iter()
            .filter_map(|window| window.downcast::<Self>().ok())
            .collect();
        let dirty = windows
            .iter()
            .flat_map(Self::published_dirty_keys)
            .collect();
        for window in windows {
            if let Some(page) = window.imp().workspace_page.borrow().as_ref() {
                page.refresh_modified(&dirty);
            }
        }
    }

    fn dirty_workspace_keys(&self) -> HashSet<SessionKey> {
        self.application()
            .into_iter()
            .flat_map(|app| app.windows())
            .filter_map(|window| window.downcast::<Self>().ok())
            .flat_map(|window| window.published_dirty_keys())
            .collect()
    }

    fn published_dirty_keys(&self) -> HashSet<SessionKey> {
        self.imp().workspace_dirty_keys.borrow().clone()
    }
}

fn watched_folders(projects: &[(Project, ProjectListing)]) -> Vec<String> {
    // A folder whose listing failed may sit on a hung mount, and creating a
    // monitor resolves its path on the main thread.
    let is_listed = |folder: Option<&FolderListing>| folder.is_some_and(|f| f.error().is_none());
    projects
        .iter()
        .flat_map(|(project, listing)| {
            let root = is_listed(Some(listing.root())).then(|| project.uri().to_owned());
            let services = project
                .services()
                .iter()
                .filter(|service| is_listed(listing.service(service.id())))
                .map(|service| service.uri().to_owned());
            root.into_iter().chain(services)
        })
        .take(MAX_WATCHED_FOLDERS)
        .collect()
}

#[cfg(test)]
mod tests {
    use envy::{
        domain::project::{Project, Service},
        services::environment_service::{
            CancelFlag, DirectoryLister, DirectoryListing, EnvironmentService, FolderError,
        },
    };

    use super::{MAX_WATCHED_FOLDERS, watched_folders};

    const MISSING: &str = "file:///work/missing";

    struct FakeLister;

    impl DirectoryLister for FakeLister {
        fn list_children(
            &self,
            folder_uri: &str,
            _limit: usize,
            _cancel: &CancelFlag,
        ) -> Result<DirectoryListing, FolderError> {
            if folder_uri == MISSING {
                Err(FolderError::Missing)
            } else {
                Ok(DirectoryListing::new(Vec::new(), false))
            }
        }
    }

    fn listed(projects: Vec<Project>) -> Vec<String> {
        let discovery = EnvironmentService::new(FakeLister);
        let listings: Vec<_> = projects
            .into_iter()
            .map(|project| {
                let listing = discovery.discover(&project);
                (project, listing)
            })
            .collect();
        watched_folders(&listings)
    }

    #[test]
    fn skips_folders_whose_listing_failed() {
        let watched = listed(vec![
            Project::new("a", "A", "file:///work/a")
                .with_service(Service::new("ok", "Ok", "file:///work/a/ok"))
                .with_service(Service::new("gone", "Gone", MISSING)),
            Project::new("b", "B", MISSING),
        ]);
        assert!(watched == ["file:///work/a", "file:///work/a/ok"]);
    }

    #[test]
    fn caps_the_number_of_watched_folders() {
        let projects = (0..=MAX_WATCHED_FOLDERS)
            .map(|index| Project::new(format!("p{index}"), "P", format!("file:///work/{index}")))
            .collect();
        assert!(listed(projects).len() == MAX_WATCHED_FOLDERS);
    }
}
