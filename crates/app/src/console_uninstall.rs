//! Uninstalling a game from a console (#253,
//! [record](../../../docs/decisions/install.md)).
//!
//! It deletes the game, so it acts only on the entry of a list read just
//! before. Nothing of the list is logged: it says what the user plays.

use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use seriousx_auth::XboxToken;

use crate::{
    console_command::{CommandError, ConsoleCommands},
    console_library::{INSTALLED_LIST, Installed},
    text,
};

/// How often, and how many times, the console's list is read until the game
/// is gone from it.
const GONE_EVERY: Duration = Duration::from_secs(2);
const GONE_TRIES: usize = 15;

/// Why a game was not uninstalled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UninstallError {
    /// The console does not list it. Nothing was sent.
    NotThere,
    /// It is there more than once, or has no usable ID. Nothing was sent.
    WhichCopy,
    /// The console took the command and still lists the game.
    StillThere,
    Command(CommandError),
}

impl From<CommandError> for UninstallError {
    fn from(error: CommandError) -> Self {
        Self::Command(error)
    }
}

impl UninstallError {
    pub(crate) fn line(self) -> &'static str {
        match self {
            Self::NotThere => text::uninstall_not_there(),
            Self::WhichCopy => text::uninstall_which_copy(),
            Self::StillThere => text::uninstall_still_there(),
            Self::Command(error) => match error {
                CommandError::RemoteOff => text::uninstall_remote_off(),
                CommandError::NotFound => text::uninstall_not_found(),
                CommandError::NotPaired => text::uninstall_not_paired(),
                CommandError::Refused => text::uninstall_refused(),
                CommandError::Unreachable => text::uninstall_unreachable(),
                CommandError::NoToken => text::uninstall_no_token(),
            },
        }
    }
}

/// How an uninstall stands, for the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UninstallState {
    Running,
    Failed(UninstallError),
}

/// An entry of the console's list, as far as it names one copy.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Copy {
    one_store_product_id: Option<String>,
    storage_device_id: Option<String>,
    unique_id: Option<String>,
}

impl Copy {
    /// The ID of this copy: braces are round both parts.
    fn instance(&self) -> Option<String> {
        let drive = uuid_of(self.storage_device_id.as_deref()?)?;
        let unique = uuid_of(self.unique_id.as_deref()?)?;
        Some(format!("{{{drive}}}#{{{unique}}}"))
    }
}

/// `text` when it is a UUID without braces, and not the empty one.
fn uuid_of(text: &str) -> Option<&str> {
    let id = uuid::Uuid::try_parse(text).ok()?;
    (text.len() == 36 && !id.is_nil()).then_some(text)
}

/// The copies of the game `product_id` that the console `server_id` lists.
async fn copies(
    commands: &ConsoleCommands,
    token: &XboxToken,
    server_id: &str,
    product_id: &str,
) -> Result<Vec<Value>, CommandError> {
    let installed: Installed = commands.list(token, server_id, INSTALLED_LIST).await?;
    let mut entries = installed.result.unwrap_or_default();
    entries.retain(|entry| {
        entry["oneStoreProductId"]
            .as_str()
            .is_some_and(|id| id.eq_ignore_ascii_case(product_id))
    });
    Ok(entries)
}

/// Uninstalls the game `product_id` from the console `server_id`: reads its
/// list, sends the command once for the one copy there, and waits until the
/// list no longer has it.
pub(crate) async fn uninstall(
    commands: &ConsoleCommands,
    token: &XboxToken,
    server_id: &str,
    product_id: &str,
) -> Result<(), UninstallError> {
    let instance = match copies(commands, token, server_id, product_id)
        .await?
        .as_slice()
    {
        [] => return Err(UninstallError::NotThere),
        [copy] => serde_json::from_value::<Copy>(copy.clone())
            .ok()
            .filter(|copy| copy.one_store_product_id.is_some())
            .and_then(|copy| copy.instance())
            .ok_or(UninstallError::WhichCopy)?,
        _ => return Err(UninstallError::WhichCopy),
    };
    commands
        .send_and_wait(
            token,
            server_id,
            "UninstallPackage",
            json!([{ "instanceId": instance }]),
        )
        .await?;
    for _ in 0..GONE_TRIES {
        // A list that cannot be read says nothing.
        if let Ok(copies) = copies(commands, token, server_id, product_id).await
            && copies.is_empty()
        {
            return Ok(());
        }
        tokio::time::sleep(GONE_EVERY).await;
    }
    Err(UninstallError::StillThere)
}

