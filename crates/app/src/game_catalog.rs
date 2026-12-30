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
/// The market and language of the names that the library shows.
const LIBRARY: (&str, &str) = ("US", "en-US");
/// The longest price shown.
const MAX_PRICE_CHARS: usize = 24;
/// The Game Pass plan for a PC only, which has no console games.
const PC_PLAN: &str = "CFQ7TTC0KGQ8";
/// The set of fields that holds the names, the art and the prices.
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
    /// Read only where a price is wanted, so that a form that changes does
    /// not take the names with it.
    anonymous_price: Option<Value>,
    /// The Game Pass plans that have the game, by their product IDs.
    pass_metadata_by_pass_product_id: Option<Value>,
}

/// The price for anybody.
#[derive(Deserialize)]
struct AnonymousPrice {
    #[serde(rename = "MSRP")]
    usual: Option<Amount>,
    /// None without a sale.
    #[serde(rename = "SalePrice")]
    sale: Option<Amount>,
}

#[derive(Deserialize)]
struct Amount {
    #[serde(rename = "formattedValue")]
    text: String,
    value: f64,
    #[serde(rename = "currencyCode")]
    currency: Option<String>,
}

impl Amount {
    /// It as the catalogue writes it, such as "£54.99"; none for a text that
    /// is no price. A sign that the client's font lacks gives way to the
    /// currency's code: "₩67,000" is "67,000 KRW".
    fn text(&self) -> Option<String> {
        let text: String = title_hub::clean_name(&self.text)?
            .chars()
            .map(|letter| match letter {
                '\u{ffe5}' => '¥',
                // The Arabic marks within a number.
                '\u{66b}' => '.',
                '\u{66c}' => ',',
                other => other,
            })
            .collect();
        let text = if text.chars().all(can_draw) {
            text
        } else {
            let code = self.currency.as_deref()?;
            let is_code = code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase());
            let number: String = text.chars().filter(|letter| can_draw(*letter)).collect();
            let number = number.trim_matches(|letter: char| !letter.is_ascii_digit());
            is_code.then(|| format!("{number} {code}"))?
        };
        let is_price = text.chars().count() <= MAX_PRICE_CHARS
            && text.chars().any(|letter| letter.is_ascii_digit());
        is_price.then_some(text)
    }
}

/// Whether the client's own font has `letter`, of those in prices.
fn can_draw(letter: char) -> bool {
    matches!(letter, ' '..='~' | '\u{a0}'..='\u{17f}' | '€' | '₪' | '₫')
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

/// A price lower than the usual one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sale {
    /// The usual price.
    pub(crate) before: String,
    /// How many percent less the game costs, rounded, and at most 99.
    pub(crate) off: u8,
}

/// What a game costs anybody in the store (#290).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Price {
    Free,
    /// As the store writes it in the country's money.
    Costs {
        now: String,
        /// While the game is on sale.
        sale: Option<Sale>,
    },
    NotSold,
    /// The catalogue did not say, or not in a form that the client knows.
    Unknown,
}

impl Price {
    /// The price in `value`, the catalogue's own. Whatever is not
    /// understood is unknown, and never free.
    fn read(value: Option<Value>) -> Self {
        let Some(Ok(price)) = value.map(serde_json::from_value::<AnonymousPrice>) else {
            return Self::Unknown;
        };
        let (now, before) = match (price.sale, price.usual) {
            (None, None) => return Self::NotSold,
            (Some(sale), usual) => (sale, usual),
            (None, Some(usual)) => (usual, None),
        };
        if now.value == 0.0 {
            return Self::Free;
        }
        match now.text().filter(|_| now.value > 0.0) {
            Some(text) => Self::Costs {
                sale: before
                    .filter(|before| before.value > now.value)
                    .and_then(|before| {
                        let off = (1.0 - now.value / before.value) * 100.0;
                        Some(Sale {
                            before: before.text()?,
                            off: off.round().min(99.0) as u8,
                        })
                    }),
                now: text,
            },
            None => Self::Unknown,
        }
    }
}

