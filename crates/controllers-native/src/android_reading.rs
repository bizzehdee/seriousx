//! What Android's key codes and axes mean on a controller (#267). Android
//! gives every pad that it knows the Xbox controller's layout.

use crate::{Buttons, Reading};

/// `KeyEvent.KEYCODE_…`, and the button that each is.
const KEYS: [(i32, Buttons); 15] = [
    (96, Buttons::A),
    (97, Buttons::B),
    (99, Buttons::X),
    (100, Buttons::Y),
    (102, Buttons::LEFT_SHOULDER),
    (103, Buttons::RIGHT_SHOULDER),
    (106, Buttons::LEFT_STICK),
    (107, Buttons::RIGHT_STICK),
    (108, Buttons::MENU),
    (109, Buttons::VIEW),
    (110, Buttons::GUIDE),
    (19, Buttons::DPAD_UP),
    (20, Buttons::DPAD_DOWN),
    (21, Buttons::DPAD_LEFT),
    (22, Buttons::DPAD_RIGHT),
];
/// `KEYCODE_BUTTON_L2` and `KEYCODE_BUTTON_R2`, for pads whose triggers are
/// only buttons.
const LEFT_TRIGGER: i32 = 104;
const RIGHT_TRIGGER: i32 = 105;
/// How far the hat goes before it counts as a direction.
const HAT: f32 = 0.5;

/// The reading of a controller that holds `keys`, with the axes X, Y, Z, RZ,
/// the hat's X and Y, and the two triggers.
pub(crate) fn reading(keys: impl Fn(i32) -> bool, axes: [f32; 8]) -> Reading {
    let [x, y, z, rz, hat_x, hat_y, left, right] = axes;
    let mut buttons = Buttons::default();
    for (key, button) in KEYS {
        if keys(key) {
            buttons.set(button, true);
        }
    }
    for (pushed, button) in [
        (hat_x < -HAT, Buttons::DPAD_LEFT),
        (hat_x > HAT, Buttons::DPAD_RIGHT),
        // Android's axes grow downwards.
        (hat_y < -HAT, Buttons::DPAD_UP),
        (hat_y > HAT, Buttons::DPAD_DOWN),
    ] {
        if pushed {
            buttons.set(button, true);
        }
    }
    let trigger = |axis: f32, key: i32| {
        if axis > 0.0 {
            axis.min(1.0)
        } else if keys(key) {
            1.0
        } else {
            0.0
        }
    };
    let stick = |x: f32, y: f32| (x.clamp(-1.0, 1.0), (-y).clamp(-1.0, 1.0));
    Reading {
        buttons,
        left_stick: stick(x, y),
        right_stick: stick(z, rz),
        left_trigger: trigger(left, LEFT_TRIGGER),
        right_trigger: trigger(right, RIGHT_TRIGGER),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_button_has_its_own_key() {
        for (index, (key, button)) in KEYS.into_iter().enumerate() {
            let read = reading(|held| held == key, [0.0; 8]);
            for (other, (_, wanted)) in KEYS.into_iter().enumerate() {
                assert_eq!(read.buttons.contains(wanted), index == other, "{key}");
            }
            assert!(read.buttons.contains(button));
        }
    }

    #[test]
    fn the_sticks_go_up_and_the_hat_is_the_d_pad() {
        let read = reading(|_| false, [0.5, -1.0, -0.25, 0.75, -1.0, -1.0, 0.0, 0.0]);
        assert_eq!(read.left_stick, (0.5, 1.0));
        assert_eq!(read.right_stick, (-0.25, -0.75));
        let mut wanted = Buttons::default();
        wanted.set(Buttons::DPAD_LEFT, true);
        wanted.set(Buttons::DPAD_UP, true);
        assert_eq!(read.buttons, wanted);
    }

    #[test]
    fn a_trigger_is_its_axis_or_else_its_button() {
        let axes = |left, right| [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, left, right];
        let both = |_| true;
        assert_eq!(reading(both, axes(0.3, 0.0)).left_trigger, 0.3);
        assert_eq!(reading(both, axes(0.3, 0.0)).right_trigger, 1.0);
        assert_eq!(reading(|_| false, axes(0.0, 2.0)).right_trigger, 1.0);
        assert_eq!(reading(|_| false, axes(0.0, 0.0)).left_trigger, 0.0);
    }
}
