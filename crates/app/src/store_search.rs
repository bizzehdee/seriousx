//! Finding games in Microsoft's store, with their prices (#290,
//! [record](../../../docs/decisions/store.md)): the store catalogue finds
//! them, and the Game Pass catalogue says what they are and cost.
//!
//! No request holds a token. What the user looks for and what was found are
//! never logged and never kept.

use std::collections::HashMap;

use serde::Deserialize;
use seriousx_auth::{AuthError, Endpoints, Http, Service};
use seriousx_signalling::is_product_id;

use crate::game_catalog::{GameCatalog, Offer, Price};

const SERVICE: Service = Service::MicrosoftStoreCatalog;
const SEARCH: &str = "/v7.0/productFamilies/autosuggest";
const PRODUCTS: &str = "/v7.0/products";
/// The most that the catalogue finds. With fewer games than this, the rest
/// were add-ons, whose games are looked for.
const MOST_FOUND: usize = 10;
/// The longest text looked for.
const MAX_TEXT_CHARS: usize = 100;
/// What the catalogue calls a game; add-ons are of other types.
const GAME: &str = "Game";
/// How an add-on's game is related to it.
const PARENT: &str = "addOnParent";
/// The catalogue finds a name by its start, and many start so.
const ARTICLE: &str = "the ";

