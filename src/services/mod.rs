//! Service layer: application use cases.
//!
//! May depend on `domain` and on storage ports, but never on GTK, GDK or
//! libadwaita.

pub mod document_service;
pub mod environment_service;
pub mod example_comparison;
pub mod project_service;
pub mod project_store;
pub mod session_registry;
pub mod state_store;
pub mod storage;
