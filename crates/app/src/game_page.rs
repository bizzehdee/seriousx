//! The page of one game of the library (#249): what the user did in it, its
//! achievements, and the buttons that start it, on the console or in the
//! cloud, which uses playtime.

use egui::{Align, Align2, FontId, Layout, Sense, vec2};

use crate::{
    cloud_library::CloudGame,
    console_drives::Drive,
    console_install::InstallState,
    console_uninstall::UninstallState,
    game_progress::{Achievement, AchievementState, GameProgress},
    library_marks::Marked,
    remote_pictures::RemotePictures,
    row_list, settings_screen,
    size_text::{free_text, size_text},
    text, theme,
    uninstall_question::UninstallQuestion,
    xbox_api::ApiError,
};

/// The width and height of the game's art, in points.
const ART: f32 = 176.0;
/// The height of an achievement's row.
const ROW: f32 = 84.0;
/// The size of an achievement's icon, which is as wide as a screen.
const ICON: egui::Vec2 = vec2(100.0, 56.0);
/// The size of the bar that shows how far an install is.
const BAR: egui::Vec2 = vec2(420.0, 8.0);
/// The space inside a row.
const PADDING: f32 = 14.0;
/// The width at a row's right for the gamerscore and the state.
const STATE: f32 = 150.0;

/// The game that a page is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PageGame {
    pub(crate) name: String,
    /// Its title ID, when it is known.
    pub(crate) title_id: Option<u32>,
    /// The product ID that starts it on the console shown, when it is
    /// installed there.
    pub(crate) installed: Option<String>,
    /// Its size there, in bytes, when it is known (#253).
    pub(crate) size: Option<u64>,
    /// Whether the account owns it and it is not installed there (#252).
    pub(crate) to_install: bool,
    /// The game in the cloud, when it can be started there from here.
    pub(crate) cloud: Option<CloudGame>,
}

/// How the page's game stands on the console and in the library.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct GameNow {
    /// How its install goes.
    pub(crate) install: Option<InstallState>,
    /// How its uninstall goes, or went wrong (#253).
    pub(crate) uninstall: Option<UninstallState>,
    /// The drive that an install goes to, when it is known (#255).
    pub(crate) free: Option<Drive>,
    /// Whether the console is in standby.
    pub(crate) standby: bool,
    /// Whether it was asked to turn on (#263).
    pub(crate) turning_on: bool,
    /// The user's marks on it (#256).
    pub(crate) marked: Marked,
}

/// What is known of the user's progress.
#[derive(Debug, Clone, PartialEq)]
enum Progress {
    /// To be asked for.
    Wanted,
    Asked,
    Known(GameProgress),
    Failed(ApiError),
}

/// What the user chose on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PageAnswer {
    OnConsole,
    Install,
    /// Confirmed that it is to be uninstalled.
    Uninstall,
    /// Wants the console turned on, for a slow download (#263).
    TurnOn,
    InCloud,
    /// Gave the game these marks (#256).
    Mark(Marked),
    /// Wants its shortcut made, or removed (#257).
    Shortcut(ShortcutChange),
    /// Wants another game picked (#259).
    PickAnother,
    Back,
}

/// What to do with a game's shortcut (#257).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShortcutChange {
    Create,
    Remove,
}

/// The game's shortcut, as the page shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PageShortcut {
    /// Whether it has one.
    pub(crate) exists: bool,
    /// What the user did with it on this page, and whether that worked.
    pub(crate) done: Option<(ShortcutChange, bool)>,
}

/// The page while it shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GamePage {
    pub(crate) game: PageGame,
    progress: Progress,
    /// Whether the first button that plays still has to take the focus, for
    /// the controller.
    focus: bool,
    /// Whether an install or uninstall went on in the last frame.
    changing: bool,
    /// The question before an uninstall, while it shows.
    question: Option<UninstallQuestion>,
    /// Its shortcut; none where none can be made.
    pub(crate) shortcut: Option<PageShortcut>,
    /// Whether the client picked the game (#259).
    pub(crate) picked: bool,
    /// Whether it was opened from the friends, where "Back" goes (#262).
    pub(crate) from_friends: bool,
    /// The achievement that the list last scrolled to, as it took the
    /// focus.
    scrolled_to: Option<usize>,
}

impl GamePage {
    pub(crate) fn new(game: PageGame) -> Self {
        Self {
            progress: match game.title_id {
                Some(_) => Progress::Wanted,
                None => Progress::Failed(ApiError::Refused),
            },
            game,
            focus: true,
            changing: false,
            question: None,
            shortcut: None,
            picked: false,
            from_friends: false,
            scrolled_to: None,
        }
    }

