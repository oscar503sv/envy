//! Discovery of dotenv files in a registered project without reading them.
//!
//! Only immediate children of the project root and of each registered service
//! folder are inspected. The service never recurses into subdirectories and
//! never opens a file, so names such as `.env` inside `node_modules` or a FIFO
//! cannot leak content or block the listing.
//!
//! A failure in one folder is reported for that folder only; the remaining
//! folders are still listed (D-19.3).

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::domain::{
    dotenv_name::{compare_dotenv_names, is_dotenv_name},
    project::Project,
};

use super::{session_registry::SessionKey, storage::ResourceRef};

/// Upper bound on children inspected per folder before reporting truncation.
pub const MAX_FOLDER_CHILDREN: usize = 10_000;

/// Cooperative cancellation for a directory listing.
///
/// The UI cancels the flag when a newer refresh replaces the previous one or
/// when the window goes away; listers check it between children so a slow
/// mount cannot hold the refresh forever.
#[derive(Clone, Debug, Default)]
pub struct CancelFlag {
    cancelled: Arc<AtomicBool>,
}

impl CancelFlag {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Kind of an immediate child as reported by a directory lister.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Regular,
    Symlink,
    Directory,
    Other,
}

/// One immediate child of a folder. The name and URI are hidden from `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct DirectoryEntry {
    name: String,
    uri: String,
    kind: EntryKind,
    identity: Option<(u64, u64)>,
}

impl DirectoryEntry {
    pub fn new(name: impl Into<String>, uri: impl Into<String>, kind: EntryKind) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            kind,
            identity: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn uri(&self) -> &str {
        &self.uri
    }

    pub fn kind(&self) -> EntryKind {
        self.kind
    }

    pub fn with_identity(mut self, identity: Option<(u64, u64)>) -> Self {
        self.identity = identity;
        self
    }
}

impl fmt::Debug for DirectoryEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DirectoryEntry")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// Children collected from one folder, plus whether enumeration stopped early.
#[derive(Clone, PartialEq, Eq)]
pub struct DirectoryListing {
    entries: Vec<DirectoryEntry>,
    truncated: bool,
}

impl DirectoryListing {
    pub fn new(entries: Vec<DirectoryEntry>, truncated: bool) -> Self {
        Self { entries, truncated }
    }

    pub fn entries(&self) -> &[DirectoryEntry] {
        &self.entries
    }

    pub fn is_truncated(&self) -> bool {
        self.truncated
    }

    pub fn into_entries(self) -> Vec<DirectoryEntry> {
        self.entries
    }
}

impl fmt::Debug for DirectoryListing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DirectoryListing")
            .field("entries", &self.entries.len())
            .field("truncated", &self.truncated)
            .finish()
    }
}

/// Why one folder could not be listed. Values are never carried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FolderError {
    #[error("folder not found")]
    Missing,
    #[error("permission denied")]
    PermissionDenied,
    #[error("path is not a directory")]
    NotADirectory,
    #[error("folder is unavailable")]
    Unavailable,
    #[error("folder listing timed out")]
    TimedOut,
    #[error("listing pending")]
    Pending,
    #[error("listing cancelled")]
    Cancelled,
}

/// Synchronous port for listing the immediate children of a folder URI.
///
/// Implementations must not follow symlinks and must not open children for
/// reading. `limit` stops enumeration once that many entries are collected;
/// `truncated` reports that more children existed. Implementations must return
/// [`FolderError::Cancelled`] as soon as `cancel` is set.
pub trait DirectoryLister: Send + Sync {
    fn list_children(
        &self,
        folder_uri: &str,
        limit: usize,
        cancel: &CancelFlag,
    ) -> Result<DirectoryListing, FolderError>;
}

impl<L: DirectoryLister + ?Sized> DirectoryLister for &L {
    fn list_children(
        &self,
        folder_uri: &str,
        limit: usize,
        cancel: &CancelFlag,
    ) -> Result<DirectoryListing, FolderError> {
        (*self).list_children(folder_uri, limit, cancel)
    }
}

