//! The hold on Windows: a power request that keeps the display on, with the
//! system request that Microsoft says it needs beside it
//! (research/extracts/keep-awake.md).

use ::windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{
            Power::{
                POWER_REQUEST_TYPE, PowerClearRequest, PowerCreateRequest,
                PowerRequestDisplayRequired, PowerRequestSystemRequired, PowerSetRequest,
            },
            SystemServices::POWER_REQUEST_CONTEXT_VERSION,
            Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0},
        },
    },
    core::PWSTR,
};

use crate::HoldError;

const REQUESTS: [POWER_REQUEST_TYPE; 2] = [PowerRequestDisplayRequired, PowerRequestSystemRequired];

pub(crate) fn hold(reason: &str) -> Result<Hold, HoldError> {
    let mut reason: Vec<u16> = reason.encode_utf16().chain([0]).collect();
    let context = REASON_CONTEXT {
        Version: POWER_REQUEST_CONTEXT_VERSION,
        Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
        Reason: REASON_CONTEXT_0 {
            SimpleReasonString: PWSTR(reason.as_mut_ptr()),
        },
    };
    // SAFETY: `context` is a whole REASON_CONTEXT whose simple string is
    // null-terminated and outlives the call, which only reads it.
    let request = unsafe { PowerCreateRequest(&context) }.map_err(HoldError::Windows)?;
    let mut hold = Hold {
        request,
        set: Vec::with_capacity(REQUESTS.len()),
    };
    for kind in REQUESTS {
        // SAFETY: `request` is the open power request made above.
        unsafe { PowerSetRequest(hold.request, kind) }.map_err(HoldError::Windows)?;
        hold.set.push(kind);
    }
    Ok(hold)
}

#[derive(Debug)]
pub(crate) struct Hold {
    request: HANDLE,
    /// The requests set on it, each cleared once on drop.
    set: Vec<POWER_REQUEST_TYPE>,
}

impl Hold {
    pub(crate) fn method(&self) -> &'static str {
        "Windows power request"
    }
}

// SAFETY: a power request's handle is a kernel object's, usable from any
// thread of the process.
unsafe impl Send for Hold {}

impl Drop for Hold {
    fn drop(&mut self) {
        for kind in self.set.drain(..) {
            // SAFETY: the request is open, and `kind` was set on it once.
            if let Err(error) = unsafe { PowerClearRequest(self.request, kind) } {
                tracing::debug!(%error, "a power request was not cleared");
            }
        }
        // SAFETY: the handle was made by `PowerCreateRequest` and is closed once.
        let _ = unsafe { CloseHandle(self.request) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_takes_the_power_requests_and_they_are_let_go() {
        let hold = hold("SeriousX keep-awake test").unwrap();

        assert_eq!(hold.set, REQUESTS);
        drop(hold);
    }
}
