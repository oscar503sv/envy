//! Catalog operations shared by all Workspace windows.

use std::{
    fmt,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use crate::domain::{
    display_name::is_spoofing_char,
    environment::EnvironmentLabel,
    project::{Catalog, Project, Service, is_absolute_uri},
};

use super::project_store::{ProjectStore, ProjectStoreError};

const MAX_NAME_LENGTH: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvalidName {
    #[error("name is empty")]
    Empty,
    #[error("name contains a control or invisible formatting character")]
    ControlCharacter,
    #[error("name is too long")]
    TooLong,
}

#[derive(thiserror::Error)]
pub enum ProjectServiceError {
    #[error("catalog entry not found")]
    NotFound,
    #[error("folder already registered")]
    AlreadyRegistered,
    #[error(transparent)]
    InvalidName(#[from] InvalidName),
    #[error("invalid folder reference")]
    InvalidFolder,
    #[error(transparent)]
    Store(#[from] ProjectStoreError),
}

impl fmt::Debug for ProjectServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyRegistered => f.write_str("AlreadyRegistered"),
            Self::NotFound => f.write_str("NotFound"),
            Self::InvalidFolder => f.write_str("InvalidFolder"),
            Self::InvalidName(error) => f.debug_tuple("InvalidName").field(error).finish(),
            Self::Store(error) => f.debug_tuple("Store").field(error).finish(),
        }
    }
}

pub struct ProjectService {
    store: Arc<dyn ProjectStore>,
    catalog: Mutex<Option<Result<Catalog, ProjectStoreError>>>,
}

impl fmt::Debug for ProjectService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProjectService").finish_non_exhaustive()
    }
}

impl ProjectService {
    pub fn new(store: Arc<dyn ProjectStore>) -> Self {
        Self {
            store,
            catalog: Mutex::new(None),
        }
    }

    pub fn load(&self) -> Result<(), ProjectServiceError> {
        self.with_catalog(|_| Ok(()))
    }

    pub fn projects(&self) -> Result<Vec<Project>, ProjectServiceError> {
        self.with_catalog(|catalog| Ok(catalog.projects().to_vec()))
    }

    pub fn add_project(&self, folder_uri: &str) -> Result<Project, ProjectServiceError> {
        let uri = canonical_uri(folder_uri)?;
        self.mutate(|catalog| {
            if catalog
                .projects()
                .iter()
                .any(|p| same_folder(p.uri(), &uri))
            {
                return Err(ProjectServiceError::AlreadyRegistered);
            }
            let project = Project::new(
                next_id(catalog, "project"),
                folder_name(&uri, "Project"),
                uri,
            );
            catalog.projects_mut().push(project.clone());
            Ok(project)
        })
    }

    pub fn rename_project(&self, id: &str, name: &str) -> Result<(), ProjectServiceError> {
        let name = validate_name(name)?;
        self.mutate(|catalog| {
            project_mut(catalog, id)?.set_name(name.to_owned());
            Ok(())
        })
    }

    pub fn remove_project(&self, id: &str) -> Result<(), ProjectServiceError> {
        self.mutate(|catalog| remove_entry(catalog.projects_mut(), |project| project.id() == id))
    }

    pub fn add_service(
        &self,
        project_id: &str,
        folder_uri: &str,
    ) -> Result<Service, ProjectServiceError> {
        let uri = canonical_uri(folder_uri)?;
        self.mutate(|catalog| {
            let id = next_id(catalog, "service");
            let project = project_mut(catalog, project_id)?;
            if same_folder(project.uri(), &uri)
                || project
                    .services()
                    .iter()
                    .any(|s| same_folder(s.uri(), &uri))
            {
                return Err(ProjectServiceError::AlreadyRegistered);
            }
            let service = Service::new(id, folder_name(&uri, "Service"), uri);
            project.services_mut().push(service.clone());
            Ok(service)
        })
    }

