//! The question before a game is uninstalled (#253), over its page.

use crate::{settings_screen, text, theme};

/// The question's width, in points.
const WIDTH: f32 = 560.0;

/// The question while it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UninstallQuestion {
    /// Whether "Cancel" still has to take the focus.
    focus: bool,
}

impl UninstallQuestion {
    pub(crate) fn new() -> Self {
        Self { focus: true }
    }

    /// Asks whether `game`, of `size` when it is known, is to be uninstalled
    /// from `console`. None until the user has answered; "Cancel", Escape, B
    /// and a click beside the question are no.
    pub(crate) fn show(
        &mut self,
        ui: &egui::Ui,
        game: &str,
        console: &str,
        size: Option<&str>,
    ) -> Option<bool> {
        let mut answer = settings_screen::back_pressed(ui).then_some(false);
        let window = ui.ctx().content_rect().size();
        let modal = egui::Modal::new(egui::Id::unique("uninstall question"))
            .frame(theme::over_video().inner_margin(28))
            .show(ui.ctx(), |ui| {
                ui.set_width(WIDTH.min(window.x - 80.0));
                let title = theme::semibold(text::uninstall_title(game), theme::HEADING);
                ui.add(egui::Label::new(title).wrap());
                ui.add_space(8.0);
                let deleted = match size {
                    Some(size) => text::uninstall_deletes_size(console, size),
                    None => text::uninstall_deletes(console),
                };
                ui.add(egui::Label::new(deleted).wrap());
                ui.add_space(4.0);
                ui.add(egui::Label::new(theme::quiet(text::uninstall_saves())).wrap());
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    // The button that deletes nothing has the focus.
                    let cancel = ui.add(theme::main_button(text::button_cancel()));
                    if std::mem::take(&mut self.focus) {
                        cancel.request_focus();
                    }
                    if cancel.clicked() {
                        answer = Some(false);
                    }
                    if ui.button(text::uninstall_do()).clicked() {
                        answer = answer.or(Some(true));
                    }
                });
            });
        if modal.backdrop_response.clicked() {
            answer = Some(false);
        }
        answer
    }
}
