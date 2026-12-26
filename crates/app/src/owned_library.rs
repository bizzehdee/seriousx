//! The console games that the account owns (#252,
//! [record](../../../docs/decisions/install.md)): asked for, named, and
//! kept in `owned-library.json` in the client's state folder.
//!
//! They say what the user bought: nothing of them is logged, nor how many
//! there are.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use seriousx_auth::{AuthError, Service, XboxToken};
use seriousx_signalling::is_product_id;

use crate::{
    game_catalog::GameCatalog,
    game_details::DetailsStore,
    library_filter::sort_key,
    state_file, user_dirs,
    xbox_api::{ApiError, Target, USUAL_LIMIT, XboxApi},
};

/// The list's file name, in the client's state folder.
const FILE_NAME: &str = "owned-library.json";
const PATH: &str = "/v8.0/collections/b2bLicensePreview";
/// The service takes any; the shared client always names one.
const CONTRACT: &str = "1";
/// The games in one answer.
const PAGE: usize = 100;
/// The most answers read: far more games than anyone has.
const MAX_PAGES: usize = 100;

/// A console game that the account owns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OwnedGame {
    /// The store's product ID, in capitals.
    pub(crate) product_id: String,
    pub(crate) name: String,
    /// The path of its art on the image server, when the catalogue has any.
    #[serde(default)]
    pub(crate) art: Option<String>,
}

/// What `owned-library.json` holds.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    /// By name.
    games: Vec<OwnedGame>,
    /// The product IDs of owned games that are not for a console, so that
    /// the catalogue is not asked for them each time.
    #[serde(default)]
    others: BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    /// Read one by one, so that one that cannot be read is left out.
    items: Vec<Value>,
    continuation_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    product_id: String,
    product_kind: Option<String>,
    status: Option<String>,
    acquisition_type: Option<String>,
    sharing_source: Option<String>,
    trial_data: Option<Trial>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trial {
    #[serde(default)]
    is_trial: bool,
}

impl Item {
    /// Whether the account itself bought the whole game and still has it.
    fn is_owned(&self) -> bool {
        let is = |value: &Option<String>, wanted| value.as_deref() == Some(wanted);
        is(&self.product_kind, "Game")
            && is(&self.status, "Active")
            && is(&self.acquisition_type, "Single")
            && self
                .sharing_source
                .as_deref()
                .is_none_or(|from| from == "None")
            && !self.trial_data.as_ref().is_some_and(|trial| trial.is_trial)
    }
}

/// The clients and the file that the owned games come from.
pub(crate) struct OwnedLibrary {
    api: XboxApi,
    catalog: GameCatalog,
    file: Option<PathBuf>,
}

impl OwnedLibrary {
    /// The library of the production services, kept in the user's state
    /// folder when the system names one.
    pub(crate) fn new() -> Result<Self, AuthError> {
        Ok(Self {
            api: XboxApi::new()?,
            catalog: GameCatalog::new()?,
            file: file_in_state_folder(),
        })
    }

    /// The games kept, by name; none when there are none, or the file cannot
    /// be read. Those with an ID that no path may hold are left out.
    pub(crate) fn kept(&self) -> Vec<OwnedGame> {
        self.load().games
    }

    fn load(&self) -> Kept {
        let Some(file) = &self.file else {
            return Kept::default();
        };
        let mut kept: Kept = state_file::load(file);
        kept.games.retain(|game| is_product_id(&game.product_id));
        kept
    }