    /// The page of the title `title_id` alone, for a session (#260).
    pub(crate) fn of_title(title_id: u32) -> Self {
        Self::new(PageGame {
            name: String::new(),
            title_id: Some(title_id),
            installed: None,
            size: None,
            to_install: false,
            cloud: None,
        })
    }

    /// Draws only what the user did in the game, and its achievements.
    pub(crate) fn show_progress(&mut self, ui: &mut egui::Ui, pictures: &mut RemotePictures) {
        pictures.start_frame();
        self.facts(ui);
        ui.add_space(14.0);
        self.achievements(ui, pictures);
    }

    /// The title ID to ask for the progress of, once.
    pub(crate) fn take_wanted(&mut self) -> Option<u32> {
        if self.progress != Progress::Wanted {
            return None;
        }
        self.progress = Progress::Asked;
        self.game.title_id
    }

    /// Takes what Xbox Live gave for the game `title_id`; nothing when the
    /// page is about another.
    pub(crate) fn answered(&mut self, title_id: u32, result: Result<GameProgress, ApiError>) {
        if self.game.title_id == Some(title_id) {
            self.progress = match result {
                Ok(progress) => Progress::Known(progress),
                Err(error) => Progress::Failed(error),
            };
        }
    }

    /// Draws the page with the game's `art`, for the console named
    /// `console`. Gives what was chosen; Escape, or B on a controller, goes
    /// back.
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        console: &str,
        art: Option<&egui::TextureHandle>,
        now: GameNow,
        pictures: &mut RemotePictures,
    ) -> Option<PageAnswer> {
        pictures.start_frame();
        let asking = self.question.is_some();
        let mut answer = (!asking && settings_screen::back_pressed(ui)).then_some(PageAnswer::Back);
        let uninstalling = now.uninstall == Some(UninstallState::Running);
        let back = ui
            .horizontal(|ui| {
                let back = ui.button(text::button_back());
                if self.picked && ui.button(text::game_pick_another()).clicked() {
                    answer = Some(PageAnswer::PickAnother);
                }
                // Away from the button that plays.
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.game.installed.is_some()
                        && !uninstalling
                        && ui.button(text::uninstall_do()).clicked()
                    {
                        self.question = Some(UninstallQuestion::new());
                        ui.ctx().request_repaint();
                    }
                    if let Some(marked) = mark_buttons(ui, now.marked) {
                        answer = Some(PageAnswer::Mark(marked));
                    }
                });
                back
            })
            .inner;
        if back.clicked() {
            answer = Some(PageAnswer::Back);
        }
        // The button that installs is never focused first: a second press of
        // A would change the console. The buttons go while an install or
        // uninstall runs, and the focus with them.
        let changing = uninstalling || now.install.is_some_and(InstallState::goes_on);
        let only_installs =
            self.game.to_install && self.game.cloud.is_none() && std::mem::take(&mut self.focus);
        if only_installs || (changing && !std::mem::replace(&mut self.changing, changing)) {
            back.request_focus();
        }
        self.changing = changing;
        ui.add_space(14.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(ART), Sense::hover());
            match art {
                Some(art) => egui::Image::new(art)
                    .corner_radius(theme::TILE_CORNER)
                    .paint_at(ui, rect),
                None => {
                    ui.painter()
                        .rect_filled(rect, theme::TILE_CORNER, theme::RAISED);
                }
            }
            ui.vertical(|ui| {
                ui.add(egui::Label::new(theme::semibold(&self.game.name, theme::TITLE)).truncate());
                self.facts(ui);
                ui.add_space(12.0);
                answer = answer.or(self.buttons(ui, console, &now));
            });
        });
        ui.add_space(20.0);
        self.achievements(ui, pictures);
        answer.or(self.ask(ui, console))
    }

    /// Draws the question before an uninstall, while it shows.
    fn ask(&mut self, ui: &egui::Ui, console: &str) -> Option<PageAnswer> {
        // The game may have gone from the console meanwhile.
        if self.game.installed.is_none() {
            self.question = None;
        }
        let size = self.game.size.map(size_text);
        let question = self.question.as_mut()?;
        let answer = question.show(ui, &self.game.name, console, size.as_deref())?;
        self.question = None;
        // Back to the button that plays.
        self.focus = !answer;
        ui.ctx().request_repaint();
        answer.then_some(PageAnswer::Uninstall)
    }

    /// When the game was played, for how long, the gamerscore, and its size
    /// on the console.
    fn facts(&self, ui: &mut egui::Ui) {
        let mut facts = match &self.progress {
            Progress::Wanted | Progress::Asked => vec![text::game_loading().to_owned()],
            Progress::Failed(error) => vec![failure(*error).to_owned()],
            Progress::Known(progress) => {
                let mut facts = Vec::new();
                facts.extend(progress.last_played.as_ref().map(text::game_last_played));
                facts.extend(progress.minutes.map(|minutes| match minutes / 60 {
                    0 => text::game_minutes(minutes),
                    hours => text::game_hours(hours),
                }));
                facts.extend(
                    progress
                        .score
                        .map(|(earned, all)| text::game_score(earned, all)),
                );
                facts
            }
        };
        facts.extend(self.game.size.map(size_text));
        theme::facts(ui, facts);
    }

    fn buttons(&mut self, ui: &mut egui::Ui, console: &str, now: &GameNow) -> Option<PageAnswer> {
        let uninstalling = now.uninstall == Some(UninstallState::Running);
        let mut answer = None;
        ui.horizontal_wrapped(|ui| {
            // Room for the ring of the one that has the focus.
            ui.spacing_mut().item_spacing.y = 12.0;
            let mut main = true;
            for (offered, text, chosen) in [
                (
                    self.game.installed.is_some() && !uninstalling,
                    text::library_play_on(console),
                    PageAnswer::OnConsole,
                ),
                (
                    self.game.to_install && !self.changing,
                    text::install_on(console),
                    PageAnswer::Install,
                ),
                (
                    self.game.cloud.is_some(),
                    text::library_play_in_cloud().to_owned(),
                    PageAnswer::InCloud,
                ),
            ] {
                if !offered {
                    continue;
                }
                let button = if std::mem::take(&mut main) {
                    ui.add(theme::main_button(&text))
                } else {
                    ui.button(text)
                };
                if chosen != PageAnswer::Install && std::mem::take(&mut self.focus) {
                    button.request_focus();
                }
                if button.clicked() {
                    answer = Some(chosen);
                }
            }
            if let Some(change) = self.shortcut_button(ui) {
                answer = Some(PageAnswer::Shortcut(change));
            }
        });
        if let Some((change, worked)) = self.shortcut.and_then(|shortcut| shortcut.done) {
            ui.add(egui::Label::new(theme::quiet(shortcut_line(change, worked))).wrap());
        } else if self.game.cloud.is_some() {
            ui.label(theme::quiet(text::library_uses_playtime()));
        }
        if self.game.to_install {
            let line = match now.install {
                Some(state) => state.line(),
                None => text::install_hint().to_owned(),
            };
            ui.add(egui::Label::new(theme::quiet(line)).wrap());
            if let Some(drive) = now.free.as_ref().filter(|_| !self.changing) {
                let free = free_text(drive.free);
                if drive.is_low() {
                    ui.add(egui::Label::new(text::install_low_space(free)).wrap());
                } else {
                    ui.label(theme::quiet(text::install_free(free)));
                }
            }
        }
        if let Some(state) = now.uninstall {
            let line = match state {
                UninstallState::Running => text::uninstall_running(),
                UninstallState::Failed(error) => error.line(),
            };
            ui.add(egui::Label::new(theme::quiet(line)).wrap());
        }
        if let Some(InstallState::Running {
            percent,
            slow: is_slow,
        }) = now.install
        {
            let (bar, _) = ui
                .allocate_exact_size(vec2(BAR.x.min(ui.available_width()), BAR.y), Sense::hover());
            let corner = BAR.y / 2.0;
            ui.painter().rect_filled(bar, corner, theme::RAISED);
            let done = bar.width() * f32::from(percent) / 100.0;
            let done = egui::Rect::from_min_size(bar.min, vec2(done.max(BAR.y), BAR.y));
            ui.painter().rect_filled(done, corner, theme::TEXT);
            if is_slow && now.standby {
                ui.add(egui::Label::new(theme::quiet(text::install_slow_standby())).wrap());
                if now.turning_on {
                    ui.label(theme::quiet(text::console_turning_on()));
                } else if ui.button(text::button_turn_on()).clicked() {
                    answer = Some(PageAnswer::TurnOn);
                }
            }
        }
        answer
    }

    /// The button that makes the game's shortcut, or removes the one it has.
    /// None is offered for a game that cannot be played from here.
    fn shortcut_button(&self, ui: &mut egui::Ui) -> Option<ShortcutChange> {
        let shortcut = self.shortcut?;
        let playable = self.game.installed.is_some() || self.game.cloud.is_some();
        let (text, change) = match (shortcut.exists, playable) {
            (true, _) => (text::shortcut_remove(), ShortcutChange::Remove),
            (false, true) => (text::shortcut_create(), ShortcutChange::Create),
            (false, false) => return None,
        };
        ui.button(text).clicked().then_some(change)
    }

    /// The achievements, in rows that fill the width. Only those on the
    /// screen and one beyond at each side are drawn.
    fn achievements(&mut self, ui: &mut egui::Ui, pictures: &mut RemotePictures) {
        let Progress::Known(progress) = &self.progress else {
            return;
        };
        let Some(achievements) = &progress.achievements else {
            ui.label(theme::quiet(text::game_achievements_missing()));
            return;
        };
        if achievements.is_empty() {
            ui.label(theme::quiet(text::game_no_achievements()));
            return;
        }
        let unlocked = achievements
            .iter()
            .filter(|one| matches!(one.state, AchievementState::Unlocked(_)))
            .count();
        ui.horizontal(|ui| {
            ui.label(theme::semibold(text::game_achievements(), theme::HEADING));
            ui.label(theme::quiet(text::game_achievements_count(
                unlocked,
                achievements.len(),
            )));
        });
        row_list::show(
            ui,
            "achievements",
            achievements.len(),
            ROW,
            &mut self.scrolled_to,
            |ui, index, rect| show_achievement(ui, rect, index, &achievements[index], pictures),
        );
    }
}

