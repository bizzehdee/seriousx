//! The "Captures" tab of the main window (#261): the recordings, replays and
//! screenshots that the client saved, and what can be done with each.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use crate::{
    capture_tiles::{self, Focus, Look, Shape, Tile},
    capture_work::{Done, FileAction, Wanted},
    captures::{Capture, Kind},
    console_captures_view::ConsoleCapturesView,
    main_frame, phone,
    question::{Question, Words},
    settings_screen::back_pressed,
    size_text::size_text,
    text, theme,
};

/// The width of the panel of one capture.
const PANEL: f32 = 560.0;
/// How many pictures are held before all are let go: each takes about
/// 0.5 MB.
const MAX_HELD: usize = 120;

/// What can be done with a capture, over the tab.
struct Panel {
    capture: Capture,
    /// Whether its first button still has to take the focus.
    focus: bool,
    /// The question before it is deleted.
    question: Option<Question>,
}

/// Where the captures that show are (#266).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Place {
    #[default]
    Computer,
    XboxLive,
}

/// What the tab shows.
#[derive(Default)]
pub(crate) struct CapturesView {
    place: Place,
    /// What the user's consoles uploaded.
    pub(crate) xbox_live: ConsoleCapturesView,
    /// None until they were read.
    captures: Option<Vec<Capture>>,
    /// Whether the tab showed the last time that it was followed.
    shows: bool,
    /// Why something was not done.
    line: Option<&'static str>,
    /// The screenshots' pictures; none for one that cannot be shown.
    pictures: HashMap<PathBuf, Option<egui::TextureHandle>>,
    wanted: Vec<Wanted>,
    panel: Option<Panel>,
    focus: Focus,
}

impl CapturesView {
    /// Takes what is to be done, while the tab `shows` or not. The folders
    /// are read each time that it is opened.
    pub(crate) fn follow(&mut self, shows: bool) -> Vec<Wanted> {
        if shows && !self.shows {
            self.wanted.push(Wanted::List);
            if self.place == Place::XboxLive {
                self.xbox_live.opened();
            }
        }
        if !shows {
            self.xbox_live.left();
            self.panel = None;
            self.line = None;
        }
        self.shows = shows;
        std::mem::take(&mut self.wanted)
    }

    /// Reads the folders again, as a capture was saved.
    pub(crate) fn read_again(&mut self) {
        self.wanted.push(Wanted::List);
    }

    /// Forgets what Xbox Live gave, as the user signed out.
    pub(crate) fn signed_out(&mut self) {
        self.xbox_live = ConsoleCapturesView::default();
        self.place = Place::Computer;
    }

