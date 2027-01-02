//! Whether the system lets the snap read controllers (#301). A snap reads
//! them only once its interface `joystick` is connected, which the store may
//! leave to the user.

use crate::{text, theme};

/// The command that lets the snap read controllers. Only the system's
/// administrator may run it, so the user does.
pub(crate) const COMMAND: &str = "sudo snap connect seriousx:joystick";

/// What the window shows of it.
#[derive(Debug, Default)]
pub(crate) struct ControllerAccess {
    /// Whether the note shows.
    pub(crate) blocked: bool,
    copied: bool,
}

impl ControllerAccess {
    /// Draws the note with the command, while controllers are blocked and
    /// the user has not hidden it.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        if !self.blocked {
            return;
        }
        egui::Frame::new()
            .fill(theme::SURFACE)
            .corner_radius(theme::PANEL_CORNER)
            .inner_margin(egui::Margin::symmetric(28, 16))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.add(egui::Label::new(text::controllers_blocked()).wrap());
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(COMMAND).monospace());
                    let copy = if self.copied {
                        text::sign_in_copied()
                    } else {
                        text::controllers_copy_command()
                    };
                    if ui.button(copy).clicked() {
                        ui.copy_text(COMMAND.to_owned());
                        self.copied = true;
                    }
                    if ui.button(text::controllers_hide_note()).clicked() {
                        self.blocked = false;
                    }
                });
            });
        ui.add_space(14.0);
    }
}

/// Whether this is the snap and the system keeps controllers from it. False
/// when that cannot be told.
#[cfg(target_os = "linux")]
pub(crate) async fn is_blocked() -> bool {
    if !crate::store::in_snap(crate::user_dirs::environment) {
        return false;
    }
    let (sender, answer) = tokio::sync::oneshot::channel();
    // A thread of its own: the end of the client does not wait for it.
    let asked = std::thread::Builder::new()
        .name("controller access".to_owned())
        .spawn(move || {
            let output = std::process::Command::new("snapctl")
                .args(["is-connected", "joystick"])
                .stdin(std::process::Stdio::null())
                .output();
            _ = sender.send(output);
        });
    let output = match (asked, answer.await) {
        (Ok(_), Ok(Ok(output))) => output,
        (Err(error), _) | (_, Ok(Err(error))) => {
            tracing::debug!(%error, "whether controllers are allowed could not be asked");
            return false;
        }
        (Ok(_), Err(_)) => return false,
    };
    let blocked = says_blocked(output.status.code(), &output.stderr);
    if blocked {
        tracing::warn!("the system keeps controllers from the snap; run: {COMMAND}");
    }
    blocked
}

#[cfg(not(target_os = "linux"))]
pub(crate) async fn is_blocked() -> bool {
    false
}

/// Whether `snapctl is-connected` said no. It also ends with 1 when it
/// fails, and then writes an error.
#[cfg(target_os = "linux")]
fn says_blocked(code: Option<i32>, errors: &[u8]) -> bool {
    code == Some(1) && errors.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::testing;

    #[cfg(target_os = "linux")]
    #[test]
    fn only_a_clear_no_counts_as_blocked() {
        assert!(says_blocked(Some(1), b""));
        assert!(!says_blocked(Some(0), b""));
        assert!(!says_blocked(Some(1), b"error: snapctl: no such plug"));
        assert!(!says_blocked(Some(2), b""));
        assert!(!says_blocked(None, b""));
    }

    #[tokio::test]
    async fn nothing_is_blocked_outside_the_snap() {
        assert!(!is_blocked().await);
    }

    /// The texts of `access` drawn with `events`.
    fn frame(
        context: &egui::Context,
        access: &mut ControllerAccess,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect)> {
        testing::frame(context, egui::vec2(1280.0, 720.0), events, |ui| {
            access.show(ui);
        })
    }

    #[test]
    fn the_note_copies_the_command_and_hides() {
        let context = theme::new_context();
        let mut access = ControllerAccess::default();
        assert!(frame(&context, &mut access, Vec::new()).is_empty());

        access.blocked = true;
        frame(&context, &mut access, Vec::new());
        let texts = frame(&context, &mut access, Vec::new());
        assert!(texts.iter().any(|(text, _)| text == COMMAND), "{texts:?}");

        let click = testing::click_on(&texts, "Copy the command");
        frame(&context, &mut access, click);
        frame(&context, &mut access, Vec::new());
        assert!(access.copied);
        let texts = frame(&context, &mut access, Vec::new());
        assert!(texts.iter().any(|(text, _)| text == "Copied"), "{texts:?}");

        let click = testing::click_on(&texts, "Hide");
        frame(&context, &mut access, click);
        frame(&context, &mut access, Vec::new());
        assert!(frame(&context, &mut access, Vec::new()).is_empty());
    }
}
