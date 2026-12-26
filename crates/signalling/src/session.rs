//! The start of a streaming session on a console, or in the cloud.
//!
//! The request is ported from `xbox-xcloud-player` (see `NOTICE`).

use serde::Deserialize;
use serde_json::json;

use crate::{
    client::{Request, SignallingClient},
    console::Console,
    error::SignallingError,
    session_path::SessionPath,
};

const PLAY_PATH: &str = "/v5/sessions/home/play";
const CLOUD_PLAY_PATH: &str = "/v5/sessions/cloud/play";
const MAX_TITLE_ID_BYTES: usize = 64;

// The settings are those of the reference. Its locale is an option with
// this default; its time zone offset is this constant.
const NANO_VERSION: &str = "V3;WebrtcTransport.dll";
const LOCALE: &str = "en-US";
const TIMEZONE_OFFSET_MINUTES: i32 = 120;
const SDK_TYPE: &str = "web";
const OS_NAME: &str = "windows";

/// A streaming session that the service started.
#[derive(Debug)]
pub struct Session {
    path: SessionPath,
}

impl Session {
    /// The path of the session on the streaming service, with its leading
    /// `/`.
    pub fn path(&self) -> &str {
        self.path.as_str()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartResponse {
    session_path: String,
}

impl SignallingClient {
    /// Asks the service to start a session on `console`.
    ///
    /// The session is not ready when this returns.
    pub async fn start_session(&self, console: &Console) -> Result<Session, SignallingError> {
        self.start(PLAY_PATH, "", console.server_id()).await
    }

    /// Asks Xbox Cloud Gaming to start a session of the game `title_id`
    /// (#234). The client must be one of [`SignallingClient::for_cloud`].
    ///
    /// The session is not ready when this returns.
    pub async fn start_cloud_session(&self, title_id: &str) -> Result<Session, SignallingError> {
        if !is_title_id(title_id) {
            return Err(SignallingError::InvalidTitleId);
        }
        self.start(CLOUD_PLAY_PATH, title_id, "").await
    }

    async fn start(
        &self,
        path: &str,
        title_id: &str,
        server_id: &str,
    ) -> Result<Session, SignallingError> {
        let body = json!({
            "clientSessionId": "",
            "titleId": title_id,
            "systemUpdateGroup": "",
            "settings": {
                "nanoVersion": NANO_VERSION,
                "enableOptionalDataCollection": false,
                "enableTextToSpeech": false,
                "highContrast": 0,
                "locale": LOCALE,
                "useIceConnection": false,
                "timezoneOffsetMinutes": TIMEZONE_OFFSET_MINUTES,
                "sdkType": SDK_TYPE,
                "osName": OS_NAME,
            },
            "serverId": server_id,
            "fallbackRegionNames": [],
        });
        let request = Request::Post { path, body: &body };

        let session = self
            .exchange(request, |reply| {
                self.capture("session-start", reply.body());
                let response: StartResponse = reply.success_json()?;
                let path = SessionPath::new(&response.session_path).ok_or(
                    SignallingError::InvalidField {
                        field: "sessionPath",
                    },
                )?;
                Ok(Session { path })
            })
            .await?;

        tracing::info!("session requested");
        Ok(session)
    }
}

/// Whether `value` can be a cloud game's title ID: 1 to 64 letters, digits,
/// `-` and `_`. It becomes a part of request paths.
pub(crate) fn is_title_id(value: &str) -> bool {
    (1..=MAX_TITLE_ID_BYTES).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}
