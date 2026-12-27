//! Notifications of the desktop (#258): the freedesktop service on Linux,
//! the notification area on Windows. A line can name a friend or a game, so
//! none is logged.
//! It knows no other crate of the project.

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

use std::{
    io,
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(windows)]
use windows as system;

/// Why a notification was not shown.
#[cfg(any(target_os = "linux", windows))]
#[derive(Debug, thiserror::Error)]
pub(crate) enum NotifyError {
    #[cfg(target_os = "linux")]
    #[error("the notification service cannot be reached: {0}")]
    Bus(#[from] zbus::Error),
    #[cfg(windows)]
    #[error("Windows refused the notification: {0}")]
    Windows(#[from] ::windows::core::Error),
}

/// Shows notifications from a thread of its own, as the service can take its
/// time. They stay until the user or the system takes them away, or the
/// client ends.
#[derive(Debug)]
pub struct Notifier {
    lines: Sender<String>,
}

impl Notifier {
    pub fn new() -> io::Result<Self> {
        let (lines, received) = mpsc::channel();
        thread::Builder::new()
            .name("notifications".to_owned())
            .spawn(move || show_all(&received))?;
        Ok(Self { lines })
    }

    /// Shows `line`. A failure is only logged.
    pub fn notify(&self, line: String) {
        if self.lines.send(line).is_err() {
            tracing::info!("the thread for notifications has ended");
        }
    }
}

/// Shows each of `lines` until there are no more senders.
fn show_all(lines: &Receiver<String>) {
    #[cfg(any(target_os = "linux", windows))]
    {
        let mut service = system::Service::new();
        while let Ok(line) = lines.recv() {
            if let Err(error) = service.show(&line, lines) {
                tracing::info!(%error, "a notification could not be shown");
            }
        }
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    while lines.recv().is_ok() {
        tracing::debug!("this system has no notifications");
    }
}
