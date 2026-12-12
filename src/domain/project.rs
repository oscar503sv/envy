//! Project catalog for the Workspace.
//!
//! The catalog stores references and presentation data only. There is no field
//! for a variable value, and unknown keys such as `value` or `contents` are
//! rejected at load time, so reading a dotenv file can never feed the catalog.

use std::{collections::BTreeSet, fmt};

use serde::{Deserialize, Serialize};

/// On-disk schema understood by this version. A different value makes the
/// catalog unreadable and, in the store, non-overwritable.
pub const SCHEMA_VERSION: u32 = 1;

/// Whole catalog persisted at `$XDG_CONFIG_HOME/envy/projects.toml`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    schema_version: u32,
    #[serde(default)]
    projects: Vec<Project>,
}

impl Catalog {
    pub fn new() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            projects: Vec::new(),
        }
    }

    pub fn with_projects(projects: Vec<Project>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            projects,
        }
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    pub(crate) fn projects_mut(&mut self) -> &mut Vec<Project> {
        &mut self.projects
    }

    /// Parses, validates and deduplicates a catalog read from disk.
    ///
    /// The returned count lets the caller report dropped duplicates without
    /// exposing their names or URIs.
    pub fn from_toml(text: &str) -> Result<ValidatedCatalog, CatalogError> {
        #[derive(Deserialize)]
        struct SchemaProbe {
            schema_version: u32,
        }

        // Read the version before the full parse so a future schema with new
        // fields is reported as unsupported instead of malformed.
        let probe: SchemaProbe = toml::from_str(text).map_err(|_| CatalogError::MalformedToml)?;
        if probe.schema_version != SCHEMA_VERSION {
            return Err(CatalogError::UnsupportedSchemaVersion {
                found: probe.schema_version,
            });
        }
        let catalog: Catalog = toml::from_str(text).map_err(|_| CatalogError::MalformedToml)?;
        catalog.validate()
    }

    /// Serializes a validated copy of the catalog.
    pub fn to_toml(&self) -> Result<String, CatalogError> {
        let validated = self.clone().validate()?;
        toml::to_string(&validated.catalog).map_err(|_| CatalogError::SerializationFailed)
    }

    /// Checks required fields, URI references and duplicates.
    ///
    /// Duplicate URIs keep the first entry and contribute to the load report.
    /// IDs must uniquely identify a project or a service within its project.
    pub fn validate(self) -> Result<ValidatedCatalog, CatalogError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(CatalogError::UnsupportedSchemaVersion {
                found: self.schema_version,
            });
        }

        let mut dropped_duplicates = 0;
        let mut seen_projects = BTreeSet::new();
        let mut project_ids = BTreeSet::new();
        let mut projects = Vec::with_capacity(self.projects.len());

        for (project_index, mut project) in self.projects.into_iter().enumerate() {
            validate_id(
                &project.id,
                &mut project_ids,
                project_index,
                ItemRef::Project,
            )?;
            if project.name.trim().is_empty() {
                return Err(CatalogError::EmptyName {
                    project_index,
                    item: ItemRef::Project,
                });
            }
            if !is_absolute_uri(&project.uri) {
                return Err(CatalogError::InvalidUri {
                    project_index,
                    field: UriField::ProjectFolder,
                });
            }
            if project
                .last_view
                .as_deref()
                .is_some_and(|uri| !is_absolute_uri(uri))
            {
                return Err(CatalogError::InvalidUri {
                    project_index,
                    field: UriField::LastView,
                });
            }

            let services = std::mem::take(&mut project.services);
            let mut seen_services = BTreeSet::new();
            let mut service_ids = BTreeSet::new();
            let mut kept_services = Vec::with_capacity(services.len());
            for (service_index, service) in services.into_iter().enumerate() {
                validate_id(
                    &service.id,
                    &mut service_ids,
                    project_index,
                    ItemRef::Service(service_index),
                )?;
                if service.name.trim().is_empty() {
                    return Err(CatalogError::EmptyName {
                        project_index,
                        item: ItemRef::Service(service_index),
                    });
                }
                if !is_absolute_uri(&service.uri) {
                    return Err(CatalogError::InvalidUri {
                        project_index,
                        field: UriField::ServiceFolder(service_index),
                    });
                }
                if seen_services.insert(service.uri.clone()) {
                    kept_services.push(service);
                } else {
                    dropped_duplicates += 1;
                }
            }
            project.services = kept_services;

            let labels = std::mem::take(&mut project.environment_labels);
            let mut seen_labels = BTreeSet::new();
            let mut kept_labels = Vec::with_capacity(labels.len());
            for (label_index, label) in labels.into_iter().enumerate() {
                if label.kind.trim().is_empty() {
                    return Err(CatalogError::EmptyLabel {
                        project_index,
                        label_index,
                    });
                }
                if !is_absolute_uri(&label.file_uri) {
                    return Err(CatalogError::InvalidUri {
                        project_index,
                        field: UriField::EnvironmentLabel(label_index),
                    });
                }
                if seen_labels.insert(label.file_uri.clone()) {
                    kept_labels.push(label);
                } else {
                    dropped_duplicates += 1;
                }
            }
            project.environment_labels = kept_labels;

            if !seen_projects.insert(project.uri.clone()) {
                dropped_duplicates += 1;
                continue;
            }
            projects.push(project);
        }

        Ok(ValidatedCatalog {
            catalog: Catalog {
                schema_version: SCHEMA_VERSION,
                projects,
            },
            dropped_duplicates,
        })
    }
}

