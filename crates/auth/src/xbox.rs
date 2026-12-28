//! The Xbox user token and the XSTS token.
//!
//! Both requests are ported from `xal-node` (see `NOTICE`), with the headers
//! the reference sends.

use std::{fmt, time::SystemTime};

use reqwest::header::{ACCEPT, CACHE_CONTROL, ORIGIN, REFERER, USER_AGENT};
use serde::Deserialize;
use serde_json::json;

use crate::{
    client::AuthClient,
    error::{AuthError, Service},
    secret::Secret,
    timestamp,
};

const USER_AUTHENTICATE_PATH: &str = "/user/authenticate";
const XSTS_AUTHORIZE_PATH: &str = "/xsts/authorize";

const CONTRACT_VERSION_HEADER: &str = "x-xbl-contract-version";
const CONTRACT_VERSION: &str = "1";
const CORRELATION_HEADER: &str = "ms-cv";
const CORRELATION_VALUE: &str = "0";
const XBOX_ORIGIN: &str = "https://www.xbox.com";
const XBOX_REFERER: &str = "https://www.xbox.com/";
/// The value the reference sends. Whether the service requires a browser
/// value is not known.
const REFERENCE_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

const USER_TOKEN_RELYING_PARTY: &str = "http://auth.xboxlive.com";
const USER_TOKEN_SITE_NAME: &str = "user.auth.xboxlive.com";
const SANDBOX_ID: &str = "RETAIL";
const TOKEN_TYPE: &str = "JWT";

const MAX_USER_HASH_LENGTH: usize = 128;
/// An XUID is a 64-bit number, so at most 20 digits.
const MAX_XUID_LENGTH: usize = 20;
/// Longer than any gamertag, with its suffix.
const MAX_GAMERTAG_LENGTH: usize = 40;

/// The service that an XSTS token is issued for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelyingParty {
    /// The Xbox web API. The token is the web token.
    Web,
    /// The streaming service. The token is exchanged for a streaming token.
    Gssv,
    /// The store's service of what an account owns (#252).
    Licensing,
}

impl RelyingParty {
    fn as_str(self) -> &'static str {
        match self {
            RelyingParty::Web => "http://xboxlive.com",
            RelyingParty::Gssv => "http://gssv.xboxlive.com/",
            RelyingParty::Licensing => "http://licensing.xboxlive.com",
        }
    }

    /// The name of the reply in a capture.
    fn capture_name(self) -> &'static str {
        match self {
            RelyingParty::Web => "xsts-token-web",
            RelyingParty::Gssv => "xsts-token-gssv",
            RelyingParty::Licensing => "xsts-token-licensing",
        }
    }
}

/// An Xbox user token or an XSTS token.
#[derive(Clone)]
pub struct XboxToken {
    /// The token value.
    pub token: Secret,
    /// The user hash that accompanies the token in a request.
    pub user_hash: String,
    /// The user's Xbox user ID, when the token's claims name it: an XSTS
    /// token for the Xbox web API does, a user token does not. It names
    /// the user, so it is never logged.
    pub xuid: Option<String>,
    /// The user's gamertag, from the same claims. Never logged either.
    pub gamertag: Option<String>,
    /// When the token stops working.
    pub not_after: SystemTime,
}

/// The user hash identifies the user, so only the expiry is shown.
impl fmt::Debug for XboxToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("XboxToken")
            .field("not_after", &self.not_after)
            .finish_non_exhaustive()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XboxTokenResponse {
    token: Secret,
    not_after: String,
    display_claims: DisplayClaims,
}

#[derive(Deserialize)]
struct DisplayClaims {
    xui: Vec<UserClaims>,
}

#[derive(Deserialize)]
struct UserClaims {
    uhs: String,
    xid: Option<String>,
    gtg: Option<String>,
}