/// What the store has to say of a game (#290).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) game: CatalogGame,
    pub(crate) price: Price,
    /// Whether a Game Pass plan for a console has it.
    pub(crate) game_pass: bool,
}

impl From<Product> for Offer {
    fn from(mut product: Product) -> Self {
        let price = Price::read(product.anonymous_price.take());
        let plans = product.pass_metadata_by_pass_product_id.take();
        let game_pass = plans
            .as_ref()
            .and_then(Value::as_object)
            .is_some_and(|plans| plans.keys().any(|plan| plan != PC_PLAN));
        Self {
            game: product.into(),
            price,
            game_pass,
        }
    }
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
            let answer = self.ask(batch, LIBRARY).await;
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

    /// What `products`, at most [`MAX_BATCH`] store product IDs, cost in
    /// the country `market`, by ID, with the names in `language` where there
    /// are any (#290). A product that it does not know is left out.
    pub(crate) async fn offers(
        &self,
        products: &[&str],
        market: &str,
        language: &str,
    ) -> Result<HashMap<String, Offer>, AuthError> {
        let products = &products[..products.len().min(MAX_BATCH)];
        let place = (market, language);
        let answer = match self.ask(products, place).await {
            // It timed out at first for some countries, and answered then.
            Err(AuthError::UnexpectedStatus { status, .. }) if status >= 500 => {
                self.ask(products, place).await?
            }
            answer => answer?,
        };
        let known = answer.products.into_iter();
        Ok(known
            .filter_map(|(id, product)| Some((id, product?.into())))
            .collect())
    }

