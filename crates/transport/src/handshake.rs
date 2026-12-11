//! The handshake with the console after the data channels open.
//!
//! The order of the messages is ported from `xbox-xcloud-player` (see
//! `NOTICE`).

use std::time::{Duration, Instant};

use seriousx_core::{Channel, Transport, TransportError, TransportEvent};
use uuid::Uuid;

use crate::handshake_messages::{
    ACKNOWLEDGEMENT, client_metadata, configuration_messages, control_messages, hello, incoming,
    transaction_complete,
};

/// The target of the console's message that ends the session, which the
/// console sends when, for example, it is used in person.
const SERVER_DISCONNECT: &str = "/streaming/sessionLifetimeManagement/serverInitiatedDisconnect";

/// How often the reference asks for a keyframe on the control channel.
pub const KEYFRAME_INTERVAL: Duration = Duration::from_secs(5);

/// The client's side of the handshake.
///
/// Give it every event of the transport. It sends on the transport when a
/// step of the handshake is due.
pub struct Handshake {
    started: Instant,
    control_open: bool,
    input_open: bool,
    acknowledged: bool,
    complete: bool,
    ended_by_console: bool,
}

impl Handshake {
    /// `started` is the time the client's clock counts from in the client
    /// metadata packet.
    pub fn new(started: Instant) -> Self {
        Self {
            started,
            control_open: false,
            input_open: false,
            acknowledged: false,
            complete: false,
            ended_by_console: false,
        }
    }

    /// Whether the console asked to end the session.
    pub fn ended_by_console(&self) -> bool {
        self.ended_by_console
    }

