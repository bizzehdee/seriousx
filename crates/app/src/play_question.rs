//! The question before a cloud game of the library starts (#237): it uses
//! playtime, and a game that is installed too can be played on the console.

use egui::vec2;

use crate::{cloud_library::CloudGame, settings_screen, text, theme};

/// The question's width, in points.
const WIDTH: f32 = 420.0;

/// The question that shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlayQuestion {
    pub(crate) game: CloudGame,
    /// The product ID that starts it on the console shown, when it is
    /// installed there.
    pub(crate) installed: Option<String>,
    /// Whether the first button still has to take the focus, for the
    /// controller.
    focus: bool,
}

/// What the user answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer {
    OnConsole,
    InCloud,
    Cancel,
}

impl PlayQuestion {
    pub(crate) fn new(game: CloudGame, installed: Option<String>) -> Self {
        Self {
            game,
            installed,
            focus: true,
        }
    }

    /// Draws the question over the window, for the console named `console`.
    /// Gives the answer. Escape, or B on a controller, cancels.
    pub(crate) fn show(&mut self, ui: &egui::Ui, console: &str) -> Option<Answer> {
        let mut answer = settings_screen::back_pressed(ui).then_some(Answer::Cancel);
        let modal = egui::Modal::new(egui::Id::unique("play question"))
            .frame(theme::over_video().inner_margin(28))
            .show(ui.ctx(), |ui| {
                ui.set_width(WIDTH.min(ui.ctx().content_rect().width() - 80.0));
                ui.spacing_mut().item_spacing.y = 14.0;
                ui.add(egui::Label::new(theme::semibold(&self.game.name, theme::HEADING)).wrap());
                let wide = vec2(ui.available_width(), theme::CONTROL);
                if self.installed.is_some() {
                    let on_console =
                        ui.add(theme::main_button(&text::library_play_on(console)).min_size(wide));
                    self.take_focus(&on_console);
                    if on_console.clicked() {
                        answer = Some(Answer::OnConsole);
                    }
                    let in_cloud =
                        ui.add(egui::Button::new(text::library_play_in_cloud()).min_size(wide));
                    if in_cloud.clicked() {
                        answer = Some(Answer::InCloud);
                    }
                    ui.label(theme::quiet(text::library_uses_playtime()));
                } else {
                    ui.label(theme::quiet(text::library_uses_playtime()));
                    let play = ui.add(theme::main_button(text::button_play()).min_size(wide));
                    self.take_focus(&play);
                    if play.clicked() {
                        answer = Some(Answer::InCloud);
                    }
                }
                let cancel = ui.add(egui::Button::new(text::button_cancel()).min_size(wide));
                if cancel.clicked() {
                    answer = Some(Answer::Cancel);
                }
            });
        answer.or(modal.backdrop_response.clicked().then_some(Answer::Cancel))
    }

    fn take_focus(&mut self, first: &egui::Response) {
        if std::mem::take(&mut self.focus) {
            first.request_focus();
        }
    }
}