fn validate_id(
    id: &str,
    seen: &mut BTreeSet<String>,
    project_index: usize,
    item: ItemRef,
) -> Result<(), CatalogError> {
    if id.trim().is_empty() {
        return Err(CatalogError::EmptyId {
            project_index,
            item,
        });
    }
    if id.chars().any(char::is_control) {
        return Err(CatalogError::ControlInId {
            project_index,
            item,
        });
    }
    if !seen.insert(id.to_owned()) {
        return Err(CatalogError::DuplicateId {
            project_index,
            item,
        });
    }
    Ok(())
}

impl Default for Catalog {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Catalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Catalog")
            .field("schema_version", &self.schema_version)
            .field("projects", &self.projects.len())
            .finish()
    }
}

/// A catalog that passed [`Catalog::validate`], with its load report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedCatalog {
    catalog: Catalog,
    dropped_duplicates: usize,
}

impl ValidatedCatalog {
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    pub fn into_catalog(self) -> Catalog {
        self.catalog
    }

    pub fn duplicates_dropped(&self) -> usize {
        self.dropped_duplicates
    }
}

/// A folder registered explicitly by the user.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    id: String,
    name: String,
    uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_view: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    services: Vec<Service>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    environment_labels: Vec<FileLabel>,
}

impl Project {
    pub fn new(id: impl Into<String>, name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            uri: uri.into(),
            last_view: None,
            services: Vec::new(),
            environment_labels: Vec::new(),
        }
    }

    pub fn with_service(mut self, service: Service) -> Self {
        self.services.push(service);
        self
    }

    pub fn with_label(mut self, label: FileLabel) -> Self {
        self.environment_labels.push(label);
        self
    }

    pub fn with_last_view(mut self, uri: impl Into<String>) -> Self {
        self.last_view = Some(uri.into());
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn services_mut(&mut self) -> &mut Vec<Service> {
        &mut self.services
    }

    pub(crate) fn set_name(&mut self, name: String) {
        self.name = name;
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn set_uri(&mut self, uri: String) {
        self.uri = uri;
    }

    pub fn uri(&self) -> &str {
        &self.uri
    }

    pub(crate) fn set_last_view(&mut self, uri: String) {
        self.last_view = Some(uri);
    }

    pub fn last_view(&self) -> Option<&str> {
        self.last_view.as_deref()
    }

    pub fn services(&self) -> &[Service] {
        &self.services
    }

    pub fn environment_label(
        &self,
        file_uri: &str,
    ) -> Option<super::environment::EnvironmentLabel> {
        self.environment_labels
            .iter()
            .find(|label| label.file_uri() == file_uri)
            .and_then(|label| super::environment::EnvironmentLabel::from_kind(label.kind()))
    }

    pub(crate) fn set_environment_label(
        &mut self,
        file_uri: &str,
        label: Option<super::environment::EnvironmentLabel>,
    ) {
        self.environment_labels
            .retain(|entry| entry.file_uri() != file_uri);
        if let Some(label) = label {
            self.environment_labels
                .push(FileLabel::new(file_uri, label.kind()));
        }
    }

    pub(crate) fn environment_labels_mut(&mut self) -> &mut Vec<FileLabel> {
        &mut self.environment_labels
    }

    pub fn environment_labels(&self) -> &[FileLabel] {
        &self.environment_labels
    }
}

impl fmt::Debug for Project {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Project")
            .field("services", &self.services.len())
            .field("environment_labels", &self.environment_labels.len())
            .field("has_last_view", &self.last_view.is_some())
            .finish_non_exhaustive()
    }
}

/// An explicitly registered extra folder inside a project.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    id: String,
    name: String,
    uri: String,
}

