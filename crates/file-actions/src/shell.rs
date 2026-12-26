//! The actions on Windows, by its shell.

use std::{path::Path, thread};

use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
        UI::{
            Shell::{
                FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_SILENT, FOF_WANTNUKEWARNING,
                ILCreateFromPathW, ILFree, SHFILEOPSTRUCTW, SHFileOperationW,
                SHOpenFolderAndSelectItems, ShellExecuteW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{HSTRING, PCWSTR, w},
};

use crate::ActionError;

/// What `ShellExecuteW` gives at least when it worked.
const STARTED: isize = 33;

pub(crate) fn open(path: &Path) -> Result<(), ActionError> {
    let path = HSTRING::from(path);
    with_com(move || {
        // SAFETY: the strings end in a zero and outlive the call.
        let started = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &path,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if started.0 as isize >= STARTED {
            Ok(())
        } else {
            Err(ActionError::Failed)
        }
    })
}

pub(crate) fn show_in_folder(path: &Path) -> Result<(), ActionError> {
    let path = HSTRING::from(path);
    with_com(move || {
        // SAFETY: the path ends in a zero and outlives the call.
        let item = unsafe { ILCreateFromPathW(&path) };
        if item.is_null() {
            return Err(ActionError::Failed);
        }
        // SAFETY: the item was made above, and without others the folder
        // opens with the item itself marked.
        let shown = unsafe { SHOpenFolderAndSelectItems(item, None, 0) };
        // SAFETY: made above, and freed once.
        unsafe { ILFree(Some(item)) };
        Ok(shown?)
    })
}

pub(crate) fn move_to_bin(path: &Path) -> Result<(), ActionError> {
    // The list of files ends in a second zero.
    let mut from: Vec<u16> = HSTRING::from(path).to_vec();
    from.extend([0, 0]);
    with_com(move || {
        let mut operation = SHFILEOPSTRUCTW {
            hwnd: HWND::default(),
            wFunc: FO_DELETE,
            pFrom: PCWSTR(from.as_ptr()),
            // Where there is no bin, Windows asks before it deletes.
            fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_WANTNUKEWARNING).0
                as u16,
            ..SHFILEOPSTRUCTW::default()
        };
        // SAFETY: the structure and its list, which ends in two zeros,
        // outlive the call.
        let result = unsafe { SHFileOperationW(&raw mut operation) };
        if result == 0 && !operation.fAnyOperationsAborted.as_bool() {
            Ok(())
        } else {
            Err(ActionError::Failed)
        }
    })
}

/// Does `work` on a thread of its own where COM runs, as the shell wants.
fn with_com(
    work: impl FnOnce() -> Result<(), ActionError> + Send + 'static,
) -> Result<(), ActionError> {
    let done = thread::spawn(move || {
        // SAFETY: a new thread, which stops COM again below.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        let result = work();
        // SAFETY: started above, on this thread.
        unsafe { CoUninitialize() };
        result
    });
    match done.join() {
        Ok(result) => result,
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    #[test]
    fn a_file_goes_to_the_bin_and_one_that_is_not_there_fails() {
        let name = format!("seriousx-file-actions-{}.txt", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::write(&path, "x").unwrap();
        crate::move_to_bin(&path).unwrap();
        assert!(!path.exists());
        assert!(crate::move_to_bin(&path).is_err());
    }
}
