//! The A button's presses, watched outside both input systems, so that the
//! delay from a press to its input packet is measured the same way for each
//! (T151).

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Receiver,
    },
    thread::JoinHandle,
    time::Instant,
};

use crate::NativeError;
#[cfg(any(windows, target_os = "linux"))]
use std::sync::mpsc;

/// Watches every gamepad's A button on a thread of its own until dropped.
pub struct PressWatch {
    presses: Receiver<Instant>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl PressWatch {
    /// Starts watching. On Linux each press carries the kernel's time of
    /// it; on Windows, the time of the 1 ms poll that first saw A held.
    #[cfg(any(windows, target_os = "linux"))]
    pub fn start() -> Result<Self, NativeError> {
        let (sender, presses) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        #[cfg(target_os = "linux")]
        let thread = crate::linux::press_watch::watch(sender, Arc::clone(&stop))?;
        #[cfg(windows)]
        let thread = crate::windows::press_watch::watch(sender, Arc::clone(&stop))?;
        Ok(Self {
            presses,
            stop,
            thread: Some(thread),
        })
    }

    /// Nothing watches here.
    #[cfg(not(any(windows, target_os = "linux")))]
    pub fn start() -> Result<Self, NativeError> {
        Err(NativeError::Unsupported)
    }

    /// The presses seen since the last call, in order.
    pub fn presses(&self) -> Vec<Instant> {
        self.presses.try_iter().collect()
    }
}

impl Drop for PressWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