    /// Asks for the console games that the account of `token`, a token of
    /// the licensing service, owns, and keeps them. The catalogue is asked
    /// only for those not kept yet; one that it does not know is left out, as
    /// nothing says that it is for a console.
    pub(crate) async fn refresh(&self, token: &XboxToken) -> Result<Vec<OwnedGame>, ApiError> {
        let owned = self.owned_ids(token).await?;
        let Kept { games, others } = self.load();
        let mut known: HashMap<String, OwnedGame> = games
            .into_iter()
            .map(|game| (game.product_id.clone(), game))
            .collect();
        let unknown: Vec<&str> = owned
            .iter()
            .map(String::as_str)
            .filter(|id| !known.contains_key(*id) && !others.contains(*id))
            .collect();
        let asked = self.catalog.games(&unknown).await;
        if let Some(folder) = self.file.as_deref().and_then(Path::parent) {
            let games = asked.iter().filter(|(_, game)| game.console);
            DetailsStore::in_folder(folder)
                .add(games.map(|(id, game)| (id.clone(), game.details.clone())));
        }
        let mut others: BTreeSet<String> =
            others.into_iter().filter(|id| owned.contains(id)).collect();
        for (id, game) in asked {
            let product_id = id.to_ascii_uppercase();
            match game.name {
                Some(name) if game.console => {
                    let game = OwnedGame {
                        product_id: product_id.clone(),
                        name,
                        art: game.art,
                    };
                    known.insert(product_id, game);
                }
                _ => {
                    others.insert(product_id);
                }
            }
        }
        let mut games: Vec<OwnedGame> = owned.iter().filter_map(|id| known.remove(id)).collect();
        games.sort_by_cached_key(|game| (sort_key(&game.name), game.product_id.clone()));
        let kept = Kept { games, others };
        if let Some(file) = &self.file
            && let Err(error) = state_file::save(file, &kept)
        {
            tracing::info!(kind = ?error.kind(), "the owned games could not be kept");
        }
        Ok(kept.games)
    }

    /// The product IDs of the games that the account owns, on any device, in
    /// capitals.
    async fn owned_ids(&self, token: &XboxToken) -> Result<HashSet<String>, ApiError> {
        let target = Target {
            service: Service::XboxCollections,
            contract: CONTRACT,
            path: PATH,
            query: &[],
            limit: USUAL_LIMIT,
        };
        let mut owned = HashSet::new();
        let mut next: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let body = json!({
                "maxPageSize": PAGE,
                "excludeDuplicates": true,
                "expandSatisfyingItems": true,
                "market": "neutral",
                "entitlementFilters": ["*:Game"],
                "continuationToken": next,
            });
            let page: Page = self.api.post(token, "en-US", &target, &body).await?;
            owned.extend(
                page.items
                    .into_iter()
                    .filter_map(|item| serde_json::from_value::<Item>(item).ok())
                    .filter(|item| item.is_owned() && is_product_id(&item.product_id))
                    .map(|item| item.product_id.to_ascii_uppercase()),
            );
            next = page.continuation_token.filter(|token| !token.is_empty());
            if next.is_none() {
                break;
            }
        }
        Ok(owned)
    }
}

fn file_in_state_folder() -> Option<PathBuf> {
    user_dirs::user_state_dir(|name| std::env::var_os(name))
        .map(|dir| dir.join("seriousx").join(FILE_NAME))
}

/// Deletes the list kept in the user's state folder. A failure is only
/// logged.
pub(crate) fn clear_kept() {
    if let Some(file) = file_in_state_folder()
        && let Err(error) = state_file::delete(&file)
    {
        tracing::warn!(kind = ?error.kind(), "the owned games could not be cleared");
    }
}

