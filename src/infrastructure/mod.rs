//! Infrastructure layer: adapters for storage ports.
//!
//! Holds the Gio-based implementations; may depend on `domain` and `services`
//! and on GLib/Gio, but not on the UI.

#[cfg(target_os = "linux")]
pub mod directory_monitor;
#[cfg(target_os = "linux")]
pub mod file_monitor;
#[cfg(target_os = "linux")]
pub mod filesystem;
#[cfg(target_os = "linux")]
pub mod gio_storage;
#[cfg(target_os = "linux")]
mod private_file;
#[cfg(target_os = "linux")]
pub mod project_store;
#[cfg(target_os = "linux")]
pub mod state_store;
