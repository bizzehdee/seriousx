//! The "Friends" tab of the main window (#250): who is online, and what each
//! one plays.

use std::time::{Duration, Instant};

use egui::{Align2, FontId, Sense, vec2};

use crate::{
    friends::Friend, remote_pictures::RemotePictures, row_list, text, theme, xbox_api::ApiError,
};

/// How often the friends are asked for while the tab shows.
const ASK_EVERY: Duration = Duration::from_secs(60);
/// The height of a friend's row.
const ROW: f32 = 72.0;
/// The width and height of a friend's picture.
const PICTURE: f32 = 48.0;
const PADDING: f32 = 14.0;
/// The radius of the dot of one who is online.
const DOT: f32 = 6.0;

/// What the tab shows.
#[derive(Default)]
pub(crate) struct FriendsView {
    /// None until they were had once.
    friends: Option<Vec<Friend>>,
    /// Why they could not be had the last time.
    failed: Option<ApiError>,
    asking: bool,
    /// When they are to be asked for again.
    again: Option<Instant>,
    scrolled_to: Option<usize>,
    /// Whether a friend plays a game that can be opened (#262).
    pub(crate) plays_known: bool,
    /// The gamertag of the friend to give the focus back to, once the page
    /// of the game has closed.
    back_to: Option<String>,
}

impl FriendsView {
    /// Whether the friends are to be asked for at `now`, while the tab
    /// shows. Counts as asked then.
    pub(crate) fn take_due(&mut self, now: Instant) -> bool {
        let due = !self.asking && self.again.is_none_or(|again| again <= now);
        self.asking |= due;
        due
    }

    /// When the friends are to be asked for again; none while they are
    /// being asked for.
    pub(crate) fn next_due(&self) -> Option<Instant> {
        self.again.filter(|_| !self.asking)
    }

    /// The request was given up, as the tab was left.
    pub(crate) fn given_up(&mut self) {
        self.asking = false;
    }

    /// Takes what Xbox Live gave at `now`. The friends of before stay after a
    /// failure.
    pub(crate) fn answered(&mut self, result: Result<Vec<Friend>, ApiError>, now: Instant) {
        self.asking = false;
        self.again = now.checked_add(ASK_EVERY);
        self.failed = result.as_ref().err().copied();
        if let Ok(friends) = result {
            self.friends = Some(friends);
        }
    }

    /// What there is to say above the list.
    fn line(&self) -> Option<&'static str> {
        if let Some(error) = self.failed {
            return Some(match error {
                ApiError::NoToken => text::friends_no_token(),
                ApiError::Refused => text::friends_refused(),
                ApiError::Unreachable => text::friends_unreachable(),
            });
        }
        match &self.friends {
            None => Some(text::friends_loading()),
            Some(friends) if friends.is_empty() => Some(text::friends_none()),
            Some(_) => None,
        }
    }

    /// Draws the tab; `known` tells the title IDs of the library's games.
    /// Gives that of the game whose friend was chosen.
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        pictures: &mut RemotePictures,
        known: impl Fn(u32) -> bool,
    ) -> Option<u32> {
        let mut chosen = None;
        self.plays_known = false;
        pictures.start_frame();
        ui.horizontal(|ui| {
            ui.heading(text::tab_friends());
            if let Some(line) = self.line() {
                ui.add_space(12.0);
                ui.label(theme::quiet(line));
            }
        });
        ui.add_space(14.0);
        let friends = self.friends.as_deref().unwrap_or_default();
        row_list::show(
            ui,
            "friends",
            friends.len(),
            ROW,
            &mut self.scrolled_to,
            |ui, index, rect| {
                let friend = &friends[index];
                let game = friend.game.filter(|game| known(*game));
                self.plays_known |= game.is_some();
                let row = show_friend(ui, rect, index, friend, game.is_some(), pictures);
                if self.back_to.as_ref() == Some(&friend.gamertag) {
                    self.back_to = None;
                    row.request_focus();
                }
                if row.clicked() && game.is_some() {
                    self.back_to = Some(friend.gamertag.clone());
                    chosen = game;
                }
                row
            },
        );
        chosen
    }
}

