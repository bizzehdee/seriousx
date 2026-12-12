//! The process's own figures, as the system keeps them (T153): each
//! thread's name and its processor time so far, and the resident memory.
//! It knows no other crate of the project.

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

use std::time::Duration;

/// One thread of this process and the processor time it has used so far,
/// in user and system mode together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadTime {
    /// The system's thread ID, unique while the thread runs.
    pub id: u64,
    /// The thread's name, empty when it has none. Linux keeps 15 bytes.
    pub name: String,
    pub time: Duration,
}

/// The threads of this process now; empty where the system is not read.
pub fn threads() -> Vec<ThreadTime> {
    #[cfg(target_os = "linux")]
    return linux::threads();
    #[cfg(windows)]
    return windows::threads();
    #[cfg(not(any(windows, target_os = "linux")))]
    Vec::new()
}

/// The process's resident memory in bytes: the resident set on Linux, the
/// working set on Windows.
pub fn resident_memory() -> Option<u64> {
    #[cfg(target_os = "linux")]
    return linux::resident_memory();
    #[cfg(windows)]
    return windows::resident_memory();
    #[cfg(not(any(windows, target_os = "linux")))]
    None
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn a_named_thread_that_spins_is_listed_with_its_time() {
        let (ready, wait) = std::sync::mpsc::channel();
        let (done, finish) = std::sync::mpsc::channel::<()>();
        let spinner = std::thread::Builder::new()
            .name("figures spin".to_owned())
            .spawn(move || {
                let started = Instant::now();
                while started.elapsed() < Duration::from_millis(50) {
                    std::hint::spin_loop();
                }
                ready.send(()).unwrap();
                let _ = finish.recv();
            })
            .unwrap();
        wait.recv().unwrap();

        let listed = threads();
        drop(done);
        spinner.join().unwrap();

        let spun = listed
            .iter()
            .find(|thread| thread.name == "figures spin")
            .expect("the spinning thread is listed");
        assert!(spun.time >= Duration::from_millis(20), "{:?}", spun.time);
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn the_resident_memory_is_read() {
        assert!(resident_memory().is_some_and(|bytes| bytes > 0));
    }
}