/// What came of a change of the shortcut.
fn shortcut_line(change: ShortcutChange, worked: bool) -> &'static str {
    match (change, worked) {
        (ShortcutChange::Create, true) if cfg!(windows) => text::shortcut_on_desktop(),
        (ShortcutChange::Create, true) => text::shortcut_in_menu(),
        (ShortcutChange::Create, false) => text::shortcut_not_created(),
        (ShortcutChange::Remove, true) => text::shortcut_removed(),
        (ShortcutChange::Remove, false) => text::shortcut_not_removed(),
    }
}

/// The buttons that mark the game, from the right. Gives its new marks.
fn mark_buttons(ui: &mut egui::Ui, now: Marked) -> Option<Marked> {
    let hide = if now.hidden {
        text::game_unhide()
    } else {
        text::game_hide()
    };
    let favourite = if now.favourite {
        text::game_not_favourite()
    } else {
        text::game_favourite()
    };
    let hidden = ui.button(hide).clicked().then_some(Marked {
        hidden: !now.hidden,
        ..now
    });
    let favourite = ui.button(favourite).clicked().then_some(Marked {
        favourite: !now.favourite,
        ..now
    });
    hidden.or(favourite)
}

fn failure(error: ApiError) -> &'static str {
    match error {
        ApiError::NoToken => text::game_no_token(),
        ApiError::Refused => text::game_refused(),
        ApiError::Unreachable => text::game_unreachable(),
    }
}