/// A game that the store has for a console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoreGame {
    /// The store's product ID, in capitals.
    pub(crate) product_id: String,
    pub(crate) name: String,
    /// The path of its art on the image server.
    pub(crate) art: Option<String>,
    pub(crate) price: Price,
    /// Whether a Game Pass plan for a console has it.
    pub(crate) game_pass: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Found {
    #[serde(default)]
    results: Vec<Family>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Family {
    #[serde(default)]
    products: Vec<Suggestion>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Suggestion {
    product_id: String,
    #[serde(rename = "Type")]
    kind: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AddOns {
    #[serde(default)]
    products: Vec<AddOn>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AddOn {
    #[serde(default)]
    market_properties: Vec<Market>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Market {
    /// Null for some.
    related_products: Option<Vec<Related>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Related {
    related_product_id: Option<String>,
    relationship_type: Option<String>,
}

/// Looks for games in the store.
pub(crate) struct StoreSearch {
    http: Http,
    endpoints: Endpoints,
    catalog: GameCatalog,
}

impl StoreSearch {
    /// A client for the production services.
    pub(crate) fn new() -> Result<Self, AuthError> {
        Ok(Self {
            http: Http::new()?,
            endpoints: Endpoints::production(),
            catalog: GameCatalog::new()?,
        })
    }

    /// Sends every request to `base_url`, for a test's local server.
    #[cfg(test)]
    fn with_base_url(mut self, base_url: &str) -> Self {
        self.endpoints = self.endpoints.with_base_url(SERVICE, base_url).unwrap();
        self.catalog = self.catalog.with_base_url(base_url).unwrap();
        self
    }

    /// The console games whose names are like `text`, the best first, with
    /// what they cost in the country `market` and with names in `language`
    /// where there are any.
    pub(crate) async fn find(
        &self,
        text: &str,
        market: &str,
        language: &str,
    ) -> Result<Vec<StoreGame>, AuthError> {
        let text: String = text.trim().chars().take(MAX_TEXT_CHARS).collect();
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let place = (market, language);
        let mut found = self.suggestions(&text, place).await?;
        if found.is_empty() && !text.to_lowercase().starts_with(ARTICLE) {
            found = self.suggestions(&format!("{ARTICLE}{text}"), place).await?;
        }
        let (games, add_ons): (Vec<Suggestion>, Vec<Suggestion>) = found
            .into_iter()
            .partition(|one| one.kind.as_deref() == Some(GAME));
        let mut ids = Vec::new();
        add_new(&mut ids, games.into_iter().map(|game| game.product_id));
        if ids.len() < MOST_FOUND && !add_ons.is_empty() {
            let add_ons: Vec<String> = add_ons.into_iter().map(|one| one.product_id).collect();
            // The games found show without them.
            match self.games_of(&add_ons, place).await {
                Ok(parents) => add_new(&mut ids, parents.into_iter()),
                Err(error) if ids.is_empty() => return Err(error),
                Err(error) => tracing::info!(%error, "the games of add-ons were not found"),
            }
        }
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let asked: Vec<&str> = ids.iter().map(String::as_str).collect();
        let offers = self.catalog.offers(&asked, market, language).await?;
        Ok(in_order(&ids, offers))
    }

    /// What the catalogue finds for `text`, games and add-ons, the best
    /// first.
    async fn suggestions(
        &self,
        text: &str,
        (market, language): (&str, &str),
    ) -> Result<Vec<Suggestion>, AuthError> {
        let mut url = self.endpoints.url(SERVICE, SEARCH);
        url.query_pairs_mut()
            .append_pair("query", text)
            .append_pair("market", market)
            .append_pair("languages", language)
            .append_pair("productFamilyNames", "Games")
            .append_pair("platformdependencyname", "windows.xbox");
        let reply = self.http.send(SERVICE, self.http.get(url)).await?;
        let found: Found = reply.success_json()?;
        Ok(found
            .results
            .into_iter()
            .flat_map(|family| family.products)
            .filter(|one| is_product_id(&one.product_id))
            .collect())
    }

    /// The product IDs of the games that `add_ons` belong to.
    async fn games_of(
        &self,
        add_ons: &[String],
        (market, language): (&str, &str),
    ) -> Result<Vec<String>, AuthError> {
        let mut url = self.endpoints.url(SERVICE, PRODUCTS);
        url.query_pairs_mut()
            .append_pair("bigIds", &add_ons.join(","))
            .append_pair("market", market)
            .append_pair("languages", language);
        let reply = self.http.send(SERVICE, self.http.get(url)).await?;
        let known: AddOns = reply.success_json()?;
        Ok(known
            .products
            .into_iter()
            .flat_map(|add_on| add_on.market_properties)
            .flat_map(|market| market.related_products.unwrap_or_default())
            .filter(|related| related.relationship_type.as_deref() == Some(PARENT))
            .filter_map(|related| related.related_product_id)
            .collect())
    }
}

/// Adds to `ids` those of `more` that it lacks and that are product IDs, in
/// capitals.
fn add_new(ids: &mut Vec<String>, more: impl Iterator<Item = String>) {
    for id in more.filter(|id| is_product_id(id)) {
        let id = id.to_ascii_uppercase();
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
}

/// The games of `offers` that have a name and are for a console, in the order
/// of `ids`.
fn in_order(ids: &[String], offers: HashMap<String, Offer>) -> Vec<StoreGame> {
    let mut offers: HashMap<String, Offer> = offers
        .into_iter()
        .map(|(id, offer)| (id.to_ascii_uppercase(), offer))
        .collect();
    ids.iter()
        .filter_map(|id| {
            let offer = offers.remove(id).filter(|offer| offer.game.console)?;
            Some(StoreGame {
                product_id: id.clone(),
                name: offer.game.name?,
                art: offer.game.art,
                price: offer.price,
                game_pass: offer.game_pass,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_json, method, path, query_param},
    };

    use super::*;

    fn store(server: &MockServer) -> StoreSearch {
        StoreSearch::new().unwrap().with_base_url(&server.uri())
    }

    /// Answers a search for `text` with `found`, IDs and types.
    async fn suggest(server: &MockServer, text: &str, found: &[(&str, &str)]) {
        let families: Vec<Value> = found
            .iter()
            .map(|(id, kind)| {
                json!({
                    "ProductFamilyName": "Games",
                    "Products": [{ "ProductId": id, "Type": kind, "Title": "unused" }],
                })
            })
            .collect();
        Mock::given(method("GET"))
            .and(path(SEARCH))
            .and(query_param("query", text))
            .and(query_param("market", "GB"))
            .and(query_param("languages", "fr"))
            .and(query_param("platformdependencyname", "windows.xbox"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({ "Results": families, "TotalResultCount": 1 })),
            )
            .expect(1)
            .mount(server)
            .await;
    }

    /// Answers the request for the offers of `asked`, each for `platform`.
    async fn offer(server: &MockServer, asked: &[&str], platform: &str) {
        let products: serde_json::Map<String, Value> = asked
            .iter()
            .map(|id| {
                let product = json!({
                    "ProductTitle": format!("Game {id}"),
                    "AvailablePlatforms": [platform],
                    "AnonymousPrice": { "MSRP": { "formattedValue": "£5.00", "value": 5 } },
                });
                ((*id).to_owned(), product)
            })
            .collect();
        Mock::given(method("POST"))
            .and(path("/v3/products"))
            .and(query_param("market", "GB"))
            .and(query_param("language", "fr"))
            .and(body_json(json!({ "Products": asked })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "Products": products })))
            .expect(1)
            .mount(server)
            .await;
    }

    async fn add_ons(server: &MockServer, ids: &str, answer: ResponseTemplate) {
        Mock::given(method("GET"))
            .and(path(PRODUCTS))
            .and(query_param("bigIds", ids))
            .and(query_param("market", "GB"))
            .respond_with(answer)
            .expect(1)
            .mount(server)
            .await;
    }

    async fn ids(server: &MockServer, text: &str) -> Vec<String> {
        let games = store(server).find(text, "GB", "fr").await.unwrap();
        games.into_iter().map(|game| game.product_id).collect()
    }

    #[tokio::test]
    async fn games_come_in_the_order_of_the_search_and_without_a_token() {
        let server = MockServer::start().await;
        suggest(
            &server,
            "conto",
            &[
                ("9zzz", GAME),
                ("../X", GAME),
                ("9AAA", GAME),
                ("9ZZZ", GAME),
            ],
        )
        .await;
        offer(&server, &["9ZZZ", "9AAA"], "XboxOne").await;

        let games = store(&server).find("  conto ", "GB", "fr").await.unwrap();

        assert_eq!(
            games[0],
            StoreGame {
                product_id: "9ZZZ".to_owned(),
                name: "Game 9ZZZ".to_owned(),
                art: None,
                price: Price::Costs {
                    now: "£5.00".to_owned(),
                    before: None,
                },
                game_pass: false,
            }
        );
        assert_eq!(games.len(), 2);
        assert_eq!(games[1].product_id, "9AAA");
        for request in server.received_requests().await.unwrap() {
            assert!(!request.headers.contains_key("authorization"));
        }
    }

    #[tokio::test]
    async fn the_game_of_an_add_on_follows_the_games() {
        let server = MockServer::start().await;
        suggest(
            &server,
            "conto",
            &[("ADD1", "Durable"), ("9AAA", GAME), ("ADD2", "Consumable")],
        )
        .await;
        let related =
            |id: &str, how: &str| json!({ "RelatedProductId": id, "RelationshipType": how });
        let answer = json!({ "Products": [
            { "MarketProperties": [{ "RelatedProducts": [
                related("BUNDLE", "Bundle"), related("9BBB", PARENT), related("9AAA", PARENT),
            ] }] },
            { "MarketProperties": [{ "RelatedProducts": null }] },
            {},
        ] });
        let answer = ResponseTemplate::new(200).set_body_json(answer);
        add_ons(&server, "ADD1,ADD2", answer).await;
        offer(&server, &["9AAA", "9BBB"], "XboxSeriesX").await;

        assert_eq!(ids(&server, "conto").await, ["9AAA", "9BBB"]);
    }

    #[tokio::test]
    async fn games_show_also_when_their_add_ons_cannot_be_asked_about() {
        let server = MockServer::start().await;
        suggest(&server, "conto", &[("ADD1", "Durable"), ("9AAA", GAME)]).await;
        add_ons(&server, "ADD1", ResponseTemplate::new(500)).await;
        offer(&server, &["9AAA"], "XboxOne").await;

        assert_eq!(ids(&server, "conto").await, ["9AAA"]);
    }

    #[tokio::test]
    async fn nothing_found_is_tried_once_more_with_the_article() {
        let server = MockServer::start().await;
        suggest(&server, "quest", &[]).await;
        suggest(&server, "the quest", &[("9AAA", GAME)]).await;
        offer(&server, &["9AAA"], "XboxOne").await;
        assert_eq!(ids(&server, "quest").await, ["9AAA"]);

        let server = MockServer::start().await;
        suggest(&server, "The end", &[]).await;
        assert_eq!(ids(&server, "The end").await, [""; 0]);
    }

    #[tokio::test]
    async fn what_is_not_for_a_console_is_left_out() {
        let server = MockServer::start().await;
        suggest(&server, "conto", &[("9AAA", GAME)]).await;
        offer(&server, &["9AAA"], "PC").await;

        assert_eq!(ids(&server, "conto").await, [""; 0]);
    }

    #[tokio::test]
    async fn an_empty_text_asks_nothing() {
        let server = MockServer::start().await;

        assert_eq!(ids(&server, " \t ").await, [""; 0]);
        assert!(server.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_refusal_of_either_catalogue_is_an_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        assert!(store(&server).find("conto", "GB", "fr").await.is_err());

        let server = MockServer::start().await;
        suggest(&server, "conto", &[("9AAA", GAME)]).await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        assert!(store(&server).find("conto", "GB", "fr").await.is_err());
    }

    /// Asks the real services, for a check by hand that they still answer in
    /// this form.
    #[tokio::test]
    #[ignore = "asks Microsoft's services"]
    async fn the_real_store_finds_games() {
        for text in ["civilization", "halo", "witcher"] {
            let found = StoreSearch::new().unwrap().find(text, "GB", "en").await;
            let games = found.unwrap();
            assert!(!games.is_empty(), "{text}");
            assert!(games.iter().any(|game| game.art.is_some()));
            let priced = |game: &StoreGame| matches!(game.price, Price::Costs { .. });
            assert!(games.iter().any(priced), "{text}: {games:?}");
        }
    }
}
