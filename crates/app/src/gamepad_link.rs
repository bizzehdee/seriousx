//! The followed gamepad, and the keyboard and mouse, as the console sees
//! them: announced on the control channel, and each change sent on the input
//! channel at once.

use std::time::Instant;

use seriousx_core::{Channel, Transport, TransportError};
use seriousx_input::{
    GamepadChange, GamepadState, InputPacketWriter, KeyChange, KeyboardMouseInput, MouseChange,
};
use seriousx_transport::gamepad_changed;

use crate::input_delay::InputDelayMeter;

/// The index under which the console knows the client's gamepad. The
/// handshake announces and withdraws this one.
const GAMEPAD_INDEX: u8 = 0;

/// The index the keyboard and mouse are attached at, beside the gamepad's,
/// as in the T107 experiment that the console acted on.
const KEYBOARD_MOUSE_INDEX: u8 = 1;

/// The most frames one report carries.
const MAX_FRAMES: usize = u8::MAX as usize;

/// What is to be sent for the gamepad once the handshake allows it.
pub(crate) struct GamepadLink<'m> {
    writer: InputPacketWriter,
    connected: bool,
    /// Whether the console was told that the gamepad is attached.
    announced: bool,
    /// The newest state not yet sent.
    pending: Option<GamepadState>,
    /// Whether the console was told that the keyboard and mouse are attached.
    keyboard_mouse_announced: bool,
    /// The key changes not yet sent, in order.
    keys: Vec<KeyChange>,
    /// The mouse changes not yet sent, in order.
    moves: Vec<MouseChange>,
    /// Given each state sent, with `--measure-input-delay` (T151).
    meter: Option<&'m mut InputDelayMeter>,
}

impl<'m> GamepadLink<'m> {
    /// `started` is the session's start, the time base of the input
    /// channel's packets.
    pub(crate) fn new(started: Instant) -> Self {
        Self {
            writer: InputPacketWriter::new(started),
            connected: false,
            announced: false,
            pending: None,
            keyboard_mouse_announced: false,
            keys: Vec::new(),
            moves: Vec::new(),
            meter: None,
        }
    }

    /// Gives `meter` each state sent from now on.
    pub(crate) fn measured_by(mut self, meter: Option<&'m mut InputDelayMeter>) -> Self {
        self.meter = meter;
        if let Some(meter) = self.meter.as_deref_mut() {
            meter.begin();
        }
        self
    }

    pub(crate) fn keyboard_mouse(&mut self, input: KeyboardMouseInput) {
        match input {
            KeyboardMouseInput::Key(key) => self.keys.push(key),
            KeyboardMouseInput::Mouse(change) => self.moves.push(change),
        }
    }

    pub(crate) fn change(&mut self, change: GamepadChange) {
        match change {
            GamepadChange::Connected => self.connected = true,
            GamepadChange::Disconnected => {
                self.connected = false;
                self.pending = None;
            }
            GamepadChange::State(state) => {
                self.connected = true;
                self.pending = Some(state);
            }
        }
    }

    /// Sends what is due. Call it only once the handshake is complete.
    pub(crate) fn flush<T: Transport>(&mut self, transport: &mut T) -> Result<(), TransportError> {
        if self.connected != self.announced {
            transport.send(
                Channel::Control,
                &gamepad_changed(GAMEPAD_INDEX, self.connected),
            )?;
            self.announced = self.connected;
        }
        if let Some(state) = self.pending.take()
            && let Some(packet) = self
                .writer
                .gamepad_report(&[(GAMEPAD_INDEX, state)], Instant::now())
        {
            transport.send(Channel::Input, &packet)?;
            if let Some(meter) = self.meter.as_deref_mut() {
                meter.sent(&state, Instant::now());
            }
        }
        self.flush_keyboard_mouse(transport)
    }

    fn flush_keyboard_mouse<T: Transport>(
        &mut self,
        transport: &mut T,
    ) -> Result<(), TransportError> {
        if self.keys.is_empty() && self.moves.is_empty() {
            return Ok(());
        }
        if !self.keyboard_mouse_announced {
            transport.send(
                Channel::Control,
                &gamepad_changed(KEYBOARD_MOUSE_INDEX, true),
            )?;
            self.keyboard_mouse_announced = true;
            tracing::info!(index = KEYBOARD_MOUSE_INDEX, "keyboard and mouse attached");
        }
        let now = Instant::now();
        // The keys are never logged: what is typed may be a password.
        for keys in std::mem::take(&mut self.keys).chunks(MAX_FRAMES) {
            if let Some(packet) = self.writer.keyboard_report(keys, now) {
                transport.send(Channel::Input, &packet)?;
            }
        }
        for moves in std::mem::take(&mut self.moves).chunks(MAX_FRAMES) {
            if let Some(packet) = self.writer.mouse_report(moves, now) {
                transport.send(Channel::Input, &packet)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use seriousx_core::{IceCandidate, TransportEvent};

    use super::*;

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

    fn key(code: u8, pressed: bool) -> KeyboardMouseInput {
        KeyboardMouseInput::Key(KeyChange { code, pressed })
    }

    /// The report type of each packet sent on the input channel.
    fn input_reports(transport: &Recording) -> Vec<u16> {
        transport
            .sent
            .iter()
            .filter(|(channel, _)| *channel == Channel::Input)
            .map(|(_, packet)| u16::from_le_bytes([packet[0], packet[1]]))
            .collect()
    }

    #[test]
    fn keyboard_and_mouse_are_announced_once_at_index_1_before_their_reports() {
        let mut link = GamepadLink::new(Instant::now());
        let mut transport = Recording::default();
        link.keyboard_mouse(key(0x41, true));
        link.keyboard_mouse(KeyboardMouseInput::Mouse(MouseChange {
            dx: 2,
            dy: -2,
            buttons: 1,
        }));

        link.flush(&mut transport).unwrap();
        link.keyboard_mouse(key(0x41, false));
        link.flush(&mut transport).unwrap();

        assert_eq!(
            transport.sent[0],
            (Channel::Control, gamepad_changed(1, true))
        );
        let announcements = transport
            .sent
            .iter()
            .filter(|(channel, _)| *channel == Channel::Control)
            .count();
        assert_eq!(announcements, 1);
        assert_eq!(input_reports(&transport), [64, 32, 64]);
    }

    #[test]
    fn nothing_is_sent_or_announced_without_a_change() {
        let mut link = GamepadLink::new(Instant::now());
        let mut transport = Recording::default();

        link.flush(&mut transport).unwrap();

        assert!(transport.sent.is_empty());
    }

    #[test]
    fn more_keys_than_one_report_holds_go_in_several_reports() {
        let mut link = GamepadLink::new(Instant::now());
        let mut transport = Recording::default();
        for _ in 0..300 {
            link.keyboard_mouse(key(0x41, true));
        }

        link.flush(&mut transport).unwrap();

        let counts: Vec<u8> = transport
            .sent
            .iter()
            .filter(|(channel, _)| *channel == Channel::Input)
            .map(|(_, packet)| packet[14])
            .collect();
        assert_eq!(counts, [255, 45]);
    }
}