    /// Takes what was done.
    pub(crate) fn done(&mut self, context: &egui::Context, done: Done) {
        match done {
            Done::Listed(captures, failed) => {
                self.pictures
                    .retain(|path, _| captures.iter().any(|one| one.path == *path));
                self.captures = Some(captures);
                self.line = failed.then(text::captures_unread);
            }
            Done::Picture(path, picture) => {
                if self.pictures.len() >= MAX_HELD {
                    // Those that show are read again.
                    self.pictures.clear();
                }
                let texture = picture.map(|picture| {
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [picture.width as usize, picture.height as usize],
                        &picture.rgba,
                    );
                    context.load_texture("capture", image, egui::TextureOptions::LINEAR)
                });
                self.pictures.insert(path, texture);
            }
            Done::Acted(action, path, true) => {
                if let (FileAction::MoveToBin, Some(captures)) = (action, &mut self.captures) {
                    captures.retain(|one| one.path != path);
                }
            }
            Done::Acted(action, _, false) => {
                self.line = Some(match action {
                    FileAction::Open => text::captures_not_opened(),
                    FileAction::ShowInFolder => text::captures_not_shown(),
                    FileAction::MoveToBin => text::captures_not_deleted(),
                });
                // It may have gone.
                self.wanted.push(Wanted::List);
            }
        }
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        self.wanted
            .retain(|wanted| !matches!(wanted, Wanted::Picture(_)));
        ui.horizontal(|ui| {
            ui.heading(text::tab_captures());
            ui.add_space(12.0);
            self.places(ui);
        });
        let line = match (self.place, &self.captures) {
            (Place::XboxLive, _) => self.xbox_live.line(),
            _ if self.line.is_some() => self.line.map(str::to_owned),
            (_, None) => Some(text::captures_reading().to_owned()),
            (_, Some(captures)) if captures.is_empty() => Some(text::captures_none().to_owned()),
            (_, Some(_)) => None,
        };
        if let Some(line) = line {
            ui.add_space(4.0);
            ui.add(egui::Label::new(theme::quiet(line)).wrap());
        }
        ui.add_space(14.0);
        if self.place == Place::XboxLive {
            let captures = self.captures.iter().flatten();
            let here: HashSet<&str> = captures.map(|one| one.name.as_str()).collect();
            self.xbox_live.show(ui, &here);
        } else {
            self.grid(ui);
            self.show_panel(ui);
        }
    }

    /// The two places, of which one is open.
    fn places(&mut self, ui: &mut egui::Ui) {
        for (place, name) in [
            (Place::Computer, text::captures_computer()),
            (Place::XboxLive, text::captures_xbox_live()),
        ] {
            let button = main_frame::tab(ui, name, theme::BODY, place == self.place);
            if button.clicked() && place != self.place {
                self.place = place;
                match place {
                    Place::Computer => self.xbox_live.left(),
                    Place::XboxLive => self.xbox_live.opened(),
                }
            }
        }
    }

    fn grid(&mut self, ui: &mut egui::Ui) {
        let shown = self.captures.as_deref().unwrap_or_default();
        let (pictures, wanted) = (&self.pictures, &mut self.wanted);
        let tile = |index: usize| {
            let capture = &shown[index];
            let look = match pictures.get(&capture.path) {
                Some(Some(texture)) => Look::Picture(texture.clone()),
                Some(None) => Look::Missing,
                None if !capture.kind.is_picture() => Look::Missing,
                None => {
                    wanted.push(Wanted::Picture(capture.path.clone()));
                    Look::Wanted
                }
            };
            Tile {
                id: egui::Id::unique(("capture", &capture.path)),
                title: kind_text(capture.kind).to_owned(),
                about: about(capture),
                price: None,
                badge: None,
                look,
                video: !capture.kind.is_picture(),
            }
        };
        let chosen = capture_tiles::show(
            ui,
            "captures",
            Shape::Wide,
            shown.len(),
            &mut self.focus,
            tile,
        );
        if let Some(index) = chosen {
            let capture = shown[index].clone();
            self.line = None;
            self.panel = Some(Panel {
                capture,
                focus: true,
                question: None,
            });
        }
    }

    /// Draws the panel of the capture chosen, and does what the user asks.
    fn show_panel(&mut self, ui: &egui::Ui) {
        let Some(mut panel) = self.panel.take() else {
            return;
        };
        if let Some(question) = &mut panel.question {
            let about = about(&panel.capture);
            let words = Words {
                title: text::captures_delete_title(),
                text: &panel.capture.name,
                quiet: delete_text(),
                no: text::button_cancel(),
                yes: text::captures_delete(),
            };
            match question.show(ui, &about, &words) {
                Some(true) => {
                    self.act(FileAction::MoveToBin, &panel.capture);
                    self.focus.panel_closed();
                    return;
                }
                Some(false) => {
                    panel.question = None;
                    panel.focus = true;
                }
                None => {}
            }
            self.panel = Some(panel);
            return;
        }
        let mut closed = back_pressed(ui);
        let window = ui.ctx().content_rect().size();
        let modal = egui::Modal::new(egui::Id::unique("capture panel"))
            .frame(theme::over_video().inner_margin(28))
            .show(ui.ctx(), |ui| {
                ui.set_width(PANEL.min(window.x - 80.0));
                ui.label(theme::semibold(
                    kind_text(panel.capture.kind),
                    theme::HEADING,
                ));
                ui.add_space(4.0);
                ui.label(theme::quiet(about(&panel.capture)));
                ui.add(egui::Label::new(theme::quiet(&panel.capture.name)).truncate());
                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    let open = ui.add(theme::main_button(text::captures_open()));
                    if std::mem::take(&mut panel.focus) {
                        open.request_focus();
                    }
                    if open.clicked() {
                        self.act(FileAction::Open, &panel.capture);
                        closed = true;
                    }
                    if !phone::IS_PHONE && ui.button(text::captures_show()).clicked() {
                        self.act(FileAction::ShowInFolder, &panel.capture);
                        closed = true;
                    }
                    if ui.button(text::captures_delete()).clicked() {
                        panel.question = Some(Question::new());
                    }
                    if ui.button(text::button_close()).clicked() {
                        closed = true;
                    }
                });
            });
        if closed || modal.backdrop_response.clicked() {
            self.focus.panel_closed();
        } else {
            self.panel = Some(panel);
        }
    }

    fn act(&mut self, action: FileAction, capture: &Capture) {
        self.wanted.push(Wanted::Act(action, capture.path.clone()));
    }
}