/// The middle of `room` that a picture of `size` fills, in its shape.
fn fitted(size: egui::Vec2, room: egui::Rect) -> egui::Rect {
    let scale = (room.width() / size.x).min(room.height() / size.y);
    egui::Rect::from_center_size(room.center(), size * scale)
}

/// Draws one achievement in `rect`.
fn show_achievement(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    index: usize,
    achievement: &Achievement,
    pictures: &mut RemotePictures,
) -> egui::Response {
    let id = egui::Id::unique(("achievement", index));
    let row = ui.interact(rect, id, Sense::focusable_noninteractive());
    let name = achievement
        .name
        .as_deref()
        .unwrap_or_else(|| text::game_secret());
    let description = match (&achievement.name, &achievement.description) {
        (None, _) => text::game_secret_hint(),
        (_, description) => description.as_deref().unwrap_or_default(),
    };
    let (unlocked, state) = match &achievement.state {
        AchievementState::Unlocked(day) => (true, day.clone().unwrap_or_default()),
        AchievementState::Locked(Some(percent)) if *percent > 0 => {
            (false, text::game_percent(percent))
        }
        AchievementState::Locked(_) => (false, text::game_locked().to_owned()),
    };
    row.widget_info(|| {
        let label = format!("{name}, {state}, {description}");
        egui::WidgetInfo::labeled(egui::Role::Label, true, label)
    });
    let painter = ui.painter();
    painter.rect_filled(rect, theme::TILE_CORNER, theme::SURFACE);
    let icon = egui::Rect::from_min_size(
        egui::pos2(rect.left() + PADDING, rect.center().y - ICON.y / 2.0),
        ICON,
    );
    painter.rect_filled(icon, theme::BUTTON_CORNER, theme::RAISED);
    if let Some(texture) = achievement
        .icon
        .as_ref()
        .and_then(|name| pictures.get(name))
    {
        // One not earned yet is dim.
        let tint = if unlocked { u8::MAX } else { 90 };
        egui::Image::new(&texture)
            .corner_radius(theme::BUTTON_CORNER)
            .tint(egui::Color32::from_gray(tint))
            .paint_at(ui, fitted(texture.resolution_vec2(), icon));
    }
    let texts = egui::Rect::from_min_max(
        egui::pos2(icon.right() + PADDING, rect.top() + 8.0),
        egui::pos2(rect.right() - STATE - PADDING, rect.bottom() - 4.0),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(texts)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut title = theme::semibold(name, theme::BODY);
            if !unlocked {
                title = title.color(theme::QUIET);
            }
            ui.add(egui::Label::new(title).selectable(false).truncate());
            let mut job = egui::text::LayoutJob::simple(
                description.to_owned(),
                FontId::proportional(theme::SMALL),
                theme::QUIET,
                texts.width(),
            );
            job.wrap.max_rows = 2;
            ui.add(egui::Label::new(job).selectable(false));
        },
    );
    let right = rect.right() - PADDING;
    let write = |up: f32, text: String, colour| {
        ui.painter().text(
            egui::pos2(right, rect.center().y + up),
            Align2::RIGHT_CENTER,
            text,
            FontId::proportional(theme::SMALL),
            colour,
        );
    };
    if let Some(score) = achievement.score {
        write(-12.0, text::game_points(score), theme::TEXT);
    }
    write(12.0, state, theme::QUIET);
    row
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{console_uninstall::UninstallError, theme::testing, ui_pad::events_for_key};

    const WINDOW: egui::Vec2 = vec2(1280.0, 720.0);

    fn page(installed: bool, cloud: bool) -> GamePage {
        GamePage::new(PageGame {
            name: "Contoso Racing".to_owned(),
            title_id: Some(7),
            installed: installed.then(|| "AAA1".to_owned()),
            size: installed.then_some(2_497_540_096),
            to_install: false,
            cloud: cloud.then(|| CloudGame {
                title_id: "T".to_owned(),
                product_id: "AAA1".to_owned(),
                name: "Contoso Racing".to_owned(),
                art: None,
            }),
        })
    }

    fn achievement(name: Option<&str>, state: AchievementState) -> Achievement {
        Achievement {
            name: name.map(str::to_owned),
            description: name.map(|name| format!("How to {name}")),
            score: name.map(|_| 15),
            state,
            icon: None,
        }
    }

    fn frame(
        context: &egui::Context,
        page: &mut GamePage,
        events: Vec<egui::Event>,
    ) -> (Option<PageAnswer>, Vec<String>) {
        frame_with(context, page, GameNow::default(), events)
    }

    fn frame_with(
        context: &egui::Context,
        page: &mut GamePage,
        now: GameNow,
        events: Vec<egui::Event>,
    ) -> (Option<PageAnswer>, Vec<String>) {
        let mut answer = None;
        let texts = testing::frame(context, WINDOW, events, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let now = now.clone();
                answer = page.show(ui, "Den", None, now, &mut RemotePictures::default());
            });
        });
        (answer, texts.into_iter().map(|(text, _)| text).collect())
    }

    #[test]
    fn the_first_button_plays_with_the_controller_and_b_goes_back() {
        for (installed, cloud, first) in [
            (true, false, PageAnswer::OnConsole),
            (true, true, PageAnswer::OnConsole),
            (false, true, PageAnswer::InCloud),
        ] {
            let context = theme::new_context();
            let mut page = page(installed, cloud);
            let (_, texts) = frame(&context, &mut page, Vec::new());
            let has = |wanted: &str| texts.iter().any(|text| text == wanted);
            assert_eq!(has("Play on Den"), installed);
            assert_eq!(has("Play in the cloud"), cloud);
            assert_eq!(has("Playing in the cloud uses your cloud playtime."), cloud);

            let (answer, _) = frame(&context, &mut page, events_for_key(egui::Key::Enter));
            assert_eq!(answer, Some(first));
            let (answer, _) = frame(&context, &mut page, events_for_key(egui::Key::Escape));
            assert_eq!(answer, Some(PageAnswer::Back));
        }
    }

    #[test]
    fn a_second_press_never_installs_and_a_running_install_has_no_button() {
        let has = |texts: &[String], wanted: &str| texts.iter().any(|text| text == wanted);
        for (cloud, second) in [(false, PageAnswer::Back), (true, PageAnswer::InCloud)] {
            let context = theme::new_context();
            let mut page = page(false, cloud);
            page.game.to_install = true;
            let (_, texts) = frame(&context, &mut page, Vec::new());
            assert!(has(&texts, "Install on Den"), "{texts:?}");
            assert!(has(&texts, text::install_hint()), "{texts:?}");
            let (answer, _) = frame(&context, &mut page, events_for_key(egui::Key::Enter));
            assert_eq!(answer, Some(second));
        }

        let context = theme::new_context();
        let mut page = page(false, true);
        page.game.to_install = true;
        frame(&context, &mut page, Vec::new());
        let mut shown = |state, standby| {
            let install = GameNow {
                install: Some(state),
                standby,
                ..GameNow::default()
            };
            frame_with(&context, &mut page, install, Vec::new()).1
        };
        let running = |slow| InstallState::Running { percent: 42, slow };
        for (state, standby, button, slow) in [
            (InstallState::Asking, false, false, false),
            (running(false), true, false, false),
            (running(true), true, false, true),
            (running(true), false, false, false),
            (InstallState::NotStarted, false, true, false),
            (InstallState::Problem, false, true, false),
        ] {
            let texts = shown(state, standby);
            assert!(has(&texts, &state.line()), "{state:?}: {texts:?}");
            assert_eq!(has(&texts, "Install on Den"), button, "{state:?}");
            assert_eq!(has(&texts, text::install_slow_standby()), slow, "{state:?}");
            assert_eq!(has(&texts, "Turn on"), slow, "{state:?}");
        }
        frame_with(
            &context,
            &mut page,
            GameNow {
                install: Some(InstallState::Starting),
                ..GameNow::default()
            },
            Vec::new(),
        );
        let (answer, _) = frame(&context, &mut page, events_for_key(egui::Key::Enter));
        assert_eq!(answer, Some(PageAnswer::Back), "the focus went to Back");
    }

    #[test]
    fn a_console_with_a_slow_download_is_turned_on_from_the_page() {
        let context = theme::new_context();
        let mut page = page(false, true);
        page.game.to_install = true;
        let mut shown = |turning_on, events| {
            let now = GameNow {
                install: Some(InstallState::Running {
                    percent: 42,
                    slow: true,
                }),
                standby: true,
                turning_on,
                ..GameNow::default()
            };
            let mut answer = None;
            let mut pictures = RemotePictures::default();
            let size = vec2(1280.0, 720.0);
            let texts = theme::testing::frame(&context, size, events, |ui| {
                answer = page
                    .show(ui, "Den", None, now.clone(), &mut pictures)
                    .or(answer.take());
            });
            (answer, texts)
        };
        let has =
            |texts: &[(String, egui::Rect)], wanted| texts.iter().any(|(text, _)| text == wanted);
        shown(false, Vec::new());
        let (_, texts) = shown(false, Vec::new());
        let (answer, _) = shown(false, theme::testing::click_on(&texts, "Turn on"));
        assert_eq!(answer, Some(PageAnswer::TurnOn));
        let (_, texts) = shown(true, Vec::new());
        assert!(
            has(&texts, "Turning on…") && !has(&texts, "Turn on"),
            "{texts:?}"
        );
    }

    #[test]
    fn the_free_space_stands_by_an_install_and_warns_when_it_is_low() {
        let context = theme::new_context();
        let mut page = page(false, false);
        page.game.to_install = true;
        let mut shown = |free, install| {
            let now = GameNow {
                install,
                free: Some(Drive {
                    name: "Internal".to_owned(),
                    is_default: true,
                    free,
                    total: 800_000_000_000,
                }),
                ..GameNow::default()
            };
            frame_with(&context, &mut page, now, Vec::new()).1
        };
        let has = |texts: &[String], wanted: String| texts.contains(&wanted);
        let texts = shown(100_000_000_000, None);
        assert!(has(&texts, text::install_free("100 GB")), "{texts:?}");
        let texts = shown(99_999_999_999, None);
        assert!(has(&texts, text::install_low_space("99 GB")), "{texts:?}");
        let texts = shown(99_999_999_999, Some(InstallState::Starting));
        assert!(!has(&texts, text::install_low_space("99 GB")), "{texts:?}");
    }

    #[test]
    fn the_marks_are_changed_one_at_a_time_and_never_have_the_focus_first() {
        let context = theme::new_context();
        let mut page = page(true, false);
        for (favourite, hidden, button, wanted) in [
            (false, false, "Add to favourites", (true, false)),
            (true, false, "Remove from favourites", (false, false)),
            (true, false, "Hide", (true, true)),
            (false, true, "Stop hiding", (false, false)),
        ] {
            let now = GameNow {
                marked: Marked { favourite, hidden },
                ..GameNow::default()
            };
            let mut texts = Vec::new();
            for _ in 0..2 {
                texts = testing::frame(&context, WINDOW, Vec::new(), |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        let pictures = &mut RemotePictures::default();
                        page.show(ui, "Den", None, now.clone(), pictures);
                    });
                });
            }
            let click = testing::click_on(&texts, button);
            let (answer, _) = frame_with(&context, &mut page, now, click);
            let (favourite, hidden) = wanted;
            let marked = Marked { favourite, hidden };
            assert_eq!(answer, Some(PageAnswer::Mark(marked)), "{button}");
        }
    }

    #[test]
    fn the_button_makes_or_removes_the_shortcut_and_says_what_came_of_it() {
        let has = |texts: &[String], wanted: &str| texts.iter().any(|text| text == wanted);
        let context = theme::new_context();
        let shown = |page: &mut GamePage| frame(&context, page, Vec::new()).1;
        let shortcut = |exists, done| Some(PageShortcut { exists, done });
        for (installed, cloud) in [(true, false), (false, true)] {
            let mut page = page(installed, cloud);
            let texts = shown(&mut page);
            assert!(!has(&texts, "Create shortcut"), "none can be made here");
            page.shortcut = shortcut(false, None);
            assert!(has(&shown(&mut page), "Create shortcut"));
            page.shortcut = shortcut(true, Some((ShortcutChange::Create, true)));
            let texts = shown(&mut page);
            assert!(has(&texts, "Remove shortcut"), "{texts:?}");
            assert!(has(&texts, shortcut_line(ShortcutChange::Create, true)));
        }
        let mut owned = page(false, false);
        owned.game.to_install = true;
        owned.shortcut = shortcut(false, None);
        assert!(!has(&shown(&mut owned), "Create shortcut"));
        owned.shortcut = shortcut(true, None);
        assert!(has(&shown(&mut owned), "Remove shortcut"), "of before");
    }

    #[test]
    fn an_uninstall_is_asked_about_and_only_a_yes_starts_it() {
        let has = |texts: &[String], wanted: &str| texts.iter().any(|text| text == wanted);
        let context = theme::new_context();
        let click = |page: &mut GamePage, button: &str| {
            let mut texts = Vec::new();
            for _ in 0..3 {
                texts = testing::frame(&context, WINDOW, Vec::new(), |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        let now = GameNow::default();
                        page.show(ui, "Den", None, now, &mut RemotePictures::default());
                    });
                });
            }
            frame(&context, page, testing::click_on(&texts, button)).0
        };
        let mut page = page(true, false);
        let (_, texts) = frame(&context, &mut page, Vec::new());
        assert!(has(&texts, "2.5 GB"), "{texts:?}");

        // A, and Escape, on the question: neither uninstalls nor leaves.
        for key in [egui::Key::Enter, egui::Key::Escape] {
            assert_eq!(click(&mut page, "Uninstall"), None);
            for _ in 0..3 {
                frame(&context, &mut page, Vec::new());
            }
            let (_, texts) = frame(&context, &mut page, Vec::new());
            assert!(has(&texts, "Uninstall Contoso Racing?"), "{texts:?}");
            assert!(
                texts
                    .iter()
                    .any(|t| t.contains("Den") && t.contains("2.5 GB")),
                "{texts:?}"
            );
            let (answer, _) = frame(&context, &mut page, events_for_key(key));
            assert_eq!((answer, &page.question), (None, &None), "{key:?}");
        }
        // The focus is on the button that plays again.
        frame(&context, &mut page, Vec::new());
        let (answer, _) = frame(&context, &mut page, events_for_key(egui::Key::Enter));
        assert_eq!(answer, Some(PageAnswer::OnConsole));

        click(&mut page, "Uninstall");
        for _ in 0..3 {
            frame(&context, &mut page, Vec::new());
        }
        // From "Cancel" to the button beside it.
        frame(&context, &mut page, events_for_key(egui::Key::ArrowRight));
        frame(&context, &mut page, Vec::new());
        let (answer, _) = frame(&context, &mut page, events_for_key(egui::Key::Enter));
        assert_eq!(answer, Some(PageAnswer::Uninstall));
    }

    #[test]
    fn an_uninstall_that_runs_leaves_no_button_and_a_failure_says_why() {
        let has = |texts: &[String], wanted: &str| texts.iter().any(|text| text == wanted);
        let context = theme::new_context();
        let mut installed = page(true, false);
        for (state, line, buttons) in [
            (UninstallState::Running, text::uninstall_running(), false),
            (
                UninstallState::Failed(UninstallError::WhichCopy),
                text::uninstall_which_copy(),
                true,
            ),
        ] {
            let now = GameNow {
                uninstall: Some(state),
                ..GameNow::default()
            };
            let (_, texts) = frame_with(&context, &mut installed, now, Vec::new());
            assert!(has(&texts, line), "{texts:?}");
            assert_eq!(has(&texts, "Uninstall"), buttons);
            assert_eq!(has(&texts, "Play on Den"), buttons);
        }
        let mut in_cloud = page(false, true);
        let (_, texts) = frame(&context, &mut in_cloud, Vec::new());
        assert!(!has(&texts, "Uninstall"), "it is not installed");
    }

    #[test]
    fn the_progress_is_asked_for_once_and_shows_what_is_known() {
        let context = theme::new_context();
        let mut page = page(true, false);
        assert_eq!(page.take_wanted(), Some(7));
        assert_eq!(page.take_wanted(), None);
        let (_, texts) = frame(&context, &mut page, Vec::new());
        assert!(texts.contains(&text::game_loading().to_owned()));

        page.answered(8, Err(ApiError::Refused));
        assert_eq!(page.progress, Progress::Asked, "about another game");
        page.answered(
            7,
            Ok(GameProgress {
                last_played: Some("2026-11-12".to_owned()),
                minutes: Some(150),
                score: Some((40, 1000)),
                achievements: Some(vec![
                    achievement(
                        Some("Win"),
                        AchievementState::Unlocked(Some("2026-11-11".to_owned())),
                    ),
                    achievement(Some("Win twice"), AchievementState::Locked(Some(50))),
                    achievement(None, AchievementState::Locked(None)),
                ]),
            }),
        );
        let (_, texts) = frame(&context, &mut page, Vec::new());
        for wanted in [
            "Last played 2026-11-12",
            "2 hours played",
            "40 of 1000 gamerscore",
            "1 of 3",
            "Win",
            "How to Win",
            "15 G",
            "2026-11-11",
            "50 %",
            "Secret achievement",
            "Locked",
        ] {
            assert!(
                texts.iter().any(|text| text == wanted),
                "{wanted}: {texts:?}"
            );
        }
    }

    #[test]
    fn what_is_not_known_is_left_out_or_said() {
        let context = theme::new_context();
        let mut known = page(true, false);
        known.answered(
            7,
            Ok(GameProgress {
                achievements: Some(Vec::new()),
                ..GameProgress::default()
            }),
        );
        let (_, texts) = frame(&context, &mut known, Vec::new());
        assert!(texts.contains(&"This game has no achievements.".to_owned()));
        assert!(
            !texts.iter().any(|text| text.contains("played")),
            "{texts:?}"
        );

        known.answered(7, Ok(GameProgress::default()));
        let (_, texts) = frame(&context, &mut known, Vec::new());
        assert!(texts.contains(&text::game_achievements_missing().to_owned()));

        for (error, line) in [
            (ApiError::NoToken, text::game_no_token()),
            (ApiError::Refused, text::game_refused()),
            (ApiError::Unreachable, text::game_unreachable()),
        ] {
            known.answered(7, Err(error));
            let (_, texts) = frame(&context, &mut known, Vec::new());
            assert!(texts.contains(&line.to_owned()), "{texts:?}");
            assert!(texts.contains(&"Play on Den".to_owned()), "it still plays");
        }
    }

    #[test]
    fn the_controller_goes_down_the_whole_list() {
        let context = theme::new_context();
        let mut page = page(true, false);
        let achievements = (0..60)
            .map(|n| achievement(Some(&format!("No. {n}")), AchievementState::Locked(None)))
            .collect();
        page.answered(
            7,
            Ok(GameProgress {
                achievements: Some(achievements),
                ..GameProgress::default()
            }),
        );
        let (_, texts) = frame(&context, &mut page, Vec::new());
        assert!(texts.len() < 60, "only those near the screen are drawn");
        for _ in 0..70 {
            frame(&context, &mut page, events_for_key(egui::Key::ArrowDown));
            for _ in 0..20 {
                frame(&context, &mut page, Vec::new());
            }
        }
        let (_, texts) = frame(&context, &mut page, Vec::new());
        assert!(texts.contains(&"No. 59".to_owned()), "{texts:?}");
    }
}
