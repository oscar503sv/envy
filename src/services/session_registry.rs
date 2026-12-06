//! Tracks which documents already have an open window.
//!
//! Keys are [`ResourceRef`]s built from the canonical URI of a local file. The
//! binary derives them from GIO before calling in, and [`ResourceRef`] equality
//! and hashing use the whole URI string. GIO returns the same canonical URI for
//! equivalent command-line spellings (relative path, absolute path and
//! `file:` URI), so equal keys denote the same file while different files stay
//! independent. The URI itself never leaves this module through `Debug`.
//!
//! The registry is generic over the window handle so the core does not depend
//! on GTK. The binary stores a weak window reference and applies the same
//! liveness rule when it presents an existing window.

use std::{collections::HashMap, fmt};

use super::storage::ResourceRef;

/// Outcome of asking the registry to open a document.
#[derive(Debug)]
pub enum OpenStatus<H> {
    /// The caller now owns the reservation for this key. It must call
    /// [`SessionRegistry::register`] when the window is ready or
    /// [`SessionRegistry::cancel_open`] if opening fails.
    Reserved,
    /// A window for this document already exists. Present it instead of
    /// loading the file again.
    AlreadyOpen(H),
    /// Another open of the same document is still in flight. The caller should
    /// drop the request: that open presents its window once ready or reports
    /// its error, so a second window can never appear.
    AlreadyOpening,
}

enum Entry<H> {
    Opening,
    Open(H),
}

/// One entry per document, keyed by its canonical resource identity.
pub struct SessionRegistry<H> {
    entries: HashMap<ResourceRef, Entry<H>>,
}

impl<H> Default for SessionRegistry<H> {
    fn default() -> Self {
        Self::new()
    }
}

impl<H> fmt::Debug for SessionRegistry<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Entries hold resource URIs, which may contain private paths.
        f.debug_struct("SessionRegistry")
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

impl<H> SessionRegistry<H> {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    /// Looks up an existing handle without reserving the document.
    pub fn lookup(&self, resource: &ResourceRef) -> Option<&H> {
        match self.entries.get(resource) {
            Some(Entry::Open(handle)) => Some(handle),
            Some(Entry::Opening) | None => None,
        }
    }

    /// Completes a reservation by storing the window handle for `resource`.
    pub fn register(&mut self, resource: ResourceRef, handle: H) {
        self.entries.insert(resource, Entry::Open(handle));
    }

    /// Moves an open handle to a destination reserved by the caller.
    /// Both keys are checked before either is changed.
    pub fn rekey_reserved(&mut self, old: &ResourceRef, new: ResourceRef) -> bool {
        if !matches!(self.entries.get(&new), Some(Entry::Opening))
            || !matches!(self.entries.get(old), Some(Entry::Open(_)))
        {
            return false;
        }
        if let Some(entry) = self.entries.remove(old) {
            self.entries.insert(new, entry);
            return true;
        }
        false
    }

    /// Releases a reservation after a failed open. A registered handle is left
    /// untouched so a late failure cannot detach a live window.
    pub fn cancel_open(&mut self, resource: &ResourceRef) {
        if matches!(self.entries.get(resource), Some(Entry::Opening)) {
            self.entries.remove(resource);
        }
    }

    /// Forgets a document, for example when its window is destroyed or its
    /// stored handle is no longer alive.
    pub fn remove(&mut self, resource: &ResourceRef) {
        self.entries.remove(resource);
    }
}

