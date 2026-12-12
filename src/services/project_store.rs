use std::io::ErrorKind;

use crate::domain::project::{Catalog, CatalogError, ValidatedCatalog};

/// Catalog persistence used by the project service.
pub trait ProjectStore: Send + Sync {
    /// Reads and validates the catalog. A missing file is an empty catalog.
    /// Any other failure blocks later saves for this store instance.
    fn load(&self) -> Result<ValidatedCatalog, ProjectStoreError>;

    /// Reports a session-wide write lockout without performing I/O.
    fn is_read_only(&self) -> bool {
        false
    }

    /// Replaces the catalog atomically with a private file.
    fn save(&self, catalog: &Catalog) -> Result<(), ProjectStoreError>;
}

/// Store failures. No variant carries a path, name or URI.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum ProjectStoreError {
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error("catalog could not be read ({0:?})")]
    Read(ErrorKind),
    #[error("catalog could not be written ({0:?})")]
    Write(ErrorKind),
    #[error("catalog path is a symbolic link")]
    Symlink,
    #[error("catalog file is too large")]
    TooLarge,
    #[error("catalog is read-only for this session")]
    ReadOnly,
}
