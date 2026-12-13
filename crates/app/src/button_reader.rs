//! The thread that reads one controller's button presses for the
//! remapping of its buttons on the settings screen.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use seriousx_input::{Button, ButtonMaps, DeviceChoice, Gamepads};
use tokio::sync::mpsc;

use crate::play::GAMEPAD_POLL;

/// A thread that reads one controller's button presses while the remapping
/// of its buttons is shown. Dropping it stops the thread within a poll.
pub(crate) struct ButtonReader {
    pub(crate) controller: String,
    stop: Arc<AtomicBool>,
    /// Each button pressed; none when the controllers could not be read.
    presses: mpsc::UnboundedReceiver<Option<Button>>,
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
    let (sender, presses) = mpsc::unbounded_channel();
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
            while !stopped.load(Ordering::Relaxed) {
                if let Some(button) = gamepads.next_press(Some(GAMEPAD_POLL))
                    && sender.send(Some(button)).is_err()
                {
                    return;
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
        presses,
        failed: false,
    }
}

/// The next button press of `reader`, if one reads; never ends otherwise.
/// A thread that ended is a failed read.
pub(crate) async fn next_press(reader: &mut Option<ButtonReader>) -> Option<Button> {
    match reader {
        Some(reader) if !reader.failed => {
            let pressed = reader.presses.recv().await.flatten();
            reader.failed = pressed.is_none();
            pressed
        }
        _ => std::future::pending().await,
    }
}