/// What `friend` does, or since when the friend is away.
fn doing(friend: &Friend) -> String {
    match (&friend.doing, &friend.last_seen) {
        (Some(doing), _) if friend.online => doing.clone(),
        (_, _) if friend.online => text::friends_online().to_owned(),
        (_, Some(day)) => text::friends_last_seen(day),
        _ => text::friends_offline().to_owned(),
    }
}

/// Draws one friend in `rect`, who can be chosen when `playable`.
fn show_friend(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    index: usize,
    friend: &Friend,
    playable: bool,
    pictures: &mut RemotePictures,
) -> egui::Response {
    let id = egui::Id::unique(("friend", index));
    let sense = if playable {
        Sense::click()
    } else {
        Sense::focusable_noninteractive()
    };
    let row = ui.interact(rect, id, sense);
    let doing = doing(friend);
    row.widget_info(|| {
        let state = if friend.online {
            text::friends_online()
        } else {
            text::friends_offline()
        };
        let label = format!("{}, {state}, {doing}", friend.gamertag);
        let role = if playable {
            egui::Role::Button
        } else {
            egui::Role::Label
        };
        egui::WidgetInfo::labeled(role, true, label)
    });
    let painter = ui.painter();
    painter.rect_filled(rect, theme::TILE_CORNER, theme::SURFACE);
    let picture = egui::Rect::from_center_size(
        egui::pos2(rect.left() + PADDING + PICTURE / 2.0, rect.center().y),
        egui::Vec2::splat(PICTURE),
    );
    painter.circle_filled(picture.center(), PICTURE / 2.0, theme::RAISED);
    if let Some(texture) = friend.picture.as_ref().and_then(|name| pictures.get(name)) {
        // One who is away is dim.
        let tint = if friend.online { u8::MAX } else { 120 };
        egui::Image::new(&texture)
            .corner_radius(PICTURE / 2.0)
            .tint(egui::Color32::from_gray(tint))
            .paint_at(ui, picture);
    }
    if friend.online {
        let at = picture.center() + vec2(1.0, 1.0) * (PICTURE / 2.0 - DOT);
        let painter = ui.painter();
        painter.circle_filled(at, DOT + 3.0, theme::SURFACE);
        painter.circle_filled(at, DOT, theme::ON_SMALL);
    }
    let left = picture.right() + PADDING;
    let mut right = rect.right() - PADDING;
    if playable {
        let painter = ui.painter();
        let see = painter.text(
            egui::pos2(right, rect.center().y),
            Align2::RIGHT_CENTER,
            text::friends_see_game(),
            FontId::proportional(theme::SMALL),
            theme::TEXT,
        );
        right = see.left() - PADDING;
        if row.hovered() {
            painter.rect_stroke(
                rect,
                theme::TILE_CORNER,
                egui::Stroke::new(2.0, theme::QUIET),
                egui::StrokeKind::Inside,
            );
        }
    }
    let room = right - left;
    let write = |up: f32, text: &str, font: FontId, colour| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, colour);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let galley = ui.painter().layout_job(job);
        let at =
            Align2::LEFT_CENTER.anchor_size(egui::pos2(left, rect.center().y + up), galley.size());
        ui.painter().galley(at.min, galley, colour);
    };
    let name = if friend.online {
        theme::TEXT
    } else {
        theme::QUIET
    };
    write(
        -12.0,
        &friend.gamertag,
        theme::semibold_font(theme::BODY),
        name,
    );
    write(
        13.0,
        &doing,
        FontId::proportional(theme::SMALL),
        theme::QUIET,
    );
    row
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{theme::testing, ui_pad::events_for_key};

    const WINDOW: egui::Vec2 = vec2(1280.0, 720.0);

    /// A made-up friend.
    pub(crate) fn friend(gamertag: &str, online: bool, doing: Option<&str>) -> Friend {
        Friend {
            gamertag: gamertag.to_owned(),
            picture: None,
            online,
            doing: doing.map(str::to_owned),
            game: None,
            last_seen: (!online).then(|| "2026-12-20".to_owned()),
        }
    }

    fn frame(
        context: &egui::Context,
        view: &mut FriendsView,
        events: Vec<egui::Event>,
    ) -> Vec<String> {
        testing::frame(context, WINDOW, events, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                view.show(ui, &mut RemotePictures::default(), |_| false);
            });
        })
        .into_iter()
        .map(|(text, _)| text)
        .collect()
    }

    #[test]
    fn they_are_asked_for_at_once_and_then_once_a_minute() {
        let start = Instant::now();
        let mut view = FriendsView::default();
        assert!(view.take_due(start));
        assert!(!view.take_due(start), "asked already");
        view.given_up();
        assert!(view.take_due(start), "the tab was left and opened again");

        view.answered(Ok(Vec::new()), start);
        assert_eq!(view.next_due(), Some(start + ASK_EVERY));
        assert!(!view.take_due(start + Duration::from_secs(59)));
        assert!(view.take_due(start + ASK_EVERY));
        assert_eq!(view.next_due(), None, "being asked for");
    }

    #[test]
    fn each_friend_shows_and_a_failure_leaves_them() {
        let context = theme::new_context();
        let mut view = FriendsView::default();
        let has = |texts: &[String], wanted: &str| {
            assert!(
                texts.iter().any(|text| text == wanted),
                "{wanted}: {texts:?}"
            );
        };
        has(
            &frame(&context, &mut view, Vec::new()),
            text::friends_loading(),
        );

        let mut unseen = friend("Bea", false, None);
        unseen.last_seen = None;
        let friends = vec![
            friend("Max", true, Some("Contoso Racing")),
            friend("Ann", true, None),
            friend("Zoe", false, Some("Offline")),
            unseen,
        ];
        view.answered(Ok(friends), Instant::now());
        let texts = frame(&context, &mut view, Vec::new());
        for wanted in [
            "Max",
            "Contoso Racing",
            "Ann",
            "Online",
            "Zoe",
            "Last seen 2026-12-20",
            "Bea",
            "Offline",
        ] {
            has(&texts, wanted);
        }

        for (error, line) in [
            (ApiError::NoToken, text::friends_no_token()),
            (ApiError::Refused, text::friends_refused()),
            (ApiError::Unreachable, text::friends_unreachable()),
        ] {
            view.answered(Err(error), Instant::now());
            let texts = frame(&context, &mut view, Vec::new());
            has(&texts, line);
            has(&texts, "Max");
        }
        view.answered(Ok(Vec::new()), Instant::now());
        has(
            &frame(&context, &mut view, Vec::new()),
            text::friends_none(),
        );
    }

    #[test]
    fn the_controller_goes_down_the_whole_list() {
        let context = theme::new_context();
        let mut view = FriendsView::default();
        let friends = (0..60).map(|n| friend(&format!("No. {n}"), false, None));
        view.answered(Ok(friends.collect()), Instant::now());
        let texts = frame(&context, &mut view, Vec::new());
        assert!(texts.len() < 60, "only those near the screen are drawn");
        frame(&context, &mut view, events_for_key(egui::Key::Tab));
        for _ in 0..60 {
            frame(&context, &mut view, events_for_key(egui::Key::ArrowDown));
            for _ in 0..20 {
                frame(&context, &mut view, Vec::new());
            }
        }
        let texts = frame(&context, &mut view, Vec::new());
        assert!(texts.contains(&"No. 59".to_owned()), "{texts:?}");
    }
}
