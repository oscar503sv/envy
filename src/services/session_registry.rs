//! Tracks open documents independently of GTK.

use std::{collections::HashMap, fmt, task::Waker};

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
    /// Another open of the same document is still in flight.
    AlreadyOpening,
}

enum Entry<H> {
    Opening(Vec<Waker>),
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
            Some(Entry::Opening(_)) | None => None,
        }
    }

    /// Completes a reservation by storing the window handle for `resource`.
    pub fn register(&mut self, resource: SessionKey, handle: H) {
        if let Some(Entry::Opening(waiters)) = self.entries.insert(resource, Entry::Open(handle)) {
            wake_waiters(waiters);
        }
    }

    /// Moves an open handle to a destination reserved by the caller.
    /// Both keys are checked before either is changed.
    pub fn rekey_reserved(
        &mut self,
        old: &SessionKey,
        reserved: &SessionKey,
        new: SessionKey,
    ) -> bool {
        if !matches!(self.entries.get(reserved), Some(Entry::Opening(_)))
            || (&new != reserved && &new != old && self.entries.contains_key(&new))
            || !matches!(self.entries.get(old), Some(Entry::Open(_)))
        {
            return false;
        }
        if let Some(entry) = self.entries.remove(old) {
            let reservation = self.entries.remove(reserved);
            self.entries.insert(new, entry);
            if let Some(Entry::Opening(waiters)) = reservation {
                wake_waiters(waiters);
            }
            return true;
        }
        false
    }

    /// Releases a reservation after a failed open. A registered handle is left
    /// untouched so a late failure cannot detach a live window.
    pub fn cancel_open(&mut self, resource: &SessionKey) {
        if matches!(self.entries.get(resource), Some(Entry::Opening(_)))
            && let Some(Entry::Opening(waiters)) = self.entries.remove(resource)
        {
            wake_waiters(waiters);
        }
    }

    /// Wakes the caller when the current reservation becomes open or available.
    pub fn wait_for_open(&mut self, resource: &SessionKey, waker: &Waker) {
        if let Some(Entry::Opening(waiters)) = self.entries.get_mut(resource)
            && !waiters.iter().any(|waiter| waiter.will_wake(waker))
        {
            waiters.push(waker.clone());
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
    /// opens from creating two windows.
    pub fn begin_open(&mut self, resource: &SessionKey) -> OpenStatus<H> {
        match self.entries.get(resource) {
            Some(Entry::Open(handle)) => OpenStatus::AlreadyOpen(handle.clone()),
            Some(Entry::Opening(_)) => OpenStatus::AlreadyOpening,
            None => {
                self.entries
                    .insert(resource.clone(), Entry::Opening(Vec::new()));
                OpenStatus::Reserved
            }
        }
    }
}

fn wake_waiters(waiters: Vec<Waker>) {
    for waiter in waiters {
        waiter.wake();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use std::task::Wake;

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
    fn opening_waiters_wake_when_a_reservation_registers_or_cancels() {
        #[derive(Default)]
        struct WakeCount(AtomicUsize);

        impl Wake for WakeCount {
            fn wake(self: Arc<Self>) {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }

        let mut registry = Registry::new();
        let first = resource("first");
        let second = resource("second");
        let first_count = Arc::new(WakeCount::default());
        let second_count = Arc::new(WakeCount::default());
        let first_waker = Arc::clone(&first_count).into();
        let second_waker = Arc::clone(&second_count).into();

        assert!(matches!(registry.begin_open(&first), OpenStatus::Reserved));
        assert!(matches!(registry.begin_open(&second), OpenStatus::Reserved));
        registry.wait_for_open(&first, &first_waker);
        registry.wait_for_open(&first, &first_waker);
        registry.wait_for_open(&second, &second_waker);
        registry.register(first.clone(), 9);
        assert!(first_count.0.load(Ordering::Relaxed) == 1);
        assert!(second_count.0.load(Ordering::Relaxed) == 0);
        assert!(matches!(
            registry.begin_open(&first),
            OpenStatus::AlreadyOpen(9)
        ));
        registry.cancel_open(&second);
        assert!(second_count.0.load(Ordering::Relaxed) == 1);
        assert!(matches!(registry.begin_open(&second), OpenStatus::Reserved));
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
