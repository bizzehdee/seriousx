//! The figures on Windows: the process's threads from a ToolHelp snapshot,
//! each one's times and description, and the process's working set.

use std::time::Duration;

use ::windows::Win32::{
    Foundation::{CloseHandle, FILETIME, HANDLE, HLOCAL, LocalFree},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
        },
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::{
            GetCurrentProcess, GetCurrentProcessId, GetThreadDescription, GetThreadTimes,
            OpenThread, THREAD_QUERY_LIMITED_INFORMATION,
        },
    },
};

use crate::ThreadTime;

/// A handle that is closed when dropped.
struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by this module and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub(crate) fn threads() -> Vec<ThreadTime> {
    // SAFETY: plain system calls; the snapshot's handle is owned and closed.
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) }) else {
        return Vec::new();
    };
    let snapshot = Owned(snapshot);
    // SAFETY: no argument.
    let process = unsafe { GetCurrentProcessId() };
    let mut entry = THREADENTRY32 {
        dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    let mut found = Vec::new();
    // SAFETY: `entry` is a THREADENTRY32 whose size is set, as the call needs.
    let mut more = unsafe { Thread32First(snapshot.0, &mut entry) }.is_ok();
    while more {
        if entry.th32OwnerProcessID == process
            && let Some(thread) = thread(entry.th32ThreadID)
        {
            found.push(thread);
        }
        // SAFETY: as for Thread32First.
        more = unsafe { Thread32Next(snapshot.0, &mut entry) }.is_ok();
    }
    found
}

fn thread(id: u32) -> Option<ThreadTime> {
    // SAFETY: opens a handle that is owned and closed.
    let handle = Owned(unsafe { OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, id) }.ok()?);
    let mut times = [FILETIME::default(); 4];
    let [created, exited, kernel, user] = &mut times;
    // SAFETY: four valid FILETIMEs for the call to write.
    unsafe { GetThreadTimes(handle.0, created, exited, kernel, user) }.ok()?;
    Some(ThreadTime {
        id: u64::from(id),
        name: description(&handle).unwrap_or_default(),
        time: filetime(*kernel) + filetime(*user),
    })
}

/// The thread's description, the name Rust gives a thread on Windows.
fn description(handle: &Owned) -> Option<String> {
    // SAFETY: the system allocates the text, which is freed below.
    let text = unsafe { GetThreadDescription(handle.0) }.ok()?;
    // SAFETY: a NUL-terminated wide string from the system.
    let name = unsafe { text.to_string() }.ok();
    // SAFETY: the text was allocated with LocalAlloc, as the call documents.
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    name
}

/// A FILETIME span, in 100 ns units, as a duration.
fn filetime(time: FILETIME) -> Duration {
    let units = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    Duration::from_nanos(units.saturating_mul(100))
}

pub(crate) fn resident_memory() -> Option<u64> {
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: the counters' size is given; the pseudo handle needs no closing.
    let read = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
    read.as_bool().then_some(counters.WorkingSetSize as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filetime_counts_in_hundreds_of_nanoseconds() {
        let time = FILETIME {
            dwLowDateTime: 10_000_000,
            dwHighDateTime: 1,
        };

        assert_eq!(
            filetime(time),
            Duration::from_nanos(((1u64 << 32) + 10_000_000) * 100)
        );
    }
}
