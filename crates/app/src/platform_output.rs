//! `egui`'s platform output on the window thread: the commands that the
//! window applies itself, and the system clipboard.

use egui::OutputCommand;

#[cfg(target_os = "linux")]
use crate::x11_clipboard::X11Clipboard as Clipboard;
#[cfg(not(any(target_os = "android", target_os = "linux")))]
use arboard::Clipboard;

/// The scheme that a link must have to be opened.
const OPENABLE_SCHEME: &str = "https://";

/// Whether `url` may be handed to the system's browser: only `https`
/// addresses, as the sign-in address is.
pub(crate) fn is_openable(url: &str) -> bool {
    url.get(..OPENABLE_SCHEME.len())
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case(OPENABLE_SCHEME))
}

/// Takes the copy commands out of `commands` and hands their text to
/// `copy`, drops each link that may not be opened, and gives the rest for
/// `egui-winit` to apply.
pub(crate) fn take_commands(
    commands: Vec<OutputCommand>,
    mut copy: impl FnMut(String),
) -> Vec<OutputCommand> {
    commands
        .into_iter()
        .filter_map(|command| match command {
            OutputCommand::CopyText(text) => {
                copy(text);
                None
            }
            OutputCommand::OpenUrl(open) if !is_openable(&open.url) => {
                // The address is not logged: it could carry anything.
                tracing::warn!("a link that is not an https address was not opened");
                None
            }
            #[cfg(target_os = "android")]
            OutputCommand::OpenUrl(open) => {
                seriousx_android_host::open_link(&open.url);
                None
            }
            other => Some(other),
        })
        .collect()
}

/// The phone's clipboard.
#[cfg(target_os = "android")]
#[derive(Default)]
pub(crate) struct SystemClipboard;

#[cfg(target_os = "android")]
impl SystemClipboard {
    pub(crate) fn copy(&mut self, text: String) {
        seriousx_android_host::copy_text(&text);
    }
}

/// The system clipboard, opened at the first copy and kept for the life of
/// the window: on X11 the copied text is held by the program that copied
/// it.
#[cfg(not(target_os = "android"))]
#[derive(Default)]
pub(crate) struct SystemClipboard {
    clipboard: Option<Clipboard>,
}

#[cfg(not(target_os = "android"))]
impl SystemClipboard {
    /// Puts `text` on the clipboard. A failure is logged, without the text.
    pub(crate) fn copy(&mut self, text: String) {
        if self.clipboard.is_none() {
            match Clipboard::new() {
                Ok(clipboard) => self.clipboard = Some(clipboard),
                Err(error) => {
                    tracing::warn!(%error, "the clipboard could not be opened");
                    return;
                }
            }
        }
        if let Some(clipboard) = &mut self.clipboard
            && let Err(error) = clipboard.set_text(text)
        {
            tracing::warn!(%error, "the text could not be copied");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(url: &str) -> OutputCommand {
        OutputCommand::OpenUrl(egui::OpenUrl::same_tab(url))
    }

    #[test]
    fn only_https_addresses_may_be_opened() {
        assert!(is_openable("https://www.microsoft.com/link"));
        assert!(is_openable("HTTPS://example.com"));
        assert!(!is_openable("http://www.microsoft.com/link"));
        assert!(!is_openable("file:///etc/passwd"));
        assert!(!is_openable("javascript:alert(1)"));
        assert!(!is_openable("https:/"));
        assert!(!is_openable(""));
    }

    #[test]
    fn copies_are_taken_out_and_their_text_handed_on() {
        let mut copied = Vec::new();

        let rest = take_commands(
            vec![OutputCommand::CopyText("ABCD1234".to_owned())],
            |text| copied.push(text),
        );

        assert_eq!(copied, ["ABCD1234"]);
        assert!(rest.is_empty());
    }

    #[test]
    fn an_https_link_is_kept_and_any_other_dropped() {
        let rest = take_commands(
            vec![
                open("https://www.microsoft.com/link"),
                open("file:///etc/passwd"),
                OutputCommand::TextSelectionSettled("text".to_owned()),
            ],
            |_| panic!("nothing is copied"),
        );

        assert_eq!(
            rest,
            [
                open("https://www.microsoft.com/link"),
                OutputCommand::TextSelectionSettled("text".to_owned()),
            ]
        );
    }
}
