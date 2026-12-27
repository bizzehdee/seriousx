//! Keeps the screen on, and the computer from sleeping because it is idle,
//! while a session runs (#203). A controller's input does not count as the
//! user's activity to the desktop, so without this the screen turns off
//! mid-game. A sleep the user asks for still happens.
//! It knows no other crate of the project, but for `seriousx-android-host`
//! on Android, whose window alone can keep the screen on (#267).

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

/// The system keeps the screen awake while this lives; dropping it lets go.
#[derive(Debug)]
pub struct Hold {
    #[cfg(target_os = "linux")]
    inner: linux::Hold,
    #[cfg(windows)]
    inner: windows::Hold,
    #[cfg(target_os = "android")]
    inner: android::Hold,
}

impl Hold {
    /// What holds the screen awake, for the log.
    pub fn method(&self) -> &'static str {
        #[cfg(any(target_os = "linux", target_os = "android", windows))]
        return self.inner.method();
        #[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
        unreachable!("no hold is made on this system")
    }
}

/// Why the system would not keep the screen awake.
#[derive(Debug, thiserror::Error)]
pub enum HoldError {
    #[cfg(target_os = "linux")]
    #[error("the session bus cannot be reached: {0}")]
    Bus(Box<zbus::Error>),
    #[cfg(target_os = "linux")]
    #[error(
        "neither the desktop portal ({portal}) nor the screen saver service ({screen_saver}) took the request"
    )]
    Refused {
        portal: Box<zbus::Error>,
        screen_saver: Box<zbus::Error>,
    },
    #[cfg(windows)]
    #[error("Windows refused the power request: {0}")]
    Windows(::windows::core::Error),
    #[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
    #[error("keeping the screen awake is not supported on this system")]
    Unsupported,
}

/// Asks the system to keep the screen on and not to sleep when idle, until
/// the returned hold is dropped. `reason` may be shown to the user. It can
/// wait on the session bus on Linux, for a few seconds at most.
pub fn hold(reason: &str) -> Result<Hold, HoldError> {
    #[cfg(target_os = "linux")]
    return linux::hold(reason).map(|inner| Hold { inner });
    #[cfg(windows)]
    return windows::hold(reason).map(|inner| Hold { inner });
    #[cfg(target_os = "android")]
    {
        let _ = reason;
        Ok(Hold {
            inner: android::Hold::new(),
        })
    }
    #[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
    {
        let _ = reason;
        Err(HoldError::Unsupported)
    }
}
