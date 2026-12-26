//! The streaming tokens: one for the consoles of the account, and one for
//! Xbox Cloud Gaming.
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
const CLIENT_HEADER: &str = "x-gssv-client";
const CLIENT_VALUE: &str = "XboxComBrowser";
const CACHE_CONTROL_VALUE: &str = "no-store, must-revalidate, no-cache";

const MAX_REGION_NAME_LENGTH: usize = 64;

/// Whether `name` can be the name of a region: up to 64 printable ASCII
/// characters.
pub fn is_region_name(name: &str) -> bool {
    (1..=MAX_REGION_NAME_LENGTH).contains(&name.len())
        && name.bytes().all(|byte| (0x20..0x7f).contains(&byte))
}

/// What a streaming token gives access to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offering {
    /// The consoles of the account.
    Home,
    /// Xbox Cloud Gaming.
    Cloud,
}

/// A service that issues streaming tokens, and the offering it is asked for.
#[derive(Clone, Copy)]
struct Login {
    service: Service,
    offering_id: &'static str,
    /// The name of the reply for the capture.
    exchange: &'static str,
}

const HOME: Login = Login {
    service: Service::XhomeStreaming,
    offering_id: "xhome",
    exchange: "streaming-token",
};
const CLOUD: Login = Login {
    service: Service::XcloudStreaming,
    offering_id: "xgpuweb",
    exchange: "cloud-streaming-token",
};
const CLOUD_FREE: Login = Login {
    service: Service::XcloudFreeStreaming,
    offering_id: "xgpuwebf2p",
    exchange: "cloud-streaming-token",
};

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

    fn from_response(
        response: StreamingTokenResponse,
        service: Service,
    ) -> Result<Self, AuthError> {
        let invalid = |field| AuthError::InvalidField { service, field };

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
                if !is_region_name(&region.name) {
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
    /// Exchanges the XSTS token for the streaming service into a streaming
    /// token for `offering`.
    ///
    /// An account that Xbox Cloud Gaming refuses may still play its free
    /// games, so those are asked for next. An error of
    /// [`Service::XcloudFreeStreaming`] therefore means that both refused.
    pub async fn request_streaming_token(
        &self,
        gssv_token: &XboxToken,
        offering: Offering,
    ) -> Result<StreamingToken, AuthError> {
        match offering {
            Offering::Home => self.log_in(gssv_token, HOME).await,
            Offering::Cloud => match self.log_in(gssv_token, CLOUD).await {
                Err(AuthError::UnexpectedStatus { status, .. }) if refuses_account(status) => {
                    tracing::info!(status, "cloud gaming refused; asking for its free games");
                    self.log_in(gssv_token, CLOUD_FREE).await
                }
                outcome => outcome,
            },
        }
    }

    async fn log_in(
        &self,
        gssv_token: &XboxToken,
        login: Login,
    ) -> Result<StreamingToken, AuthError> {
        let request = self
            .http
            .post(self.endpoints.url(login.service, LOGIN_PATH))
            .header(CACHE_CONTROL, CACHE_CONTROL_VALUE)
            .header(CLIENT_HEADER, CLIENT_VALUE)
            .json(&json!({
                "token": gssv_token.token.expose(),
                "offeringId": login.offering_id,
            }));

        let reply = self.http.send(login.service, request).await?;
        self.capture(login.exchange, &reply);
        let token = StreamingToken::from_response(reply.success_json()?, login.service)?;

        tracing::info!(
            offering = login.offering_id,
            expires_in_secs = token.expires_in.as_secs(),
            regions = token.regions.len(),
            "streaming token issued"
        );
        Ok(token)
    }
}

/// Whether `status` says that the account may not use the offering. 401 is
/// about the token and 429 about the number of requests, so neither says
/// anything about the account.
fn refuses_account(status: u16) -> bool {
    (400..500).contains(&status) && !matches!(status, 401 | 429)
}