    pub fn rename_service(
        &self,
        project_id: &str,
        service_id: &str,
        name: &str,
    ) -> Result<(), ProjectServiceError> {
        let name = validate_name(name)?;
        self.mutate(|catalog| {
            let service = project_mut(catalog, project_id)?
                .services_mut()
                .iter_mut()
                .find(|service| service.id() == service_id)
                .ok_or(ProjectServiceError::NotFound)?;
            service.set_name(name.to_owned());
            Ok(())
        })
    }

    pub fn remove_service(
        &self,
        project_id: &str,
        service_id: &str,
    ) -> Result<(), ProjectServiceError> {
        self.mutate(|catalog| {
            remove_entry(
                project_mut(catalog, project_id)?.services_mut(),
                |service| service.id() == service_id,
            )
        })
    }

    pub fn is_read_only(&self) -> bool {
        self.store.is_read_only()
    }

    pub fn set_environment_label(
        &self,
        project_id: &str,
        file_uri: &str,
        label: Option<EnvironmentLabel>,
    ) -> Result<(), ProjectServiceError> {
        if self.is_read_only() {
            return Err(ProjectStoreError::ReadOnly.into());
        }
        let (folder, name) = file_uri
            .rsplit_once('/')
            .filter(|(_, name)| !name.is_empty() && is_absolute_uri(file_uri))
            .ok_or(ProjectServiceError::InvalidFolder)?;
        if matches!(name, "." | "..") {
            return Err(ProjectServiceError::InvalidFolder);
        }
        let folder = canonical_uri(folder)?;
        // Listings always report canonical URIs, so a label stored under
        // another spelling would never match a row.
        let file_uri = format!("{folder}/{name}");
        self.mutate(|catalog| {
            let project = project_mut(catalog, project_id)?;
            if !same_folder(project.uri(), &folder)
                && !project
                    .services()
                    .iter()
                    .any(|service| same_folder(service.uri(), &folder))
            {
                return Err(ProjectServiceError::NotFound);
            }
            project.set_environment_label(&file_uri, label);
            Ok(())
        })
    }

    fn with_catalog<T>(
        &self,
        operation: impl FnOnce(&mut Catalog) -> Result<T, ProjectServiceError>,
    ) -> Result<T, ProjectServiceError> {
        let mut state = self
            .catalog
            .lock()
            .map_err(|_| ProjectStoreError::ReadOnly)?;
        let catalog = state
            .get_or_insert_with(|| self.store.load().map(|loaded| loaded.into_catalog()))
            .as_mut()
            .map_err(|error| error.clone())?;
        operation(catalog)
    }

    fn mutate<T>(
        &self,
        operation: impl FnOnce(&mut Catalog) -> Result<T, ProjectServiceError>,
    ) -> Result<T, ProjectServiceError> {
        self.with_catalog(|catalog| {
            // Start from the file on disk so edits made outside this session
            // (by hand or by another instance) are not silently discarded.
            let mut candidate = self.store.load()?.into_catalog();
            let result = operation(&mut candidate)?;
            self.store.save(&candidate)?;
            *catalog = candidate;
            Ok(result)
        })
    }
}

pub fn validate_name(name: &str) -> Result<&str, InvalidName> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(InvalidName::Empty);
    }
    if trimmed.chars().any(is_spoofing_char) {
        return Err(InvalidName::ControlCharacter);
    }
    if trimmed.chars().count() > MAX_NAME_LENGTH {
        return Err(InvalidName::TooLong);
    }
    Ok(trimmed)
}

fn canonical_uri(uri: &str) -> Result<String, ProjectServiceError> {
    if !is_absolute_uri(uri) {
        return Err(ProjectServiceError::InvalidFolder);
    }
    let (_, path) = uri
        .split_once("://")
        .and_then(|(_, remainder)| remainder.split_once('/'))
        .ok_or(ProjectServiceError::InvalidFolder)?;
    let path = path.trim_end_matches('/');
    if path.is_empty() {
        return Err(ProjectServiceError::InvalidFolder);
    }
    Ok(format!("file:///{path}"))
}

