//! The names of cloud games, and where their art is, from the public Game
//! Pass catalogue (#236, #237,
//! [record](../../../docs/decisions/cloud-gaming.md)).
//!
//! A request holds store product IDs, no token and nothing about the user.
//! Nothing of it or of its answer is logged beyond the status: they say
//! what the user may play.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::{Value, json};
use seriousx_auth::{AuthError, Endpoints, Http, InvalidEndpoint, Service};

use crate::{
    game_art,
    game_details::{GameDetails, Genre, Players},
    title_hub,
};

const SERVICE: Service = Service::GamePassCatalog;
const PATH: &str = "/v3/products";
/// The most products in one request. The catalogue answers with about
/// 10 KB for each, and the HTTP layer takes 1 MiB.
const MAX_BATCH: usize = 50;
/// The set of fields that holds the names and the art.
const HYDRATION: &str = "RemoteHighSapphire0";
/// The headers that the catalogue was asked with in the record.
const HEADERS: [(&str, &str); 3] = [
    ("ms-cv", "0"),
    ("calling-app-name", "Xbox Cloud Gaming Web"),
    ("calling-app-version", "21.0.0"),
];

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Answer {
    /// Some products are null, or have no name.
    #[serde(default)]
    products: HashMap<String, Option<Product>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Product {
    product_title: Option<String>,
    #[serde(rename = "Image_Tile")]
    tile: Option<Image>,
    #[serde(rename = "Image_Poster")]
    poster: Option<Image>,
    /// Its genres.
    categories: Option<Vec<String>>,
    attributes: Option<Vec<Attribute>>,
    available_platforms: Option<Vec<String>>,
    /// A number, or one as text.
    xbox_title_id: Option<Value>,
}

/// Something that the catalogue says a game has or can do.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Attribute {
    name: Option<String>,
}

/// The attribute of a game made for the Xbox Series X and S.
const OPTIMISED: &str = "ConsoleGen9Optimized";
/// The platform of a game that plays on an Xbox One.
const XBOX_ONE: &str = "XboxOne";
/// What the name of every console's platform starts with.
const CONSOLE: &str = "Xbox";

#[derive(Deserialize)]
struct Image {
    #[serde(rename = "URL")]
    url: Option<String>,
}

/// What the catalogue knows of a game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CatalogGame {
    pub(crate) name: Option<String>,
    /// The path of its art on the image server.
    pub(crate) art: Option<String>,
    /// Whether it plays on a console (#252).
    pub(crate) console: bool,
    /// What the library's filter uses (#247).
    pub(crate) details: GameDetails,
}

impl From<Product> for CatalogGame {
    fn from(product: Product) -> Self {
        // The tile, else the poster.
        let art = [product.tile, product.poster]
            .into_iter()
            .find_map(|image| game_art::image_path(&image?.url?));
        let attributes: Vec<String> = product
            .attributes
            .unwrap_or_default()
            .into_iter()
            .filter_map(|attribute| attribute.name)
            .collect();
        let title_id = product.xbox_title_id.and_then(|id| match id {
            Value::String(id) => id.trim().parse().ok(),
            id => id.as_u64().and_then(|id| u32::try_from(id).ok()),
        });
        let platforms = product.available_platforms.unwrap_or_default();
        let details = GameDetails {
            title_id: title_id.filter(|id| *id != 0),
            genres: product
                .categories
                .unwrap_or_default()
                .iter()
                .filter_map(|name| Genre::from_catalog(name))
                .collect(),
            players: attributes
                .iter()
                .filter_map(|name| Players::from_attribute(name))
                .collect(),
            optimised: attributes.iter().any(|name| name == OPTIMISED),
            xbox_one: platforms.iter().any(|name| name == XBOX_ONE),
        };
        Self {
            name: product
                .product_title
                .and_then(|title| title_hub::clean_name(&title)),
            art,
            console: platforms.iter().any(|name| name.starts_with(CONSOLE)),
            details,
        }
    }
}

/// Asks the Game Pass catalogue for games.
pub(crate) struct GameCatalog {
    http: Http,
    endpoints: Endpoints,
}

impl GameCatalog {
    /// A client for the production service.
    pub(crate) fn new() -> Result<Self, AuthError> {
        Ok(Self {
            http: Http::new()?,
            endpoints: Endpoints::production(),
        })
    }

    /// Sends every request to `base_url`, for a test's local server.
    pub(crate) fn with_base_url(mut self, base_url: &str) -> Result<Self, InvalidEndpoint> {
        self.endpoints = self.endpoints.with_base_url(SERVICE, base_url)?;
        Ok(self)
    }

