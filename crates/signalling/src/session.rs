//! The start of a streaming session on a console.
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

// The settings are those of the reference. Its locale is an option with
// this default; its time zone offset is this constant.
const NANO_VERSION: &str = "V3;WebrtcTransport.dll";
const LOCALE: &str = "en-US";
const TIMEZONE_OFFSET_MINUTES: i32 = 120;
const SDK_TYPE: &str = "web";
const OS_NAME: &str = "windows";

/// A streaming session that the service started on a console.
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
        let body = json!({
            "clientSessionId": "",
            "titleId": "",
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
            "serverId": console.server_id(),
            "fallbackRegionNames": [],
        });
        let request = Request::Post {
            path: PLAY_PATH,
            body: &body,
        };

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
