//! The standard handles on Windows, through `AttachConsole`, `CONOUT$` and
//! `SetStdHandle` (research/extracts/windows-terminal-attach.md).

use ::windows::{
    Win32::{
        Foundation::{GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE, NO_ERROR},
        Storage::FileSystem::{
            CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
            FILE_TYPE_UNKNOWN, GetFileType, OPEN_EXISTING,
        },
        System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, CONSOLE_MODE, GetConsoleMode, GetStdHandle,
            STD_ERROR_HANDLE, STD_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
        },
    },
    core::w,
};

use crate::{Given, Plan, Use};

/// One standard handle as the process was started with it.
struct Stream {
    id: STD_HANDLE,
    given: Given,
    handle: HANDLE,
}

impl Stream {
    fn read(id: STD_HANDLE) -> Self {
        // SAFETY: `GetStdHandle` only reads the process's standard handle table.
        let Ok(handle) = (unsafe { GetStdHandle(id) }) else {
            return Self {
                id,
                given: Given::Nothing,
                handle: HANDLE::default(),
            };
        };
        Self {
            id,
            given: kind(handle),
            handle,
        }
    }

    fn set(&self, use_: Use, console: Option<HANDLE>) {
        let handle = match (use_, console) {
            (Use::ParentConsole, Some(console)) => console,
            (Use::ParentConsole, None) | (Use::Given, _) => self.handle,
            (Use::Nothing, _) => HANDLE::default(),
        };
        // SAFETY: `handle` is the one the process was started with, the
        // console opened by `parent_console`, which stays open, or null. It
        // runs first in `main`, before any thread could hold the old handle.
        // A failure leaves the handle as it was, which is all that can be done.
        let _ = unsafe { SetStdHandle(self.id, handle) };
    }
}

pub(crate) fn attach_to_parent_terminal() {
    let input = Stream::read(STD_INPUT_HANDLE);
    let output = Stream::read(STD_OUTPUT_HANDLE);
    let error = Stream::read(STD_ERROR_HANDLE);
    let mut plan = Plan::new(input.given, output.given, error.given);
    let mut console = None;
    if plan.needs_parent_console() {
        console = parent_console();
        if console.is_none() {
            plan = plan.without_parent_console();
        }
    }
    // Set after attaching: attaching can fill the standard handles itself.
    input.set(plan.input, console);
    output.set(plan.output, console);
    error.set(plan.error, console);
}

fn kind(handle: HANDLE) -> Given {
    let mut mode = CONSOLE_MODE::default();
    // SAFETY: `handle` comes from `GetStdHandle`, and `mode` is a valid
    // place for the call to write to.
    if unsafe { GetConsoleMode(handle, &mut mode) }.is_ok() {
        return Given::Console;
    }
    // SAFETY: `GetFileType` only reads the handle. It sets the last error,
    // read straight after, to NO_ERROR when the handle is valid.
    if unsafe { GetFileType(handle) } == FILE_TYPE_UNKNOWN && unsafe { GetLastError() } != NO_ERROR
    {
        return Given::Nothing;
    }
    Given::Other
}

/// Attaches to the parent process's console and opens its screen buffer.
/// Nothing when the parent has no console, as from Explorer.
fn parent_console() -> Option<HANDLE> {
    // SAFETY: takes no pointer. It fails when the parent has no console or
    // this process already has one.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.ok()?;
    // SAFETY: the name is a null-terminated constant and no other pointer
    // is passed. The handle is never closed: it is a standard handle for
    // the life of the process. Read and write sharing, as Microsoft asks
    // for a console that child processes may use.
    unsafe {
        CreateFileW(
            w!("CONOUT$"),
            (GENERIC_READ | GENERIC_WRITE).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .ok()
}
