//! GTK4/libadwaita presentation layer.
//!
//! The only layer allowed to depend on GTK.

mod add_variable;
pub(crate) mod assignment_row;
mod copy;
mod delete_variable;
mod document_status;
pub(crate) mod editor;
mod key_search;
mod multiline_row;
mod value_edit;
pub(crate) mod window;
pub(crate) mod workspace_refresh;