fn kind_text(kind: Kind) -> &'static str {
    match kind {
        Kind::Screenshot => text::captures_screenshot(),
        Kind::Replay => text::captures_replay(),
        Kind::Recording => text::captures_recording(),
        Kind::ConsoleScreenshot => text::captures_console_screenshot(),
        Kind::ConsoleClip => text::captures_console_clip(),
    }
}

/// The day and the size of `capture`.
fn about(capture: &Capture) -> String {
    format!("{}, {}", capture.day(), size_text(capture.bytes))
}

/// Where a deleted file goes: a phone has no bin that an app can use alone.
fn delete_text() -> &'static str {
    if phone::IS_PHONE {
        text::captures_delete_for_good()
    } else {
        text::captures_delete_text()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use egui::vec2;

    use super::*;
    use crate::{captures::tests::capture, game_art::Picture, ui_pad::events_for_key};

    /// Captures of each kind, and a picture for the first.
    pub(crate) fn filled(context: &egui::Context) -> CapturesView {
        let mut view = CapturesView::default();
        view.follow(true);
        let captures = vec![
            capture(Kind::Screenshot, "20261226-140312", 2_400_000),
            capture(Kind::Replay, "20261226-135905", 84_000_000),
            capture(Kind::Recording, "20261224-201500", 5_310_000_000),
            capture(Kind::Screenshot, "20261223-091500", 3_100_000),
            capture(Kind::Screenshot, "20261223-091000", 1_900_000),
        ];
        let (first, last) = (captures[0].path.clone(), captures[4].path.clone());
        view.done(context, Done::Listed(captures, false));
        let rgba = (0..90u32 * 160)
            .flat_map(|at| [(at / 160) as u8, 110, (at % 160) as u8, 255])
            .collect();
        let picture = Picture {
            width: 160,
            height: 90,
            rgba,
        };
        view.done(context, Done::Picture(first, Some(picture)));
        view.done(context, Done::Picture(last, None));
        view
    }

    impl CapturesView {
        /// Shows what `xbox_live` has.
        pub(crate) fn show_xbox_live(&mut self, xbox_live: ConsoleCapturesView) {
            self.place = Place::XboxLive;
            self.xbox_live = xbox_live;
        }

        /// Shows the panel of the first capture, or the question on it. The
        /// others go, as their texts would stand behind it.
        pub(crate) fn open_for_picture(&mut self, delete: bool) {
            let captures = self.captures.as_mut().unwrap();
            captures.truncate(1);
            let capture = captures[0].clone();
            self.panel = Some(Panel {
                capture,
                focus: true,
                question: delete.then(Question::new),
            });
        }
    }

    fn frame(
        context: &egui::Context,
        view: &mut CapturesView,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect)> {
        let size = vec2(1280.0, 720.0);
        theme::testing::frame(context, size, events, |ui| view.show(ui))
    }

    fn click(context: &egui::Context, view: &mut CapturesView, on: &str) {
        // A panel is drawn from its second frame.
        frame(context, view, Vec::new());
        let texts = frame(context, view, Vec::new());
        frame(context, view, theme::testing::click_on(&texts, on));
    }

    fn has(texts: &[(String, egui::Rect)], wanted: &str) -> bool {
        texts.iter().any(|(text, _)| text == wanted)
    }

    /// Opens the panel of the first capture, with the keyboard.
    fn open_first(context: &egui::Context, view: &mut CapturesView) {
        frame(context, view, Vec::new());
        context.memory_mut(|memory| {
            if let Some(focused) = memory.focused() {
                memory.surrender_focus(focused);
            }
        });
        // Past the two places.
        for _ in 0..3 {
            frame(context, view, events_for_key(egui::Key::Tab));
        }
        frame(context, view, events_for_key(egui::Key::Enter));
        assert!(view.panel.is_some());
    }

    #[test]
    fn the_folders_are_read_when_the_tab_opens() {
        let context = theme::new_context();
        let mut view = CapturesView::default();
        assert_eq!(view.follow(false), []);
        assert_eq!(view.follow(true), [Wanted::List]);
        assert!(has(
            &frame(&context, &mut view, Vec::new()),
            "Looking for captures…"
        ));
        assert_eq!(view.follow(true), []);
        view.done(&context, Done::Listed(Vec::new(), false));
        let texts = frame(&context, &mut view, Vec::new());
        assert!(has(&texts, text::captures_none()), "{texts:?}");
        view.done(&context, Done::Listed(Vec::new(), true));
        let texts = frame(&context, &mut view, Vec::new());
        assert!(has(&texts, text::captures_unread()), "{texts:?}");
        assert_eq!(view.follow(false), []);
        assert_eq!(view.follow(true), [Wanted::List]);
    }

    #[test]
    fn only_a_screenshot_without_its_picture_wants_it() {
        let context = theme::new_context();
        let mut view = filled(&context);
        frame(&context, &mut view, Vec::new());
        frame(&context, &mut view, Vec::new());
        let lacks = capture(Kind::Screenshot, "20261223-091500", 0).path;
        assert_eq!(view.follow(true), [Wanted::Picture(lacks)]);
    }

    #[test]
    fn the_first_button_of_the_panel_has_the_focus() {
        let context = theme::new_context();
        let mut view = filled(&context);
        view.follow(true);
        open_first(&context, &mut view);
        frame(&context, &mut view, Vec::new());
        frame(&context, &mut view, events_for_key(egui::Key::Enter));
        let first = capture(Kind::Screenshot, "20261226-140312", 0).path;
        let open = Wanted::Act(FileAction::Open, first);
        assert!(view.follow(true).contains(&open));

        // And then its tile again.
        frame(&context, &mut view, Vec::new());
        frame(&context, &mut view, events_for_key(egui::Key::Enter));
        assert!(view.panel.is_some());
    }

    #[test]
    fn a_capture_is_opened_and_shown_from_its_panel() {
        let context = theme::new_context();
        let mut view = filled(&context);
        let first = capture(Kind::Screenshot, "20261226-140312", 0).path;
        for (button, action) in [
            ("Open", FileAction::Open),
            ("Show in folder", FileAction::ShowInFolder),
        ] {
            open_first(&context, &mut view);
            view.follow(true);
            click(&context, &mut view, button);
            let wanted = view.follow(true);
            assert!(
                wanted.contains(&Wanted::Act(action, first.clone())),
                "{wanted:?}"
            );
            assert!(view.panel.is_none());
        }
        view.done(&context, Done::Acted(FileAction::Open, first, false));
        let texts = frame(&context, &mut view, Vec::new());
        assert!(has(&texts, text::captures_not_opened()), "{texts:?}");
        assert!(view.follow(true).contains(&Wanted::List));
    }

    #[test]
    fn xbox_live_is_asked_only_once_its_place_is_chosen() {
        use crate::console_capture_work::ConsoleWanted;

        let context = theme::new_context();
        let mut view = filled(&context);
        frame(&context, &mut view, Vec::new());
        assert_eq!(view.xbox_live.take_wanted(), []);
        click(&context, &mut view, "Xbox Live");
        assert_eq!(view.xbox_live.take_wanted(), [ConsoleWanted::List]);
        let texts = frame(&context, &mut view, Vec::new());
        assert!(has(&texts, text::captures_asking()), "{texts:?}");
        assert!(!has(&texts, "Replay"), "{texts:?}");

        view.follow(false);
        view.signed_out();
        view.follow(true);
        assert_eq!(view.xbox_live.take_wanted(), [], "on this computer again");
        assert!(has(&frame(&context, &mut view, Vec::new()), "Replay"));
    }

    #[test]
    fn a_capture_is_deleted_only_after_a_yes() {
        let context = theme::new_context();
        let mut view = filled(&context);
        open_first(&context, &mut view);
        click(&context, &mut view, "Delete");
        frame(&context, &mut view, Vec::new());
        frame(&context, &mut view, events_for_key(egui::Key::Escape));
        assert!(
            view.panel
                .as_ref()
                .is_some_and(|panel| panel.question.is_none())
        );
        let bins = |wanted: &[Wanted]| {
            let bin = |one: &&Wanted| matches!(one, Wanted::Act(FileAction::MoveToBin, _));
            wanted.iter().filter(bin).count()
        };
        assert_eq!(bins(&view.follow(true)), 0);

        click(&context, &mut view, "Delete");
        click(&context, &mut view, "Delete");
        assert_eq!(bins(&view.follow(true)), 1);
        assert_eq!(view.captures.as_ref().unwrap().len(), 5, "until it is done");
        let first = capture(Kind::Screenshot, "20261226-140312", 0).path;
        view.done(&context, Done::Acted(FileAction::MoveToBin, first, true));
        assert_eq!(view.captures.as_ref().unwrap().len(), 4);
    }
}
