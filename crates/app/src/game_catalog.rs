//! The names of cloud games from the public Game Pass catalogue (#236,
//! [record](../../../docs/decisions/cloud-gaming.md)).
//!
//! A request holds store product IDs, no token and nothing about the user.
//! Nothing of it or of its answer is logged beyond the status: they say
//! what the user may play.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::json;
use seriousx_auth::{AuthError, Endpoints, Http, InvalidEndpoint, Service};

use crate::title_hub;

const SERVICE: Service = Service::GamePassCatalog;
const PATH: &str = "/v3/products";
/// The most products in one request. The catalogue answers with about
/// 10 KB for each, and the HTTP layer takes 1 MiB.
const MAX_BATCH: usize = 50;
/// The set of fields that holds the names.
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
}

/// Asks the Game Pass catalogue for names.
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

    /// The name of each of `products`, store product IDs, by ID. A product
    /// without a name is left out, and so is every product of a batch that
    /// was not answered.
    pub(crate) async fn names(&self, products: &[&str]) -> HashMap<String, String> {
        let mut names = HashMap::new();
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
                Ok(answer) => {
                    names.extend(answer.products.into_iter().filter_map(|(id, product)| {
                        let name = title_hub::clean_name(&product?.product_title?)?;
                        Some((id, name))
                    }));
                }
                Err(error) => {
                    tracing::info!(%error, "the Game Pass catalogue gave no names");
                }
            }
        }
        names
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
                "9AAA": { "ProductTitle": " Contoso\nRacing ", "Image_Tile": { "URL": "//x" } },
                "9BBB": { "ProductTitle": null },
                "9CCC": null,
                "9DDD": { "ProductTitle": " \u{7} " },
            } })),
            )
            .expect(1)
            .mount(&server)
            .await;

        let names = catalog(&server)
            .names(&["9AAA", "9BBB", "9CCC", "9DDD"])
            .await;

        assert_eq!(
            names,
            HashMap::from([("9AAA".to_owned(), "ContosoRacing".to_owned())])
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

        let names = catalog(&server).names(&products).await;

        assert_eq!(
            names,
            HashMap::from([("LAST".to_owned(), "Fabrikam Quest".to_owned())])
        );
    }
}
