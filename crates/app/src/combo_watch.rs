//! The controller combination of a session (#210): held for 1 s it opens
//! the stream bar under the controller's focus, held on for the time set, 3 s
//! by default, it ends the session. Until 1 s every button still goes to the console, so nothing
//! is delayed.

use std::{
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
    time::{Duration, Instant},
};

use seriousx_input::GamepadState;

use crate::ui_pad::Nav;

/// How long the combination is held before the controller mode starts.
pub(crate) const OPEN_AFTER: Duration = Duration::from_secs(1);

/// What a hold of the combination reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ComboEvent {
    /// Held for [`OPEN_AFTER`]: the controller mode starts.
    Open,
    /// Held for the time set: the session ends.
    End,
}

/// Watches the controller's states for the combination's buttons, all
/// pressed together.
#[derive(Debug)]
pub(crate) struct ComboWatch {
    /// The combination, as the bits of its buttons.
    buttons: u16,
    /// How long it is held before the session ends.
    end_after: Duration,
    /// Since when it is held, if it is.
    since: Option<Instant>,
    opened: bool,
    ended: bool,
}

impl ComboWatch {
    pub(crate) fn new(buttons: u16, end_after: Duration) -> Self {
        Self {
            buttons,
            end_after,
            since: None,
            opened: false,
            ended: false,
        }
    }

    /// Takes the controller's `state` at `now`. Other buttons pressed with
    /// the combination's do not stop it counting.
    pub(crate) fn state(&mut self, state: &GamepadState, now: Instant) {
        let held = self.buttons != 0 && state.buttons & self.buttons == self.buttons;
        match (held, self.since) {
            (true, None) => self.since = Some(now),
            (false, Some(_)) => self.reset(),
            _ => {}
        }
    }

    /// Ends the hold, as when the controller goes.
    pub(crate) fn reset(&mut self) {
        self.since = None;
        self.opened = false;
        self.ended = false;
    }

    /// What the hold reached at `now`, once each.
    pub(crate) fn tick(&mut self, now: Instant) -> Option<ComboEvent> {
        let held = now.saturating_duration_since(self.since?);
        if held >= self.end_after && !self.ended {
            self.ended = true;
            self.opened = true;
            return Some(ComboEvent::End);
        }
        if held >= OPEN_AFTER && !self.opened {
            self.opened = true;
            return Some(ComboEvent::Open);
        }
        None
    }

    /// The time left before the session ends, while the combination is
    /// held past [`OPEN_AFTER`].
    pub(crate) fn left(&self, now: Instant) -> Option<Duration> {
        let held = now.saturating_duration_since(self.since?);
        (held >= OPEN_AFTER && held < self.end_after).then(|| self.end_after - held)
    }
}

/// The controller mode of a session, shared by its controller thread,
/// which starts it and asks for the end, and the draw thread, which shows
/// it and leaves it.
#[derive(Debug, Default)]
pub(crate) struct ControllerMode {
    on: AtomicBool,
    end: AtomicBool,
    /// The milliseconds left before the end while the combination is held
    /// past [`OPEN_AFTER`]; 0 otherwise.
    left_ms: AtomicU32,
}

impl ControllerMode {
    pub(crate) fn is_on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    pub(crate) fn set_on(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
    }

    /// Asks for the session to end.
    pub(crate) fn ask_end(&self) {
        self.end.store(true, Ordering::Relaxed);
    }

    /// Whether the end was asked for since the last call.
    pub(crate) fn take_end(&self) -> bool {
        self.end.swap(false, Ordering::Relaxed)
    }

    pub(crate) fn set_left(&self, left: Option<Duration>) {
        let ms = left.map_or(0, |left| {
            u32::try_from(left.as_millis()).unwrap_or(u32::MAX)
        });
        self.left_ms.store(ms, Ordering::Relaxed);
    }

    /// The time left before the end, while the combination is held.
    pub(crate) fn left(&self) -> Option<Duration> {
        let ms = self.left_ms.load(Ordering::Relaxed);
        (ms > 0).then(|| Duration::from_millis(u64::from(ms)))
    }

    /// Back to off, as a session starts.
    pub(crate) fn clear(&self) {
        self.set_on(false);
        self.end.store(false, Ordering::Relaxed);
        self.set_left(None);
    }
}

/// Where the controller's steps go in the controller mode, with the
/// settings window open or not: the steps for the UI, until B with the
/// window closed, which leaves the mode and drops the rest. With the window
/// open, B is the window's "Cancel" (#209).
pub(crate) fn route(steps: impl IntoIterator<Item = Nav>, settings_open: bool) -> (Vec<Nav>, bool) {
    let mut to_ui = Vec::new();
    for step in steps {
        if step == Nav::Back && !settings_open {
            return (to_ui, true);
        }
        to_ui.push(step);
    }
    (to_ui, false)
}

