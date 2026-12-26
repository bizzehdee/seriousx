//! The panel over "My library" that sets its filter (#247).

use std::collections::BTreeSet;

use egui::vec2;

use crate::{
    game_details::{Genre, Players},
    library_filter::Filter,
    settings_screen, text, theme,
};

/// The panel's width, in points.
const WIDTH: f32 = 860.0;
/// The height that the panel leaves of the window, with its title and its
/// buttons, for the choices.
const AROUND_CHOICES: f32 = 270.0;

/// The filter's panel while it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FilterPanel {
    /// Whether the first choice still has to take the focus, for the
    /// controller.
    focus: bool,
}

/// What the panel has choices for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Offered<'a> {
    /// The genres of the library's games.
    pub(crate) genres: &'a BTreeSet<Genre>,
    /// Whether the cloud's games show.
    pub(crate) cloud: bool,
    /// Whether any games show that may not be installed.
    pub(crate) others: bool,
    /// Whether the user has hidden any games (#256).
    pub(crate) hidden: bool,
}

impl FilterPanel {
    pub(crate) fn new() -> Self {
        Self { focus: true }
    }

    /// Draws the panel over the window, with what is `offered`. True when
    /// it is to close: with "Close", Escape, or B on a controller. What is
    /// chosen applies at once.
    pub(crate) fn show(
        &mut self,
        ui: &egui::Ui,
        filter: &mut Filter,
        offered: Offered<'_>,
    ) -> bool {
        let mut close = settings_screen::back_pressed(ui);
        let window = ui.ctx().content_rect().size();
        let modal = egui::Modal::new(egui::Id::unique("library filter"))
            .frame(theme::over_video().inner_margin(28))
            .show(ui.ctx(), |ui| {
                ui.set_width(WIDTH.min(window.x - 80.0));
                ui.label(theme::semibold(text::filter_title(), theme::HEADING));
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .max_height((window.y - AROUND_CHOICES).max(theme::CONTROL))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        self.choices(ui, filter, offered);
                    });
                ui.add_space(8.0);
                ui.add(egui::Label::new(theme::quiet(text::filter_note())).wrap());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    close |= ui.add(theme::main_button(text::button_close())).clicked();
                    let clear = egui::Button::new(text::filter_clear());
                    if ui.add_enabled(filter.count() > 0, clear).clicked() {
                        *filter = Filter::default();
                    }
                });
            });
        close || modal.backdrop_response.clicked()
    }

    fn choices(&mut self, ui: &mut egui::Ui, filter: &mut Filter, offered: Offered<'_>) {
        if offered.others {
            let texts = [text::library_installed(), text::filter_not_installed()];
            self.either(ui, text::filter_console(), &mut filter.installed, texts);
        }
        if offered.cloud {
            let texts = [text::filter_in_cloud(), text::filter_not_in_cloud()];
            self.either(ui, text::filter_cloud(), &mut filter.cloud, texts);
        }
        group(ui, text::filter_made_for(), |ui| {
            for (on, text) in [
                (&mut filter.optimised, text::filter_optimised()),
                (&mut filter.xbox_one, text::filter_xbox_one()),
            ] {
                if self.choice(ui, *on, text) {
                    *on = !*on;
                }
            }
        });
        group(ui, text::filter_players(), |ui| {
            for way in Players::ALL {
                if self.choice(ui, filter.players.contains(&way), players_text(way)) {
                    toggle(&mut filter.players, way);
                }
            }
        });
        // A chosen one stays, to be turned off.
        let genres: BTreeSet<Genre> = offered.genres.union(&filter.genres).copied().collect();
        if !genres.is_empty() {
            group(ui, text::filter_genre(), |ui| {
                for genre in genres {
                    if self.choice(ui, filter.genres.contains(&genre), genre_text(genre)) {
                        toggle(&mut filter.genres, genre);
                    }
                }
            });
        }
        if offered.hidden || filter.hidden {
            group(ui, text::filter_hidden(), |ui| {
                if self.choice(ui, filter.hidden, text::filter_only_hidden()) {
                    filter.hidden = !filter.hidden;
                }
            });
        }
    }

    /// All games, or those that are, or those that are not; `texts` are the
    /// last two.
    fn either(
        &mut self,
        ui: &mut egui::Ui,
        name: &str,
        value: &mut Option<bool>,
        [is, is_not]: [&str; 2],
    ) {
        group(ui, name, |ui| {
            for (choice, text) in [
                (None, text::filter_all()),
                (Some(true), is),
                (Some(false), is_not),
            ] {
                if self.choice(ui, *value == choice, text) {
                    *value = choice;
                }
            }
        });
    }

    /// One choice, a button that is on or off. True when pressed.
    fn choice(&mut self, ui: &mut egui::Ui, on: bool, text: &str) -> bool {
        let button = ui.add(
            egui::Button::selectable(on, text)
                .frame_when_inactive(true)
                .wrap_mode(egui::TextWrapMode::Extend),
        );
        if std::mem::take(&mut self.focus) {
            button.request_focus();
        }
        if button.gained_focus() {
            button.scroll_to_me(None);
        }
        button.clicked()
    }
}

/// The choices that `contents` draws, in lines beneath `name`.
fn group(ui: &mut egui::Ui, name: &str, contents: impl FnOnce(&mut egui::Ui)) {
    ui.label(theme::quiet(name));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        contents(ui);
    });
    ui.add_space(8.0);
}

fn toggle<T: Ord>(chosen: &mut BTreeSet<T>, value: T) {
    if !chosen.remove(&value) {
        chosen.insert(value);
    }
}

fn players_text(way: Players) -> &'static str {
    match way {
        Players::Single => text::filter_single_player(),
        Players::OnlineMultiplayer => text::filter_online_multiplayer(),
        Players::LocalMultiplayer => text::filter_local_multiplayer(),
        Players::OnlineCoop => text::filter_online_coop(),
        Players::LocalCoop => text::filter_local_coop(),
        Players::SplitScreen => text::filter_split_screen(),
    }
}

fn genre_text(genre: Genre) -> &'static str {
    match genre {
        Genre::ActionAdventure => text::genre_action_adventure(),
        Genre::CardBoard => text::genre_card_board(),
        Genre::Classics => text::genre_classics(),
        Genre::FamilyKids => text::genre_family_kids(),
        Genre::Fighting => text::genre_fighting(),
        Genre::Moba => text::genre_moba(),
        Genre::Music => text::genre_music(),
        Genre::Platformer => text::genre_platformer(),
        Genre::PuzzleTrivia => text::genre_puzzle_trivia(),
        Genre::RacingFlying => text::genre_racing_flying(),
        Genre::RolePlaying => text::genre_role_playing(),
        Genre::Shooter => text::genre_shooter(),
        Genre::Simulation => text::genre_simulation(),
        Genre::Sports => text::genre_sports(),
        Genre::Strategy => text::genre_strategy(),
        Genre::Tools => text::genre_tools(),
        Genre::Other => text::genre_other(),
    }
}
