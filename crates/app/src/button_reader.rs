//! The thread that reads one controller's button presses for the
//! remapping of its buttons on the settings screen, and plays the test of
//! its motors there (#230).

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use seriousx_input::{Button, ButtonMaps, DeviceChoice, Gamepads, Motor, Rumble, RumbleReach};
use tokio::sync::mpsc;

use crate::{play::GAMEPAD_POLL, settings_screen::Target};

/// What the thread tells of its controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Told {
    /// A button was pressed.
    Pressed(Button),
    /// The motors that a rumble reaches; none while the controller is not
    /// connected.
    Reach(Option<RumbleReach>),
}

/// A thread that reads one controller's button presses while the remapping
/// of its buttons is shown. Dropping it stops the thread within a poll.
pub(crate) struct ButtonReader {
    pub(crate) controller: String,
    stop: Arc<AtomicBool>,
    /// What it tells; none when the controllers could not be read.
    told: mpsc::UnboundedReceiver<Option<Told>>,
    /// The motors to test.
    tests: std::sync::mpsc::Sender<Motor>,
    /// Set once the reading failed, so that it is neither waited on nor
    /// started again for the same controller.
    failed: bool,
}

impl Drop for ButtonReader {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Starts reading the button presses of `controller`.
pub(crate) fn read_buttons(controller: String) -> ButtonReader {
    let stop = Arc::new(AtomicBool::new(false));
    let (sender, told) = mpsc::unbounded_channel();
    let (tests, tested) = std::sync::mpsc::channel();
    let choice = DeviceChoice::Named(controller.clone());
    let stopped = Arc::clone(&stop);
    let started = std::thread::Builder::new()
        .name("seriousx buttons".to_owned())
        .spawn(move || {
            let mut gamepads = match Gamepads::new(choice, ButtonMaps::new()) {
                Ok(gamepads) => gamepads,
                Err(error) => {
                    tracing::warn!(%error, "the controller's buttons cannot be read");
                    let _ = sender.send(None);
                    return;
                }
            };
            let mut reach = None;
            while !stopped.load(Ordering::Relaxed) {
                // The view that waits for these has gone when a send fails.
                if let Some(button) = gamepads.next_press(Some(GAMEPAD_POLL))
                    && sender.send(Some(Told::Pressed(button))).is_err()
                {
                    return;
                }
                let now = gamepads.rumble_reach();
                if now != reach && sender.send(Some(Told::Reach(now))).is_err() {
                    return;
                }
                reach = now;
                while let Ok(motor) = tested.try_recv() {
                    gamepads.rumble(&Rumble::test(motor));
                }
            }
        });
    if let Err(error) = started {
        // The receiver then ends at once, as a failed read.
        tracing::warn!(%error, "the controller's buttons cannot be read");
    }
    tracing::info!("reading the controller's buttons");
    ButtonReader {
        controller,
        stop,
        told,
        tests,
        failed: false,
    }
}

/// What `reader` tells next, if one reads; never ends otherwise.
/// A thread that ended is a failed read.
pub(crate) async fn next_told(reader: &mut Option<ButtonReader>) -> Option<Told> {
    match reader {
        Some(reader) if !reader.failed => {
            let told = reader.told.recv().await.flatten();
            reader.failed = told.is_none();
            told
        }
        _ => std::future::pending().await,
    }
}

impl ButtonReader {
    /// Runs `motor` alone for a moment, in place of a test still running.
    pub(crate) fn test(&self, motor: Motor) {
        tracing::info!(?motor, "a motor of the controller is tested");
        // The thread has gone after a failed read, which the view shows.
        let _ = self.tests.send(motor);
    }

    /// What has been told next, without waiting; none, once, when the
    /// controllers could not be read. Nothing when nothing waits, or after
    /// a failed read.
    pub(crate) fn try_told(&mut self) -> Option<Option<Told>> {
        if self.failed {
            return None;
        }
        let told = match self.told.try_recv() {
            Ok(told) => told,
            Err(mpsc::error::TryRecvError::Empty) => return None,
            // The thread ended: a failed read.
            Err(mpsc::error::TryRecvError::Disconnected) => None,
        };
        self.failed = told.is_none();
        Some(told)
    }
}

/// Logs what was told for the remapping, a press as set to `waiting` or
/// only shown; none is a failed read. Button names only, never the
/// controller's name.
pub(crate) fn log_told(told: Option<Told>, waiting: Option<Target>) {
    let pressed = match told {
        Some(Told::Reach(reach)) => {
            tracing::info!(?reach, "the motors that the test reaches");
            return;
        }
        Some(Told::Pressed(button)) => Some(button),
        None => None,
    };
    match (pressed, waiting) {
        (None, _) => tracing::warn!("the controller's buttons stopped being read"),
        (Some(button), Some(Target::Sends(sent))) => tracing::info!(
            button = button.name(),
            sends = sent.name(),
            "controller button set"
        ),
        (Some(button), Some(Target::Nothing)) => tracing::info!(
            button = button.name(),
            sends = "none",
            "controller button set"
        ),
        (Some(button), None) => {
            tracing::info!(button = button.name(), "controller button pressed");
        }
    }
}
