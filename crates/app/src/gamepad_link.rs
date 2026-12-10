//! The followed gamepad, as the console sees it: announced on the control
//! channel, and each state sent on the input channel at once.

use std::time::Instant;

use seriousx_core::{Channel, Transport, TransportError};
use seriousx_input::{GamepadChange, GamepadState, InputPacketWriter};
use seriousx_transport::gamepad_changed;

/// The index under which the console knows the client's gamepad. The
/// handshake announces and withdraws this one.
const GAMEPAD_INDEX: u8 = 0;

/// What is to be sent for the gamepad once the handshake allows it.
pub(crate) struct GamepadLink {
    writer: InputPacketWriter,
    connected: bool,
    /// Whether the console was told that the gamepad is attached.
    announced: bool,
    /// The newest state not yet sent.
    pending: Option<GamepadState>,
}

impl GamepadLink {
    /// `started` is the session's start, the time base of the input
    /// channel's packets.
    pub(crate) fn new(started: Instant) -> Self {
        Self {
            writer: InputPacketWriter::new(started),
            connected: false,
            announced: false,
            pending: None,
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
        }
        Ok(())
    }
}
