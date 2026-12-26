//! The games that the account may play in Xbox Cloud Gaming (#236,
//! [record](../../../docs/decisions/cloud-gaming.md)).
//!
//! The list says what the user may play and what they played: only counts
//! are logged.

use serde::Deserialize;
use serde_json::Value;

use crate::{SignallingClient, client::Request, error::SignallingError, session::is_title_id};

const TITLES_PATH: &str = "/v2/titles";
const RECENT_PATH: &str = "/v2/titles/mru";
/// The 25 games played last.
const RECENT_QUERY: &str = "mr=25";
/// The largest list read. The service names every game it has, whether the
/// account may play it or not: 1.25 MB for 2,933 games on 2026-12-26.
const MAX_LIST_BYTES: usize = 8 * 1024 * 1024;
/// The longest product ID kept, in characters.
const MAX_PRODUCT_ID_CHARS: usize = 32;

/// A game that the account may play in the cloud.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudTitle {
    /// The ID that a session is started by.
    pub title_id: String,
    /// The store's product ID, which finds the game's name and art. In
    /// capitals, as the catalogue writes it: the service has a few in
    /// small letters.
    pub product_id: String,
}

/// The list's answer: entries are read one by one, so one that cannot be
/// read is left out and the rest are kept.
#[derive(Deserialize)]
struct Titles {
    #[serde(default)]
    results: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    title_id: String,
    details: Details,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Details {
    product_id: String,
    #[serde(default)]
    has_entitlement: bool,
    #[serde(default)]
    is_free_in_store: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecentEntry {
    title_id: String,
}

/// Whether `id` is 1 to 32 ASCII letters and digits, as product IDs are.
/// It becomes a part of paths, on disk too.
pub fn is_product_id(id: &str) -> bool {
    (1..=MAX_PRODUCT_ID_CHARS).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

impl SignallingClient {
    /// The games that the account may play in the cloud, in the service's
    /// order. The client must be one of [`SignallingClient::for_cloud`].
    pub async fn cloud_titles(&self) -> Result<Vec<CloudTitle>, SignallingError> {
        let entries = self.titles(TITLES_PATH, None).await?;
        let offered = entries.len();
        let titles: Vec<CloudTitle> = entries
            .into_iter()
            .filter_map(|entry| serde_json::from_value::<Entry>(entry).ok())
            .filter(|entry| entry.details.has_entitlement || entry.details.is_free_in_store)
            .filter(|entry| {
                is_title_id(&entry.title_id) && is_product_id(&entry.details.product_id)
            })
            .map(|entry| CloudTitle {
                title_id: entry.title_id,
                product_id: entry.details.product_id.to_ascii_uppercase(),
            })
            .collect();
        tracing::info!(offered, playable = titles.len(), "cloud games received");
        Ok(titles)
    }

    /// The title IDs of the games that the account last played in the
    /// cloud, the newest first.
    pub async fn recent_cloud_titles(&self) -> Result<Vec<String>, SignallingError> {
        Ok(self
            .titles(RECENT_PATH, Some(RECENT_QUERY))
            .await?
            .into_iter()
            .filter_map(|entry| serde_json::from_value::<RecentEntry>(entry).ok())
            .map(|entry| entry.title_id)
            .filter(|title_id| is_title_id(title_id))
            .collect())
    }

    async fn titles(&self, path: &str, query: Option<&str>) -> Result<Vec<Value>, SignallingError> {
        let request = Request::List {
            path,
            query,
            limit: MAX_LIST_BYTES,
        };
        self.exchange(request, |reply| Ok(reply.success_json::<Titles>()?.results))
            .await
    }
}
