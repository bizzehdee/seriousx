//! Notifications through the notification area. Windows shows them as it
//! does those of an installed app, and wants no identity of the program for
//! them, which the newer interface does: SeriousX also runs from a zip.

use std::{
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleFileNameW,
        UI::{
            Shell::{
                ExtractIconExW, NIF_ICON, NIF_INFO, NIF_TIP, NIIF_RESPECT_QUIET_TIME, NIM_ADD,
                NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DestroyIcon, DestroyWindow, DispatchMessageW, HICON, HWND_MESSAGE,
                IDI_APPLICATION, LoadIconW, MSG, PM_REMOVE, PeekMessageW, WINDOW_EX_STYLE,
                WINDOW_STYLE,
            },
        },
    },
    core::{PCWSTR, w},
};

use crate::NotifyError;

const TITLE: &str = "SeriousX";
/// How long the icon stays after the last notification: with it goes the
/// notification.
const ICON_FOR: Duration = Duration::from_secs(12);
/// How often the window's messages are taken meanwhile.
const TAKE_EVERY: Duration = Duration::from_millis(250);

#[derive(Debug)]
pub(crate) struct Service;

impl Service {
    pub(crate) fn new() -> Self {
        Self
    }

    /// Shows `line`, and what else comes in `more` while its icon stays.
    pub(crate) fn show(&mut self, line: &str, more: &Receiver<String>) -> Result<(), NotifyError> {
        let mut icon = AreaIcon::new(line)?;
        let mut until = Instant::now() + ICON_FOR;
        while Instant::now() < until {
            take_messages();
            if let Ok(line) = more.recv_timeout(TAKE_EVERY) {
                icon.show(&line)?;
                until = Instant::now() + ICON_FOR;
            }
        }
        Ok(())
    }
}

/// The client's icon in the notification area, while it lives.
struct AreaIcon {
    window: HWND,
    /// The program's own, to be destroyed; none when it is the system's.
    own: Option<HICON>,
    data: NOTIFYICONDATAW,
}

impl AreaIcon {
    fn new(line: &str) -> Result<Self, NotifyError> {
        // SAFETY: the class is the system's own, the names are constants,
        // and a window of messages alone has no parent to outlive.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("SeriousX"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )?
        };
        let own = own_icon();
        // SAFETY: the name is a constant of the system for its own icon,
        // which is shared and not to be destroyed.
        let shown = own.or_else(|| unsafe { LoadIconW(None, IDI_APPLICATION) }.ok());
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_INFO,
            hIcon: shown.unwrap_or_default(),
            dwInfoFlags: NIIF_RESPECT_QUIET_TIME,
            ..NOTIFYICONDATAW::default()
        };
        put(&mut data.szTip, TITLE);
        put(&mut data.szInfoTitle, TITLE);
        put(&mut data.szInfo, line);
        // From here on, dropping it takes everything back.
        let icon = Self { window, own, data };
        // SAFETY: the structure has its own size, and its window and icon
        // live as long as it does.
        unsafe { Shell_NotifyIconW(NIM_ADD, &raw const icon.data) }.ok()?;
        Ok(icon)
    }

    fn show(&mut self, line: &str) -> Result<(), NotifyError> {
        put(&mut self.data.szInfo, line);
        // SAFETY: as when it was added.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const self.data) }.ok()?;
        Ok(())
    }
}

impl Drop for AreaIcon {
    fn drop(&mut self) {
        // SAFETY: the icon, its picture and the window were made by `new` on
        // this thread, and are not used after this. Taking back what was not
        // added does nothing.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &raw const self.data);
            if let Some(own) = self.own {
                let _ = DestroyIcon(own);
            }
            let _ = DestroyWindow(self.window);
        }
    }
}

/// The program's first icon.
fn own_icon() -> Option<HICON> {
    let mut path = [0_u16; 1024];
    // SAFETY: no module means the program, and the buffer has its length.
    let length = unsafe { GetModuleFileNameW(None, &mut path) } as usize;
    if length == 0 || length >= path.len() {
        return None;
    }
    let mut icon = HICON::default();
    // SAFETY: the path ends in a zero, as it was shorter than the buffer,
    // and there is room for the one icon asked for.
    let found = unsafe { ExtractIconExW(PCWSTR(path.as_ptr()), 0, Some(&raw mut icon), None, 1) };
    (found == 1 && !icon.is_invalid()).then_some(icon)
}

/// Hands the window its messages, so that nobody waits for it.
fn take_messages() {
    let mut message = MSG::default();
    // SAFETY: the message is written before it is read, on the thread of the
    // window.
    unsafe {
        while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&raw const message);
        }
    }
}

/// Writes `text` to `field`, cut to its length, with a zero at the end.
fn put(field: &mut [u16], text: &str) {
    let mut at = 0;
    for letter in text.chars() {
        let mut units = [0; 2];
        let units = letter.encode_utf16(&mut units);
        if at + units.len() >= field.len() {
            break;
        }
        field[at..at + units.len()].copy_from_slice(units);
        at += units.len();
    }
    field[at..].fill(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_cut_between_letters_and_ends_in_a_zero() {
        let mut field = [7_u16; 4];
        put(&mut field, "ab");
        assert_eq!(field, [97, 98, 0, 0]);
        put(&mut field, "abc\u{1F600}");
        assert_eq!(field, [97, 98, 99, 0]);
        put(&mut field, "ab\u{1F600}");
        assert_eq!(field, [97, 98, 0, 0], "no half of a letter");
    }
}
