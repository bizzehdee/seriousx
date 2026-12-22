//! The art of games from Microsoft's public store catalogue (#240,
//! [record](../../../docs/decisions/library.md)), for the games that
//! TitleHub has none for.
//!
//! A request holds store product IDs and no token. Nothing of it or of its
//! answer is logged beyond the status: they say what the user plays.

use std::collections::HashMap;

use serde::Deserialize;
use seriousx_auth::{AuthError, Endpoints, Http, Service};

const SERVICE: Service = Service::MicrosoftStoreCatalog;
const PATH: &str = "/v7.0/products";
/// The most products in one request. The catalogue answers with up to
/// about 24 KB for each, and the HTTP layer takes 1 MiB.
const MAX_BATCH: usize = 20;
/// The kinds of image taken for a game's art, best first.
const ART_KINDS: [&str; 3] = ["BoxArt", "Poster", "Tile"];

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Answer {
    #[serde(default)]
    products: Vec<Product>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Product {
    product_id: String,
    #[serde(default)]
    localized_properties: Vec<Localized>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Localized {
    #[serde(default)]
    images: Vec<Image>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Image {
    image_purpose: Option<String>,
    uri: Option<String>,
}

/// Asks the store catalogue for art.
pub(crate) struct StoreCatalog {
    http: Http,
    endpoints: Endpoints,
}

impl StoreCatalog {
    /// A client for the production service.
    pub(crate) fn new() -> Result<Self, AuthError> {
        Ok(Self {
            http: Http::new()?,
            endpoints: Endpoints::production(),
        })
    }

    /// Sends every request to `base_url`, for a test's local server.
    #[cfg(test)]
    pub(crate) fn with_base_url(
        mut self,
        base_url: &str,
    ) -> Result<Self, seriousx_auth::InvalidEndpoint> {
        self.endpoints = self.endpoints.with_base_url(SERVICE, base_url)?;
        Ok(self)
    }

    /// The art's URL for each of `products`, store product IDs, by ID. A
    /// product without art is left out, and so is every product of a batch
    /// that was not answered.
    pub(crate) async fn images(&self, products: &[&str]) -> HashMap<String, String> {
        let mut found = HashMap::new();
        for batch in products.chunks(MAX_BATCH) {
            let mut url = self.endpoints.url(SERVICE, PATH);
            url.query_pairs_mut()
                .append_pair("bigIds", &batch.join(","))
                .append_pair("market", "US")
                .append_pair("languages", "en-US")
                .append_pair("fieldsTemplate", "Browse");
            let answer = match self.http.send(SERVICE, self.http.get(url)).await {
                Ok(reply) if reply.status.is_success() => reply.json::<Answer>().ok(),
                Ok(reply) => {
                    tracing::info!(
                        status = reply.status.as_u16(),
                        "the store catalogue gave no images"
                    );
                    None
                }
                Err(error) => {
                    tracing::info!(%error, "the store catalogue could not be asked");
                    None
                }
            };
            for product in answer.map(|answer| answer.products).unwrap_or_default() {
                if let Some(url) = art_url(&product) {
                    found.insert(product.product_id, url);
                }
            }
        }
        found
    }
}

/// The URL of `product`'s art: the first image of the best kind. The
/// catalogue writes its URLs without a scheme.
fn art_url(product: &Product) -> Option<String> {
    let images = || {
        product
            .localized_properties
            .iter()
            .flat_map(|localized| &localized.images)
    };
    let uri = ART_KINDS.iter().find_map(|kind| {
        images()
            .find(|image| image.image_purpose.as_deref() == Some(kind))
            .and_then(|image| image.uri.as_deref())
    })?;
    Some(if uri.starts_with("//") {
        format!("https:{uri}")
    } else {
        uri.to_owned()
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path, query_param},
    };

    use super::*;

    fn product(id: &str, images: serde_json::Value) -> serde_json::Value {
        json!({ "ProductId": id, "LocalizedProperties": [{ "Images": images }] })
    }

    #[tokio::test]
    async fn the_best_picture_of_each_product_is_given_without_a_token() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(PATH))
            .and(query_param("bigIds", "BOX,POSTER,NONE"))
            .and(query_param("market", "US"))
            .and(query_param("fieldsTemplate", "Browse"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "Products": [
                product("BOX", json!([
                    { "ImagePurpose": "Poster", "Uri": "//images.example/poster" },
                    { "ImagePurpose": "BoxArt", "Uri": "//images.example/box" }
                ])),
                product("POSTER", json!([
                    { "ImagePurpose": "Logo", "Uri": "//images.example/logo" },
                    { "ImagePurpose": "Poster", "Uri": "https://images.example/poster" }
                ])),
                product("NONE", json!([{ "ImagePurpose": "Logo", "Uri": "//images.example/logo" }])),
            ] })))
            .expect(1)
            .mount(&server)
            .await;
        let catalog = StoreCatalog::new()
            .unwrap()
            .with_base_url(&server.uri())
            .unwrap();

        let found = catalog.images(&["BOX", "POSTER", "NONE"]).await;

        assert_eq!(found.len(), 2);
        assert_eq!(found["BOX"], "https://images.example/box");
        assert_eq!(found["POSTER"], "https://images.example/poster");
        let requests = server.received_requests().await.unwrap();
        assert!(!requests[0].headers.contains_key("authorization"));
    }

    #[tokio::test]
    async fn products_are_asked_for_in_batches_and_a_failed_one_gives_none() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(query_param("bigIds", "LAST"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "Products": [
                product("LAST", json!([{ "ImagePurpose": "Tile", "Uri": "//images.example/tile" }]))
            ] })),
            )
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(503))
            .with_priority(10)
            .expect(1)
            .mount(&server)
            .await;
        let catalog = StoreCatalog::new()
            .unwrap()
            .with_base_url(&server.uri())
            .unwrap();
        let mut products = vec!["FIRST"; MAX_BATCH];
        products.push("LAST");

        let found = catalog.images(&products).await;

        assert_eq!(found.keys().collect::<Vec<_>>(), ["LAST"]);
    }
}
