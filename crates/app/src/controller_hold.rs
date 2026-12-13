//! Holds a session's controller back from the console while the settings
//! window waits for a controller button to be set, so that the press that
//! sets it does nothing in the game (#163).

use seriousx_input::{GamepadChange, GamepadState};

/// The hold between the controller and the console, from one read to the
/// next.
#[derive(Debug, Default)]
pub(crate) struct ControllerHold {
    held: bool,
}

impl ControllerHold {
    /// What goes to the console for `change`, read while the hold is
    /// `held` or not. When the hold starts the console gets a released
    /// state, so that nothing stays pressed; when it ends, the controller's
    /// state as `current` gives it. Connections always pass.
    pub(crate) fn pass(
        &mut self,
        held: bool,
        change: Option<GamepadChange>,
        current: impl FnOnce() -> Option<GamepadState>,
    ) -> [Option<GamepadChange>; 2] {
        let edge = match (self.held, held) {
            (false, true) => Some(GamepadChange::State(GamepadState::default())),
            (true, false) => current().map(GamepadChange::State),
            _ => None,
        };
        self.held = held;
        let change = change.filter(|change| !held || !matches!(change, GamepadChange::State(_)));
        [edge, change]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed() -> GamepadState {
        GamepadState {
            buttons: 1,
            ..GamepadState::default()
        }
    }

    fn changes(sent: [Option<GamepadChange>; 2]) -> Vec<GamepadChange> {
        sent.into_iter().flatten().collect()
    }

    #[test]
    fn without_a_hold_every_change_passes() {
        let mut hold = ControllerHold::default();

        let sent = hold.pass(false, Some(GamepadChange::State(pressed())), || None);

        assert_eq!(changes(sent), [GamepadChange::State(pressed())]);
    }

    #[test]
    fn the_start_of_a_hold_releases_everything_once() {
        let mut hold = ControllerHold::default();

        let first = hold.pass(true, None, || Some(pressed()));
        let second = hold.pass(true, None, || Some(pressed()));

        assert_eq!(
            changes(first),
            [GamepadChange::State(GamepadState::default())]
        );
        assert_eq!(changes(second), []);
    }

    #[test]
    fn a_held_controller_sends_no_state() {
        let mut hold = ControllerHold::default();
        hold.pass(true, None, || None);

        let sent = hold.pass(true, Some(GamepadChange::State(pressed())), || None);

        assert_eq!(changes(sent), []);
    }

    #[test]
    fn connections_pass_while_held() {
        let mut hold = ControllerHold::default();
        hold.pass(true, None, || None);

        let connected = hold.pass(true, Some(GamepadChange::Connected), || None);
        let disconnected = hold.pass(true, Some(GamepadChange::Disconnected), || None);

        assert_eq!(changes(connected), [GamepadChange::Connected]);
        assert_eq!(changes(disconnected), [GamepadChange::Disconnected]);
    }

    #[test]
    fn the_end_of_a_hold_sends_the_controller_as_it_is() {
        let mut hold = ControllerHold::default();
        hold.pass(true, None, || None);

        let sent = hold.pass(false, None, || Some(pressed()));

        assert_eq!(changes(sent), [GamepadChange::State(pressed())]);
    }

    #[test]
    fn the_end_of_a_hold_with_no_controller_sends_nothing() {
        let mut hold = ControllerHold::default();
        hold.pass(true, None, || None);

        let sent = hold.pass(false, None, || None);

        assert_eq!(changes(sent), []);
    }
}