    async fn ask(
        &self,
        products: &[&str],
        (market, language): (&str, &str),
    ) -> Result<Answer, AuthError> {
        let mut url = self.endpoints.url(SERVICE, PATH);
        url.query_pairs_mut()
            .append_pair("market", market)
            .append_pair("language", language)
            .append_pair("hydration", HYDRATION);
        let request = HEADERS
            .iter()
            .fold(self.http.post(url), |request, (name, value)| {
                request.header(*name, *value)
            })
            .json(&json!({ "Products": products }));
        self.http.send(SERVICE, request).await?.success_json()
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

    #[test]
    fn a_price_is_told_from_free_from_not_sold_and_from_not_known() {
        let amount = |text: &str, value: f64| json!({ "formattedValue": text, "value": value });
        let price = |usual, sale| Price::read(Some(json!({ "MSRP": usual, "SalePrice": sale })));
        let costs = |now: &str, sale: Option<(&str, u8)>| Price::Costs {
            now: now.to_owned(),
            sale: sale.map(|(before, off)| Sale {
                before: before.to_owned(),
                off,
            }),
        };
        let none = Value::Null;

        assert_eq!(
            price(amount("£54.99", 54.99), none.clone()),
            costs("£54.99", None)
        );
        assert_eq!(
            price(amount("69,99 €", 69.99), amount("23,09 €", 23.09)),
            costs("23,09 €", Some(("69,99 €", 67)))
        );
        for (usual, sale, off) in [(10.0, 9.0, 10), (1000.0, 1.0, 99), (1000.0, 999.0, 0)] {
            let price = price(amount("£2", usual), amount("£1", sale));
            assert_eq!(price, costs("£1", Some(("£2", off))));
        }
        assert_eq!(
            price(amount("£5.00", 5.0), amount("£5.00", 5.0)),
            costs("£5.00", None),
            "no sale"
        );
        assert_eq!(price(amount("£0.00", 0.0), none.clone()), Price::Free);
        assert_eq!(
            price(amount("£5.00", 5.0), amount("£0.00", 0.0)),
            Price::Free
        );
        assert_eq!(price(none.clone(), none.clone()), Price::NotSold);
        for odd in [
            None,
            Some(none.clone()),
            Some(json!("£5.00")),
            Some(json!({ "MSRP": { "formattedValue": "£5.00" } })),
            Some(json!({ "MSRP": amount("", 5.0) })),
            Some(json!({ "MSRP": amount("ask", 5.0) })),
            Some(json!({ "MSRP": amount("£5.00", -5.0) })),
            Some(json!({ "MSRP": amount(&"5".repeat(25), 5.0) })),
        ] {
            assert_eq!(Price::read(odd.clone()), Price::Unknown, "{odd:?}");
        }
    }

    #[test]
    fn a_price_whose_sign_the_font_lacks_has_the_currencys_code() {
        for (text, code, wanted) in [
            ("1\u{a0}749,00 Kč", "CZK", Some("1\u{a0}749,00 Kč")),
            ("1.339.900 ₫", "VND", Some("1.339.900 ₫")),
            ("\u{ffe5}8,360", "JPY", Some("¥8,360")),
            ("₩67,000", "KRW", Some("67,000 KRW")),
            ("1\u{a0}540,00 ₴", "UAH", Some("1\u{a0}540,00 UAH")),
            (
                "\u{202a}ر.س.\u{200f}\u{200e} 2٬430٫00\u{202c}",
                "SAR",
                Some("2,430.00 SAR"),
            ),
            ("₩67,000", "won", None),
            ("₩", "KRW", None),
        ] {
            let amount = Amount {
                text: text.to_owned(),
                value: 1.0,
                currency: Some(code.to_owned()),
            };
            assert_eq!(amount.text().as_deref(), wanted, "{text}");
        }
    }

    #[tokio::test]
    async fn a_service_that_timed_out_is_asked_for_the_offers_once_more() {
        for (times, had) in [(1, true), (2, false)] {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .respond_with(ResponseTemplate::new(504))
                .up_to_n_times(times)
                .mount(&server)
                .await;
            Mock::given(method("POST"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "Products": {} })))
                .mount(&server)
                .await;

            let offers = catalog(&server).offers(&["9AAA"], "GB", "en").await;

            assert_eq!(offers.is_ok(), had);
            assert_eq!(server.received_requests().await.unwrap().len(), 2);
        }
    }

    #[tokio::test]
    async fn offers_are_asked_for_in_a_country_and_without_a_token() {
        let server = MockServer::start().await;
        let usual = json!({ "formattedValue": "£5.00", "value": 5.0 });
        Mock::given(method("POST"))
            .and(path(PATH))
            .and(query_param("market", "GB"))
            .and(query_param("language", "fr"))
            .and(body_json(json!({ "Products": ["9AAA", "9BBB", "9CCC"] })))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "Products": {
                "9AAA": {
                    "ProductTitle": "Contoso Racing",
                    "AnonymousPrice": { "MSRP": usual, "SalePrice": null },
                    "PassMetadataByPassProductId": { "CFQ7TTC0KGQ8": {}, "OTHER": {} },
                },
                "9BBB": {
                    "ProductTitle": "Fabrikam Quest",
                    "PassMetadataByPassProductId": { "CFQ7TTC0KGQ8": {} },
                },
                "9CCC": null,
            } })),
            )
            .expect(1)
            .mount(&server)
            .await;

        let offers = catalog(&server)
            .offers(&["9AAA", "9BBB", "9CCC"], "GB", "fr")
            .await
            .unwrap();

        assert_eq!(
            offers,
            HashMap::from([
                (
                    "9AAA".to_owned(),
                    Offer {
                        game: named("Contoso Racing"),
                        price: Price::Costs {
                            now: "£5.00".to_owned(),
                            sale: None,
                        },
                        game_pass: true,
                    }
                ),
                (
                    "9BBB".to_owned(),
                    Offer {
                        game: named("Fabrikam Quest"),
                        price: Price::Unknown,
                        game_pass: false,
                    }
                ),
            ])
        );
        let requests = server.received_requests().await.unwrap();
        assert!(!requests[0].headers.contains_key("authorization"));
    }
}
