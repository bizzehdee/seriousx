//! The place "Xbox Live" of the "Captures" tab (#266): what the user's
//! consoles uploaded, and saving one on this computer.

use std::collections::{HashMap, HashSet};

use crate::{
    capture_tiles::{self, Focus, Look, Shape, Tile},
    captures::day_of,
    console_capture_work::{ConsoleDone, ConsoleWanted},
    console_captures::ConsoleCapture,
    settings_screen::back_pressed,
    size_text::size_text,
    text, theme,
    xbox_api::ApiError,
};

/// The width of the panel of one capture.
const PANEL: f32 = 560.0;
/// How many pictures are held before all are let go: each takes about
/// 0.3 MB.
const MAX_HELD: usize = 200;

/// What the place shows.
#[derive(Default)]
pub(crate) struct ConsoleCapturesView {
    /// None until they were had once.
    captures: Option<Vec<ConsoleCapture>>,
    asking: bool,
    /// What came of the last request or download.
    line: Option<String>,
    /// How many percent of the file being saved are here, and its name.
    saving: Option<(String, u8)>,
    /// By ID; none for one that cannot be shown.
    pictures: HashMap<String, Option<egui::TextureHandle>>,
    wanted: Vec<ConsoleWanted>,
    panel: Option<Panel>,
    focus: Focus,
}

/// What can be done with a capture, over the tab.
struct Panel {
    capture: ConsoleCapture,
    /// Whether its first button still has to take the focus.
    focus: bool,
}

impl ConsoleCapturesView {
    /// The user came to the place.
    pub(crate) fn opened(&mut self) {
        if !self.asking {
            self.asking = true;
            self.line = None;
            self.wanted.push(ConsoleWanted::List);
        }
    }

    /// The user left it. What is being saved goes on.
    pub(crate) fn left(&mut self) {
        self.panel = None;
    }

    pub(crate) fn take_wanted(&mut self) -> Vec<ConsoleWanted> {
        std::mem::take(&mut self.wanted)
    }

    /// Every request was stopped, as a session starts.
    pub(crate) fn stopped(&mut self) {
        self.asking = false;
        self.wanted.clear();
        if self.saving.take().is_some() {
            self.line = Some(text::captures_stopped().to_owned());
        }
    }

    /// Takes what was done. True when a file was saved.
    pub(crate) fn done(&mut self, context: &egui::Context, done: ConsoleDone) -> bool {
        match done {
            ConsoleDone::Listed(Ok(captures)) => {
                self.asking = false;
                self.captures = Some(captures);
            }
            ConsoleDone::Listed(Err(error)) => {
                self.asking = false;
                let line = match error {
                    ApiError::NoToken => text::captures_no_token(),
                    ApiError::Refused => text::captures_refused(),
                    ApiError::Unreachable => text::friends_unreachable(),
                };
                self.line = Some(line.to_owned());
            }
            ConsoleDone::Picture(id, picture) => {
                if self.pictures.len() >= MAX_HELD {
                    // Those that show are fetched again.
                    self.pictures.clear();
                }
                let texture = picture.map(|picture| {
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [picture.width as usize, picture.height as usize],
                        &picture.rgba,
                    );
                    context.load_texture("console capture", image, egui::TextureOptions::LINEAR)
                });
                self.pictures.insert(id, texture);
            }
            ConsoleDone::Progress(percent) => {
                if let Some((_, shown)) = &mut self.saving {
                    *shown = percent;
                }
            }
            ConsoleDone::Saved(result) => {
                self.saving = None;
                let saved = result.is_ok();
                self.line = Some(match result {
                    Ok(name) => text::captures_saved(name),
                    Err(error) => error.line().to_owned(),
                });
                return saved;
            }
        }
        false
    }

    /// The line above the grid.
    pub(crate) fn line(&self) -> Option<String> {
        if let Some((_, percent)) = &self.saving {
            return Some(text::captures_saving(text::game_percent(percent)));
        }
        if self.line.is_some() {
            return self.line.clone();
        }
        let line = match &self.captures {
            None => text::captures_asking(),
            Some(captures) if captures.is_empty() => text::captures_none_uploaded(),
            Some(_) => return None,
        };
        Some(line.to_owned())
    }

    /// Draws the grid and the panel. `here` has the names of the files that
    /// are on this computer.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, here: &HashSet<&str>) {
        self.wanted
            .retain(|wanted| !matches!(wanted, ConsoleWanted::Picture(..)));
        let captures = self.captures.take();
        let shown = captures.as_deref().unwrap_or_default();
        let (pictures, wanted) = (&self.pictures, &mut self.wanted);
        let tile = |index: usize| {
            let capture = &shown[index];
            let look = match (pictures.get(&capture.id), &capture.picture) {
                (Some(Some(texture)), _) => Look::Picture(texture.clone()),
                (Some(None), _) | (None, None) => Look::Missing,
                (None, Some(address)) => {
                    let id = capture.id.clone();
                    wanted.push(ConsoleWanted::Picture(id, address.clone()));
                    Look::Wanted
                }
            };
            Tile {
                id: egui::Id::unique(("console capture", &capture.id)),
                title: title(capture),
                about: about(capture),
                price: None,
                badge: None,
                look,
                video: !capture.kind.is_picture(),
            }
        };
        let grid = "console captures";
        if let Some(index) =
            capture_tiles::show(ui, grid, Shape::Wide, shown.len(), &mut self.focus, tile)
        {
            self.panel = Some(Panel {
                capture: shown[index].clone(),
                focus: true,
            });
        }
        self.captures = captures;
        self.show_panel(ui, here);
    }

    /// Draws the panel of the capture chosen, and does what the user asks.
    fn show_panel(&mut self, ui: &egui::Ui, here: &HashSet<&str>) {
        let Some(mut panel) = self.panel.take() else {
            return;
        };
        let name = panel.capture.file_name();
        let mut closed = back_pressed(ui);
        let window = ui.ctx().content_rect().size();
        let modal = egui::Modal::new(egui::Id::unique("console capture panel"))
            .frame(theme::over_video().inner_margin(28))
            .show(ui.ctx(), |ui| {
                ui.set_width(PANEL.min(window.x - 80.0));
                let title = theme::semibold(title(&panel.capture), theme::HEADING);
                ui.add(egui::Label::new(title).wrap());
                ui.add_space(4.0);
                ui.label(theme::quiet(about(&panel.capture)));
                let state = match &self.saving {
                    Some((saving, percent)) if *saving == name => {
                        Some(text::captures_saving(text::game_percent(percent)))
                    }
                    Some(_) => Some(text::captures_one_at_a_time().to_owned()),
                    None if here.contains(name.as_str()) => Some(text::captures_here().to_owned()),
                    None => None,
                };
                let can_save = state.is_none();
                if let Some(state) = state {
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(state).wrap());
                }
                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    if can_save {
                        let save = ui.add(theme::main_button(text::captures_save()));
                        if std::mem::take(&mut panel.focus) {
                            save.request_focus();
                        }
                        if save.clicked() {
                            self.saving = Some((name.clone(), 0));
                            self.line = None;
                            let capture = panel.capture.clone();
                            self.wanted.push(ConsoleWanted::Save(capture));
                            // The button goes.
                            panel.focus = true;
                        }
                    }
                    let close = ui.button(text::button_close());
                    if !can_save && std::mem::take(&mut panel.focus) {
                        close.request_focus();
                    }
                    closed |= close.clicked();
                });
            });
        if closed || modal.backdrop_response.clicked() {
            self.focus.panel_closed();
        } else {
            self.panel = Some(panel);
        }
    }
}

