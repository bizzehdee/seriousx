//! SeriousX's own controller input (phase 11): each system's interfaces,
//! with SDL's controller database read as data for controllers that are not
//! laid out as an Xbox controller. `seriousx-input` reads the controllers
//! through it.
//!
//! It gives plain readings, and `seriousx-input` turns them into what the
//! console is sent. It knows no other crate of the project, but for
//! `seriousx-android-host` on Android, where only the activity can read a
//! controller (#267).

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(target_os = "android")]
mod android;
#[cfg(any(target_os = "android", test))]
mod android_reading;
mod battery;
#[cfg(target_os = "linux")]
mod bluetooth_battery;
mod database;
#[cfg(target_os = "linux")]
mod linux;
mod press_watch;
#[cfg(windows)]
mod windows;

use std::time::Duration;

pub use battery::{Battery, BatteryLevel};
pub use database::{Database, Guid, Mapping, RawState};
pub use press_watch::PressWatch;

/// A controller, while it is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ControllerId(pub u64);

/// A connected controller and its name, as the system gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Controller {
    pub id: ControllerId,
    pub name: String,
    /// Its battery, when the system reports one (#217). A connection event
    /// gives none: the backend's list has it once read.
    pub battery: Option<Battery>,
    /// The motors that a rumble reaches (#230).
    pub reach: RumbleReach,
}

/// The motors of a controller that the system lets a rumble reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RumbleReach {
    #[default]
    Nothing,
    /// The two motors in the body.
    Body,
    /// Those, and the motor in each trigger, if the controller has them:
    /// Windows does not say.
    BodyAndTriggers,
}

/// The pressed buttons, in the Xbox controller's layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Buttons(u32);

impl Buttons {
    pub const A: Self = Self(1 << 0);
    pub const B: Self = Self(1 << 1);
    pub const X: Self = Self(1 << 2);
    pub const Y: Self = Self(1 << 3);
    pub const LEFT_SHOULDER: Self = Self(1 << 4);
    pub const RIGHT_SHOULDER: Self = Self(1 << 5);
    pub const VIEW: Self = Self(1 << 6);
    pub const MENU: Self = Self(1 << 7);
    pub const LEFT_STICK: Self = Self(1 << 8);
    pub const RIGHT_STICK: Self = Self(1 << 9);
    pub const DPAD_UP: Self = Self(1 << 10);
    pub const DPAD_DOWN: Self = Self(1 << 11);
    pub const DPAD_LEFT: Self = Self(1 << 12);
    pub const DPAD_RIGHT: Self = Self(1 << 13);
    pub const GUIDE: Self = Self(1 << 14);

    /// Every button, in the order above.
    pub const ALL: [Self; 15] = [
        Self::A,
        Self::B,
        Self::X,
        Self::Y,
        Self::LEFT_SHOULDER,
        Self::RIGHT_SHOULDER,
        Self::VIEW,
        Self::MENU,
        Self::LEFT_STICK,
        Self::RIGHT_STICK,
        Self::DPAD_UP,
        Self::DPAD_DOWN,
        Self::DPAD_LEFT,
        Self::DPAD_RIGHT,
        Self::GUIDE,
    ];

    pub fn contains(self, button: Self) -> bool {
        self.0 & button.0 == button.0
    }

    pub fn set(&mut self, button: Self, pressed: bool) {
        if pressed {
            self.0 |= button.0;
        } else {
            self.0 &= !button.0;
        }
    }
}

/// What a controller holds at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Reading {
    pub buttons: Buttons,
    /// Each stick's x and y, from -1 to 1, with right and up positive.
    pub left_stick: (f32, f32),
    pub right_stick: (f32, f32),
    /// From 0 when released to 1 when fully pressed.
    pub left_trigger: f32,
    pub right_trigger: f32,
}

/// What happened to the controllers.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Connected(Controller),
    Disconnected(ControllerId),
    Changed(ControllerId, Reading),
}

/// The strength of each motor, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Motors {
    /// The body's strong, low motor.
    pub left: f32,
    /// The body's weak, high motor.
    pub right: f32,
    pub left_trigger: f32,
    pub right_trigger: f32,
}

impl Motors {
    /// The strong and the weak motor of a controller without trigger
    /// motors. The weak one carries some of the triggers' rumble, as the
    /// reference does for such controllers.
    pub fn dual_motors(&self) -> (f32, f32) {
        let room = if self.right < 0.6 {
            (0.6 - self.right) / 2.0
        } else {
            0.0
        };
        let triggers = (self.left_trigger + self.right_trigger) / 4.0;
        let weak = (self.right + room.min(triggers)).min(1.0);
        (self.left, weak)
    }
}