#[cfg(test)]
mod tests {
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_partial_json, header, method, path},
    };

    use super::*;
    use crate::{state_file::tests::NewFolder, xbox_api::tests::token};

    fn library(server: &MockServer, folder: &NewFolder) -> OwnedLibrary {
        OwnedLibrary {
            api: XboxApi::new()
                .unwrap()
                .with_base_url(&[Service::XboxCollections], &server.uri()),
            catalog: GameCatalog::new()
                .unwrap()
                .with_base_url(&server.uri())
                .unwrap(),
            file: Some(folder.0.join(FILE_NAME)),
        }
    }

    fn item(product_id: &str, change: (&str, Value)) -> Value {
        let mut item = json!({
            "productId": product_id, "productKind": "Game", "status": "Active",
            "acquisitionType": "Single", "sharingSource": "None",
            "trialData": { "isTrial": false, "isInTrialPeriod": false },
        });
        item[change.0] = change.1;
        item
    }

    fn whole(product_id: &str) -> Value {
        item(product_id, ("quantity", json!(1)))
    }

    async fn page(server: &MockServer, asked: Value, items: Value, next: Value, times: u64) {
        Mock::given(method("POST"))
            .and(path(PATH))
            .and(header("authorization", "XBL3.0 x=1234567890;web-token"))
            .and(body_partial_json(json!({ "continuationToken": asked })))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({ "items": items, "continuationToken": next })),
            )
            .expect(times)
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn the_owned_console_games_of_every_page_are_kept_by_name() {
        let server = MockServer::start().await;
        page(
            &server,
            json!(null),
            json!([
                whole("bbb2"),
                whole("PPP1"),
                whole("UUU1"),
                item("XXX1", ("status", json!("Revoked"))),
                item("XXX2", ("sharingSource", json!("Shared"))),
                item("XXX3", ("acquisitionType", json!("Recurring"))),
                item("XXX4", ("productKind", json!("Durable"))),
                item("XXX5", ("trialData", json!({ "isTrial": true }))),
                { "status": "Active" },
                whole("../X"),
            ]),
            json!("more"),
            2,
        )
        .await;
        page(
            &server,
            json!("more"),
            json!([whole("AAA1")]),
            json!(null),
            2,
        )
        .await;
        let product = |name: &str, platform: &str| {
            json!({
                "ProductTitle": name, "AvailablePlatforms": [platform], "XboxTitleId": 5,
                "Image_Tile": { "URL": "//store-images.s-microsoft.com/image/tile" },
            })
        };
        Mock::given(method("POST"))
            .and(path("/v3/products"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "Products": {
                "AAA1": product("zebra Run", "XboxOne"),
                "BBB2": product("Apple Farm", "XboxSeriesX"),
                "PPP1": product("On a PC", "PC"),
                "UUU1": null,
            } })),
            )
            .mount(&server)
            .await;
        let folder = NewFolder::new("owned-library");
        let library = library(&server, &folder);
        let game = |product_id: &str, name: &str| OwnedGame {
            product_id: product_id.to_owned(),
            name: name.to_owned(),
            art: Some("/image/tile".to_owned()),
        };
        let expected = [game("BBB2", "Apple Farm"), game("AAA1", "zebra Run")];

        assert_eq!(library.refresh(&token()).await.unwrap(), expected);
        assert_eq!(library.kept(), expected);
        let details = DetailsStore::in_folder(&folder.0).load();
        assert_eq!(details["AAA1"].title_id, Some(5));
        assert!(!details.contains_key("PPP1"));

        // Only what the catalogue did not know is asked for again.
        assert_eq!(library.refresh(&token()).await.unwrap(), expected);
        let asked: Vec<Value> = server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|request| request.url.path() == "/v3/products")
            .map(|request| request.body_json::<Value>().unwrap()["Products"].clone())
            .collect();
        assert_eq!(asked.len(), 2);
        assert_eq!(asked[1], json!(["UUU1"]));
    }

    #[tokio::test]
    async fn a_refusal_leaves_the_games_of_before() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&server)
            .await;
        let folder = NewFolder::new("owned-refused");
        let library = library(&server, &folder);
        let game = |product_id: &str| OwnedGame {
            product_id: product_id.to_owned(),
            name: "A".to_owned(),
            art: None,
        };
        let kept = Kept {
            games: vec![game("AAA1"), game("../X")],
            others: BTreeSet::new(),
        };
        state_file::save(&folder.0.join(FILE_NAME), &kept).unwrap();

        assert_eq!(library.refresh(&token()).await, Err(ApiError::Refused));
        assert_eq!(library.kept(), [game("AAA1")]);
    }
}