/// The game, or else the kind.
fn title(capture: &ConsoleCapture) -> String {
    let game = capture.game.clone();
    game.unwrap_or_else(|| kind_text(capture).to_owned())
}

fn kind_text(capture: &ConsoleCapture) -> &'static str {
    if capture.kind.is_picture() {
        text::captures_screenshot()
    } else {
        text::captures_clip()
    }
}

/// The kind, a clip's length, the day and the size.
fn about(capture: &ConsoleCapture) -> String {
    let length = capture
        .seconds
        .map(|seconds| format!("{}:{:02}", seconds / 60, seconds % 60));
    [
        Some(kind_text(capture).to_owned()),
        length,
        Some(day_of(&capture.stamp)),
        capture.bytes.map(size_text),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ")
}

#[cfg(test)]
pub(crate) mod tests {
    use egui::vec2;

    use super::*;
    use crate::{
        captures::Kind,
        console_captures::{SaveError, tests::capture},
        game_art::Picture,
        ui_pad::events_for_key,
    };

    /// Made-up captures of both kinds, with pictures for the first two.
    pub(crate) fn filled(context: &egui::Context) -> ConsoleCapturesView {
        let mut view = ConsoleCapturesView::default();
        view.opened();
        let captures = vec![
            capture(Kind::ConsoleClip, "Night Circuit", "20261226-140312"),
            capture(Kind::ConsoleScreenshot, "Hollow Tide", "20261226-120000"),
            capture(Kind::ConsoleScreenshot, "Iron Orchard", "20261221-201500"),
        ];
        let ids: Vec<String> = captures.iter().map(|one| one.id.clone()).collect();
        view.done(context, ConsoleDone::Listed(Ok(captures)));
        for (id, red) in ids.iter().zip([30, 120]) {
            let rgba = (0..90u32 * 160)
                .flat_map(|at| [red, (at / 160) as u8, (at % 160) as u8, 255])
                .collect();
            let picture = Picture {
                width: 160,
                height: 90,
                rgba,
            };
            view.done(context, ConsoleDone::Picture(id.clone(), Some(picture)));
        }
        view
    }

    impl ConsoleCapturesView {
        /// Shows the panel of the first capture alone.
        pub(crate) fn open_for_picture(&mut self, saving: bool) {
            let captures = self.captures.as_mut().unwrap();
            captures.truncate(1);
            let capture = captures[0].clone();
            self.saving = saving.then(|| (capture.file_name(), 42));
            self.panel = Some(Panel {
                capture,
                focus: true,
            });
        }
    }

    fn frame(
        context: &egui::Context,
        view: &mut ConsoleCapturesView,
        here: &[&str],
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect)> {
        let here = here.iter().copied().collect();
        theme::testing::frame(context, vec2(1280.0, 720.0), events, |ui| {
            view.show(ui, &here);
        })
    }

    fn has(texts: &[(String, egui::Rect)], wanted: &str) -> bool {
        texts.iter().any(|(text, _)| text == wanted)
    }

    #[test]
    fn it_is_asked_each_time_that_it_is_opened_and_says_what_came() {
        let context = theme::new_context();
        let mut view = ConsoleCapturesView::default();
        assert_eq!(view.take_wanted(), []);
        view.opened();
        view.opened();
        assert_eq!(view.take_wanted(), [ConsoleWanted::List], "asked once");
        assert_eq!(view.line().as_deref(), Some(text::captures_asking()));
        for (error, line) in [
            (ApiError::NoToken, text::captures_no_token()),
            (ApiError::Refused, text::captures_refused()),
            (ApiError::Unreachable, text::friends_unreachable()),
        ] {
            view.done(&context, ConsoleDone::Listed(Err(error)));
            assert_eq!(view.line().as_deref(), Some(line));
        }
        view.opened();
        assert_eq!(view.take_wanted(), [ConsoleWanted::List]);
        view.done(&context, ConsoleDone::Listed(Ok(Vec::new())));
        assert_eq!(view.line().as_deref(), Some(text::captures_none_uploaded()));
    }

    #[test]
    fn each_capture_shows_and_one_without_its_picture_wants_it() {
        let context = theme::new_context();
        let mut view = filled(&context);
        view.take_wanted();
        let texts = frame(&context, &mut view, &[], Vec::new());
        for wanted in [
            "Night Circuit",
            "Clip, 0:28, 2026-12-26, 22 MB",
            "Hollow Tide",
            "Screenshot, 2026-12-26, 2 MB",
        ] {
            assert!(has(&texts, wanted), "{wanted}: {texts:?}");
        }
        let wanted = view.take_wanted();
        let id = "20261221-201500";
        assert!(
            matches!(&wanted[..], [ConsoleWanted::Picture(of, _)] if of == id),
            "{wanted:?}"
        );
    }

    #[test]
    fn a_capture_is_saved_from_its_panel_one_at_a_time() {
        let context = theme::new_context();
        let mut view = filled(&context);
        view.take_wanted();
        frame(&context, &mut view, &[], Vec::new());
        frame(&context, &mut view, &[], events_for_key(egui::Key::Tab));
        frame(&context, &mut view, &[], events_for_key(egui::Key::Enter));
        frame(&context, &mut view, &[], Vec::new());
        // The button to save has the focus.
        frame(&context, &mut view, &[], events_for_key(egui::Key::Enter));
        let saves = |view: &mut ConsoleCapturesView| {
            let wanted = view.take_wanted();
            let save = |one: &&ConsoleWanted| matches!(one, ConsoleWanted::Save(_));
            wanted.iter().filter(save).count()
        };
        assert_eq!(saves(&mut view), 1);
        view.done(&context, ConsoleDone::Progress(42));
        let texts = frame(&context, &mut view, &[], Vec::new());
        assert!(has(&texts, "Saving… 42 %"), "{texts:?}");
        assert!(!has(&texts, text::captures_save()), "{texts:?}");
        assert_eq!(view.line().as_deref(), Some("Saving… 42 %"));

        // Another one waits.
        let other = capture(Kind::ConsoleScreenshot, "Hollow Tide", "20261226-120000");
        let name = other.file_name();
        let name = name.as_str();
        view.panel.as_mut().unwrap().capture = other;
        let texts = frame(&context, &mut view, &[], Vec::new());
        assert!(has(&texts, text::captures_one_at_a_time()), "{texts:?}");

        assert!(view.done(&context, ConsoleDone::Saved(Ok(name.to_owned()))));
        let line = format!("Saved as {name}");
        assert_eq!(view.line().as_deref(), Some(line.as_str()));
        let texts = frame(&context, &mut view, &[name], Vec::new());
        assert!(has(&texts, text::captures_here()), "{texts:?}");
        assert!(!has(&texts, text::captures_save()), "{texts:?}");
        assert_eq!(saves(&mut view), 0);

        frame(
            &context,
            &mut view,
            &[name],
            events_for_key(egui::Key::Escape),
        );
        assert!(view.panel.is_none());
    }

    #[test]
    fn a_failure_and_a_session_say_why_nothing_was_saved() {
        let context = theme::new_context();
        let mut view = filled(&context);
        view.saving = Some(("a".to_owned(), 5));
        let failed = ConsoleDone::Saved(Err(SaveError::Gone));
        assert!(!view.done(&context, failed));
        assert_eq!(view.line().as_deref(), Some(text::captures_gone()));

        view.stopped();
        assert_eq!(view.line().as_deref(), Some(text::captures_gone()));
        view.saving = Some(("a".to_owned(), 5));
        view.stopped();
        assert_eq!(view.line().as_deref(), Some(text::captures_stopped()));
    }
}