/// A rumble: the motors on for `on`, off for `off`, `times` times.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rumble {
    pub motors: Motors,
    pub on: Duration,
    pub off: Duration,
    pub times: u16,
}

/// The native input could not start.
#[derive(Debug, thiserror::Error)]
pub enum NativeError {
    #[error("this system has no native controller input")]
    Unsupported,
    #[error("the controllers could not be read: {0}")]
    System(String),
}

/// The controllers, read through the system's interfaces.
pub struct NativeControllers {
    #[cfg(windows)]
    backend: windows::Backend,
    #[cfg(target_os = "linux")]
    backend: linux::Backend,
    #[cfg(target_os = "android")]
    backend: android::Backend,
}

impl NativeControllers {
    /// Starts reading the controllers. Each one connected now is reported
    /// as a `Connected` event first.
    pub fn new() -> Result<Self, NativeError> {
        #[cfg(windows)]
        return Ok(Self {
            backend: windows::Backend::new()?,
        });
        #[cfg(target_os = "linux")]
        return Ok(Self {
            backend: linux::Backend::new()?,
        });
        #[cfg(target_os = "android")]
        return Ok(Self {
            backend: android::Backend::new(),
        });
        #[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
        Err(NativeError::Unsupported)
    }

    /// The next event, waiting up to `timeout`, or for ever without one.
    pub fn next_event(&mut self, timeout: Option<Duration>) -> Option<Event> {
        #[cfg(any(windows, target_os = "linux", target_os = "android"))]
        return self.backend.next_event(timeout);
        #[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
        {
            let _ = timeout;
            None
        }
    }

    /// The connected controllers.
    pub fn controllers(&self) -> Vec<Controller> {
        #[cfg(any(windows, target_os = "linux", target_os = "android"))]
        return self.backend.controllers();
        #[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
        Vec::new()
    }

    /// Plays `rumble` on `id`, in place of the one playing; a still one
    /// stops it.
    pub fn rumble(&mut self, id: ControllerId, rumble: Rumble) {
        #[cfg(any(windows, target_os = "linux", target_os = "android"))]
        self.backend.rumble(id, rumble);
        #[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
        let _ = (id, rumble);
    }
}

/// Whether the motors at `elapsed` into `rumble` are on: on for `on`, then
/// off for `off`, `times` times.
pub fn rumble_is_on(rumble: &Rumble, elapsed: Duration) -> bool {
    let period = rumble.on + rumble.off;
    if period.is_zero() || rumble.times == 0 {
        return false;
    }
    let whole = period * u32::from(rumble.times);
    if elapsed >= whole {
        return false;
    }
    let into = Duration::from_nanos((elapsed.as_nanos() % period.as_nanos()) as u64);
    into < rumble.on
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_are_set_and_cleared() {
        let mut buttons = Buttons::default();
        buttons.set(Buttons::A, true);
        buttons.set(Buttons::GUIDE, true);
        buttons.set(Buttons::A, false);

        assert!(!buttons.contains(Buttons::A));
        assert!(buttons.contains(Buttons::GUIDE));
    }

    fn motors(left: f32, right: f32, left_trigger: f32, right_trigger: f32) -> Motors {
        Motors {
            left,
            right,
            left_trigger,
            right_trigger,
        }
    }

    #[test]
    fn the_triggers_are_blended_into_the_weak_motor() {
        // Room (0.6 - 0.2) / 2 = 0.2; triggers (0.4 + 0) / 4 = 0.1; the
        // smaller, 0.1, is added to the right motor's 0.2.
        let (strong, weak) = motors(0.5, 0.2, 0.4, 0.0).dual_motors();

        assert_eq!(strong, 0.5);
        assert!((weak - 0.3).abs() < 1e-6, "{weak}");
    }

    #[test]
    fn a_right_motor_at_sixty_percent_or_more_takes_no_trigger_rumble() {
        let (_, weak) = motors(0.5, 0.7, 1.0, 0.0).dual_motors();

        assert!((weak - 0.7).abs() < 1e-6, "{weak}");
    }

    #[test]
    fn a_rumble_is_on_for_its_times_and_off_between() {
        let ms = Duration::from_millis;
        let rumble = Rumble {
            motors: Motors::default(),
            on: ms(100),
            off: ms(50),
            times: 2,
        };

        assert!(rumble_is_on(&rumble, ms(0)));
        assert!(rumble_is_on(&rumble, ms(99)));
        assert!(!rumble_is_on(&rumble, ms(120)));
        assert!(rumble_is_on(&rumble, ms(160)));
        assert!(!rumble_is_on(&rumble, ms(300)));
        assert!(!rumble_is_on(&Rumble { times: 0, ..rumble }, ms(0)));
    }
}
