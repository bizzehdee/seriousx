//! The requests of the store in "My library" (#292), beside the window's own
//! work. A new search takes the place of one that runs.

use std::{collections::HashSet, sync::Arc};

use tokio::{
    sync::mpsc,
    task::{AbortHandle, JoinSet},
};

use crate::{
    game_art::{self, GameArt, Picture},
    store_country::StoreCountry,
    store_search::{StoreGame, StoreSearch},
    text,
};

/// The most pictures fetched at a time.
const MAX_PICTURES: usize = 4;

/// What the store wants done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct StoreWanted {
    /// The search to make, by its number, and the text and the country of it.
    pub(crate) search: Option<(u64, String, StoreCountry)>,
    /// The paths on the image server of the art that the tiles lack.
    pub(crate) art: Vec<String>,
}

/// What was done.
#[derive(Debug)]
pub(crate) enum StoreDone {
    /// What the search of this number found; none when it failed.
    Found(u64, Option<Vec<StoreGame>>),
    Art(String, Option<Picture>),
}

pub(crate) struct StoreWork {
    search: Arc<StoreSearch>,
    art: Arc<GameArt>,
    running: JoinSet<()>,
    searching: Option<AbortHandle>,
    done: mpsc::UnboundedSender<StoreDone>,
    results: mpsc::UnboundedReceiver<StoreDone>,
    /// The art being fetched.
    fetching: HashSet<String>,
}

impl StoreWork {
    /// None, with a line in the log, when no request can be made.
    pub(crate) fn new() -> Option<Self> {
        let clients = StoreSearch::new().and_then(|search| Ok((search, GameArt::new()?)));
        let (search, art) = clients
            .inspect_err(|error| tracing::warn!(%error, "the store cannot be asked"))
            .ok()?;
        let (done, results) = mpsc::unbounded_channel();
        Some(Self {
            search: Arc::new(search),
            art: Arc::new(art),
            running: JoinSet::new(),
            searching: None,
            done,
            results,
            fetching: HashSet::new(),
        })
    }

    /// Starts what is `wanted`. Art beyond what can be fetched now is wanted
    /// again by the next frame that lacks it.
    pub(crate) fn start(&mut self, wanted: StoreWanted) {
        while self.running.try_join_next().is_some() {}
        // Nothing takes what is sent once the window has closed.
        if let Some((number, looked_for, country)) = wanted.search {
            if let Some(before) = self.searching.take() {
                before.abort();
            }
            let (search, done) = (Arc::clone(&self.search), self.done.clone());
            let language = text::language().tag();
            self.searching = Some(self.running.spawn(async move {
                let found = search.find(&looked_for, country.code(), language).await;
                let found = found
                    .inspect_err(|error| tracing::info!(%error, "the store was not searched"))
                    .ok();
                let _ = done.send(StoreDone::Found(number, found));
            }));
        }
        for path in wanted.art {
            if self.fetching.len() >= MAX_PICTURES || !self.fetching.insert(path.clone()) {
                continue;
            }
            let (art, done) = (Arc::clone(&self.art), self.done.clone());
            self.running.spawn(async move {
                let picture = match art.fetch(&path).await {
                    // Off the thread that draws.
                    Some(png) => tokio::task::spawn_blocking(move || game_art::decode(&png))
                        .await
                        .ok()
                        .flatten(),
                    None => None,
                };
                let _ = done.send(StoreDone::Art(path, picture));
            });
        }
    }

    /// The next that is done.
    async fn next(&mut self) -> StoreDone {
        match self.results.recv().await {
            Some(done) => {
                if let StoreDone::Art(path, _) = &done {
                    self.fetching.remove(path);
                }
                done
            }
            // Never, as a sender is kept here.
            None => std::future::pending().await,
        }
    }

    /// Stops everything, also what was done and not yet taken.
    pub(crate) fn stop(&mut self) {
        self.running = JoinSet::new();
        self.searching = None;
        self.fetching.clear();
        let (done, results) = mpsc::unbounded_channel();
        (self.done, self.results) = (done, results);
    }
}

/// The next that `work` has done, or never without one.
pub(crate) async fn next_of(work: &mut Option<StoreWork>) -> StoreDone {
    match work {
        Some(work) => work.next().await,
        None => std::future::pending().await,
    }
}
