//! The A button's presses on Linux (T151): each evdev device that has the A
//! button, opened read-only and not grabbed, with the kernel's time of each
//! press on the monotonic clock, the clock of `Instant`.

use std::{
    fs::{File, OpenOptions},
    io::{ErrorKind, Read},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use super::{
    BTN_SOUTH, EV_KEY, INPUT_FOLDER, IOC_WRITE, KEY_MAX, WAKE, bits, ioc, is_gamepad, parse_event,
};
use crate::NativeError;

fn eviocsclockid() -> u64 {
    ioc(IOC_WRITE, 0xa0, std::mem::size_of::<libc::c_int>() as u64)
}

/// Opens the gamepads now connected and watches them on a thread of its
/// own until `stop`.
pub(crate) fn watch(
    presses: Sender<Instant>,
    stop: Arc<AtomicBool>,
) -> Result<JoinHandle<()>, NativeError> {
    let devices = open_gamepads();
    tracing::info!(devices = devices.len(), "watching the A button");
    std::thread::Builder::new()
        .name("press watch".to_owned())
        .spawn(move || run(devices, &presses, &stop))
        .map_err(|error| NativeError::System(error.to_string()))
}

/// Every device under `/dev/input` that has the A button, so no keyboard,
/// with its events stamped on the monotonic clock.
fn open_gamepads() -> Vec<File> {
    let Ok(entries) = std::fs::read_dir(INPUT_FOLDER) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("event"))
        })
        .filter_map(|path| {
            let file = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
                .open(&path)
                .ok()?;
            if !is_gamepad(&bits(&file, EV_KEY, KEY_MAX)) {
                return None;
            }
            let clock: libc::c_int = libc::CLOCK_MONOTONIC;
            // SAFETY: EVIOCSCLOCKID reads one `int` through its argument.
            // It sets the clock of this descriptor's events only.
            let set = unsafe {
                libc::ioctl(
                    file.as_raw_fd(),
                    eviocsclockid() as _,
                    &clock as *const libc::c_int,
                ) >= 0
            };
            if !set {
                tracing::debug!("a gamepad's event clock could not be set; it is not watched");
                return None;
            }
            Some(file)
        })
        .collect()
}

fn run(mut devices: Vec<File>, presses: &Sender<Instant>, stop: &AtomicBool) {
    let size = std::mem::size_of::<libc::input_event>();
    let mut buffer = vec![0u8; size * 64];
    while !stop.load(Ordering::Relaxed) && !devices.is_empty() {
        let mut fds: Vec<libc::pollfd> = devices
            .iter()
            .map(|device| libc::pollfd {
                fd: device.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        // SAFETY: a valid array of `pollfd`s of the length given.
        let ready = unsafe {
            libc::poll(
                fds.as_mut_ptr(),
                fds.len() as libc::nfds_t,
                WAKE.as_millis() as i32,
            )
        };
        if ready <= 0 {
            continue;
        }
        let mut gone = Vec::new();
        for (index, fd) in fds.iter().enumerate() {
            if fd.revents == 0 {
                continue;
            }
            loop {
                match devices[index].read(&mut buffer) {
                    Ok(0) => {
                        gone.push(index);
                        break;
                    }
                    Ok(read) => {
                        for event in buffer[..read].chunks_exact(size) {
                            if let Some(stamp) = press_stamp(event) {
                                let at = instant_of(stamp, monotonic_now(), Instant::now());
                                let _ = presses.send(at);
                            }
                        }
                    }
                    Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                    Err(_) => {
                        gone.push(index);
                        break;
                    }
                }
            }
        }
        for index in gone.into_iter().rev() {
            devices.remove(index);
        }
    }
}

/// The time of the event in `bytes`, as the kernel stamped it, when it is a
/// press of the A button.
fn press_stamp(bytes: &[u8]) -> Option<Duration> {
    if parse_event(bytes)? != (EV_KEY, BTN_SOUTH, 1) {
        return None;
    }
    // struct timeval: two `long`s, seconds and microseconds.
    let long = std::mem::size_of::<libc::c_long>();
    let field = |at: usize| -> Option<u64> {
        let bytes = bytes.get(at..at + long)?;
        let value = match long {
            8 => i64::from_ne_bytes(bytes.try_into().ok()?),
            4 => i64::from(i32::from_ne_bytes(bytes.try_into().ok()?)),
            _ => return None,
        };
        u64::try_from(value).ok()
    };
    Some(Duration::from_secs(field(0)?) + Duration::from_micros(field(long)?))
}

/// The `Instant` of a time on the monotonic clock, from the clock's time
/// and the `Instant` read together.
fn instant_of(stamp: Duration, clock_now: Duration, now: Instant) -> Instant {
    let age = clock_now.saturating_sub(stamp);
    now.checked_sub(age).unwrap_or(now)
}

fn monotonic_now() -> Duration {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: clock_gettime writes one `timespec`.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes of an input event, as the kernel lays it out.
    fn event(seconds: i64, micros: i64, kind: u16, code: u16, value: i32) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&(seconds as libc::time_t).to_ne_bytes());
        bytes.extend_from_slice(&(micros as libc::suseconds_t).to_ne_bytes());
        bytes.extend_from_slice(&kind.to_ne_bytes());
        bytes.extend_from_slice(&code.to_ne_bytes());
        bytes.extend_from_slice(&value.to_ne_bytes());
        assert_eq!(bytes.len(), std::mem::size_of::<libc::input_event>());
        bytes
    }

    #[test]
    fn a_press_of_a_gives_the_kernels_time_of_it() {
        assert_eq!(
            press_stamp(&event(12, 345_678, EV_KEY, BTN_SOUTH, 1)),
            Some(Duration::new(12, 345_678_000))
        );
    }

    #[test]
    fn a_release_a_repeat_another_button_or_an_axis_gives_nothing() {
        for (kind, code, value) in [
            (EV_KEY, BTN_SOUTH, 0),
            (EV_KEY, BTN_SOUTH, 2),
            (EV_KEY, super::super::BTN_EAST, 1),
            (super::super::EV_ABS, BTN_SOUTH, 1),
        ] {
            assert_eq!(press_stamp(&event(1, 0, kind, code, value)), None);
        }
        assert_eq!(press_stamp(&[0u8; 4]), None);
    }

    #[test]
    fn a_stamp_becomes_the_instant_as_old_as_it() {
        let now = Instant::now();

        assert_eq!(
            instant_of(Duration::from_millis(990), Duration::from_secs(1), now),
            now - Duration::from_millis(10)
        );
        assert_eq!(
            instant_of(Duration::from_secs(2), Duration::from_secs(1), now),
            now
        );
    }
}
