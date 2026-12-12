//! The xHome streaming token.
//!
//! The request is ported from `xal-node` (see `NOTICE`).

use std::time::Duration;

use reqwest::{Url, header::CACHE_CONTROL};
use serde::Deserialize;
use serde_json::json;

use crate::{
    client::AuthClient,
    error::{AuthError, Service},
    secret::Secret,
    xbox::XboxToken,
};

const LOGIN_PATH: &str = "/v2/login/user";
const OFFERING_ID: &str = "xhome";
const CLIENT_HEADER: &str = "x-gssv-client";
const CLIENT_VALUE: &str = "XboxComBrowser";
const CACHE_CONTROL_VALUE: &str = "no-store, must-revalidate, no-cache";

const SERVICE: Service = Service::XhomeStreaming;
const MAX_REGION_NAME_LENGTH: usize = 64;

/// The token for the streaming API, with the regions that serve it.
#[derive(Debug, Clone)]
pub struct StreamingToken {
    /// The token value.
    pub token: Secret,
    /// How long the token is valid, from the time of the response.
    pub expires_in: Duration,
    /// The regions of the streaming service. Never empty.
    pub regions: Vec<Region>,
}

/// One region of the streaming service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    /// The name of the region.
    pub name: String,
    /// The base address of the streaming API in the region. Always `https`.
    pub base_uri: Url,
    /// Whether the service marks the region as the default.
    pub is_default: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StreamingTokenResponse {
    gs_token: Secret,
    duration_in_seconds: u64,
    offering_settings: OfferingSettings,
}

#[derive(Deserialize)]
struct OfferingSettings {
    regions: Vec<RegionResponse>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegionResponse {
    name: String,
    base_uri: String,
    is_default: bool,
}

impl StreamingToken {
    /// Returns the first region that the service marks as the default.
    pub fn default_region(&self) -> Option<&Region> {
        self.regions.iter().find(|region| region.is_default)
    }

    fn from_response(response: StreamingTokenResponse) -> Result<Self, AuthError> {
        let invalid = |field| AuthError::InvalidField {
            service: SERVICE,
            field,
        };

        if response.duration_in_seconds == 0 {
            return Err(invalid("durationInSeconds"));
        }
        if response.offering_settings.regions.is_empty() {
            return Err(invalid("offeringSettings.regions"));
        }

        let regions = response
            .offering_settings
            .regions
            .into_iter()
            .map(|region| {
                let printable = region.name.bytes().all(|byte| (0x20..0x7f).contains(&byte));
                if !(1..=MAX_REGION_NAME_LENGTH).contains(&region.name.len()) || !printable {
                    return Err(invalid("offeringSettings.regions.name"));
                }
                // Later requests send the streaming token to this address,
                // so it must not be reachable without encryption.
                let base_uri = Url::parse(&region.base_uri)
                    .ok()
                    .filter(|url| url.scheme() == "https")
                    .ok_or_else(|| invalid("offeringSettings.regions.baseUri"))?;
                Ok(Region {
                    name: region.name,
                    base_uri,
                    is_default: region.is_default,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self {
            token: response.gs_token,
            expires_in: Duration::from_secs(response.duration_in_seconds),
            regions,
        })
    }
}

impl AuthClient {
    /// Exchanges the XSTS token for the streaming service into an xHome
    /// streaming token.
    pub async fn request_streaming_token(
        &self,
        gssv_token: &XboxToken,
    ) -> Result<StreamingToken, AuthError> {
        let request = self
            .http
            .post(self.endpoints.url(SERVICE, LOGIN_PATH))
            .header(CACHE_CONTROL, CACHE_CONTROL_VALUE)
            .header(CLIENT_HEADER, CLIENT_VALUE)
            .json(&json!({
                "token": gssv_token.token.expose(),
                "offeringId": OFFERING_ID,
            }));

        let reply = self.http.send(SERVICE, request).await?;
        self.capture("streaming-token", &reply);
        let token = StreamingToken::from_response(reply.success_json()?)?;

        tracing::info!(
            expires_in_secs = token.expires_in.as_secs(),
            regions = token.regions.len(),
            "streaming token issued"
        );
        Ok(token)
    }
}
