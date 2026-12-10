//! The binary packets of the input channel, ported from
//! `xbox-xcloud-player`'s `src/channel/input/packet.ts` (see `NOTICE`).

use std::time::Instant;

use crate::GamepadState;

/// The report type of a packet with gamepad frames.
const GAMEPAD_REPORT: u16 = 2;
const HEADER_BYTES: usize = 14;
const GAMEPAD_FRAME_BYTES: usize = 23;
/// The reference writes 1 for both "physicality" words of a frame.
const PHYSICALITY: u32 = 1;

/// Writes the gamepad reports of one session, with their sequence numbers.
#[derive(Debug, Clone)]
pub struct InputPacketWriter {
    /// The start of the session: packets carry the milliseconds since.
    started: Instant,
    sequence: u32,
}

impl InputPacketWriter {
    /// `started` is the session's start, the time base of the handshake's
    /// own input packet.
    pub fn new(started: Instant) -> Self {
        Self {
            started,
            sequence: 0,
        }
    }

    /// The report of `gamepads`, each with its index. No gamepad gives no
    /// packet.
    pub fn gamepad_report(
        &mut self,
        gamepads: &[(u8, GamepadState)],
        now: Instant,
    ) -> Option<Vec<u8>> {
        if gamepads.is_empty() {
            return None;
        }
        self.sequence = self.sequence.wrapping_add(1);
        let millis = now.saturating_duration_since(self.started).as_secs_f64() * 1000.0;
        let mut packet =
            Vec::with_capacity(HEADER_BYTES + 1 + GAMEPAD_FRAME_BYTES * gamepads.len());
        packet.extend_from_slice(&GAMEPAD_REPORT.to_le_bytes());
        packet.extend_from_slice(&self.sequence.to_le_bytes());
        packet.extend_from_slice(&millis.to_le_bytes());
        // The reference writes the count in one byte; four gamepads at most.
        packet.push(gamepads.len().min(usize::from(u8::MAX)) as u8);
        for (index, state) in gamepads.iter().take(usize::from(u8::MAX)) {
            packet.push(*index);
            packet.extend_from_slice(&state.buttons.to_le_bytes());
            for axis in [
                state.left_stick.0,
                state.left_stick.1,
                state.right_stick.0,
                state.right_stick.1,
            ] {
                packet.extend_from_slice(&axis_value(axis).to_le_bytes());
            }
            for trigger in [state.left_trigger, state.right_trigger] {
                packet.extend_from_slice(&trigger_value(trigger).to_le_bytes());
            }
            packet.extend_from_slice(&PHYSICALITY.to_le_bytes());
            packet.extend_from_slice(&PHYSICALITY.to_be_bytes());
        }
        Some(packet)
    }
}

/// A stick axis from -1 to 1 as -32767 to 32767, cut towards zero.
fn axis_value(axis: f32) -> i16 {
    (axis.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16
}

/// A trigger from 0 to 1 as 0 to 65535, cut towards zero.
fn trigger_value(trigger: f32) -> u16 {
    (trigger.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::Button;

    fn state() -> GamepadState {
        let mut state = GamepadState {
            left_stick: (0.5, -1.0),
            right_stick: (0.0, 0.25),
            left_trigger: 1.0,
            right_trigger: 0.5,
            ..GamepadState::default()
        };
        state.press(Button::A, true);
        state.press(Button::DPadLeft, true);
        state
    }

    #[test]
    fn a_gamepad_report_has_the_layout_of_the_reference() {
        let started = Instant::now();
        let mut writer = InputPacketWriter::new(started);

        let packet = writer
            .gamepad_report(&[(0, state())], started + Duration::from_millis(1500))
            .unwrap();

        assert_eq!(packet.len(), 14 + 1 + 23);
        assert_eq!(packet[0..2], [2, 0], "report type");
        assert_eq!(packet[2..6], [1, 0, 0, 0], "sequence");
        assert_eq!(packet[6..14], 1500.0f64.to_le_bytes(), "milliseconds");
        assert_eq!(packet[14], 1, "gamepad count");
        assert_eq!(packet[15], 0, "gamepad index");
        assert_eq!(
            packet[16..18],
            (16u16 | 1024).to_le_bytes(),
            "A and DPadLeft"
        );
        assert_eq!(packet[18..20], 16383i16.to_le_bytes(), "left x");
        assert_eq!(packet[20..22], (-32767i16).to_le_bytes(), "left y");
        assert_eq!(packet[22..24], 0i16.to_le_bytes(), "right x");
        assert_eq!(packet[24..26], 8191i16.to_le_bytes(), "right y");
        assert_eq!(packet[26..28], 65535u16.to_le_bytes(), "left trigger");
        assert_eq!(packet[28..30], 32767u16.to_le_bytes(), "right trigger");
        assert_eq!(
            packet[30..34],
            [1, 0, 0, 0],
            "physical physicality, little-endian"
        );
        assert_eq!(
            packet[34..38],
            [0, 0, 0, 1],
            "virtual physicality, big-endian"
        );
    }

    #[test]
    fn values_past_the_range_are_limited() {
        assert_eq!(axis_value(1.7), 32767);
        assert_eq!(axis_value(-3.0), -32767);
        assert_eq!(trigger_value(-0.2), 0);
        assert_eq!(trigger_value(1.2), 65535);
    }

    #[test]
    fn the_sequence_counts_up_from_one() {
        let started = Instant::now();
        let mut writer = InputPacketWriter::new(started);

        let sequences: Vec<_> = (0..3)
            .map(|_| writer.gamepad_report(&[(0, state())], started).unwrap()[2..6].to_vec())
            .collect();

        assert_eq!(sequences, [[1, 0, 0, 0], [2, 0, 0, 0], [3, 0, 0, 0]]);
    }

    #[test]
    fn two_gamepads_give_two_frames_in_one_report() {
        let started = Instant::now();
        let mut writer = InputPacketWriter::new(started);

        let packet = writer
            .gamepad_report(&[(0, state()), (1, GamepadState::default())], started)
            .unwrap();

        assert_eq!(packet.len(), 14 + 1 + 2 * 23);
        assert_eq!(packet[14], 2);
        assert_eq!(packet[15 + 23], 1, "the second frame's index");
        assert_eq!(packet[16 + 23..18 + 23], [0, 0], "no button of the second");
    }

    #[test]
    fn no_gamepad_gives_no_packet_and_uses_no_sequence_number() {
        let started = Instant::now();
        let mut writer = InputPacketWriter::new(started);

        assert_eq!(writer.gamepad_report(&[], started), None);
        let packet = writer.gamepad_report(&[(0, state())], started).unwrap();
        assert_eq!(packet[2..6], [1, 0, 0, 0]);
    }
}