/// One dotenv entry found in a folder. The name and URI are hidden from `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct DiscoveredFile {
    name: String,
    resource: ResourceRef,
    identity: Option<(u64, u64)>,
    is_symlink: bool,
}

impl DiscoveredFile {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn uri(&self) -> &str {
        self.resource.uri()
    }

    pub fn session_key(&self) -> SessionKey {
        SessionKey::new(&self.resource, self.identity)
    }

    /// Symlinks are shown with a notice and are never edited automatically.
    pub fn is_symlink(&self) -> bool {
        self.is_symlink
    }
}

impl fmt::Debug for DiscoveredFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DiscoveredFile")
            .field("is_symlink", &self.is_symlink)
            .finish_non_exhaustive()
    }
}

/// Sorted dotenv entries, or the status that prevented listing a folder.
#[derive(Clone, PartialEq, Eq)]
pub enum FolderListing {
    Listed {
        entries: Vec<DiscoveredFile>,
        truncated: bool,
    },
    Failed(FolderError),
}

impl FolderListing {
    pub fn entries(&self) -> &[DiscoveredFile] {
        match self {
            Self::Listed { entries, .. } => entries,
            Self::Failed(_) => &[],
        }
    }

    pub fn is_truncated(&self) -> bool {
        matches!(
            self,
            Self::Listed {
                truncated: true,
                ..
            }
        )
    }

    pub fn error(&self) -> Option<FolderError> {
        match self {
            Self::Listed { .. } => None,
            Self::Failed(error) => Some(*error),
        }
    }

    /// A cancelled listing is not an error to show: the caller replaced it.
    pub fn is_cancelled(&self) -> bool {
        matches!(self, Self::Failed(FolderError::Cancelled))
    }
}

impl fmt::Debug for FolderListing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Listed { entries, truncated } => formatter
                .debug_struct("FolderListing::Listed")
                .field("entries", &entries.len())
                .field("truncated", truncated)
                .finish(),
            Self::Failed(error) => formatter
                .debug_struct("FolderListing::Failed")
                .field("error", error)
                .finish(),
        }
    }
}

/// Discovery result for one registered service folder.
#[derive(Clone, PartialEq, Eq)]
pub struct ServiceListing {
    service_id: String,
    folder: FolderListing,
}

impl ServiceListing {
    pub fn service_id(&self) -> &str {
        &self.service_id
    }

    pub fn folder(&self) -> &FolderListing {
        &self.folder
    }
}

impl fmt::Debug for ServiceListing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ServiceListing")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

/// Root folder plus one entry per registered service, keyed by service id.
#[derive(Clone, PartialEq, Eq)]
pub struct ProjectListing {
    root: FolderListing,
    services: Vec<ServiceListing>,
}

impl ProjectListing {
    pub fn from_folders(project: &Project, mut folder: impl FnMut(&str) -> FolderListing) -> Self {
        Self {
            root: folder(project.uri()),
            services: project
                .services()
                .iter()
                .map(|service| ServiceListing {
                    service_id: service.id().to_owned(),
                    folder: folder(service.uri()),
                })
                .collect(),
        }
    }

    pub fn root(&self) -> &FolderListing {
        &self.root
    }

    pub fn services(&self) -> &[ServiceListing] {
        &self.services
    }

    pub fn service(&self, service_id: &str) -> Option<&FolderListing> {
        self.services
            .iter()
            .find(|listing| listing.service_id == service_id)
            .map(ServiceListing::folder)
    }
}

impl fmt::Debug for ProjectListing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProjectListing")
            .field("root", &self.root)
            .field("services", &self.services.len())
            .finish()
    }
}

/// Lists the dotenv files of a project through a [`DirectoryLister`].
pub struct EnvironmentService<L> {
    lister: L,
}

impl<L: DirectoryLister> EnvironmentService<L> {
    pub fn new(lister: L) -> Self {
        Self { lister }
    }

    /// Lists the project root and every service folder independently.
    pub fn discover(&self, project: &Project) -> ProjectListing {
        self.discover_with_cancel(project, &CancelFlag::new())
    }