impl<H: Clone> SessionRegistry<H> {
    /// Reserves `resource` for an open in progress.
    ///
    /// Only one caller can reserve a document, which prevents two concurrent
    /// opens from creating two windows. A caller receiving
    /// [`OpenStatus::AlreadyOpen`] presents that window; one receiving
    /// [`OpenStatus::AlreadyOpening`] drops the request because the in-flight
    /// open will present the window when it finishes.
    pub fn begin_open(&mut self, resource: &ResourceRef) -> OpenStatus<H> {
        match self.entries.get(resource) {
            Some(Entry::Open(handle)) => OpenStatus::AlreadyOpen(handle.clone()),
            Some(Entry::Opening) => OpenStatus::AlreadyOpening,
            None => {
                self.entries.insert(resource.clone(), Entry::Opening);
                OpenStatus::Reserved
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::SENTINEL;

    type Registry = SessionRegistry<u32>;

    fn resource(name: &str) -> ResourceRef {
        ResourceRef::from_uri(format!("file:///{SENTINEL}/{name}"))
    }

    #[test]
    fn same_file_twice_returns_the_registered_handle() {
        let mut registry: Registry = Registry::new();
        let document = resource("same");

        assert!(matches!(
            registry.begin_open(&document),
            OpenStatus::Reserved
        ));
        registry.register(document.clone(), 7_u32);

        match registry.begin_open(&document) {
            OpenStatus::AlreadyOpen(handle) => assert!(handle == 7),
            _ => panic!("expected the registered handle"),
        }
    }

    #[test]
    fn concurrent_open_reserves_the_document_once() {
        let mut registry: Registry = Registry::new();
        let document = resource("concurrent");

        assert!(matches!(
            registry.begin_open(&document),
            OpenStatus::Reserved
        ));
        assert!(matches!(
            registry.begin_open(&document),
            OpenStatus::AlreadyOpening
        ));
        assert!(registry.lookup(&document).is_none());
    }

    #[test]
    fn failed_open_releases_the_reservation() {
        let mut registry: Registry = Registry::new();
        let document = resource("failed");

        assert!(matches!(
            registry.begin_open(&document),
            OpenStatus::Reserved
        ));
        registry.cancel_open(&document);

        assert!(matches!(
            registry.begin_open(&document),
            OpenStatus::Reserved
        ));
    }

    #[test]
    fn cancelling_does_not_detach_a_registered_handle() {
        let mut registry: Registry = Registry::new();
        let document = resource("late-failure");

        assert!(matches!(
            registry.begin_open(&document),
            OpenStatus::Reserved
        ));
        registry.register(document.clone(), 3_u32);
        registry.cancel_open(&document);

        match registry.begin_open(&document) {
            OpenStatus::AlreadyOpen(handle) => assert!(handle == 3),
            _ => panic!("expected the registered handle"),
        }
    }

    #[test]
    fn closing_removes_the_entry() {
        let mut registry: Registry = Registry::new();
        let document = resource("closed");

        assert!(matches!(
            registry.begin_open(&document),
            OpenStatus::Reserved
        ));
        registry.register(document.clone(), 5_u32);
        assert!(registry.lookup(&document).is_some());

        registry.remove(&document);

        assert!(registry.lookup(&document).is_none());
        assert!(matches!(
            registry.begin_open(&document),
            OpenStatus::Reserved
        ));
    }

    #[test]
    fn different_files_are_independent() {
        let mut registry: Registry = Registry::new();
        let first = resource("first");
        let second = resource("second");

        assert!(matches!(registry.begin_open(&first), OpenStatus::Reserved));
        assert!(matches!(registry.begin_open(&second), OpenStatus::Reserved));
        registry.register(first.clone(), 1_u32);
        registry.register(second.clone(), 2_u32);

        assert!(registry.lookup(&first).is_some_and(|handle| *handle == 1));
        assert!(registry.lookup(&second).is_some_and(|handle| *handle == 2));
    }

    #[test]
    fn rekey_keeps_the_original_until_a_reserved_destination_can_be_adopted() {
        let mut registry = Registry::new();
        let original = resource("original");
        let occupied = resource("occupied");
        let destination = resource("destination");
        registry.register(original.clone(), 1);
        registry.register(occupied.clone(), 2);

        assert!(!registry.rekey_reserved(&original, occupied.clone()));
        assert!(registry.lookup(&original) == Some(&1) && registry.lookup(&occupied) == Some(&2));
        assert!(matches!(
            registry.begin_open(&destination),
            OpenStatus::Reserved
        ));
        assert!(matches!(
            registry.begin_open(&destination),
            OpenStatus::AlreadyOpening
        ));
        assert!(registry.rekey_reserved(&original, destination.clone()));
        registry.cancel_open(&destination);
        assert!(registry.lookup(&original).is_none() && registry.lookup(&destination) == Some(&1));
    }

    #[test]
    fn debug_output_redacts_document_keys() {
        let mut registry: Registry = Registry::new();
        registry.register(resource("secret"), 9_u32);

        let output = format!("{registry:?}");

        assert!(!output.contains(SENTINEL));
        assert!(output.contains("entries"));
    }
}
