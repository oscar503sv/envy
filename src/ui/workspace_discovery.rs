use std::{
    cell::RefCell,
    collections::{HashMap, hash_map::Entry},
    sync::{Arc, OnceLock},
    time::Duration,
};

use envy::{
    infrastructure::filesystem::GioDirectoryLister,
    services::environment_service::{
        CancelFlag, DirectoryLister, EnvironmentService, FolderError, FolderListing,
    },
};
use gtk::{gio, glib};

const FOLDER_DEADLINE: Duration = Duration::from_secs(5);
const DISCOVERY_THREADS: u32 = 4;

thread_local! {
    static IN_FLIGHT: RefCell<HashMap<String, gio::Cancellable>> = RefCell::default();
}

fn pool() -> Option<&'static glib::ThreadPool> {
    // Dropping a GLib pool waits for its workers, so keep it for the process lifetime.
    static POOL: OnceLock<Option<glib::ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| glib::ThreadPool::exclusive(DISCOVERY_THREADS).ok())
        .as_ref()
}

#[derive(Clone)]
pub(super) struct FolderDiscovery {
    pub(super) lister: Arc<dyn DirectoryLister>,
    pub(super) deadline: Duration,
}

impl Default for FolderDiscovery {
    fn default() -> Self {
        Self {
            lister: Arc::new(GioDirectoryLister),
            deadline: FOLDER_DEADLINE,
        }
    }
}

impl FolderDiscovery {
    pub(super) async fn list(&self, uri: String, cancel: CancelFlag) -> FolderListing {
        match glib::future_with_timeout(self.deadline, self.list_when_idle(uri, &cancel)).await {
            Ok(listing) => listing,
            Err(_) => {
                cancel.cancel();
                FolderListing::Failed(FolderError::TimedOut)
            }
        }
    }

    async fn list_when_idle(&self, uri: String, cancel: &CancelFlag) -> FolderListing {
        loop {
            if cancel.is_cancelled() {
                return FolderListing::Failed(FolderError::Cancelled);
            }
            match IN_FLIGHT.with_borrow_mut(|jobs| match jobs.entry(uri.clone()) {
                Entry::Occupied(job) => Err(job.get().clone()),
                Entry::Vacant(job) => Ok(job.insert(gio::Cancellable::new()).clone()),
            }) {
                Ok(finished) => return self.start(uri, cancel.clone(), finished).await,
                // A timed-out listing may still be inside a system call. Its
                // result no longer belongs to this refresh.
                Err(pending) => pending.await,
            }
        }
    }

    async fn start(
        &self,
        uri: String,
        cancel: CancelFlag,
        finished: gio::Cancellable,
    ) -> FolderListing {
        use gio::prelude::CancellableExt;

        let lister = self.lister.clone();
        let folder = uri.clone();
        let work = pool().and_then(|pool| {
            pool.push_future(move || {
                EnvironmentService::new(lister.as_ref()).discover_folder(&folder, &cancel)
            })
            .ok()
        });
        // The task must release the URI even if its caller stops waiting.
        let task = glib::MainContext::ref_thread_default().spawn_local(async move {
            let result = match work {
                Some(work) => work.await.ok(),
                None => None,
            };
            IN_FLIGHT.with_borrow_mut(|jobs| jobs.remove(&uri));
            finished.cancel();
            result.unwrap_or(FolderListing::Failed(FolderError::Unavailable))
        });
        task.await
            .unwrap_or(FolderListing::Failed(FolderError::Unavailable))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    };

    use envy::services::environment_service::DirectoryListing;

    use super::*;

    #[derive(Default)]
    struct GatedLister {
        first_gate: Mutex<Option<mpsc::Receiver<()>>>,
        first_calls: AtomicUsize,
    }

    impl DirectoryLister for GatedLister {
        fn list_children(
            &self,
            uri: &str,
            _limit: usize,
            _cancel: &CancelFlag,
        ) -> Result<DirectoryListing, FolderError> {
            if uri == "file:///first" {
                self.first_calls.fetch_add(1, Ordering::SeqCst);
                if let Some(gate) = self.first_gate.lock().ok().and_then(|mut gate| gate.take()) {
                    let _ = gate.recv_timeout(Duration::from_secs(10));
                }
            }
            Ok(DirectoryListing::new(Vec::new(), false))
        }
    }

    #[test]
    fn timed_out_folder_keeps_its_slot_until_the_worker_returns() {
        let (release, gate) = mpsc::channel();
        let lister = Arc::new(GatedLister {
            first_gate: Mutex::new(Some(gate)),
            ..GatedLister::default()
        });
        let mut discovery = FolderDiscovery {
            lister: lister.clone(),
            deadline: Duration::from_secs(2),
        };
        let context = glib::MainContext::new();
        let run = context.with_thread_default(|| {
            context.block_on(async {
                let first = "file:///first".to_owned();
                let cancel = CancelFlag::new();
                let result = discovery.list(first.clone(), cancel.clone()).await;
                assert!(result.error() == Some(FolderError::TimedOut));
                assert!(cancel.is_cancelled());
                assert!(lister.first_calls.load(Ordering::SeqCst) == 1);

                discovery.deadline = Duration::from_millis(20);
                let retry = discovery.list(first.clone(), CancelFlag::new()).await;
                assert!(retry.error() == Some(FolderError::TimedOut));
                assert!(lister.first_calls.load(Ordering::SeqCst) == 1);

                discovery.deadline = Duration::from_secs(2);
                let other = discovery
                    .list("file:///other".into(), CancelFlag::new())
                    .await;
                assert!(other.error().is_none());

                assert!(release.send(()).is_ok());
                let retry = discovery.list(first, CancelFlag::new()).await;
                assert!(retry.error().is_none());
                assert!(lister.first_calls.load(Ordering::SeqCst) == 2);
            })
        });
        assert!(run.is_ok());
    }

    #[test]
    fn listing_workers_are_bounded() {
        assert!(pool().and_then(glib::ThreadPool::max_threads) == Some(DISCOVERY_THREADS));
    }
}