    /// Whether everything of the handshake is sent.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// Reads one event and sends what it makes due. Returns true when this
    /// event completed the handshake.
    pub fn handle<T: Transport>(
        &mut self,
        transport: &mut T,
        event: &TransportEvent,
        now: Instant,
    ) -> Result<bool, TransportError> {
        match event {
            TransportEvent::ChannelOpen(Channel::Message) => {
                transport.send(Channel::Message, &hello())?;
                tracing::info!("handshake sent");
            }
            TransportEvent::ChannelOpen(Channel::Control) => self.control_open = true,
            TransportEvent::ChannelOpen(Channel::Input) => self.input_open = true,
            TransportEvent::ChannelMessage {
                channel: Channel::Message,
                data,
            } => match incoming(data) {
                Some(message) if message.kind == ACKNOWLEDGEMENT => self.acknowledged = true,
                Some(message) if message.target.as_deref() == Some(SERVER_DISCONNECT) => {
                    // The reference answers before it closes, so that the
                    // console's transaction completes.
                    let id = message.id.as_deref().unwrap_or_default();
                    transport.send(Channel::Message, &transaction_complete(id))?;
                    self.ended_by_console = true;
                    tracing::info!(kind = %message.kind, "the console ended the session");
                }
                Some(message) => tracing::info!(
                    kind = %message.kind,
                    target = message.target.as_deref(),
                    "console message not handled"
                ),
                None => tracing::debug!("a console message that is not JSON was ignored"),
            },
            _ => {}
        }

        if self.complete || !(self.acknowledged && self.control_open && self.input_open) {
            return Ok(false);
        }
        for message in control_messages() {
            transport.send(Channel::Control, &message)?;
        }
        let elapsed = now.saturating_duration_since(self.started);
        transport.send(Channel::Input, &client_metadata(elapsed))?;
        for message in configuration_messages(|| Uuid::new_v4().to_string()) {
            transport.send(Channel::Message, &message)?;
        }
        self.complete = true;
        tracing::info!("handshake complete");
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use seriousx_core::IceCandidate;

    use super::*;
    use crate::handshake_messages::CLIENT_METADATA_BYTES;

    /// A transport that records what is sent on it.
    #[derive(Default)]
    struct Recording {
        sent: Vec<(Channel, Vec<u8>)>,
    }

    impl Transport for Recording {
        fn create_offer(&mut self) -> Result<String, TransportError> {
            Ok(String::new())
        }

        fn local_candidates(&self) -> Vec<IceCandidate> {
            Vec::new()
        }

        fn accept_answer(&mut self, _: &str) -> Result<(), TransportError> {
            Ok(())
        }

        fn add_remote_candidate(&mut self, _: &IceCandidate) -> Result<(), TransportError> {
            Ok(())
        }

        async fn next_event(&mut self) -> Result<TransportEvent, TransportError> {
            Ok(TransportEvent::Closed)
        }

        fn send(&mut self, channel: Channel, data: &[u8]) -> Result<(), TransportError> {
            self.sent.push((channel, data.to_vec()));
            Ok(())
        }

        fn request_keyframe(&mut self) -> Result<(), TransportError> {
            Ok(())
        }
    }

    fn open(channel: Channel) -> TransportEvent {
        TransportEvent::ChannelOpen(channel)
    }

    fn message(text: &str) -> TransportEvent {
        TransportEvent::ChannelMessage {
            channel: Channel::Message,
            data: text.as_bytes().to_vec(),
        }
    }

    const ACK: &str = r#"{"type":"HandshakeAck","version":"messageV1","id":"x","cv":""}"#;

    /// Feeds `events` to a new handshake. Returns what was sent and the
    /// result of each event.
    fn run(events: &[TransportEvent]) -> (Recording, Vec<bool>) {
        let started = Instant::now();
        let mut transport = Recording::default();
        let mut handshake = Handshake::new(started);
        let results = events
            .iter()
            .map(|event| {
                handshake
                    .handle(&mut transport, event, started + Duration::from_millis(250))
                    .expect("the send succeeds")
            })
            .collect();
        (transport, results)
    }

    #[test]
    fn the_handshake_message_is_sent_when_the_message_channel_opens() {
        let (transport, results) = run(&[open(Channel::Message)]);

        assert_eq!(transport.sent, [(Channel::Message, hello())]);
        assert_eq!(results, [false]);
    }

    #[test]
    fn the_acknowledgement_starts_control_then_input_then_the_configuration() {
        let (transport, results) = run(&[
            open(Channel::Chat),
            open(Channel::Control),
            open(Channel::Input),
            open(Channel::Message),
            message(ACK),
        ]);

        assert_eq!(results, [false, false, false, false, true]);
        let channels: Vec<Channel> = transport.sent.iter().map(|(channel, _)| *channel).collect();
        assert_eq!(
            channels,
            [
                vec![Channel::Message],
                vec![Channel::Control; 3],
                vec![Channel::Input],
                vec![Channel::Message; 6],
            ]
            .concat()
        );
        let control: Vec<Vec<u8>> = transport.sent[1..4]
            .iter()
            .map(|(_, data)| data.clone())
            .collect();
        assert_eq!(control, control_messages());
        let packet = &transport.sent[4].1;
        assert_eq!(packet.len(), CLIENT_METADATA_BYTES);
        assert_eq!(packet[6..14], 250.0f64.to_le_bytes());
    }

    #[test]
    fn every_configuration_message_has_its_own_version_4_uuid() {
        let (transport, _) = run(&[
            open(Channel::Control),
            open(Channel::Input),
            open(Channel::Message),
            message(ACK),
        ]);

        let ids: HashSet<Uuid> = transport.sent[5..]
            .iter()
            .map(|(_, data)| {
                let value: serde_json::Value = serde_json::from_slice(data).unwrap();
                Uuid::parse_str(value["id"].as_str().unwrap()).unwrap()
            })
            .collect();

        assert_eq!(ids.len(), 6);
        assert!(ids.iter().all(|id| id.get_version_num() == 4));
    }

    #[test]
    fn the_handshake_waits_for_the_control_and_input_channels() {
        let (transport, results) = run(&[
            open(Channel::Message),
            message(ACK),
            open(Channel::Control),
            open(Channel::Input),
        ]);

        assert_eq!(results, [false, false, false, true]);
        assert_eq!(transport.sent.len(), 11);
    }

    #[test]
    fn nothing_is_sent_a_second_time() {
        let (transport, results) = run(&[
            open(Channel::Control),
            open(Channel::Input),
            open(Channel::Message),
            message(ACK),
            message(ACK),
            open(Channel::Control),
        ]);

        assert_eq!(results, [false, false, false, true, false, false]);
        assert_eq!(transport.sent.len(), 11);
    }

    #[test]
    fn a_message_that_is_no_acknowledgement_starts_nothing() {
        let (transport, results) = run(&[
            open(Channel::Control),
            open(Channel::Input),
            open(Channel::Message),
            message("not json"),
            message(r#"{"type":"Message","target":"/streaming/properties/titleinfo"}"#),
            TransportEvent::ChannelMessage {
                channel: Channel::Control,
                data: ACK.as_bytes().to_vec(),
            },
        ]);

        assert_eq!(results, [false; 6]);
        assert_eq!(transport.sent.len(), 1);
    }

    #[test]
    fn the_consoles_disconnect_is_answered_and_reported() {
        let started = Instant::now();
        let mut transport = Recording::default();
        let mut handshake = Handshake::new(started);
        let disconnect = message(
            r#"{"type":"TransactionStart","target":"/streaming/sessionLifetimeManagement/serverInitiatedDisconnect","id":"t-9","cv":"1"}"#,
        );

        handshake
            .handle(&mut transport, &disconnect, started)
            .expect("the send succeeds");

        assert!(handshake.ended_by_console());
        assert_eq!(transport.sent.len(), 1);
        let (channel, data) = &transport.sent[0];
        assert_eq!(*channel, Channel::Message);
        assert_eq!(
            std::str::from_utf8(data).expect("text"),
            r#"{"type":"TransactionComplete","content":"\"\"","id":"t-9","cv":""}"#
        );
    }

    #[test]
    fn other_console_messages_do_not_end_the_session() {
        let started = Instant::now();
        let mut transport = Recording::default();
        let mut handshake = Handshake::new(started);

        for text in [
            r#"{"type":"Message","target":"/streaming/properties/titleinfo","id":"m-1"}"#,
            r#"{"type":"TransactionStart","target":"/streaming/systemUi/messages/ShowMessageDialog","id":"t-1"}"#,
        ] {
            handshake
                .handle(&mut transport, &message(text), started)
                .expect("the send succeeds");
        }

        assert!(!handshake.ended_by_console());
        assert!(transport.sent.is_empty());
    }
}