/// The countdown's text for `left`, in tenths of a second.
pub(crate) fn countdown(left: Duration) -> String {
    format!(
        "Keep holding to end the session: {:.1} s",
        left.as_secs_f32()
    )
}

#[cfg(test)]
mod tests {
    use seriousx_input::Button;

    use super::*;

    const END_AFTER: Duration = Duration::from_secs(3);
    const COMBO: u16 = Button::View as u16 | Button::LeftShoulder as u16;

    fn held(extra: u16) -> GamepadState {
        GamepadState {
            buttons: COMBO | extra,
            ..GamepadState::default()
        }
    }

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn a_hold_opens_at_one_second_and_ends_at_three_once_each() {
        let start = Instant::now();
        let mut watch = ComboWatch::new(COMBO, END_AFTER);
        watch.state(&held(0), start);

        assert_eq!(watch.tick(at(start, 900)), None);
        assert_eq!(watch.left(at(start, 900)), None);
        assert_eq!(watch.tick(at(start, 1000)), Some(ComboEvent::Open));
        assert_eq!(watch.tick(at(start, 1500)), None);
        assert_eq!(
            watch.left(at(start, 1500)),
            Some(Duration::from_millis(1500))
        );
        assert_eq!(watch.tick(at(start, 3000)), Some(ComboEvent::End));
        assert_eq!(watch.tick(at(start, 4000)), None);
        assert_eq!(watch.left(at(start, 3000)), None);
    }

    #[test]
    fn a_longer_hold_opens_at_one_second_too_and_counts_down_to_its_own_end() {
        let start = Instant::now();
        let mut watch = ComboWatch::new(COMBO, Duration::from_secs(5));
        watch.state(&held(0), start);

        assert_eq!(watch.tick(at(start, 1000)), Some(ComboEvent::Open));
        assert_eq!(watch.left(at(start, 1000)), Some(Duration::from_secs(4)));
        assert_eq!(watch.tick(at(start, 4900)), None);
        assert_eq!(watch.tick(at(start, 5000)), Some(ComboEvent::End));
    }

    #[test]
    fn a_release_and_a_new_hold_start_from_zero() {
        let start = Instant::now();
        let mut watch = ComboWatch::new(COMBO, END_AFTER);
        watch.state(&held(0), start);
        watch.tick(at(start, 1000));

        watch.state(&GamepadState::default(), at(start, 2000));
        assert_eq!(watch.tick(at(start, 3000)), None);
        watch.state(&held(0), at(start, 3000));

        assert_eq!(watch.tick(at(start, 3900)), None);
        assert_eq!(watch.tick(at(start, 4000)), Some(ComboEvent::Open));
    }

    #[test]
    fn other_buttons_pressed_too_still_count_but_part_of_it_does_not() {
        let start = Instant::now();
        let mut with_extra = ComboWatch::new(COMBO, END_AFTER);
        let mut part = ComboWatch::new(COMBO, END_AFTER);

        with_extra.state(&held(Button::A as u16), start);
        part.state(
            &GamepadState {
                buttons: Button::View as u16,
                ..GamepadState::default()
            },
            start,
        );

        assert_eq!(with_extra.tick(at(start, 1000)), Some(ComboEvent::Open));
        assert_eq!(part.tick(at(start, 1000)), None);
    }

    #[test]
    fn a_reset_ends_the_hold() {
        let start = Instant::now();
        let mut watch = ComboWatch::new(COMBO, END_AFTER);
        watch.state(&held(0), start);

        watch.reset();

        assert_eq!(watch.tick(at(start, 5000)), None);
    }

    #[test]
    fn the_mode_carries_the_end_once_and_the_time_left() {
        let mode = ControllerMode::default();

        mode.ask_end();
        mode.set_left(Some(Duration::from_millis(1200)));

        assert!(mode.take_end());
        assert!(!mode.take_end());
        assert_eq!(mode.left(), Some(Duration::from_millis(1200)));
        mode.set_on(true);
        mode.clear();
        assert!(!mode.is_on());
        assert_eq!(mode.left(), None);
    }

    #[test]
    fn b_leaves_the_mode_only_with_the_settings_window_closed() {
        let steps = [Nav::Down, Nav::Back, Nav::Act];

        assert_eq!(route(steps, false), (vec![Nav::Down], true));
        assert_eq!(route(steps, true), (steps.to_vec(), false));
    }

    #[test]
    fn the_countdown_gives_tenths_of_a_second() {
        assert_eq!(
            countdown(Duration::from_millis(1460)),
            "Keep holding to end the session: 1.5 s"
        );
    }
}