impl Service {
    pub fn new(id: impl Into<String>, name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            uri: uri.into(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn set_name(&mut self, name: String) {
        self.name = name;
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn set_uri(&mut self, uri: String) {
        self.uri = uri;
    }

    pub fn uri(&self) -> &str {
        &self.uri
    }
}

impl fmt::Debug for Service {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Service(<redacted>)")
    }
}

/// A visual label assigned to one dotenv file.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileLabel {
    file_uri: String,
    kind: String,
}

impl FileLabel {
    pub fn new(file_uri: impl Into<String>, kind: impl Into<String>) -> Self {
        Self {
            file_uri: file_uri.into(),
            kind: kind.into(),
        }
    }

    pub(crate) fn set_file_uri(&mut self, uri: String) {
        self.file_uri = uri;
    }

    pub fn file_uri(&self) -> &str {
        &self.file_uri
    }

    pub fn kind(&self) -> &str {
        &self.kind
    }
}

impl fmt::Debug for FileLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FileLabel(<redacted>)")
    }
}

/// Which catalog entry a validation error refers to. Indices are not secrets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemRef {
    Project,
    Service(usize),
}

/// Which reference field failed validation. No value is carried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UriField {
    ProjectFolder,
    ServiceFolder(usize),
    EnvironmentLabel(usize),
    LastView,
}

/// Catalog validation failures. Messages contain indices and field tags only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CatalogError {
    #[error("catalog is not valid TOML")]
    MalformedToml,
    #[error("catalog schema version {found} is not supported")]
    UnsupportedSchemaVersion { found: u32 },
    #[error("project {project_index}: {item:?} has an empty id")]
    EmptyId { project_index: usize, item: ItemRef },
    #[error("project {project_index}: {item:?} has a control character in its id")]
    ControlInId { project_index: usize, item: ItemRef },
    #[error("project {project_index}: {item:?} has a duplicate id")]
    DuplicateId { project_index: usize, item: ItemRef },
    #[error("project {project_index}: {item:?} has an empty name")]
    EmptyName { project_index: usize, item: ItemRef },
    #[error("project {project_index}: environment label {label_index} is empty")]
    EmptyLabel {
        project_index: usize,
        label_index: usize,
    },
    #[error("project {project_index}: {field:?} is not an absolute URI")]
    InvalidUri {
        project_index: usize,
        field: UriField,
    },
    #[error("catalog could not be serialized")]
    SerializationFailed,
}

/// Accepts only local `file:` URIs with an absolute path, such as
/// `file:///work/app`.
///
/// Other schemes and remote hosts are rejected so a hostile catalog cannot make
/// GIO reach the network when a project or its last view is restored (D-19.10).
/// Relative paths, bare paths, drive letters and URIs with control characters
/// or spaces are rejected as well.
pub(crate) fn is_absolute_uri(value: &str) -> bool {
    if !value.is_ascii() || value.chars().any(|ch| ch.is_ascii_control() || ch == ' ') {
        return false;
    }
    let Some((scheme, remainder)) = value.split_once(':') else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case(FILE_SCHEME) {
        return false;
    }
    let Some(authority_and_path) = remainder.strip_prefix("//") else {
        return false;
    };
    let Some((host, path)) = authority_and_path.split_once('/') else {
        return false;
    };
    (host.is_empty() || host.eq_ignore_ascii_case(LOCAL_HOST)) && !path.is_empty()
}

const FILE_SCHEME: &str = "file";
const LOCAL_HOST: &str = "localhost";

#[cfg(test)]
mod tests {
    use super::{Catalog, CatalogError, FileLabel, Project, SCHEMA_VERSION, Service, UriField};
    use crate::test_support::SENTINEL;

    fn sample_catalog() -> Catalog {
        Catalog::with_projects(vec![
            Project::new("project-medicore", "Medicore", "file:///work/medicore")
                .with_service(Service::new(
                    "service-backend",
                    "Backend",
                    "file:///work/medicore/backend",
                ))
                .with_label(FileLabel::new(
                    "file:///work/medicore/backend/.env.production",
                    "production",
                ))
                .with_last_view("file:///work/medicore/backend/.env.production"),
        ])
    }

    #[test]
    fn round_trips_through_toml() {
        let catalog = sample_catalog();
        let text = catalog.to_toml().unwrap();
        let loaded = Catalog::from_toml(&text).unwrap();

        assert!(loaded.catalog() == &catalog);
        assert!(loaded.duplicates_dropped() == 0);
        assert!(loaded.catalog().schema_version() == SCHEMA_VERSION);
        let projects = loaded.catalog().projects();
        assert!(projects.len() == 1);
        assert!(projects[0].services().len() == 1);
        assert!(projects[0].environment_labels().len() == 1);
        assert!(projects[0].last_view() == Some("file:///work/medicore/backend/.env.production"));
    }