#[cfg(test)]
mod tests {
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_partial_json, method, path},
    };

    use super::*;
    use crate::console_command::{
        COMMANDS_PATH,
        tests::{SERVER_ID, commands, token},
    };

    const DRIVE: &str = "11111111-2222-3333-4444-555555555555";
    const UNIQUE: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";

    fn entry(product_id: &str, drive: &str, unique: &str) -> Value {
        json!({ "oneStoreProductId": product_id, "storageDeviceId": drive, "uniqueId": unique })
    }

    async fn lists(server: &MockServer, entries: Value, times: Option<u64>) {
        let mock = Mock::given(method("GET"))
            .and(path("/lists/installedApps"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({ "status": { "errorCode": "OK" }, "result": entries })),
            );
        match times {
            Some(times) => mock.up_to_n_times(times).mount(server).await,
            None => mock.mount(server).await,
        }
    }

    async fn takes(server: &MockServer, code: &str, times: u64) {
        Mock::given(method("POST"))
            .and(path(COMMANDS_PATH))
            .and(body_partial_json(json!({
                "type": "Shell", "command": "UninstallPackage", "linkedXboxId": SERVER_ID,
                "parameters": [{ "instanceId": format!("{{{DRIVE}}}#{{{UNIQUE}}}") }],
            })))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({ "status": { "errorCode": code } })),
            )
            .expect(times)
            .mount(server)
            .await;
    }

    async fn asked(server: &MockServer) -> Result<(), UninstallError> {
        uninstall(&commands(server), &token(), SERVER_ID, "AAA1").await
    }

    #[tokio::test]
    async fn the_one_copy_is_uninstalled_once_and_waited_for() {
        let server = MockServer::start().await;
        let other = entry("BBB2", DRIVE, "99999999-bbbb-cccc-dddd-eeeeeeeeeeee");
        let both = json!([other, entry("aaa1", DRIVE, UNIQUE)]);
        // Before the command, and once more after it.
        lists(&server, both, Some(2)).await;
        lists(&server, json!([other]), None).await;
        takes(&server, "OK", 1).await;
        assert_eq!(asked(&server).await, Ok(()));
    }

    #[tokio::test]
    async fn nothing_is_sent_when_the_copy_is_not_certain() {
        let nil = "00000000-0000-0000-0000-000000000000";
        for (entries, error) in [
            (json!([]), UninstallError::NotThere),
            (
                json!([entry("BBB2", DRIVE, UNIQUE)]),
                UninstallError::NotThere,
            ),
            (
                json!([entry("AAA1", DRIVE, UNIQUE), entry("AAA1", UNIQUE, DRIVE)]),
                UninstallError::WhichCopy,
            ),
            (
                json!([entry("AAA1", DRIVE, nil)]),
                UninstallError::WhichCopy,
            ),
            (
                json!([entry("AAA1", "}#", UNIQUE)]),
                UninstallError::WhichCopy,
            ),
            (
                json!([{ "oneStoreProductId": "AAA1" }]),
                UninstallError::WhichCopy,
            ),
        ] {
            let server = MockServer::start().await;
            lists(&server, entries, None).await;
            takes(&server, "OK", 0).await;
            assert_eq!(asked(&server).await, Err(error));
        }
    }

    #[tokio::test]
    async fn a_refusal_says_why() {
        let server = MockServer::start().await;
        lists(&server, json!([entry("AAA1", DRIVE, UNIQUE)]), None).await;
        takes(&server, "RemoteManagementDisabled", 1).await;
        assert_eq!(
            asked(&server).await,
            Err(UninstallError::Command(CommandError::RemoteOff))
        );
        // The list itself is refused.
        let server = MockServer::start().await;
        takes(&server, "OK", 0).await;
        assert_eq!(
            asked(&server).await,
            Err(UninstallError::Command(CommandError::Refused))
        );
    }
}
