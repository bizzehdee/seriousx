//! The reason, in a system message box, that `seriousx` or `seriousx play`
//! could not run (T99): started from the Start menu or a launcher, standard
//! error is seen by no one. Standard error keeps the whole error.

use std::borrow::Cow;

use seriousx_pipeline::{GraphicsError, SelectionError};

use crate::{
    cli::CliError,
    cloud_error::{cloud_line, service_line},
    cloud_library::CloudLibraryError,
    library::LibraryError,
    play::PlayError,
    session_end, text,
};

/// The sentence that says why the window's run ended with `error`.
pub(crate) fn reason(error: &CliError) -> String {
    match error {
        CliError::Config(error) => text::error_config(error),
        CliError::Play(error) => play_reason(error).into_owned(),
        CliError::StoredSignIn(_) => stored_sign_in_reason().to_owned(),
        _ => text::error_not_started().to_owned(),
    }
}

fn stored_sign_in_reason() -> &'static str {
    text::error_stored_sign_in()
}

fn play_reason(error: &PlayError) -> Cow<'static, str> {
    let reason = match error {
        PlayError::Cloud(error) => return cloud_line(error),
        PlayError::CloudLibrary(CloudLibraryError::List(error)) => return service_line(error),
        PlayError::CloudLibrary(CloudLibraryError::NoGame) => text::error_no_cloud_game(),
        PlayError::CloudLibrary(CloudLibraryError::SeveralGames(_)) => {
            text::error_several_cloud_games()
        }
        PlayError::EventLoop(_) | PlayError::Window(_) => text::error_window(),
        PlayError::Surface(_) => text::error_surface(),
        PlayError::Graphics(GraphicsError::NoAdapter(_)) => text::error_no_gpu(),
        PlayError::Graphics(GraphicsError::Device(_)) => text::error_gpu_stopped(),
        PlayError::Selection(SelectionError::UnknownDecoder { .. }) => {
            text::error_unknown_decoder()
        }
        PlayError::Selection(SelectionError::UnknownRenderer { .. }) => {
            text::error_unknown_renderer()
        }
        PlayError::Selection(SelectionError::NoDecoder(_)) => text::error_no_decoder(),
        PlayError::Selection(SelectionError::NoRenderer(_)) => text::error_no_renderer(),
        PlayError::StoredSignIn(_) => stored_sign_in_reason(),
        PlayError::Runtime(_) | PlayError::Setup(_) => text::error_not_started(),
        PlayError::StreamThreadLost => text::error_video_stopped(),
        PlayError::Library(LibraryError::List(_)) => text::error_no_games_listed(),
        PlayError::Library(LibraryError::NoGame) => text::error_no_game(),
        PlayError::Library(LibraryError::SeveralGames(_)) => text::error_several_games(),
        PlayError::Transport(_) | PlayError::Stream(_) | PlayError::Live(_) => {
            session_end::reason(error)
        }
    };
    reason.into()
}

/// The message box's text for `error`.
#[cfg(not(target_os = "android"))]
pub(crate) fn message(error: &CliError) -> String {
    format!("{}\n\n{}", reason(error), text::error_details())
}

/// Shows `error`'s reason in a dialog of Android's, which closes the app.
#[cfg(target_os = "android")]
pub(crate) fn show(error: &CliError) {
    seriousx_android_host::show_error(&reason(error));
}

/// Shows `error`'s reason in a system message box, and returns when the
/// user closes it.
#[cfg(not(target_os = "android"))]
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

    #[test]
    fn a_cloud_session_that_failed_has_its_own_reason() {
        assert_eq!(
            play(PlayError::Cloud(Box::new(PlayError::Transport(
                seriousx_core::TransportError::Connection("closed".to_owned())
            )))),
            "The cloud session could not start."
        );
    }
}
