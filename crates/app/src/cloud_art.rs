//! The art of the library's cloud games (#237): fetched for the tiles near
//! the screen only, as an account can have hundreds of games, and kept in
//! `cloud-art/` in the client's state folder, by the rules of
//! [`crate::game_art`].

use std::{collections::HashSet, fs, io, path::PathBuf, sync::Arc, time::SystemTime};

use seriousx_signalling::is_product_id;
use tokio::task::JoinSet;

use crate::{game_art::GameArt, state_file, user_dirs, window_mode};

/// The folder's name, in the client's state folder.
pub(crate) const FOLDER: &str = "cloud-art";
/// The most pictures kept: about 100 MB.
const MAX_KEPT: usize = 500;
/// The most pictures fetched at the same time.
const MAX_FETCHES: usize = 4;

/// The kept art.
#[derive(Debug, Clone)]
pub(crate) struct CloudArtStore {
    folder: PathBuf,
}

impl CloudArtStore {
    /// The art in the user's state folder, if the system names one.
    pub(crate) fn in_state_folder() -> Option<Self> {
        user_dirs::user_state_dir(|name| std::env::var_os(name))
            .map(|dir| Self::in_folder(dir.join("seriousx").join(FOLDER)))
    }

    /// The art in `folder`.
    pub(crate) fn in_folder(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Product IDs are letters and digits, so the path stays in the folder.
    fn path(&self, product_id: &str) -> Option<PathBuf> {
        is_product_id(product_id).then(|| self.folder.join(format!("{product_id}.png")))
    }

    /// The kept PNG of the game `product_id`, which now counts as used last.
    pub(crate) fn read(&self, product_id: &str) -> Option<Vec<u8>> {
        let path = self.path(product_id)?;
        let png = fs::read(&path).ok()?;
        // Only the order of deletion needs the time.
        let _ = fs::File::options()
            .append(true)
            .open(&path)
            .and_then(|file| file.set_modified(SystemTime::now()));
        Some(png)
    }

    /// Keeps `png` as the art of the game `product_id`, and deletes the
    /// pictures used longest ago when there are more than `most`.
    fn save(&self, product_id: &str, png: &[u8], most: usize) -> io::Result<()> {
        let path = self
            .path(product_id)
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        window_mode::folder_builder().create(&self.folder)?;
        state_file::write_private(&path, png)?;
        let mut kept: Vec<(SystemTime, PathBuf)> = fs::read_dir(&self.folder)?
            .flatten()
            .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
            .collect();
        if kept.len() > most {
            kept.sort();
            for (_, path) in &kept[..kept.len() - most] {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

/// A picture that a tile near the screen lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WantedArt {
    pub(crate) product_id: String,
    /// Its path on the image server.
    pub(crate) path: String,
}

/// Fetches the art that the tiles near the screen lack, a few at a time.
pub(crate) struct ArtFetch {
    art: Arc<GameArt>,
    store: CloudArtStore,
    running: JoinSet<String>,
    /// The games asked for in this run: art that could not be had is not
    /// asked for again.
    asked: HashSet<String>,
}

impl ArtFetch {
    pub(crate) fn new(art: GameArt, store: CloudArtStore) -> Self {
        Self {
            art: Arc::new(art),
            store,
            running: JoinSet::new(),
            asked: HashSet::new(),
        }
    }

    /// Starts to fetch the first of `wanted`, what the tiles near the
    /// screen lack now, as far as fetches are free. The rest is not kept: by
    /// the time a fetch is free, other tiles may show.
    pub(crate) fn want(&mut self, wanted: Vec<WantedArt>) {
        for wanted in wanted {
            if self.running.len() >= MAX_FETCHES {
                return;
            }
            if !self.asked.insert(wanted.product_id.clone()) {
                continue;
            }
            let (art, store) = (Arc::clone(&self.art), self.store.clone());
            self.running.spawn(async move {
                if let Some(png) = art.fetch(&wanted.path).await
                    && let Err(error) = store.save(&wanted.product_id, &png, MAX_KEPT)
                {
                    tracing::info!(kind = ?error.kind(), "cloud art could not be kept");
                }
                wanted.product_id
            });
        }
    }

    /// The product ID of the next game whose fetch ends, had or not. Never,
    /// while none runs.
    pub(crate) async fn next(&mut self) -> String {
        loop {
            match self.running.join_next().await {
                Some(Ok(product_id)) => return product_id,
                Some(Err(_)) => {}
                None => std::future::pending().await,
            }
        }
    }

    /// Stops every fetch and forgets what was asked for, as the art is
    /// deleted.
    pub(crate) fn forget(&mut self) {
        self.running = JoinSet::new();
        self.asked.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

    use super::*;
    use crate::state_file::tests::NewFolder;

    fn wanted(product_id: &str) -> WantedArt {
        WantedArt {
            product_id: product_id.to_owned(),
            path: format!("/image/{product_id}"),
        }
    }

    /// A PNG of one point.
    fn png() -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[1, 2, 3]).unwrap();
        writer.finish().unwrap();
        bytes
    }

    #[tokio::test]
    async fn at_most_four_are_fetched_at_a_time_and_each_once() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_bytes(png())
                    .set_delay(Duration::from_millis(20)),
            )
            .mount(&server)
            .await;
        let folder = NewFolder::new("cloud-art-fetch");
        let store = CloudArtStore::in_folder(folder.0.clone());
        let art = GameArt::new()
            .unwrap()
            .with_base_url(&server.uri())
            .unwrap();
        let mut fetch = ArtFetch::new(art, store.clone());

        let six: Vec<WantedArt> = ["A1", "A2", "A3", "A4", "A5", "A6"].map(wanted).into();
        fetch.want(six);
        assert_eq!(fetch.running.len(), MAX_FETCHES);
        // The user scrolls on: only what is wanted now is fetched next.
        fetch.want([wanted("B1")].into());
        assert_eq!(fetch.running.len(), MAX_FETCHES);
        let mut done = Vec::new();
        for _ in 0..4 {
            done.push(fetch.next().await);
        }
        fetch.want([wanted("A1"), wanted("B1")].into());
        done.push(fetch.next().await);

        done.sort();
        assert_eq!(done, ["A1", "A2", "A3", "A4", "B1"]);
        assert_eq!(store.read("B1"), Some(png()));
        assert_eq!(store.read("A5"), None);
        assert!(fetch.running.is_empty());
        assert_eq!(server.received_requests().await.unwrap().len(), 5);

        fetch.forget();
        fetch.want([wanted("A1")].into());
        assert_eq!(fetch.next().await, "A1", "asked for again once deleted");
    }

    #[test]
    fn the_pictures_used_longest_ago_go_when_there_are_too_many() {
        let folder = NewFolder::new("cloud-art-most");
        let store = CloudArtStore::in_folder(folder.0.clone());
        let used = |product_id: &str, seconds: u64| {
            fs::File::options()
                .append(true)
                .open(store.path(product_id).unwrap())
                .unwrap()
                .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
                .unwrap();
        };
        for (product_id, seconds) in [("OLD", 1), ("OLDER", 2), ("NEW", 3)] {
            store.save(product_id, b"png", 3).unwrap();
            used(product_id, seconds);
        }
        // A look at the oldest makes it the newest.
        assert!(store.read("OLD").is_some());

        store.save("LAST", b"png", 3).unwrap();

        assert!(store.read("OLDER").is_none());
        for kept in ["OLD", "NEW", "LAST"] {
            assert!(store.read(kept).is_some(), "{kept}");
        }
        assert!(store.save("../x", b"png", 3).is_err());
        assert!(store.read("../x").is_none());
    }
}
