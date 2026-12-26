//! A question over the window with two answers, of which the one that changes
//! nothing has the focus (#253, #218).

use crate::{settings_screen, theme};

/// The question's width, in points.
const WIDTH: f32 = 560.0;

/// What a question says.
pub(crate) struct Words<'a> {
    pub(crate) title: &'a str,
    pub(crate) text: &'a str,
    /// Beneath the text, in the quiet colour.
    pub(crate) quiet: &'a str,
    pub(crate) no: &'a str,
    pub(crate) yes: &'a str,
}

/// A question while it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Question {
    /// Whether the "no" button still has to take the focus.
    focus: bool,
}

impl Question {
    pub(crate) fn new() -> Self {
        Self { focus: true }
    }

    /// Asks `words`. None until the user has answered; Escape, B and a click
    /// beside the question are no.
    pub(crate) fn show(&mut self, ui: &egui::Ui, id: &str, words: &Words<'_>) -> Option<bool> {
        let mut answer = settings_screen::back_pressed(ui).then_some(false);
        let window = ui.ctx().content_rect().size();
        let modal = egui::Modal::new(egui::Id::unique(id))
            .frame(theme::over_video().inner_margin(28))
            .show(ui.ctx(), |ui| {
                ui.set_width(WIDTH.min(window.x - 80.0));
                let title = theme::semibold(words.title, theme::HEADING);
                ui.add(egui::Label::new(title).wrap());
                ui.add_space(8.0);
                ui.add(egui::Label::new(words.text).wrap());
                ui.add_space(4.0);
                ui.add(egui::Label::new(theme::quiet(words.quiet)).wrap());
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    // The button that changes nothing has the focus.
                    let no = ui.add(theme::main_button(words.no));
                    if std::mem::take(&mut self.focus) {
                        no.request_focus();
                    }
                    if no.clicked() {
                        answer = Some(false);
                    }
                    if ui.button(words.yes).clicked() {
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
