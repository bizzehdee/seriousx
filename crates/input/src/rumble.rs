//! The console's rumble, ported from `xbox-xcloud-player`'s
//! `src/channel/input.ts` and `src/input/gamepad.ts` (see `NOTICE`).

use std::time::Duration;

/// The report type of a rumble on the input channel.
const VIBRATION_REPORT: u8 = 128;
const VIBRATION_BYTES: usize = 13;

/// One rumble that the console asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rumble {
    pub gamepad_index: u8,
    /// Each motor from 0 to 1.
    pub left_motor: f32,
    pub right_motor: f32,
    pub left_trigger_motor: f32,
    pub right_trigger_motor: f32,
    pub duration: Duration,
    /// The pause before each repeat.
    pub delay: Duration,
    /// How many times it plays again after the first.
    pub repeat: u8,
}

impl Rumble {
    /// The rumble in a message of the input channel, if it holds one.
    pub fn parse(data: &[u8]) -> Option<Self> {
        if data.len() < VIBRATION_BYTES || data[0] != VIBRATION_REPORT {
            return None;
        }
        let percent = |byte: u8| f32::from(byte.min(100)) / 100.0;
        let millis = |at: usize| {
            Duration::from_millis(u64::from(u16::from_le_bytes([data[at], data[at + 1]])))
        };
        // Byte 1 belongs to the report type; byte 2 is the rumble type, of
        // which the reference knows one.
        Some(Self {
            gamepad_index: data[3],
            left_motor: percent(data[4]),
            right_motor: percent(data[5]),
            left_trigger_motor: percent(data[6]),
            right_trigger_motor: percent(data[7]),
            duration: millis(8),
            delay: millis(10),
            repeat: data[12],
        })
    }

    /// The strong and the weak motor of a gamepad without trigger motors.
    /// The weak one carries some of the triggers' rumble, as the reference
    /// does for such gamepads.
    pub fn dual_motors(&self) -> (f32, f32) {
        let room = if self.right_motor < 0.6 {
            (0.6 - self.right_motor) / 2.0
        } else {
            0.0
        };
        let triggers = (self.left_trigger_motor + self.right_trigger_motor) / 4.0;
        let weak = (self.right_motor + room.min(triggers)).min(1.0);
        (self.left_motor, weak)
    }

    /// True when every motor rests.
    pub fn is_still(&self) -> bool {
        let (strong, weak) = self.dual_motors();
        strong == 0.0 && weak == 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> Vec<u8> {
        let mut data = vec![128, 0, 0, 1, 50, 20, 40, 0];
        data.extend_from_slice(&300u16.to_le_bytes());
        data.extend_from_slice(&100u16.to_le_bytes());
        data.push(2);
        data
    }

    #[test]
    fn a_vibration_report_decodes_as_the_reference_reads_it() {
        assert_eq!(
            Rumble::parse(&report()),
            Some(Rumble {
                gamepad_index: 1,
                left_motor: 0.5,
                right_motor: 0.2,
                left_trigger_motor: 0.4,
                right_trigger_motor: 0.0,
                duration: Duration::from_millis(300),
                delay: Duration::from_millis(100),
                repeat: 2,
            })
        );
    }

    #[test]
    fn a_short_report_or_another_type_is_not_a_rumble() {
        assert_eq!(Rumble::parse(&report()[..12]), None);
        let mut other = report();
        other[0] = 16;
        assert_eq!(Rumble::parse(&other), None);
    }

    #[test]
    fn the_triggers_are_blended_into_the_weak_motor() {
        let rumble = Rumble::parse(&report()).unwrap();

        // Room (0.6 - 0.2) / 2 = 0.2; triggers (0.4 + 0) / 4 = 0.1; the
        // smaller, 0.1, is added to the right motor's 0.2.
        let (strong, weak) = rumble.dual_motors();

        assert_eq!(strong, 0.5);
        assert!((weak - 0.3).abs() < 1e-6, "{weak}");
    }

    #[test]
    fn a_right_motor_at_sixty_percent_or_more_takes_no_trigger_rumble() {
        let mut data = report();
        data[5] = 70;
        data[6] = 100;

        let (_, weak) = Rumble::parse(&data).unwrap().dual_motors();

        assert!((weak - 0.7).abs() < 1e-6, "{weak}");
    }

    #[test]
    fn a_rumble_of_nothing_is_still() {
        let mut data = report();
        data[4..8].copy_from_slice(&[0, 0, 0, 0]);

        assert!(Rumble::parse(&data).unwrap().is_still());
        assert!(!Rumble::parse(&report()).unwrap().is_still());
    }
}
