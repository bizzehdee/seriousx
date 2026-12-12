//! The consoles on the account.
//!
//! The request is ported from `xbox-xcloud-player` (see `NOTICE`).

use serde::{Deserialize, de::IgnoredAny};

use crate::{
    client::{Request, SignallingClient},
    error::SignallingError,
    text::{is_display_text, is_identifier},
};

const CONSOLES_PATH: &str = "/v6/servers/home";
const MAX_NAME_BYTES: usize = 256;
const MAX_IDENTIFIER_BYTES: usize = 64;

/// One console that the account can stream from.
///
/// Every text is checked when the list is read: none is empty, over-long or
/// holds a control character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Console {
    name: String,
    server_id: String,
    console_type: String,
    power_state: String,
}

/// The consoles that the service returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleList {
    /// The consoles, in the order of the service.
    pub consoles: Vec<Console>,
    /// Whether the service has more consoles than it sent. The client does
    /// not request them.
    pub more_available: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConsolesResponse {
    results: Vec<ConsoleResponse>,
    #[serde(default)]
    continuation_token: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConsoleResponse {
    device_name: String,
    server_id: String,
    console_type: String,
    power_state: String,
}

impl Console {
    /// The name the user gave the console.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The identifier that a session start names the console by.
    pub fn server_id(&self) -> &str {
        &self.server_id
    }

    /// The model of the console, in the words of the service.
    pub fn console_type(&self) -> &str {
        &self.console_type
    }

    /// The power state of the console, in the words of the service.
    pub fn power_state(&self) -> &str {
        &self.power_state
    }

    fn from_response(response: ConsoleResponse) -> Result<Self, SignallingError> {
        let invalid = |field| Err(SignallingError::InvalidField { field });

        if !is_display_text(&response.device_name, MAX_NAME_BYTES) {
            return invalid("results.deviceName");
        }
        if !is_identifier(&response.server_id, MAX_IDENTIFIER_BYTES) {
            return invalid("results.serverId");
        }
        if !is_identifier(&response.console_type, MAX_IDENTIFIER_BYTES) {
            return invalid("results.consoleType");
        }
        if !is_identifier(&response.power_state, MAX_IDENTIFIER_BYTES) {
            return invalid("results.powerState");
        }

        Ok(Self {
            name: response.device_name,
            server_id: response.server_id,
            console_type: response.console_type,
            power_state: response.power_state,
        })
    }
}

impl SignallingClient {
    /// Requests the consoles on the account.
    pub async fn consoles(&self) -> Result<ConsoleList, SignallingError> {
        let list = self
            .exchange(
                Request::Get {
                    path: CONSOLES_PATH,
                },
                |reply| {
                    self.capture("console-list", reply.body());
                    let response: ConsolesResponse = reply.success_json()?;
                    Ok(ConsoleList {
                        consoles: response
                            .results
                            .into_iter()
                            .map(Console::from_response)
                            .collect::<Result<_, _>>()?,
                        more_available: response.continuation_token.is_some(),
                    })
                },
            )
            .await?;

        tracing::info!(
            consoles = list.consoles.len(),
            more_available = list.more_available,
            "console list received"
        );
        Ok(list)
    }
}
