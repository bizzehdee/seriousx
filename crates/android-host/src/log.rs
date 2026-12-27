//! Android's log, which `adb logcat -s SeriousX` shows.

use std::ffi::{CStr, CString, c_char, c_int};

const TAG: &CStr = c"SeriousX";
const DEBUG: c_int = 3;
const INFO: c_int = 4;

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    fn __android_log_is_loggable(priority: c_int, tag: *const c_char, default: c_int) -> c_int;
}

/// Writes one line.
pub fn write_log(line: &[u8]) {
    let text: Vec<u8> = line
        .iter()
        .copied()
        .filter(|byte| !matches!(byte, 0 | b'\n'))
        .collect();
    let Ok(text) = CString::new(text) else {
        return;
    };
    // SAFETY: both strings end with NUL, and Android copies them.
    unsafe { __android_log_write(INFO, TAG.as_ptr(), text.as_ptr()) };
}

/// Whether the user asked for the whole log, with
/// `adb shell setprop log.tag.SeriousX DEBUG`.
pub fn is_verbose() -> bool {
    // SAFETY: the tag ends with NUL, and Android only reads it.
    unsafe { __android_log_is_loggable(DEBUG, TAG.as_ptr(), INFO) == 1 }
}
