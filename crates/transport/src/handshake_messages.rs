//! The messages of the handshake.
//!
//! The texts, the fixed values and the client metadata packet are ported
//! from `xbox-xcloud-player` (see `NOTICE`). Each JSON text is written
//! from a struct, so that its keys keep the order of the reference.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Fixed values of the reference client. They are public and identify
/// the client software, not the user.
const HANDSHAKE_ID: &str = "be0bfc6d-1e83-4c8a-90ed-fa8601c5a179";
const ACCESS_KEY: &str = "4BDB3609-C1F1-4195-9B37-FEFF45DA8B8E";
const INSTALL_ID: &str = "c97d7ee0-73b2-4239-bf1d-9d805a338429";

const PROTOCOL_VERSION: &str = "messageV1";
pub(crate) const ACKNOWLEDGEMENT: &str = "HandshakeAck";
/// No message of the handshake is near this size.
const MAX_MESSAGE_BYTES: usize = 64 * 1024;

/// The report type of the client metadata packet.
const CLIENT_METADATA: u16 = 8;
/// The client has no touch screen; the reference sends at least one.
const MAX_TOUCH_POINTS: u8 = 1;
pub(crate) const CLIENT_METADATA_BYTES: usize = 15;

#[derive(Serialize)]
struct Hello<'a> {
    r#type: &'a str,
    version: &'a str,
    id: &'a str,
    cv: &'a str,
}

#[derive(Serialize)]
struct Envelope<'a> {
    r#type: &'a str,
    content: &'a str,
    id: &'a str,
    target: &'a str,
    cv: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Authorisation<'a> {
    message: &'a str,
    access_key: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GamepadChanged<'a> {
    message: &'a str,
    gamepad_index: u8,
    was_added: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyframeRequest<'a> {
    message: &'a str,
    ifr_requested: bool,
}

#[derive(Serialize)]
struct TransactionComplete<'a> {
    r#type: &'a str,
    content: &'a str,
    id: &'a str,
    cv: &'a str,
}

/// A message from the console on the message channel.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct Incoming {
    #[serde(rename = "type")]
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) target: Option<String>,
    #[serde(default)]
    pub(crate) id: Option<String>,
}

/// The JSON text of `value`. A struct of texts, numbers and flags always
/// has one, so a failure yields an empty message, which the console drops.
fn text(value: &impl Serialize) -> Vec<u8> {
    serde_json::to_vec(value).unwrap_or_default()
}

/// The first message on the message channel.
pub(crate) fn hello() -> Vec<u8> {
    text(&Hello {
        r#type: "Handshake",
        version: PROTOCOL_VERSION,
        id: HANDSHAKE_ID,
        cv: "0",
    })
}

/// The messages on the control channel, in the order of the reference:
/// the authorisation, then a gamepad that is added and removed.
pub(crate) fn control_messages() -> [Vec<u8>; 3] {
    let gamepad = |was_added| gamepad_changed(0, was_added);
    [
        text(&Authorisation {
            message: "authorizationRequest",
            access_key: ACCESS_KEY,
        }),
        gamepad(true),
        gamepad(false),
    ]
}

/// Tells the console on the control channel that the gamepad numbered
/// `index` was attached or detached (`sendGamepadState` of the reference).
pub fn gamepad_changed(index: u8, was_added: bool) -> Vec<u8> {
    text(&GamepadChanged {
        message: "gamepadChanged",
        gamepad_index: index,
        was_added,
    })
}

/// Asks the console for a keyframe on the control channel.
pub fn keyframe_request() -> Vec<u8> {
    text(&KeyframeRequest {
        message: "videoKeyframeRequested",
        ifr_requested: true,
    })
}