    #[test]
    fn rejects_malformed_toml_and_unknown_fields() {
        assert!(matches!(
            Catalog::from_toml("schema_version ="),
            Err(CatalogError::MalformedToml)
        ));
        assert!(matches!(
            Catalog::from_toml("projects = []"),
            Err(CatalogError::MalformedToml)
        ));

        let with_value = "\
schema_version = 1

[[projects]]
id = \"project\"
name = \"Project\"
uri = \"file:///work/project\"
value = \"ENVY_TEST_SENTINEL_9F2C\"
";
        assert!(matches!(
            Catalog::from_toml(with_value),
            Err(CatalogError::MalformedToml)
        ));
    }

    #[test]
    fn rejects_empty_ids_names_and_labels() {
        let empty_id = Catalog::with_projects(vec![Project::new(" ", "Name", "file:///work/a")]);
        assert!(matches!(
            empty_id.validate(),
            Err(CatalogError::EmptyId { .. })
        ));

        let empty_name = Catalog::with_projects(vec![Project::new("id", "", "file:///work/a")]);
        assert!(matches!(
            empty_name.validate(),
            Err(CatalogError::EmptyName { .. })
        ));

        let empty_service = Catalog::with_projects(vec![
            Project::new("id", "Name", "file:///work/a").with_service(Service::new(
                "service",
                " ",
                "file:///work/a/service",
            )),
        ]);
        assert!(matches!(
            empty_service.validate(),
            Err(CatalogError::EmptyName { .. })
        ));

        let empty_label = Catalog::with_projects(vec![
            Project::new("id", "Name", "file:///work/a")
                .with_label(FileLabel::new("file:///work/a/.env", " ")),
        ]);
        assert!(matches!(
            empty_label.validate(),
            Err(CatalogError::EmptyLabel { .. })
        ));
    }

    #[test]
    fn accepts_local_file_uris() {
        for uri in [
            "file:///work/app",
            "file://localhost/work/app",
            "FILE:///work/app",
            "file:///work/caf%C3%A9",
        ] {
            let catalog = Catalog::with_projects(vec![Project::new("id", "Name", uri)]);
            assert!(catalog.validate().is_ok(), "{uri:?}");
        }
    }

    #[test]
    fn rejects_non_absolute_references() {
        for uri in [
            "",
            "relative/path",
            "/absolute/path",
            "file:relative",
            "file:///work/with space",
            "file:///work/\ncontrol",
            "C:\\work",
            "file:/work/app",
            "file:///",
            "file://remote-host/work/app",
            "smb://host/share",
            "sftp://host/work",
            "http://host/work",
            "dav://host/work",
        ] {
            let catalog = Catalog::with_projects(vec![Project::new("id", "Name", uri)]);
            assert!(
                matches!(
                    catalog.validate(),
                    Err(CatalogError::InvalidUri {
                        field: UriField::ProjectFolder,
                        ..
                    })
                ),
                "{uri:?}"
            );
        }

        let invalid_service = Catalog::with_projects(vec![
            Project::new("id", "Name", "file:///work/a").with_service(Service::new(
                "service",
                "Service",
                "not-a-uri",
            )),
        ]);
        assert!(matches!(
            invalid_service.validate(),
            Err(CatalogError::InvalidUri {
                field: UriField::ServiceFolder(0),
                ..
            })
        ));

        let invalid_label = Catalog::with_projects(vec![
            Project::new("id", "Name", "file:///work/a")
                .with_label(FileLabel::new("not-a-uri", "production")),
        ]);
        assert!(matches!(
            invalid_label.validate(),
            Err(CatalogError::InvalidUri {
                field: UriField::EnvironmentLabel(0),
                ..
            })
        ));

        let invalid_last_view = Catalog::with_projects(vec![
            Project::new("id", "Name", "file:///work/a").with_last_view("not-a-uri"),
        ]);
        assert!(matches!(
            invalid_last_view.validate(),
            Err(CatalogError::InvalidUri {
                field: UriField::LastView,
                ..
            })
        ));
    }