    /// What the catalogue knows of `products`, store product IDs, by ID. A
    /// product that it does not know is left out, and so is every product of
    /// a batch that was not answered.
    pub(crate) async fn games(&self, products: &[&str]) -> HashMap<String, CatalogGame> {
        let mut games = HashMap::new();
        for batch in products.chunks(MAX_BATCH) {
            let mut url = self.endpoints.url(SERVICE, PATH);
            url.query_pairs_mut()
                .append_pair("market", "US")
                .append_pair("language", "en-US")
                .append_pair("hydration", HYDRATION);
            let request = HEADERS
                .iter()
                .fold(self.http.post(url), |request, (name, value)| {
                    request.header(*name, *value)
                })
                .json(&json!({ "Products": batch }));
            let answer = match self.http.send(SERVICE, request).await {
                Ok(reply) => reply.success_json::<Answer>(),
                Err(error) => Err(error),
            };
            match answer {
                Ok(answer) => games.extend(
                    answer
                        .products
                        .into_iter()
                        .filter_map(|(id, product)| Some((id, product?.into()))),
                ),
                Err(error) => {
                    tracing::info!(%error, "the Game Pass catalogue gave no games");
                }
            }
        }
        games
    }
}

#[cfg(test)]
mod tests {
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_json, method, path, query_param},
    };

    use super::*;

    fn catalog(server: &MockServer) -> GameCatalog {
        GameCatalog::new()
            .unwrap()
            .with_base_url(&server.uri())
            .unwrap()
    }

    fn named(name: &str) -> CatalogGame {
        CatalogGame {
            name: Some(name.to_owned()),
            ..CatalogGame::default()
        }
    }

    #[tokio::test]
    async fn names_are_cleaned_and_asked_for_without_a_token() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(PATH))
            .and(query_param("market", "US"))
            .and(query_param("language", "en-US"))
            .and(query_param("hydration", HYDRATION))
            .and(body_json(
                json!({ "Products": ["9AAA", "9BBB", "9CCC", "9DDD"] }),
            ))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "Products": {
                "9AAA": {
                    "ProductTitle": " Contoso\nRacing ",
                    "Image_Tile": { "URL": "//elsewhere.example/image/tile" },
                    "Image_Poster": { "URL": "//store-images.s-microsoft.com/image/poster" },
                },
                "9BBB": {
                    "ProductTitle": null,
                    "Categories": [
                        "Racing & flying",
                        "Not a genre yet",
                        "Multi-player Online Battle Arena",
                    ],
                    "Attributes": [
                        { "Name": "SinglePlayer", "LocalizedName": "Single player" },
                        { "Name": "60fps" },
                        { "Name": null },
                        { "Name": "SharedSplitScreen" },
                        { "Name": "ConsoleGen9Optimized" },
                    ],
                    "AvailablePlatforms": ["XboxSeriesX", "XboxOne"],
                    "XboxTitleId": "4294967295",
                    "Image_Tile": { "URL": "https://store-images.s-microsoft.com/image/tile" },
                    "Image_Poster": { "URL": "//store-images.s-microsoft.com/image/poster" },
                },
                "9CCC": null,
                "9DDD": { "ProductTitle": " \u{7} " },
            } })),
            )
            .expect(1)
            .mount(&server)
            .await;

        let games = catalog(&server)
            .games(&["9AAA", "9BBB", "9CCC", "9DDD"])
            .await;

        assert_eq!(
            games,
            HashMap::from([
                (
                    "9AAA".to_owned(),
                    CatalogGame {
                        art: Some("/image/poster".to_owned()),
                        ..named("ContosoRacing")
                    }
                ),
                (
                    "9BBB".to_owned(),
                    CatalogGame {
                        art: Some("/image/tile".to_owned()),
                        console: true,
                        details: GameDetails {
                            genres: vec![Genre::RacingFlying, Genre::Moba],
                            players: vec![Players::Single, Players::SplitScreen],
                            optimised: true,
                            xbox_one: true,
                            title_id: Some(u32::MAX),
                        },
                        ..CatalogGame::default()
                    }
                ),
                ("9DDD".to_owned(), CatalogGame::default()),
            ])
        );
        let requests = server.received_requests().await.unwrap();
        assert!(!requests[0].headers.contains_key("authorization"));
    }

    #[tokio::test]
    async fn fifty_are_asked_for_at_a_time_and_a_failed_batch_leaves_the_others() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(body_json(json!({ "Products": ["LAST"] })))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({ "Products": { "LAST": { "ProductTitle": "Fabrikam Quest" } } }),
            ))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(body_json(json!({ "Products": vec!["FIRST"; 50] })))
            .respond_with(ResponseTemplate::new(503))
            .expect(1)
            .mount(&server)
            .await;
        let mut products = vec!["FIRST"; 50];
        products.push("LAST");

        let games = catalog(&server).games(&products).await;

        assert_eq!(
            games,
            HashMap::from([("LAST".to_owned(), named("Fabrikam Quest"))])
        );
    }
}