fn same_folder(existing: &str, canonical: &str) -> bool {
    canonical_uri(existing).is_ok_and(|uri| uri == canonical)
}

fn folder_name(uri: &str, fallback: &str) -> String {
    let segment = uri.rsplit('/').next().unwrap_or_default();
    let mut bytes = segment.bytes();
    let mut decoded = Vec::with_capacity(segment.len());
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut escaped = bytes.clone();
            if let (Some(high), Some(low)) = (escaped.next(), escaped.next())
                && let (Some(high), Some(low)) =
                    ((high as char).to_digit(16), (low as char).to_digit(16))
            {
                decoded.push((high * 16 + low) as u8);
                bytes = escaped;
                continue;
            }
        }
        decoded.push(byte);
    }
    let decoded = String::from_utf8_lossy(&decoded);
    let name: String = decoded
        .chars()
        .map(|ch| if is_spoofing_char(ch) { '�' } else { ch })
        .take(MAX_NAME_LENGTH)
        .collect();
    let name = name.trim();
    if name.is_empty() { fallback } else { name }.to_owned()
}

fn next_id(catalog: &Catalog, prefix: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    loop {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let id = format!("{prefix}-{number}");
        if !catalog.projects().iter().any(|project| {
            project.id() == id || project.services().iter().any(|service| service.id() == id)
        }) {
            return id;
        }
    }
}

fn project_mut<'a>(
    catalog: &'a mut Catalog,
    id: &str,
) -> Result<&'a mut Project, ProjectServiceError> {
    catalog
        .projects_mut()
        .iter_mut()
        .find(|project| project.id() == id)
        .ok_or(ProjectServiceError::NotFound)
}