    #[test]
    fn deduplicates_projects_services_and_labels_keeping_the_first() {
        let text = "\
schema_version = 1

[[projects]]
id = \"first\"
name = \"First\"
uri = \"file:///work/shared\"

[[projects.services]]
id = \"api\"
name = \"API\"
uri = \"file:///work/shared/api\"

[[projects.services]]
id = \"api-again\"
name = \"API again\"
uri = \"file:///work/shared/api\"

[[projects.environment_labels]]
file_uri = \"file:///work/shared/.env\"
kind = \"production\"

[[projects.environment_labels]]
file_uri = \"file:///work/shared/.env\"
kind = \"staging\"

[[projects]]
id = \"second\"
name = \"Second\"
uri = \"file:///work/shared\"
";
        let loaded = Catalog::from_toml(text).unwrap();
        assert!(loaded.duplicates_dropped() == 3);

        let projects = loaded.catalog().projects();
        assert!(projects.len() == 1);
        assert!(projects[0].name() == "First");
        assert!(projects[0].services().len() == 1);
        assert!(projects[0].services()[0].name() == "API");
        assert!(projects[0].environment_labels().len() == 1);
        assert!(projects[0].environment_labels()[0].kind() == "production");
    }

    #[test]
    fn rejects_control_characters_in_project_and_service_ids() {
        let control_id = format!("{SENTINEL}\0");
        let project = Project::new(SENTINEL, SENTINEL, "file:///work/project");
        let invalid_project = Project::new(&control_id, SENTINEL, "file:///work/project");
        let invalid_service = Service::new(&control_id, SENTINEL, "file:///work/project/service");
        for catalog in [
            Catalog::with_projects(vec![invalid_project]),
            Catalog::with_projects(vec![project.with_service(invalid_service)]),
        ] {
            let result = catalog.validate();
            assert!(matches!(result, Err(CatalogError::ControlInId { .. })));
            assert!(!format!("{result:?}").contains(SENTINEL));
        }
    }

    #[test]
    fn rejects_duplicate_action_targets_within_their_scope() {
        let first = Project::new(SENTINEL, SENTINEL, "file:///work/first");
        let second = Project::new(SENTINEL, SENTINEL, "file:///work/second");
        assert!(matches!(
            Catalog::with_projects(vec![first.clone(), second]).validate(),
            Err(CatalogError::DuplicateId { .. })
        ));

        let service = Service::new(SENTINEL, SENTINEL, "file:///work/first/service");
        let duplicate = Service::new(SENTINEL, SENTINEL, "file:///work/first/duplicate");
        assert!(matches!(
            Catalog::with_projects(vec![
                first
                    .clone()
                    .with_service(service.clone())
                    .with_service(duplicate)
            ])
            .validate(),
            Err(CatalogError::DuplicateId { .. })
        ));

        let second = Project::new("second", SENTINEL, "file:///work/second").with_service(
            Service::new(SENTINEL, SENTINEL, "file:///work/second/service"),
        );
        assert!(
            Catalog::with_projects(vec![first.with_service(service), second])
                .validate()
                .is_ok()
        );
    }

    #[test]
    fn rejects_unknown_schema_versions() {
        assert!(matches!(
            Catalog::from_toml("schema_version = 2\n"),
            Err(CatalogError::UnsupportedSchemaVersion { found: 2 })
        ));
        assert!(matches!(
            Catalog::from_toml("schema_version = 0\n"),
            Err(CatalogError::UnsupportedSchemaVersion { found: 0 })
        ));
    }

    #[test]
    fn debug_output_hides_project_data() {
        let project = Project::new(SENTINEL, SENTINEL, format!("file:///{SENTINEL}"))
            .with_service(Service::new(
                SENTINEL,
                SENTINEL,
                format!("file:///{SENTINEL}/service"),
            ))
            .with_label(FileLabel::new(format!("file:///{SENTINEL}/.env"), SENTINEL))
            .with_last_view(format!("file:///{SENTINEL}/.env"));
        let catalog = Catalog::with_projects(vec![project]);

        for output in [
            format!("{catalog:?}"),
            format!("{catalog:#?}"),
            format!("{:?}", catalog.projects()[0]),
            format!("{:?}", catalog.projects()[0].services()[0]),
            format!("{:?}", catalog.projects()[0].environment_labels()[0]),
        ] {
            assert!(!output.contains(SENTINEL));
        }
    }

    #[test]
    fn errors_hide_project_data() {
        let invalid = Catalog::with_projects(vec![Project::new(
            SENTINEL,
            "",
            format!("file:///{SENTINEL}"),
        )]);
        let error = match invalid.validate() {
            Err(error) => error,
            Ok(_) => panic!("expected a validation error"),
        };
        assert!(!error.to_string().contains(SENTINEL));
        assert!(!format!("{error:?}").contains(SENTINEL));
    }
}
