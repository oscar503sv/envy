//! Tracks open documents independently of GTK.

use std::{collections::HashMap, fmt};

use super::storage::ResourceRef;

/// Local files share a key across path aliases. Unavailable identities fall back to the URI.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum SessionKey {
    File(u64, u64),
    Uri(ResourceRef),
}

impl SessionKey {
    pub fn new(resource: &ResourceRef, identity: Option<(u64, u64)>) -> Self {
        match identity {
            Some((device, inode)) => Self::File(device, inode),
            None => Self::Uri(resource.clone()),
        }
    }
}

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
    entries: HashMap<SessionKey, Entry<H>>,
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
    pub fn lookup(&self, resource: &SessionKey) -> Option<&H> {
        match self.entries.get(resource) {
            Some(Entry::Open(handle)) => Some(handle),
            Some(Entry::Opening) | None => None,
        }
    }

    /// Completes a reservation by storing the window handle for `resource`.
    pub fn register(&mut self, resource: SessionKey, handle: H) {
        self.entries.insert(resource, Entry::Open(handle));
    }

    /// Moves an open handle to a destination reserved by the caller.
    /// Both keys are checked before either is changed.
    pub fn rekey_reserved(
        &mut self,
        old: &SessionKey,
        reserved: &SessionKey,
        new: SessionKey,
    ) -> bool {
        if !matches!(self.entries.get(reserved), Some(Entry::Opening))
            || (&new != reserved && &new != old && self.entries.contains_key(&new))
            || !matches!(self.entries.get(old), Some(Entry::Open(_)))
        {
            return false;
        }
        if let Some(entry) = self.entries.remove(old) {
            self.entries.remove(reserved);
            self.entries.insert(new, entry);
            return true;
        }
        false
    }

    /// Releases a reservation after a failed open. A registered handle is left
    /// untouched so a late failure cannot detach a live window.
    pub fn cancel_open(&mut self, resource: &SessionKey) {
        if matches!(self.entries.get(resource), Some(Entry::Opening)) {
            self.entries.remove(resource);
        }
    }

    /// Removes the entry only when it still belongs to the closing window.
    pub fn remove_if(&mut self, resource: &SessionKey, matches: impl FnOnce(&H) -> bool) {
        if self.lookup(resource).is_some_and(matches) {
            self.entries.remove(resource);
        }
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
    pub fn begin_open(&mut self, resource: &SessionKey) -> OpenStatus<H> {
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

    fn resource(name: &str) -> SessionKey {
        SessionKey::Uri(ResourceRef::from_uri(format!("file:///{SENTINEL}/{name}")))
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

        registry.remove_if(&document, |handle| *handle == 5);

        assert!(registry.lookup(&document).is_none());
        assert!(matches!(
            registry.begin_open(&document),
            OpenStatus::Reserved
        ));
    }

    #[test]
    fn late_destroy_leaves_replacement_handle_and_reservation_intact() {
        let mut registry = Registry::new();
        let document = resource("reopened");
        registry.register(document.clone(), 1);
        registry.remove_if(&document, |handle| *handle == 1);
        assert!(matches!(
            registry.begin_open(&document),
            OpenStatus::Reserved
        ));
        registry.remove_if(&document, |handle| *handle == 1);
        assert!(matches!(
            registry.begin_open(&document),
            OpenStatus::AlreadyOpening
        ));
        registry.register(document.clone(), 2);
        registry.remove_if(&document, |handle| *handle == 1);
        assert!(matches!(
            registry.begin_open(&document),
            OpenStatus::AlreadyOpen(2)
        ));
    }

    #[test]
    fn rekey_promotes_a_uri_reservation_to_the_published_inode() {
        let mut registry = Registry::new();
        let original = SessionKey::File(1, 2);
        let destination = resource("destination");
        let published = SessionKey::File(1, 3);
        registry.register(original.clone(), 7);
        assert!(matches!(
            registry.begin_open(&destination),
            OpenStatus::Reserved
        ));
        assert!(registry.rekey_reserved(&original, &destination, published.clone()));
        assert!(registry.lookup(&original).is_none());
        assert!(registry.lookup(&destination).is_none());
        assert!(matches!(
            registry.begin_open(&published),
            OpenStatus::AlreadyOpen(7)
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

        assert!(!registry.rekey_reserved(&original, &occupied, occupied.clone()));
        assert!(registry.lookup(&original) == Some(&1) && registry.lookup(&occupied) == Some(&2));
        assert!(matches!(
            registry.begin_open(&destination),
            OpenStatus::Reserved
        ));
        assert!(matches!(
            registry.begin_open(&destination),
            OpenStatus::AlreadyOpening
        ));
        assert!(registry.rekey_reserved(&original, &destination, destination.clone()));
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
