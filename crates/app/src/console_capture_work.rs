//! The requests of the "Xbox Live" part of the "Captures" tab (#266), beside
//! the window's own work.

use std::{collections::HashSet, io::Cursor, path::PathBuf, sync::Arc};

use seriousx_auth::{Http, TokenManager};
use tokio::{sync::mpsc, task::JoinSet};

use crate::{
    captures,
    console_captures::{self, Address, ConsoleCapture, SaveError},
    game_art::Picture,
    library, text,
    xbox_api::{ApiError, XboxApi},
};

/// The most pictures fetched at a time.
const MAX_PICTURES: usize = 4;

/// What the tab wants done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ConsoleWanted {
    List,
    /// The picture of the capture of this ID.
    Picture(String, Address),
    Save(ConsoleCapture),
}

/// What was done.
#[derive(Debug)]
pub(crate) enum ConsoleDone {
    Listed(Result<Vec<ConsoleCapture>, ApiError>),
    Picture(String, Option<Picture>),
    /// How many percent of the file being saved are here.
    Progress(u8),
    /// It was saved under this name, or not.
    Saved(Result<String, SaveError>),
}

pub(crate) struct ConsoleCaptureWork {
    manager: Arc<TokenManager>,
    api: Arc<XboxApi>,
    http: Arc<Http>,
    running: JoinSet<()>,
    done: mpsc::UnboundedSender<ConsoleDone>,
    results: mpsc::UnboundedReceiver<ConsoleDone>,
    /// The IDs of the captures whose pictures are being fetched.
    fetching: HashSet<String>,
}

impl ConsoleCaptureWork {
    /// None, with a line in the log, when no request can be made.
    pub(crate) fn new(manager: Arc<TokenManager>) -> Option<Self> {
        let clients = XboxApi::new().and_then(|api| Ok((api, Http::new()?)));
        let (api, http) = clients
            .inspect_err(|error| tracing::warn!(%error, "Xbox Live's captures cannot be asked"))
            .ok()?;
        let (done, results) = mpsc::unbounded_channel();
        Some(Self {
            manager,
            api: Arc::new(api),
            http: Arc::new(http),
            running: JoinSet::new(),
            done,
            results,
            fetching: HashSet::new(),
        })
    }

    /// Starts what is `wanted`; `folder` gives where a capture is saved. A
    /// picture beyond those that can be fetched now is wanted again by the
    /// next frame that lacks it.
    pub(crate) fn start(
        &mut self,
        wanted: Vec<ConsoleWanted>,
        folder: impl Fn(&ConsoleCapture) -> Option<PathBuf>,
    ) {
        while self.running.try_join_next().is_some() {}
        for one in wanted {
            let done = self.done.clone();
            // The window has closed when nothing takes what is sent.
            match one {
                ConsoleWanted::List => {
                    let (manager, api) = (Arc::clone(&self.manager), Arc::clone(&self.api));
                    self.running.spawn(async move {
                        let listed = match library::token(&manager).await {
                            Ok(token) => console_captures::list(&api, &token).await,
                            Err(_) => Err(ApiError::NoToken),
                        };
                        let _ = done.send(ConsoleDone::Listed(listed));
                    });
                }
                ConsoleWanted::Picture(id, address) => {
                    if self.fetching.len() >= MAX_PICTURES || !self.fetching.insert(id.clone()) {
                        continue;
                    }
                    let http = Arc::clone(&self.http);
                    self.running.spawn(async move {
                        let picture = match console_captures::picture(&http, address).await {
                            // Off the thread that draws.
                            Some(png) => {
                                let read = move || captures::shrink(Cursor::new(png));
                                tokio::task::spawn_blocking(read).await.ok().flatten()
                            }
                            None => None,
                        };
                        let _ = done.send(ConsoleDone::Picture(id, picture));
                    });
                }
                ConsoleWanted::Save(capture) => {
                    let folder = folder(&capture);
                    let (manager, api) = (Arc::clone(&self.manager), Arc::clone(&self.api));
                    let http = Arc::clone(&self.http);
                    self.running.spawn(async move {
                        let progress = |percent| {
                            let _ = done.send(ConsoleDone::Progress(percent));
                        };
                        let saved = match (folder, library::token(&manager).await) {
                            (None, _) => Err(SaveError::File(text::file_no_folder())),
                            (_, Err(_)) => Err(SaveError::NoToken),
                            (Some(folder), Ok(token)) => {
                                console_captures::save(
                                    &api, &http, &token, &capture, &folder, progress,
                                )
                                .await
                            }
                        };
                        let saved = saved.map(|()| capture.file_name());
                        let _ = done.send(ConsoleDone::Saved(saved));
                    });
                }
            }
        }
    }

    /// The next that is done.
    pub(crate) async fn next(&mut self) -> ConsoleDone {
        match self.results.recv().await {
            Some(done) => {
                if let ConsoleDone::Picture(id, _) = &done {
                    self.fetching.remove(id);
                }
                done
            }
            // Never, as a sender is kept here.
            None => std::future::pending().await,
        }
    }

    /// Stops everything, also a download, whose file goes.
    pub(crate) fn stop(&mut self) {
        self.running = JoinSet::new();
        self.fetching.clear();
        let (done, results) = mpsc::unbounded_channel();
        self.done = done;
        self.results = results;
    }
}

/// The next that is done, or never without a client.
pub(crate) async fn next_of(work: &mut Option<ConsoleCaptureWork>) -> ConsoleDone {
    match work {
        Some(work) => work.next().await,
        None => std::future::pending().await,
    }
}