    /// Lists every folder of a project, stopping early if `cancel` is set.
    ///
    /// Folders skipped because of cancellation are reported as
    /// [`FolderError::Cancelled`] instead of being enumerated.
    pub fn discover_with_cancel(&self, project: &Project, cancel: &CancelFlag) -> ProjectListing {
        ProjectListing::from_folders(project, |uri| self.discover_folder(uri, cancel))
    }

    /// Re-lists only the project root, for a directory monitor event.
    pub fn discover_root(&self, project: &Project, cancel: &CancelFlag) -> FolderListing {
        self.discover_folder(project.uri(), cancel)
    }

    /// Re-lists only one registered service folder, for a monitor event.
    pub fn discover_service(
        &self,
        project: &Project,
        service_id: &str,
        cancel: &CancelFlag,
    ) -> Option<FolderListing> {
        project
            .services()
            .iter()
            .find(|service| service.id() == service_id)
            .map(|service| self.discover_folder(service.uri(), cancel))
    }

    /// Re-lists one folder URI already known to belong to the project.
    pub fn discover_folder(&self, folder_uri: &str, cancel: &CancelFlag) -> FolderListing {
        if cancel.is_cancelled() {
            return FolderListing::Failed(FolderError::Cancelled);
        }
        let listing = match self
            .lister
            .list_children(folder_uri, MAX_FOLDER_CHILDREN, cancel)
        {
            Ok(listing) => listing,
            Err(error) => return FolderListing::Failed(error),
        };

        let mut truncated = listing.is_truncated();
        let mut entries = Vec::new();
        for entry in listing.into_entries() {
            if cancel.is_cancelled() {
                return FolderListing::Failed(FolderError::Cancelled);
            }
            if !matches!(entry.kind(), EntryKind::Regular | EntryKind::Symlink)
                || !is_dotenv_name(entry.name())
            {
                continue;
            }
            if entries.len() >= MAX_FOLDER_CHILDREN {
                truncated = true;
                break;
            }
            entries.push(DiscoveredFile {
                name: entry.name,
                resource: ResourceRef::from_uri(entry.uri),
                identity: entry.identity,
                is_symlink: entry.kind == EntryKind::Symlink,
            });
        }
        entries.sort_by(|left, right| compare_dotenv_names(left.name(), right.name()));
        FolderListing::Listed { entries, truncated }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex},
    };

    use super::{
        CancelFlag, DirectoryEntry, DirectoryLister, DirectoryListing, EntryKind,
        EnvironmentService, FolderError, FolderListing, MAX_FOLDER_CHILDREN,
    };
    use crate::domain::project::{Project, Service};

    #[derive(Default)]
    struct FakeState {
        folders: HashMap<String, Result<DirectoryListing, FolderError>>,
        requests: Vec<(String, usize)>,
    }

    #[derive(Clone, Default)]
    struct FakeLister {
        state: Arc<Mutex<FakeState>>,
    }

    impl FakeLister {
        fn new(
            folders: impl IntoIterator<Item = (&'static str, Result<DirectoryListing, FolderError>)>,
        ) -> Self {
            let state = FakeState {
                folders: folders
                    .into_iter()
                    .map(|(uri, listing)| (uri.to_owned(), listing))
                    .collect(),
                requests: Vec::new(),
            };
            Self {
                state: Arc::new(Mutex::new(state)),
            }
        }

        fn requests(&self) -> Vec<(String, usize)> {
            self.state.lock().unwrap().requests.clone()
        }
    }

    impl DirectoryLister for FakeLister {
        fn list_children(
            &self,
            folder_uri: &str,
            limit: usize,
            _cancel: &CancelFlag,
        ) -> Result<DirectoryListing, FolderError> {
            let mut state = self.state.lock().unwrap();
            state.requests.push((folder_uri.to_owned(), limit));
            match state.folders.get(folder_uri) {
                Some(Ok(listing)) => {
                    let entries: Vec<_> = listing.entries().iter().take(limit).cloned().collect();
                    let truncated = listing.is_truncated() || listing.entries().len() > limit;
                    Ok(DirectoryListing::new(entries, truncated))
                }
                Some(Err(error)) => Err(*error),
                None => Err(FolderError::Missing),
            }
        }
    }

    fn entry(name: &str, kind: EntryKind) -> DirectoryEntry {
        DirectoryEntry::new(name, format!("file:///folder/{name}"), kind)
    }

    fn project(services: &[(&'static str, &'static str)]) -> Project {
        let mut project = Project::new("project", "Project", "file:///project");
        for (id, uri) in services {
            project = project.with_service(Service::new(*id, *id, *uri));
        }
        project
    }

    #[test]
    fn keeps_only_matching_regular_files_and_symlinks() {
        let root = "file:///project";
        let listing = DirectoryListing::new(
            vec![
                entry("notes.txt", EntryKind::Regular),
                entry(".env.local", EntryKind::Regular),
                entry(".env", EntryKind::Regular),
                entry(".env.10", EntryKind::Regular),
                entry(".env.2", EntryKind::Regular),
                entry(".envrc", EntryKind::Regular),
                entry(".env.example.txt", EntryKind::Regular),
                entry(".env.d", EntryKind::Directory),
                entry(".env.pipe", EntryKind::Other),
                entry(".env.link", EntryKind::Symlink),
                entry("service.env", EntryKind::Regular),
            ],
            false,
        );
        let fake = FakeLister::new([(root, Ok(listing))]);

        let listing = EnvironmentService::new(fake).discover(&project(&[]));
        let names: Vec<_> = listing
            .root()
            .entries()
            .iter()
            .map(|file| file.name())
            .collect();
        assert!(
            names
                == [
                    ".env",
                    ".env.2",
                    ".env.10",
                    ".env.link",
                    ".env.local",
                    "service.env",
                ]
        );
        let symlink = listing
            .root()
            .entries()
            .iter()
            .find(|file| file.name() == ".env.link");
        assert!(symlink.is_some_and(|file| file.is_symlink()));
        assert!(
            listing
                .root()
                .entries()
                .iter()
                .filter(|file| file.name() != ".env.link")
                .all(|file| !file.is_symlink())
        );
    }

    #[test]
    fn folder_errors_do_not_affect_other_folders() {
        let root = "file:///project";
        let fake = FakeLister::new([
            (
                root,
                Ok(DirectoryListing::new(
                    vec![entry(".env", EntryKind::Regular)],
                    false,
                )),
            ),
            ("file:///missing", Err(FolderError::Missing)),
            ("file:///denied", Err(FolderError::PermissionDenied)),
            ("file:///file", Err(FolderError::NotADirectory)),
            ("file:///other", Err(FolderError::Unavailable)),
        ]);
        let project = project(&[
            ("missing", "file:///missing"),
            ("denied", "file:///denied"),
            ("file", "file:///file"),
            ("other", "file:///other"),
        ]);

        let listing = EnvironmentService::new(fake).discover(&project);
        assert!(listing.root().error().is_none());
        assert!(listing.root().entries().len() == 1);
        assert!(
            listing.service("missing").and_then(FolderListing::error) == Some(FolderError::Missing)
        );
        assert!(
            listing.service("denied").and_then(FolderListing::error)
                == Some(FolderError::PermissionDenied)
        );
        assert!(
            listing.service("file").and_then(FolderListing::error)
                == Some(FolderError::NotADirectory)
        );
        assert!(
            listing.service("other").and_then(FolderListing::error)
                == Some(FolderError::Unavailable)
        );
    }

    #[test]
    fn propagates_truncation_and_passes_the_child_limit() {
        let root = "file:///project";
        let listing = DirectoryListing::new(vec![entry(".env.1", EntryKind::Regular)], true);
        let fake = FakeLister::new([(root, Ok(listing))]);

        let service = EnvironmentService::new(fake.clone());
        let listing = service.discover(&project(&[]));
        assert!(listing.root().is_truncated());
        assert!(listing.root().entries().len() == 1);
        assert!(fake.requests() == [(root.to_owned(), MAX_FOLDER_CHILDREN)]);
    }

    #[test]
    fn requests_each_registered_folder_exactly_once() {
        let root = "file:///project";
        let service_uri = "file:///project/backend";
        let fake = FakeLister::new([
            (
                root,
                Ok(DirectoryListing::new(
                    vec![
                        entry(".env", EntryKind::Regular),
                        entry("sub", EntryKind::Directory),
                    ],
                    false,
                )),
            ),
            (
                service_uri,
                Ok(DirectoryListing::new(
                    vec![entry(".env.backend", EntryKind::Regular)],
                    false,
                )),
            ),
        ]);
        let project = project(&[("backend", service_uri)]);

        let service = EnvironmentService::new(fake.clone());
        let listing = service.discover(&project);
        assert!(
            fake.requests()
                == [
                    (root.to_owned(), MAX_FOLDER_CHILDREN),
                    (service_uri.to_owned(), MAX_FOLDER_CHILDREN),
                ]
        );
        assert!(listing.root().entries().len() == 1);
        assert!(
            listing
                .service("backend")
                .is_some_and(|folder| folder.entries().len() == 1)
        );
    }

    #[test]
    fn cancel_flag_is_shared_between_clones() {
        let flag = CancelFlag::new();
        let clone = flag.clone();
        assert!(!clone.is_cancelled());
        flag.cancel();
        assert!(clone.is_cancelled());
    }

    #[test]
    fn single_folder_discovery_lists_only_the_requested_folder() {
        let root = "file:///project";
        let backend = "file:///project/backend";
        let fake = FakeLister::new([
            (
                root,
                Ok(DirectoryListing::new(
                    vec![entry(".env", EntryKind::Regular)],
                    false,
                )),
            ),
            (
                backend,
                Ok(DirectoryListing::new(
                    vec![entry(".env.backend", EntryKind::Regular)],
                    false,
                )),
            ),
        ]);
        let project = project(&[("backend", backend)]);
        let service = EnvironmentService::new(fake.clone());
        let cancel = CancelFlag::new();

        let listing = service.discover_root(&project, &cancel);
        assert!(listing.entries().len() == 1);
        assert!(fake.requests() == [(root.to_owned(), MAX_FOLDER_CHILDREN)]);

        let listing = service.discover_service(&project, "backend", &cancel);
        assert!(listing.is_some_and(|folder| folder.entries().len() == 1));
        assert!(
            fake.requests()
                == [
                    (root.to_owned(), MAX_FOLDER_CHILDREN),
                    (backend.to_owned(), MAX_FOLDER_CHILDREN),
                ]
        );

        assert!(
            service
                .discover_service(&project, "missing", &cancel)
                .is_none()
        );
    }

    #[test]
    fn cancelled_discovery_does_not_call_the_lister() {
        let fake = FakeLister::new([(
            "file:///project",
            Ok(DirectoryListing::new(
                vec![entry(".env", EntryKind::Regular)],
                false,
            )),
        )]);
        let cancel = CancelFlag::new();
        cancel.cancel();

        let listing =
            EnvironmentService::new(fake.clone()).discover_folder("file:///project", &cancel);
        assert!(listing.is_cancelled());
        assert!(fake.requests().is_empty());
    }

    #[test]
    fn cancellation_during_a_listing_discards_the_partial_result() {
        struct CancellingLister {
            cancel: CancelFlag,
        }

        impl DirectoryLister for CancellingLister {
            fn list_children(
                &self,
                _folder_uri: &str,
                _limit: usize,
                _cancel: &CancelFlag,
            ) -> Result<DirectoryListing, FolderError> {
                self.cancel.cancel();
                Ok(DirectoryListing::new(
                    vec![entry(".env", EntryKind::Regular)],
                    false,
                ))
            }
        }

        let cancel = CancelFlag::new();
        let service = EnvironmentService::new(CancellingLister {
            cancel: cancel.clone(),
        });
        let listing = service.discover_folder("file:///project", &cancel);
        assert!(listing.is_cancelled());
        assert!(listing.entries().is_empty());
    }
}
