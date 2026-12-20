//! The reason, in a system message box, that `seriousx` or `seriousx play`
//! could not run (T99): started from the Start menu or a launcher, standard
//! error is seen by no one. Standard error keeps the whole error.

use seriousx_pipeline::{GraphicsError, SelectionError};

use crate::{cli::CliError, library::LibraryError, play::PlayError, session_end};

/// The line under every reason.
const DETAILS: &str = "Run `seriousx --verbose` in a terminal for the details.";

/// The sentence that says why the window's run ended with `error`.
pub(crate) fn reason(error: &CliError) -> String {
    match error {
        CliError::Config(error) => format!("The configuration file could not be read: {error}."),
        CliError::Play(error) => play_reason(error).to_owned(),
        CliError::StoredSignIn(_) => stored_sign_in_reason().to_owned(),
        _ => "SeriousX could not start.".to_owned(),
    }
}

fn stored_sign_in_reason() -> &'static str {
    "The stored sign-in could not be used. Run `seriousx` to sign in again."
}

fn play_reason(error: &PlayError) -> &'static str {
    match error {
        PlayError::EventLoop(_) | PlayError::Window(_) => "The window could not be opened.",
        PlayError::Surface(_) => "The GPU cannot draw in the window. Check the graphics driver.",
        PlayError::Graphics(GraphicsError::NoAdapter(_)) => {
            "No GPU on this computer can draw the window. Check the graphics driver."
        }
        PlayError::Graphics(GraphicsError::Device(_)) => {
            "The GPU stopped working. Check the graphics driver."
        }
        PlayError::Selection(SelectionError::UnknownDecoder { .. }) => {
            "The decoder named in seriousx.toml or on the command line is not in this build."
        }
        PlayError::Selection(SelectionError::UnknownRenderer { .. }) => {
            "The renderer named in seriousx.toml or on the command line is not in this build."
        }
        PlayError::Selection(SelectionError::NoDecoder(_)) => {
            "No video decoder works on this computer. Installing FFmpeg adds one that decodes without the GPU's video decoder."
        }
        PlayError::Selection(SelectionError::NoRenderer(_)) => {
            "No renderer works on this computer. Check the graphics driver."
        }
        PlayError::StoredSignIn(_) => stored_sign_in_reason(),
        PlayError::Runtime(_) | PlayError::Setup(_) => "SeriousX could not start.",
        PlayError::StreamThreadLost => "The video stopped unexpectedly.",
        PlayError::Library(LibraryError::List(_)) => {
            "The console's games could not be listed. Check that its remote features are on."
        }
        PlayError::Library(LibraryError::NoGame) => {
            "The console lists no game with that name or product ID. Run `seriousx library` to see them."
        }
        PlayError::Library(LibraryError::SeveralGames(_)) => {
            "Several of the console's games have that name. Give the product ID that `seriousx library` prints."
        }
        PlayError::Transport(_) | PlayError::Stream(_) | PlayError::Live(_) => {
            session_end::reason(error)
        }
    }
}

/// The message box's text for `error`.
pub(crate) fn message(error: &CliError) -> String {
    format!("{}\n\n{DETAILS}", reason(error))
}

/// Shows `error`'s reason in a system message box, and returns when the
/// user closes it.
pub(crate) fn show(error: &CliError) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("SeriousX")
        .set_description(message(error))
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stored_sign_in::StoredSignInError;

    fn play(error: PlayError) -> String {
        reason(&CliError::Play(error))
    }

    #[test]
    fn the_gpu_and_the_backends_each_have_their_reason() {
        assert_eq!(
            play(PlayError::Graphics(GraphicsError::NoAdapter(
                "none".to_owned()
            ))),
            "No GPU on this computer can draw the window. Check the graphics driver."
        );
        assert_eq!(
            play(PlayError::Graphics(GraphicsError::Device(
                "lost".to_owned()
            ))),
            "The GPU stopped working. Check the graphics driver."
        );
        assert_eq!(
            play(PlayError::Selection(SelectionError::UnknownDecoder {
                name: "no-such".to_owned(),
                known: "gpu-video".to_owned(),
            })),
            "The decoder named in seriousx.toml or on the command line is not in this build."
        );
        assert_eq!(
            play(PlayError::Selection(SelectionError::UnknownRenderer {
                name: "no-such".to_owned(),
                known: "wgpu".to_owned(),
            })),
            "The renderer named in seriousx.toml or on the command line is not in this build."
        );
        assert!(
            play(PlayError::Selection(SelectionError::NoDecoder(Vec::new())))
                .starts_with("No video decoder works on this computer.")
        );
        assert_eq!(
            play(PlayError::Selection(SelectionError::NoRenderer(Vec::new()))),
            "No renderer works on this computer. Check the graphics driver."
        );
    }

    #[test]
    fn the_stored_sign_in_and_anything_else_have_a_reason() {
        assert_eq!(
            reason(&CliError::StoredSignIn(StoredSignInError::Rejected)),
            "The stored sign-in could not be used. Run `seriousx` to sign in again."
        );
        assert_eq!(
            play(PlayError::StreamThreadLost),
            "The video stopped unexpectedly."
        );
        assert_eq!(
            reason(&CliError::Output(std::io::Error::other("closed"))),
            "SeriousX could not start."
        );
    }

    #[test]
    fn the_message_ends_with_where_the_details_are() {
        let text = message(&CliError::Play(PlayError::StreamThreadLost));

        assert_eq!(
            text,
            "The video stopped unexpectedly.\n\nRun `seriousx --verbose` in a terminal for the details."
        );
    }
}