/// The configuration messages on the message channel. `new_id` gives the
/// identifier of each message.
pub(crate) fn configuration_messages(mut new_id: impl FnMut() -> String) -> Vec<Vec<u8>> {
    let install_id = format!(r#"{{"clientAppInstallId":"{INSTALL_ID}"}}"#);
    [
        (
            "/streaming/systemUi/configuration",
            r#"{"version":[0,2,0],"systemUis":[]}"#,
        ),
        (
            "/streaming/properties/clientappinstallidchanged",
            install_id.as_str(),
        ),
        (
            "/streaming/characteristics/orientationchanged",
            r#"{"orientation":0}"#,
        ),
        (
            "/streaming/characteristics/touchinputenabledchanged",
            r#"{"touchInputEnabled":false}"#,
        ),
        ("/streaming/characteristics/clientdevicecapabilities", "{}"),
        (
            "/streaming/characteristics/dimensionschanged",
            r#"{"horizontal":1920,"vertical":1080,"preferredWidth":1920,"preferredHeight":1080,"safeAreaLeft":0,"safeAreaTop":0,"safeAreaRight":1920,"safeAreaBottom":1080,"supportsCustomResolution":true}"#,
        ),
    ]
    .into_iter()
    .map(|(target, content)| {
        text(&Envelope {
            r#type: "Message",
            content,
            id: &new_id(),
            target,
            cv: "",
        })
    })
    .collect()
}

/// The first packet on the input channel. `elapsed` is the time since the
/// client started, which stands for the page time of the reference.
pub(crate) fn client_metadata(elapsed: Duration) -> [u8; CLIENT_METADATA_BYTES] {
    let mut packet = [0; CLIENT_METADATA_BYTES];
    packet[0..2].copy_from_slice(&CLIENT_METADATA.to_le_bytes());
    // Bytes 2 to 5 are the sequence number. The first packet has 0.
    packet[6..14].copy_from_slice(&(elapsed.as_secs_f64() * 1000.0).to_le_bytes());
    packet[14] = MAX_TOUCH_POINTS;
    packet
}

/// The type and the target of a message of the console, when it is a JSON
/// object with a type.
pub(crate) fn incoming(data: &[u8]) -> Option<Incoming> {
    if data.len() > MAX_MESSAGE_BYTES {
        return None;
    }
    serde_json::from_slice(data).ok()
}

/// The answer to the console's transaction `id` that takes it with no
/// result: the `content` is the JSON text of an empty text, as the
/// reference sends.
pub(crate) fn transaction_complete(id: &str) -> Vec<u8> {
    text(&TransactionComplete {
        r#type: "TransactionComplete",
        content: "\"\"",
        id,
        cv: "",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(bytes: &[u8]) -> &str {
        std::str::from_utf8(bytes).expect("the message is text")
    }

    #[test]
    fn the_hello_has_the_text_of_the_reference() {
        assert_eq!(
            string(&hello()),
            format!(
                r#"{{"type":"Handshake","version":"messageV1","id":"{HANDSHAKE_ID}","cv":"0"}}"#
            )
        );
    }

    #[test]
    fn the_control_messages_have_the_texts_of_the_reference() {
        let messages = control_messages();

        assert_eq!(
            string(&messages[0]),
            format!(r#"{{"message":"authorizationRequest","accessKey":"{ACCESS_KEY}"}}"#)
        );
        assert_eq!(
            string(&messages[1]),
            r#"{"message":"gamepadChanged","gamepadIndex":0,"wasAdded":true}"#
        );
        assert_eq!(
            string(&messages[2]),
            r#"{"message":"gamepadChanged","gamepadIndex":0,"wasAdded":false}"#
        );
    }

    #[test]
    fn the_keyframe_request_has_the_text_of_the_reference() {
        assert_eq!(
            string(&keyframe_request()),
            r#"{"message":"videoKeyframeRequested","ifrRequested":true}"#
        );
    }

    #[test]
    fn the_configuration_messages_wrap_a_json_text_each() {
        let mut next = 0;
        let messages = configuration_messages(|| {
            next += 1;
            format!("id-{next}")
        });

        assert_eq!(messages.len(), 6);
        assert_eq!(
            string(&messages[0]),
            r#"{"type":"Message","content":"{\"version\":[0,2,0],\"systemUis\":[]}","id":"id-1","target":"/streaming/systemUi/configuration","cv":""}"#
        );
        assert_eq!(
            string(&messages[4]),
            r#"{"type":"Message","content":"{}","id":"id-5","target":"/streaming/characteristics/clientdevicecapabilities","cv":""}"#
        );
        let targets: Vec<String> = messages
            .iter()
            .map(|message| incoming(message).unwrap().target.unwrap())
            .collect();
        assert_eq!(
            targets,
            [
                "/streaming/systemUi/configuration",
                "/streaming/properties/clientappinstallidchanged",
                "/streaming/characteristics/orientationchanged",
                "/streaming/characteristics/touchinputenabledchanged",
                "/streaming/characteristics/clientdevicecapabilities",
                "/streaming/characteristics/dimensionschanged",
            ]
        );
    }

    #[test]
    fn the_client_metadata_packet_has_the_layout_of_the_reference() {
        let packet = client_metadata(Duration::from_millis(1500));

        assert_eq!(packet[0..2], [8, 0]);
        assert_eq!(packet[2..6], [0, 0, 0, 0]);
        assert_eq!(packet[6..14], 1500.0f64.to_le_bytes());
        assert_eq!(packet[14], 1);
    }

    #[test]
    fn an_incoming_message_gives_its_type_target_and_id() {
        assert_eq!(
            incoming(br#"{"type":"HandshakeAck"}"#),
            Some(Incoming {
                kind: "HandshakeAck".to_owned(),
                target: None,
                id: None,
            })
        );
        assert_eq!(
            incoming(br#"{"type":"Message","target":"/a/b","content":"{}","id":"m-1"}"#),
            Some(Incoming {
                kind: "Message".to_owned(),
                target: Some("/a/b".to_owned()),
                id: Some("m-1".to_owned()),
            })
        );
        assert_eq!(incoming(b"not json"), None);
        assert_eq!(incoming(br#"{"target":"/a/b"}"#), None);
        assert_eq!(incoming(&vec![b' '; MAX_MESSAGE_BYTES + 1]), None);
    }

    #[test]
    fn a_transaction_is_completed_with_the_text_of_the_reference() {
        assert_eq!(
            string(&transaction_complete("t-7")),
            r#"{"type":"TransactionComplete","content":"\"\"","id":"t-7","cv":""}"#
        );
    }
}