impl XboxToken {
    fn from_response(service: Service, response: XboxTokenResponse) -> Result<Self, AuthError> {
        let invalid = |field| AuthError::InvalidField { service, field };

        let claims = response.display_claims.xui.into_iter().next();
        // An XUID goes into a request path later, so only digits are kept.
        let xuid = claims
            .as_ref()
            .and_then(|claims| claims.xid.clone())
            .filter(|xid| {
                (1..=MAX_XUID_LENGTH).contains(&xid.len())
                    && xid.bytes().all(|b| b.is_ascii_digit())
            });
        let gamertag = claims
            .as_ref()
            .and_then(|claims| claims.gtg.clone())
            .filter(|name| {
                (1..=MAX_GAMERTAG_LENGTH).contains(&name.chars().count())
                    && !name.chars().any(char::is_control)
            });
        let user_hash = claims
            .map(|claims| claims.uhs)
            // The hash goes into a request header later, so it must hold
            // nothing that could split or extend that header.
            .filter(|hash| {
                (1..=MAX_USER_HASH_LENGTH).contains(&hash.len())
                    && hash.bytes().all(|byte| byte.is_ascii_graphic())
            })
            .ok_or_else(|| invalid("DisplayClaims"))?;

        let not_after =
            timestamp::parse_utc(&response.not_after).ok_or_else(|| invalid("NotAfter"))?;

        Ok(Self {
            token: response.token,
            user_hash,
            xuid,
            gamertag,
            not_after,
        })
    }
}

impl AuthClient {
    /// Exchanges a Microsoft access token for an Xbox user token.
    pub async fn request_xbox_user_token(
        &self,
        access_token: &Secret,
    ) -> Result<XboxToken, AuthError> {
        const SERVICE: Service = Service::XboxUserAuth;

        let request = self
            .http
            .post(self.endpoints.url(SERVICE, USER_AUTHENTICATE_PATH))
            .header(CONTRACT_VERSION_HEADER, CONTRACT_VERSION)
            .header(CACHE_CONTROL, "no-cache")
            .header(ORIGIN, XBOX_ORIGIN)
            .header(REFERER, XBOX_REFERER)
            .json(&json!({
                "Properties": {
                    "AuthMethod": "RPS",
                    "RpsTicket": format!("d={}", access_token.expose()),
                    "SiteName": USER_TOKEN_SITE_NAME,
                },
                "RelyingParty": USER_TOKEN_RELYING_PARTY,
                "TokenType": TOKEN_TYPE,
            }));

        let reply = self.http.send(SERVICE, request).await?;
        self.capture("xbox-user-token", &reply);
        let token = XboxToken::from_response(SERVICE, reply.success_json()?)?;

        tracing::info!("Xbox user token issued");
        Ok(token)
    }

    /// Exchanges an Xbox user token for an XSTS token for one relying party.
    pub async fn request_xsts_token(
        &self,
        user_token: &XboxToken,
        relying_party: RelyingParty,
    ) -> Result<XboxToken, AuthError> {
        const SERVICE: Service = Service::XboxXsts;

        let request = self
            .http
            .post(self.endpoints.url(SERVICE, XSTS_AUTHORIZE_PATH))
            .header(CONTRACT_VERSION_HEADER, CONTRACT_VERSION)
            .header(CACHE_CONTROL, "no-cache")
            .header(ORIGIN, XBOX_ORIGIN)
            .header(REFERER, XBOX_REFERER)
            .header(ACCEPT, "*/*")
            .header(CORRELATION_HEADER, CORRELATION_VALUE)
            .header(USER_AGENT, REFERENCE_USER_AGENT)
            .json(&json!({
                "Properties": {
                    "SandboxId": SANDBOX_ID,
                    "UserTokens": [user_token.token.expose()],
                },
                "RelyingParty": relying_party.as_str(),
                "TokenType": TOKEN_TYPE,
            }));

        let reply = self.http.send(SERVICE, request).await?;
        self.capture(relying_party.capture_name(), &reply);
        let token = XboxToken::from_response(SERVICE, reply.success_json()?)?;

        tracing::info!(?relying_party, "XSTS token issued");
        Ok(token)
    }
}
