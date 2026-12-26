//! The "Captures" tab of the main window (#261): the recordings, replays and
//! screenshots that the client saved, and what can be done with each.

use std::{collections::HashMap, path::PathBuf};

use egui::{Align2, Sense, vec2};

use crate::{
    capture_work::{Done, FileAction, Wanted},
    captures::{Capture, Kind},
    question::{Question, Words},
    row_list::rows_to_draw,
    settings_screen::back_pressed,
    size_text::size_text,
    text, theme,
};

/// The least width of a tile, in points: a row's tiles grow to fill it.
const TILE: f32 = 230.0;
const TILE_GAP: f32 = 20.0;
/// The height of the two lines beneath a tile's picture.
const TILE_TEXT: f32 = 56.0;
/// The space left at the right for the scroll bar.
const SCROLL_BAR: f32 = 14.0;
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

/// What the tab shows.
#[derive(Default)]
pub(crate) struct CapturesView {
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
    scrolled_to: Option<usize>,
    /// The tile to give the focus back to, once the panel has closed.
    back_to: Option<usize>,
}

impl CapturesView {
    /// Takes what is to be done, while the tab `shows` or not. The folders
    /// are read each time that it is opened.
    pub(crate) fn follow(&mut self, shows: bool) -> Vec<Wanted> {
        if shows && !self.shows {
            self.wanted.push(Wanted::List);
        }
        if !shows {
            self.panel = None;
            self.line = None;
        }
        self.shows = shows;
        std::mem::take(&mut self.wanted)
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
            let line = match &self.captures {
                _ if self.line.is_some() => self.line,
                None => Some(text::captures_reading()),
                Some(captures) if captures.is_empty() => Some(text::captures_none()),
                Some(_) => None,
            };
            if let Some(line) = line {
                ui.add_space(12.0);
                ui.add(egui::Label::new(theme::quiet(line)).wrap());
            }
        });
        ui.add_space(14.0);
        self.grid(ui);
        self.show_panel(ui);
    }

    fn grid(&mut self, ui: &mut egui::Ui) {
        let captures = self.captures.take();
        let shown = captures.as_deref().unwrap_or_default();
        egui::ScrollArea::vertical()
            .id_salt("captures")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let width = ui.available_width() - SCROLL_BAR;
                let columns = ((width + TILE_GAP) / (TILE + TILE_GAP)).floor().max(1.0);
                let size = ((width + TILE_GAP) / columns - TILE_GAP).floor().max(1.0);
                let columns = columns as usize;
                let picture = vec2(size, (size * 9.0 / 16.0).floor());
                let step = picture.y + TILE_TEXT + TILE_GAP;
                let rows = shown.len().div_ceil(columns);
                ui.set_height((step * rows as f32 - TILE_GAP).max(0.0));
                let area = ui.max_rect();
                for row in rows_to_draw(viewport.y_range(), step, rows) {
                    let from = row * columns;
                    let to = shown.len().min(from + columns);
                    for (column, index) in (from..to).enumerate() {
                        let at = vec2((size + TILE_GAP) * column as f32, step * row as f32);
                        let rect = egui::Rect::from_min_size(area.min + at, picture);
                        self.tile(ui, rect, index, &shown[index]);
                    }
                }
            });
        self.captures = captures;
    }

    fn tile(&mut self, ui: &mut egui::Ui, rect: egui::Rect, index: usize, capture: &Capture) {
        let id = egui::Id::unique(("capture", &capture.path));
        let tile = ui.interact(rect, id, Sense::click());
        let (kind, about) = (kind_text(capture.kind), about(capture));
        tile.widget_info(|| {
            let label = format!("{kind}, {about}");
            egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label)
        });
        if self.back_to == Some(index) {
            self.back_to = None;
            tile.request_focus();
        }
        if tile.has_focus() && self.scrolled_to != Some(index) {
            self.scrolled_to = Some(index);
            let whole = rect.with_max_y(rect.bottom() + TILE_TEXT);
            ui.scroll_to_rect(whole.expand(TILE_GAP), None);
        }
        self.paint(ui, rect, capture);
        if tile.hovered() {
            ui.painter().rect_stroke(
                rect,
                theme::TILE_CORNER,
                egui::Stroke::new(2.0, theme::QUIET),
                egui::StrokeKind::Inside,
            );
        }
        let beneath = egui::Rect::from_min_size(
            rect.left_bottom() + vec2(0.0, 6.0),
            vec2(rect.width(), TILE_TEXT - 6.0),
        );
        theme::inside(ui, beneath, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(egui::Label::new(theme::semibold(kind, theme::SMALL)).truncate());
            ui.add(egui::Label::new(theme::quiet(about)).truncate());
        });
        if tile.clicked() {
            self.line = None;
            self.back_to = Some(index);
            self.panel = Some(Panel {
                capture: capture.clone(),
                focus: true,
                question: None,
            });
        }
    }

    /// Paints the screenshot in `rect`, whole, or a video's sign.
    fn paint(&mut self, ui: &egui::Ui, rect: egui::Rect, capture: &Capture) {
        let painter = ui.painter();
        painter.rect_filled(rect, theme::TILE_CORNER, theme::RAISED);
        if capture.kind != Kind::Screenshot {
            let (at, side) = (rect.center(), rect.height() * 0.16);
            let corners = [vec2(-0.8, -1.0), vec2(-0.8, 1.0), vec2(1.0, 0.0)];
            painter.add(egui::Shape::convex_polygon(
                corners.map(|corner| at + corner * side).into(),
                theme::QUIET,
                egui::Stroke::NONE,
            ));
            return;
        }
        match self.pictures.get(&capture.path) {
            Some(Some(texture)) => {
                let size = texture.resolution_vec2();
                let fit = (rect.width() / size.x).min(rect.height() / size.y);
                let place = Align2::CENTER_CENTER.align_size_within_rect(size * fit, rect);
                egui::Image::new(texture)
                    .corner_radius(theme::TILE_CORNER)
                    .paint_at(ui, place);
            }
            Some(None) => {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    text::captures_no_picture(),
                    egui::FontId::proportional(theme::SMALL),
                    theme::QUIET,
                );
            }
            None => self.wanted.push(Wanted::Picture(capture.path.clone())),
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
                quiet: text::captures_delete_text(),
                no: text::button_cancel(),
                yes: text::captures_delete(),
            };
            match question.show(ui, &about, &words) {
                Some(true) => {
                    self.act(FileAction::MoveToBin, &panel.capture);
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
                    if ui.button(text::captures_show()).clicked() {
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
        if !closed && !modal.backdrop_response.clicked() {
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
    }
}

/// The day and the size of `capture`.
fn about(capture: &Capture) -> String {
    format!("{}, {}", capture.day(), size_text(capture.bytes))
}

#[cfg(test)]
pub(crate) mod tests {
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
        frame(context, view, events_for_key(egui::Key::Tab));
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
