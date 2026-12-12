use std::fmt;

use serde::{Deserialize, Serialize};

use crate::domain::project::is_absolute_uri;

const SCHEMA_VERSION: u32 = 1;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceState {
    schema_version: u32,
    last_file: Option<String>,
}

impl WorkspaceState {
    pub fn new(last_file: String) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            last_file: Some(last_file),
        }
    }

    pub fn last_file(&self) -> Option<&str> {
        self.last_file.as_deref()
    }

    pub fn is_valid(&self) -> bool {
        self.schema_version == SCHEMA_VERSION && self.last_file().is_none_or(is_absolute_uri)
    }
}

impl fmt::Debug for WorkspaceState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WorkspaceState")
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, thiserror::Error, PartialEq, Eq)]
#[error("could not save Workspace state")]
pub struct StateWriteError;

pub trait StateStore: Send + Sync {
    fn load(&self) -> Option<WorkspaceState>;
    fn save(&self, state: &WorkspaceState) -> Result<(), StateWriteError>;
}
