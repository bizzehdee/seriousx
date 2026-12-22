//! The names of the connected controllers for the settings (#241). Listing
//! them takes over half a second, as Windows reports them late, so a thread
//! of its own does it and the settings open with the names known so far.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::Notify;

/// Lists the controllers, which takes a while.
type List = fn() -> Vec<String>;

/// The controllers last listed. Clones share them.
#[derive(Clone)]
pub(crate) struct ControllerList {
    shared: Arc<Shared>,
    list: List,
}

#[derive(Default)]
struct Shared {
    listed: Mutex<Listed>,
    changed: Notify,
}

#[derive(Default)]
struct Listed {
    names: Vec<String>,
    /// Whether a thread is listing them.
    listing: bool,
}

impl ControllerList {
    pub(crate) fn new() -> Self {
        Self::with(list)
    }

    fn with(list: List) -> Self {
        Self {
            shared: Arc::default(),
            list,
        }
    }

    /// Lists the controllers again, on a thread of its own, unless that is
    /// being done.
    pub(crate) fn refresh(&self) {
        if std::mem::replace(&mut self.listed().listing, true) {
            return;
        }
        let this = self.clone();
        let started = std::thread::Builder::new()
            .name("seriousx list".to_owned())
            .spawn(move || {
                let names = (this.list)();
                *this.listed() = Listed {
                    names,
                    listing: false,
                };
                this.shared.changed.notify_one();
            });
        if let Err(error) = started {
            tracing::warn!(%error, "the controllers cannot be listed");
            self.listed().listing = false;
        }
    }

    /// The names listed last, at once.
    pub(crate) fn names(&self) -> Vec<String> {
        self.listed().names.clone()
    }

    /// Waits for the end of a listing.
    pub(crate) async fn changed(&self) {
        self.shared.changed.notified().await;
    }

    fn listed(&self) -> MutexGuard<'_, Listed> {
        self.shared
            .listed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

fn list() -> Vec<String> {
    seriousx_input::controller_names().unwrap_or_else(|error| {
        tracing::info!(%error, "no controllers are listed in the settings");
        Vec::new()
    })
}

#[cfg(test)]
mod tests {
    use std::{
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };

    use super::*;

    static LISTINGS: AtomicUsize = AtomicUsize::new(0);
    /// Held by the test while the listing must not end.
    static GATE: Mutex<()> = Mutex::new(());

    fn slow_list() -> Vec<String> {
        LISTINGS.fetch_add(1, Ordering::SeqCst);
        let _open = GATE.lock().unwrap();
        vec!["Pad A".to_owned()]
    }

    #[tokio::test]
    async fn the_names_arrive_later_and_one_listing_runs_at_a_time() {
        let list = ControllerList::with(slow_list);
        let closed = GATE.lock().unwrap();

        list.refresh();
        list.refresh();
        // The listing cannot end yet, and nothing here waited for it.
        assert!(list.names().is_empty());
        drop(closed);

        tokio::time::timeout(Duration::from_secs(10), list.changed())
            .await
            .expect("the end of the listing wakes a waiter");
        assert_eq!(list.names(), ["Pad A"]);
        assert_eq!(LISTINGS.load(Ordering::SeqCst), 1);
    }
}
