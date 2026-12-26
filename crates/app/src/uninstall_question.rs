//! The question before a game is uninstalled (#253), over its page.

use crate::{
    question::{Question, Words},
    text,
};

/// The question while it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UninstallQuestion(Question);

impl UninstallQuestion {
    pub(crate) fn new() -> Self {
        Self(Question::new())
    }

    /// Asks whether `game`, of `size` when it is known, is to be uninstalled
    /// from `console`. None until the user has answered.
    pub(crate) fn show(
        &mut self,
        ui: &egui::Ui,
        game: &str,
        console: &str,
        size: Option<&str>,
    ) -> Option<bool> {
        let deleted = match size {
            Some(size) => text::uninstall_deletes_size(console, size),
            None => text::uninstall_deletes(console),
        };
        self.0.show(
            ui,
            "uninstall question",
            &Words {
                title: &text::uninstall_title(game),
                text: &deleted,
                quiet: text::uninstall_saves(),
                no: text::button_cancel(),
                yes: text::uninstall_do(),
            },
        )
    }
}
