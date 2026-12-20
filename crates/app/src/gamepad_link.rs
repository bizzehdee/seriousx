//! The followed gamepad, and the keyboard and mouse, as the console sees
//! them: announced on the control channel, and each change sent on the input
//! channel at once.

use std::time::Instant;

use seriousx_core::{Channel, Transport, TransportError};
use seriousx_input::{
    GamepadChange, GamepadState, InputPacketWriter, KeyChange, KeyboardMouseInput, MouseChange,
    PadMap, VirtualPad, WindowInput,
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
    /// The virtual pad, when it is the input device (#202): its states
    /// are the gamepad's.
    pad: Option<VirtualPad>,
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
            pad: None,
        }
    }

    /// Makes the virtual pad of `map` the gamepad; none leaves it out.
    pub(crate) fn with_pad(mut self, map: Option<PadMap>) -> Self {
        self.pad = map.map(VirtualPad::new);
        self
    }

    /// Makes the virtual pad follow `map` from now on, as a game's profile
    /// asks (#214), letting go of what the old mapping held. Without the
    /// virtual pad it does nothing.
    pub(crate) fn set_pad_map(&mut self, map: PadMap) {
        if let Some(state) = self.pad.as_mut().and_then(|pad| pad.set_map(map)) {
            self.change(GamepadChange::State(state));
        }
    }

    /// Takes the window's input at `now`: keyboard and mouse frames to
    /// send, or the virtual pad's inputs, whose new state is the gamepad's.
    pub(crate) fn window_input(&mut self, input: WindowInput, now: Instant) {
        match input {
            WindowInput::KeyboardMouse(input) => self.keyboard_mouse(input),
            WindowInput::Pad(event) => {
                if let Some(state) = self.pad.as_mut().and_then(|pad| pad.event(event, now)) {
                    self.change(GamepadChange::State(state));
                }
            }
        }
    }

    /// When the virtual pad next needs `pad_tick`; none when it does not.
    pub(crate) fn pad_deadline(&self) -> Option<Instant> {
        self.pad.as_ref().and_then(VirtualPad::next_deadline)
    }

    /// Lets the virtual pad's stick fall back as the mouse's movement ages.
    pub(crate) fn pad_tick(&mut self, now: Instant) {
        if let Some(state) = self.pad.as_mut().and_then(|pad| pad.tick(now)) {
            self.change(GamepadChange::State(state));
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

    fn pad_key(name: &str, pressed: bool) -> WindowInput {
        WindowInput::Pad(seriousx_input::PadEvent::Input(
            seriousx_input::PadInput::key(name),
            pressed,
        ))
    }

    /// The gamepad index and buttons of each gamepad report sent.
    fn gamepad_frames(transport: &Recording) -> Vec<(u8, u16)> {
        transport
            .sent
            .iter()
            .filter(|(channel, packet)| *channel == Channel::Input && packet[0] == 2)
            .map(|(_, packet)| (packet[15], u16::from_le_bytes([packet[16], packet[17]])))
            .collect()
    }

    #[test]
    fn a_pad_key_sends_the_gamepad_at_index_0_with_its_button() {
        let now = Instant::now();
        let mut link = GamepadLink::new(now).with_pad(Some(PadMap::default()));
        let mut transport = Recording::default();

        link.window_input(pad_key("Space", true), now);
        link.flush(&mut transport).unwrap();
        link.window_input(pad_key("Space", false), now);
        link.flush(&mut transport).unwrap();

        assert_eq!(
            transport.sent[0],
            (Channel::Control, gamepad_changed(0, true))
        );
        let a = seriousx_input::Button::A as u16;
        assert_eq!(gamepad_frames(&transport), [(0, a), (0, 0)]);
    }

    #[test]
    fn a_new_pad_map_lets_go_and_then_maps_the_keys_anew() {
        let now = Instant::now();
        let mut link = GamepadLink::new(now).with_pad(Some(PadMap::default()));
        let mut transport = Recording::default();
        link.window_input(pad_key("Space", true), now);
        link.flush(&mut transport).unwrap();
        let mut swapped = PadMap::default();
        swapped.set(
            seriousx_input::PadInput::key("Space"),
            seriousx_input::PadTarget::Button(seriousx_input::Button::B),
        );

        link.set_pad_map(swapped);
        link.flush(&mut transport).unwrap();
        link.window_input(pad_key("Space", true), now);
        link.flush(&mut transport).unwrap();

        let (a, b) = (
            seriousx_input::Button::A as u16,
            seriousx_input::Button::B as u16,
        );
        assert_eq!(gamepad_frames(&transport), [(0, a), (0, 0), (0, b)]);
    }

    #[test]
    fn without_a_pad_a_new_pad_map_sends_nothing() {
        let now = Instant::now();
        let mut link = GamepadLink::new(now);
        let mut transport = Recording::default();

        link.set_pad_map(PadMap::default());
        link.flush(&mut transport).unwrap();

        assert!(transport.sent.is_empty());
    }

    #[test]
    fn the_pads_stick_falls_back_on_its_ticks() {
        let now = Instant::now();
        let mut link = GamepadLink::new(now).with_pad(Some(PadMap::default()));
        let mut transport = Recording::default();
        link.window_input(
            WindowInput::Pad(seriousx_input::PadEvent::Motion(64.0, 0.0)),
            now,
        );
        link.flush(&mut transport).unwrap();
        assert!(link.pad_deadline().is_some());

        link.pad_tick(now + std::time::Duration::from_millis(20));
        link.flush(&mut transport).unwrap();

        assert_eq!(gamepad_frames(&transport).len(), 2);
        assert_eq!(link.pad_deadline(), None);
    }

    #[test]
    fn without_a_pad_its_inputs_send_nothing() {
        let now = Instant::now();
        let mut link = GamepadLink::new(now);
        let mut transport = Recording::default();

        link.window_input(pad_key("Space", true), now);
        link.flush(&mut transport).unwrap();

        assert!(transport.sent.is_empty());
        assert_eq!(link.pad_deadline(), None);
    }
}
