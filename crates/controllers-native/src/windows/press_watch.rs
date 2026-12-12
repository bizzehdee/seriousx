//! The A button's presses on Windows (T151): the gamepads of
//! Windows.Gaming.Input polled every 1 ms, each press at the time of the
//! poll that first saw A held. A reading's own `Timestamp` is not used: its
//! unit and epoch are not documented.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    thread::JoinHandle,
    time::Instant,
};

use ::windows::Gaming::Input::{Gamepad, GamepadButtons};

use super::{POLL, SCAN};
use crate::NativeError;

/// Watches the gamepads on a thread of its own until `stop`.
pub(crate) fn watch(
    presses: Sender<Instant>,
    stop: Arc<AtomicBool>,
) -> Result<JoinHandle<()>, NativeError> {
    std::thread::Builder::new()
        .name("press watch".to_owned())
        .spawn(move || run(&presses, &stop))
        .map_err(|error| NativeError::System(error.to_string()))
}

fn run(presses: &Sender<Instant>, stop: &AtomicBool) {
    let mut pads: Vec<(Gamepad, bool)> = Vec::new();
    let mut scanned: Option<Instant> = None;
    while !stop.load(Ordering::Relaxed) {
        if scanned.is_none_or(|at| at.elapsed() >= SCAN) {
            pads = rescan(pads);
            scanned = Some(Instant::now());
        }
        let before: Vec<bool> = pads.iter().map(|(_, held)| *held).collect();
        let after: Vec<bool> = pads
            .iter()
            .map(|(pad, held)| a_held(pad).unwrap_or(*held))
            .collect();
        let now = Instant::now();
        for _ in 0..pressed(&before, &after) {
            let _ = presses.send(now);
        }
        for ((_, held), now_held) in pads.iter_mut().zip(after) {
            *held = now_held;
        }
        std::thread::sleep(POLL);
    }
}

fn a_held(pad: &Gamepad) -> Option<bool> {
    let reading = pad.GetCurrentReading().ok()?;
    Some(reading.Buttons.0 & GamepadButtons::A.0 != 0)
}

/// The gamepads now connected, each with A's last state when it was
/// watched already, else A's state now, so that a scan makes no press.
fn rescan(old: Vec<(Gamepad, bool)>) -> Vec<(Gamepad, bool)> {
    let Ok(list) = Gamepad::Gamepads() else {
        return old;
    };
    (0..list.Size().unwrap_or(0))
        .filter_map(|index| list.GetAt(index).ok())
        .map(|pad| {
            let held = old
                .iter()
                .find(|(known, _)| *known == pad)
                .map(|(_, held)| *held)
                .unwrap_or_else(|| a_held(&pad).unwrap_or(false));
            (pad, held)
        })
        .collect()
}

/// How many gamepads' A went from released to held between two polls.
fn pressed(before: &[bool], after: &[bool]) -> usize {
    before
        .iter()
        .zip(after)
        .filter(|(was, is)| !**was && **is)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_released_then_held_is_a_press() {
        assert_eq!(
            pressed(&[false, true, true, false], &[true, true, false, false]),
            1
        );
        assert_eq!(pressed(&[false, false], &[true, true]), 2);
        assert_eq!(pressed(&[], &[]), 0);
    }
}
