//! The drives of a console, with their free space (#255), from Xbox Live's
//! console command service.

use serde::Deserialize;
use serde_json::Value;
use seriousx_auth::XboxToken;

use crate::{
    console_command::{CommandError, ConsoleCommands},
    title_hub,
};

/// The most drives shown: a console takes three.
const MAX_DRIVES: usize = 4;
/// The most bytes that a drive's size is taken for.
const MAX_BYTES: f64 = 1e15;
/// With less free than this, a game may not fit: many are larger.
const LOW: u64 = 100_000_000_000;

/// A drive of a console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Drive {
    pub(crate) name: String,
    /// Whether the console installs games on it.
    pub(crate) is_default: bool,
    pub(crate) free: u64,
    pub(crate) total: u64,
}

impl Drive {
    /// Whether a game may not fit.
    pub(crate) fn is_low(&self) -> bool {
        self.free < LOW
    }
}

#[derive(Deserialize)]
struct Consoles {
    result: Option<Vec<Value>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Console {
    id: String,
    storage_devices: Option<Vec<Value>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    storage_device_name: Option<String>,
    #[serde(default)]
    is_default: bool,
    total_space_bytes: f64,
    free_space_bytes: f64,
}

/// The drives of the console `server_id`, the default one first.
pub(crate) async fn drives(
    commands: &ConsoleCommands,
    token: &XboxToken,
    server_id: &str,
) -> Result<Vec<Drive>, CommandError> {
    let consoles: Consoles = commands
        .list_of(token, "devices", ("includeStorageDevices", "true"))
        .await?;
    let console = consoles
        .result
        .unwrap_or_default()
        .into_iter()
        .filter_map(|console| serde_json::from_value::<Console>(console).ok())
        .find(|console| console.id.eq_ignore_ascii_case(server_id));
    let mut drives: Vec<Drive> = console
        .and_then(|console| console.storage_devices)
        .unwrap_or_default()
        .into_iter()
        .filter_map(drive)
        .collect();
    drives.sort_by_key(|drive| !drive.is_default);
    drives.truncate(MAX_DRIVES);
    Ok(drives)
}

/// The drive of `entry`; none with figures that cannot be.
fn drive(entry: Value) -> Option<Drive> {
    let entry: Entry = serde_json::from_value(entry).ok()?;
    let (free, total) = (entry.free_space_bytes, entry.total_space_bytes);
    if !(1.0..=MAX_BYTES).contains(&total) || !(0.0..=total).contains(&free) {
        return None;
    }
    Some(Drive {
        name: entry
            .storage_device_name
            .and_then(|name| title_hub::clean_name(&name))
            .unwrap_or_default(),
        is_default: entry.is_default,
        free: free as u64,
        total: total as u64,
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
    use crate::console_command::tests::{SERVER_ID, commands, token};

    fn device(name: &str, is_default: bool, free: f64, total: f64) -> Value {
        json!({
            "storageDeviceId": "1",
            "storageDeviceName": name,
            "isDefault": is_default,
            "freeSpaceBytes": free,
            "totalSpaceBytes": total,
            "isGen9Compatible": null,
        })
    }

    /// What the service's `consoles` give for the console.
    async fn found(consoles: Value) -> Result<Vec<Drive>, CommandError> {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/lists/devices"))
            .and(query_param("includeStorageDevices", "true"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "status": { "errorCode": "OK", "errorMessage": null },
                "result": consoles,
            })))
            .expect(1)
            .mount(&server)
            .await;
        drives(&commands(&server), &token(), SERVER_ID).await
    }

    #[tokio::test]
    async fn the_drives_are_those_of_the_console_the_default_first() {
        let drives = found(json!([
            { "id": "F4000000000000BB", "storageDevices": [device("Other", true, 1.0, 2.0)] },
            { "id": SERVER_ID.to_lowercase(), "storageDevices": [
                device("Extra", false, 5e10, 2e12),
                device("Internal", true, 2.5e11, 8e11),
            ] },
        ]))
        .await
        .unwrap();

        let names: Vec<_> = drives.iter().map(|drive| drive.name.as_str()).collect();
        assert_eq!(names, ["Internal", "Extra"]);
        assert_eq!(
            (drives[0].free, drives[0].total),
            (250_000_000_000, 800_000_000_000)
        );
        assert!(!drives[0].is_low());
        assert!(drives[1].is_low());
    }

    #[tokio::test]
    async fn figures_that_cannot_be_are_left_out() {
        let drives = found(json!([{ "id": SERVER_ID, "storageDevices": [
            device("More free than there is", true, 3.0, 2.0),
            device("Negative", true, -1.0, 2.0),
            device("Empty", true, 0.0, 0.0),
            device("Huge", true, 0.0, 1e30),
            { "storageDeviceName": "Nothing known" },
            device(" \u{7} ", false, 0.0, 2.0),
        ] }]))
        .await
        .unwrap();

        assert_eq!(drives.len(), 1);
        assert_eq!((drives[0].name.as_str(), drives[0].free), ("", 0));
    }

    #[tokio::test]
    async fn a_console_without_drives_or_not_listed_has_none() {
        for consoles in [json!(null), json!([]), json!([{ "id": SERVER_ID }])] {
            assert_eq!(found(consoles).await, Ok(Vec::new()));
        }
    }
}