fn remove_entry<T>(
    entries: &mut Vec<T>,
    matches: impl FnMut(&T) -> bool,
) -> Result<(), ProjectServiceError> {
    let index = entries
        .iter()
        .position(matches)
        .ok_or(ProjectServiceError::NotFound)?;
    entries.remove(index);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        io::ErrorKind,
        sync::atomic::{AtomicBool, AtomicUsize},
    };

    use super::*;
    use crate::{domain::project::ValidatedCatalog, test_support::SENTINEL};

    #[derive(Default)]
    struct MemoryStore {
        catalog: Mutex<Catalog>,
        loads: AtomicUsize,
        fail_load: AtomicBool,
        fail_save: AtomicBool,
    }

    impl ProjectStore for MemoryStore {
        fn load(&self) -> Result<ValidatedCatalog, ProjectStoreError> {
            self.loads.fetch_add(1, Ordering::Relaxed);
            if self.fail_load.load(Ordering::Relaxed) {
                return Err(ProjectStoreError::Read(ErrorKind::InvalidData));
            }
            self.catalog
                .lock()
                .expect("fake catalog lock")
                .clone()
                .validate()
                .map_err(Into::into)
        }

        fn save(&self, catalog: &Catalog) -> Result<(), ProjectStoreError> {
            if self.fail_save.load(Ordering::Relaxed) {
                return Err(ProjectStoreError::Write(ErrorKind::PermissionDenied));
            }
            *self.catalog.lock().expect("fake catalog lock") = catalog.clone();
            Ok(())
        }
    }

    #[test]
    fn loads_lazily_and_remembers_load_failure() {
        let store = Arc::new(MemoryStore::default());
        let service = ProjectService::new(store.clone());
        assert!(store.loads.load(Ordering::Relaxed) == 0);
        store.fail_load.store(true, Ordering::Relaxed);
        assert!(matches!(
            service.load(),
            Err(ProjectServiceError::Store(ProjectStoreError::Read(_)))
        ));
        store.fail_load.store(false, Ordering::Relaxed);
        assert!(service.add_project("file:///a").is_err());
        assert!(store.loads.load(Ordering::Relaxed) == 1);
    }

    #[test]
    fn canonicalizes_folders_and_rejects_duplicates() {
        let service = ProjectService::new(Arc::new(MemoryStore::default()));
        let project = service
            .add_project("FILE://localhost/a///")
            .expect("add project");
        assert!(project.uri() == "file:///a");
        for uri in ["file:///a", "file:///a/", "FILE:///a", "file://localhost/a"] {
            assert!(matches!(
                service.add_project(uri),
                Err(ProjectServiceError::AlreadyRegistered)
            ));
        }
        for uri in [
            "file:///",
            "file://///",
            "file://remote/a",
            "sftp:///a",
            "relative",
        ] {
            assert!(matches!(
                service.add_project(uri),
                Err(ProjectServiceError::InvalidFolder)
            ));
        }
        assert!(service.projects().expect("catalog").len() == 1);
    }

    #[test]
    fn checks_legacy_uris_and_redacts_loaded_identifiers() {
        let uri = format!("FILE://localhost/{SENTINEL}/");
        let store = MemoryStore {
            catalog: Mutex::new(Catalog::with_projects(vec![Project::new(
                SENTINEL, SENTINEL, uri,
            )])),
            ..MemoryStore::default()
        };
        let service = ProjectService::new(Arc::new(store));
        let error = service
            .add_project(&format!("file:///{SENTINEL}"))
            .expect_err("duplicate");
        assert!(matches!(&error, ProjectServiceError::AlreadyRegistered));
        let projects = service.projects().expect("catalog");
        let diagnostic = format!("{error:?} {error} {service:?} {projects:?}");
        assert!(!diagnostic.contains(SENTINEL));
    }

    #[test]
    fn keeps_catalog_edits_made_outside_the_session() {
        let store = Arc::new(MemoryStore::default());
        let service = ProjectService::new(store.clone());
        let first = service.add_project("file:///work/first").expect("first");
        let external = Project::new("external-project", "External", "file:///work/external");
        store
            .catalog
            .lock()
            .expect("fake catalog lock")
            .projects_mut()
            .push(external);

        assert!(service.rename_project(first.id(), "Renamed").is_ok());
        let projects = service.projects().expect("catalog");
        assert!(projects.len() == 2);
        assert!(projects.iter().any(|p| p.id() == "external-project"));
        assert!(projects.iter().any(|p| p.name() == "Renamed"));
    }

    #[test]
    fn rejects_bidi_and_invisible_characters_in_names() {
        for name in [
            "a\u{202E}b",
            "a\u{2066}b",
            "a\u{200B}b",
            "a\u{2028}b",
            "\u{FEFF}a",
        ] {
            assert!(matches!(
                validate_name(name),
                Err(InvalidName::ControlCharacter)
            ));
        }
        assert!(validate_name("a\u{200D}b").is_ok());

        let service = ProjectService::new(Arc::new(MemoryStore::default()));
        let project = service
            .add_project("file:///a/x%E2%80%AEy")
            .expect("add project");
        assert!(project.name() == "x\u{FFFD}y");
    }

    #[test]
    fn derives_names_from_percent_encoded_folders() {
        let service = ProjectService::new(Arc::new(MemoryStore::default()));
        for (uri, name) in [
            ("file:///a/my%20api/", "my api"),
            ("file:///a/invalid%ff", "invalid�"),
            ("file:///a/a+b", "a+b"),
            ("file:///a/%20", "Project"),
        ] {
            let project = service.add_project(uri).expect("add project");
            assert!(project.name() == name);
        }
    }

    #[test]
    fn validates_renames_and_trims_unicode_names() {
        let service = ProjectService::new(Arc::new(MemoryStore::default()));
        let project = service.add_project("file:///a").expect("add project");
        let long = "é".repeat(121);
        for (name, expected) in [
            ("   ", InvalidName::Empty),
            ("before\nafter", InvalidName::ControlCharacter),
            (long.as_str(), InvalidName::TooLong),
        ] {
            assert!(
                matches!(service.rename_project(project.id(), name), Err(ProjectServiceError::InvalidName(error)) if error == expected)
            );
        }
        let limit = "é".repeat(120);
        assert!(
            service
                .rename_project(project.id(), &format!("  {limit} "))
                .is_ok()
        );
        let projects = service.projects().expect("catalog");
        assert!(
            projects
                .first()
                .is_some_and(|project| project.name() == limit)
        );
    }

    #[test]
    fn manages_services_per_project() {
        let service = ProjectService::new(Arc::new(MemoryStore::default()));
        let first = service.add_project("file:///first").expect("add project");
        let second = service.add_project("file:///second").expect("add project");
        let api_uri = "file:///first/my%20api";
        let api = service
            .add_service(first.id(), api_uri)
            .expect("add service");
        let other = service
            .add_service(second.id(), api_uri)
            .expect("add service");
        assert!(api.id().starts_with("service-") && api.id() != other.id());
        assert!(api.name() == "my api");
        for uri in ["file://localhost/first/", "FILE:///first/my%20api/"] {
            assert!(matches!(
                service.add_service(first.id(), uri),
                Err(ProjectServiceError::AlreadyRegistered)
            ));
        }
        assert!(
            service
                .rename_service(first.id(), api.id(), SENTINEL)
                .is_ok()
        );
        let projects = service.projects().expect("catalog");
        let renamed = projects
            .first()
            .and_then(|project| project.services().first())
            .expect("renamed service");
        assert!(renamed.name() == SENTINEL);
        assert!(!format!("{renamed:?}").contains(SENTINEL));
        assert!(service.remove_service(first.id(), api.id()).is_ok());
        let projects = service.projects().expect("catalog");
        assert!(
            projects
                .first()
                .is_some_and(|project| project.services().is_empty())
        );
        assert!(
            projects
                .last()
                .is_some_and(|project| project.services().len() == 1)
        );
    }

    #[test]
    fn reports_missing_projects_and_services() {
        let service = ProjectService::new(Arc::new(MemoryStore::default()));
        let project = service.add_project("file:///a").expect("add project");
        for result in [
            service.rename_project("missing", SENTINEL),
            service.remove_project("missing"),
            service.add_service("missing", "file:///a/b").map(|_| ()),
            service.rename_service("missing", "missing", SENTINEL),
            service.remove_service("missing", "missing"),
            service.rename_service(project.id(), "missing", SENTINEL),
            service.remove_service(project.id(), "missing"),
        ] {
            assert!(matches!(result, Err(ProjectServiceError::NotFound)));
        }
    }

    #[test]
    fn save_failure_preserves_previous_snapshot_for_each_mutation() {
        let store = Arc::new(MemoryStore::default());
        let service = ProjectService::new(store.clone());
        let project = service.add_project("file:///a").expect("add project");
        let child = service
            .add_service(project.id(), "file:///a/b")
            .expect("add service");
        let before = service.projects().expect("catalog");
        store.fail_save.store(true, Ordering::Relaxed);
        for result in [
            service.add_project("file:///new").map(|_| ()),
            service.rename_project(project.id(), SENTINEL),
            service.remove_project(project.id()),
            service
                .add_service(project.id(), "file:///a/new")
                .map(|_| ()),
            service.rename_service(project.id(), child.id(), SENTINEL),
            service.remove_service(project.id(), child.id()),
        ] {
            assert!(matches!(
                result,
                Err(ProjectServiceError::Store(ProjectStoreError::Write(
                    ErrorKind::PermissionDenied
                )))
            ));
        }
        assert!(service.projects().expect("catalog") == before);
        assert!(
            store
                .load()
                .expect("load persisted catalog")
                .catalog()
                .projects()
                == before
        );
        store.fail_save.store(false, Ordering::Relaxed);
        assert!(service.remove_project(project.id()).is_ok());
        assert!(service.projects().expect("catalog").is_empty());
    }
}
