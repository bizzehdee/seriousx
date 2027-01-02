//! The pictures of the app's page on Google Play (#278): the logo, the
//! feature graphic, and screens of the client as a phone shows them, with
//! made-up consoles, friends and games whose covers are drawn here. Run on a
//! machine with a graphics adapter:
//!
//! `SERIOUSX_LISTING=<folder> cargo test -p seriousx-app listing_pictures -- --ignored`

use std::{fs, time::Instant};

use egui::{Align2, Color32, Mesh, Pos2, Rect, Shape, Stroke, pos2, vec2};
use seriousx_auth::AuthState;

use crate::{
    account_menu::AccountMenu,
    console_library::Game,
    friends::Friend,
    friends_view::tests::friend,
    game_art,
    game_page::{GamePage, PageGame},
    game_progress::{Achievement, AchievementState, GameProgress},
    interface_pictures::{Pictures, console, library},
    library_store::LibraryStore,
    library_view::{LibraryView, Tab},
    logo,
    release_check::Releases,
    remote_pictures::PictureName,
    screens::{self, ConsoleEntry, PickerStage},
    stream_bar::{BarState, StreamBar},
    text, theme,
};

/// The size and the scale of a phone's screen in Google's shape of 16:9: the
/// client gives a phone 540 points of height.
const SCREEN: (u32, u32) = (1920, 1080);
const SCALE: f32 = 2.0;
/// The size of a game's cover, as the library asks Microsoft for.
const COVER: (u32, u32) = (300, 300);

/// The title IDs of two of the games: their places in [`COVERS`], from 1.
const HOLLOW_TIDE: u32 = 2;
const PAPER_KINGS: u32 = 6;

/// What the covers show, so that no two beside each other look the same.
#[derive(Clone, Copy)]
enum Scene {
    Road,
    Sea,
    Trees,
    Peaks,
    Lanterns,
    Planet,
    Towers,
}

/// A made-up game: its name, what its cover shows, and the colours of its
/// sky, from the top to the horizon, and of what stands before it.
type Cover = (&'static str, Scene, [u32; 3]);

const COVERS: [Cover; 14] = [
    ("Night Circuit", Scene::Road, [0x1A1140, 0xE0457B, 0x120B2B]),
    ("Hollow Tide", Scene::Sea, [0x0B2B40, 0x3FB8AF, 0x06202E]),
    ("Iron Orchard", Scene::Trees, [0x7A2E1D, 0xF2A65A, 0x2B120C]),
    ("Skyhook", Scene::Planet, [0x0D1B4C, 0x6D8BFF, 0x0A1130]),
    ("Quiet Harbour", Scene::Sea, [0x40304F, 0xF5B08A, 0x231A33]),
    ("Paper Kings", Scene::Towers, [0xB8324A, 0xFFD27A, 0x4A1020]),
    (
        "Lantern Row",
        Scene::Lanterns,
        [0x101A3A, 0x3A2F6B, 0xFFB648],
    ),
    ("Far Meridian", Scene::Peaks, [0x1F6F8B, 0xBFE8E0, 0x123B4A]),
    ("Copper Run", Scene::Road, [0x5A2A12, 0xF0913A, 0x2A140A]),
    ("Two Rivers", Scene::Peaks, [0x2F5D3A, 0xD8E8A0, 0x16301E]),
    (
        "Glass Harvest",
        Scene::Planet,
        [0x3A0F4F, 0xE07BD0, 0x1C0828],
    ),
    ("Old Signal", Scene::Towers, [0x14323A, 0x6FA8A0, 0x0A1A1F]),
    ("Longshore", Scene::Trees, [0x15506B, 0xF7D9A0, 0x0B2836]),
    ("Vesper", Scene::Lanterns, [0x2A0D2E, 0x7A2A55, 0xFF7A90]),
];

fn colour(rgb: u32) -> Color32 {
    let [_, red, green, blue] = rgb.to_be_bytes();
    Color32::from_rgb(red, green, blue)
}

/// Fills `rect` from `top` to `bottom`.
fn sky(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    for (corner, colour) in [
        (rect.left_top(), top),
        (rect.right_top(), top),
        (rect.right_bottom(), bottom),
        (rect.left_bottom(), bottom),
    ] {
        mesh.colored_vertex(corner, colour);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

fn fill(painter: &egui::Painter, points: Vec<Pos2>, colour: Color32) {
    painter.add(Shape::convex_polygon(points, colour, Stroke::NONE));
}

/// Draws `scene` in `rect`.
fn paint_scene(painter: &egui::Painter, rect: Rect, scene: Scene, [top, low, dark]: [Color32; 3]) {
    // The place at `x` and `y`, each from 0 to 1.
    let at = |x: f32, y: f32| rect.min + vec2(x * rect.width(), y * rect.height());
    let unit = rect.height();
    let block = |left: f32, up: f32, right: f32, down: f32| {
        Rect::from_min_max(at(left, up), at(right, down))
    };
    let horizon = 0.62;
    sky(painter, block(0.0, 0.0, 1.0, horizon), top, low);
    let far = low.lerp_to_gamma(dark, 0.55);
    match scene {
        Scene::Road => {
            painter.circle_filled(
                at(0.5, horizon),
                unit * 0.2,
                low.lerp_to_gamma(Color32::WHITE, 0.35),
            );
            for (index, height) in [0.16, 0.3, 0.2, 0.36, 0.14, 0.12, 0.33, 0.22, 0.28, 0.17]
                .into_iter()
                .enumerate()
            {
                let left = index as f32 / 10.0;
                painter.rect_filled(block(left, horizon - height, left + 0.085, horizon), 0, far);
            }
            sky(
                painter,
                block(0.0, horizon, 1.0, 1.0),
                dark,
                dark.lerp_to_gamma(low, 0.25),
            );
            let road = Color32::from_rgb(0x15, 0x15, 0x1C);
            fill(
                painter,
                vec![
                    at(0.47, horizon),
                    at(0.53, horizon),
                    at(0.95, 1.0),
                    at(0.05, 1.0),
                ],
                road,
            );
            for (left, right, foot_left, foot_right) in
                [(0.468, 0.472, 0.03, 0.07), (0.528, 0.532, 0.93, 0.97)]
            {
                fill(
                    painter,
                    vec![
                        at(left, horizon),
                        at(right, horizon),
                        at(foot_right, 1.0),
                        at(foot_left, 1.0),
                    ],
                    low,
                );
            }
            for (up, down) in [(0.65, 0.67), (0.7, 0.74), (0.79, 0.86), (0.92, 1.0)] {
                let half = |y: f32| (y - horizon) * 0.03;
                fill(
                    painter,
                    vec![
                        at(0.5 - half(up), up),
                        at(0.5 + half(up), up),
                        at(0.5 + half(down), down),
                        at(0.5 - half(down), down),
                    ],
                    Color32::WHITE,
                );
            }
        }
        Scene::Sea => {
            let sun = at(0.68, horizon - 0.16);
            painter.circle_filled(sun, unit * 0.11, low.lerp_to_gamma(Color32::WHITE, 0.6));
            sky(painter, block(0.0, horizon, 1.0, 1.0), far, dark);
            for (step, y) in [0.66, 0.71, 0.77, 0.84].into_iter().enumerate() {
                let half = 0.05 + step as f32 * 0.03;
                painter.rect_filled(
                    block(0.68 - half, y, 0.68 + half, y + 0.012),
                    0,
                    low.lerp_to_gamma(Color32::WHITE, 0.4),
                );
            }
            fill(
                painter,
                vec![at(0.18, 0.7), at(0.52, 0.7), at(0.46, 0.78), at(0.24, 0.78)],
                dark,
            );
            fill(
                painter,
                vec![at(0.34, 0.26), at(0.34, 0.67), at(0.5, 0.67)],
                Color32::WHITE,
            );
            fill(
                painter,
                vec![at(0.32, 0.34), at(0.32, 0.67), at(0.21, 0.67)],
                low,
            );
        }
        Scene::Trees => {
            painter.circle_filled(
                at(0.3, 0.36),
                unit * 0.12,
                low.lerp_to_gamma(Color32::WHITE, 0.5),
            );
            painter.rect_filled(block(0.0, horizon, 1.0, 1.0), 0, dark);
            for (x, foot, size, near) in [
                (0.14, 0.66, 0.1, false),
                (0.46, 0.66, 0.09, false),
                (0.88, 0.66, 0.11, false),
                (0.3, 0.8, 0.14, true),
                (0.7, 0.82, 0.17, true),
            ] {
                let leaves = if near {
                    dark.lerp_to_gamma(low, 0.3)
                } else {
                    far
                };
                painter.rect_filled(
                    block(x - 0.012, foot - size * 1.6, x + 0.012, foot + 0.02),
                    0,
                    dark.lerp_to_gamma(Color32::BLACK, 0.3),
                );
                painter.circle_filled(at(x, foot - size * 1.8), unit * size, leaves);
                painter.circle_filled(
                    at(x - size * 0.5, foot - size * 1.3),
                    unit * size * 0.7,
                    leaves,
                );
                painter.circle_filled(
                    at(x + size * 0.5, foot - size * 1.3),
                    unit * size * 0.7,
                    leaves,
                );
            }
        }
        Scene::Peaks => {
            painter.circle_filled(at(0.74, 0.24), unit * 0.08, Color32::WHITE);
            for (left, peak, right, up, shade) in [
                (-0.2, 0.2, 0.6, 0.26, 0.3),
                (0.35, 0.72, 1.2, 0.32, 0.45),
                (0.05, 0.46, 0.95, 0.42, 0.7),
            ] {
                let rock = low.lerp_to_gamma(dark, shade);
                fill(
                    painter,
                    vec![at(left, 0.8), at(peak, up), at(right, 0.8)],
                    rock,
                );
                let snow = |side: f32| peak + (side - peak) * 0.2;
                let line = up + (0.8 - up) * 0.2;
                fill(
                    painter,
                    vec![at(snow(left), line), at(peak, up), at(snow(right), line)],
                    Color32::from_rgb(0xF4, 0xFA, 0xFA),
                );
            }
            painter.rect_filled(block(0.0, 0.79, 1.0, 1.0), 0, dark);
        }
        Scene::Lanterns => {
            sky(painter, block(0.0, horizon, 1.0, 1.0), low, top);
            // The third colour is that of the light here.
            for (x, y, size) in [
                (0.16, 0.3, 0.06),
                (0.34, 0.5, 0.09),
                (0.55, 0.26, 0.07),
                (0.72, 0.52, 0.11),
                (0.88, 0.24, 0.05),
                (0.1, 0.66, 0.05),
                (0.5, 0.7, 0.05),
            ] {
                for (wider, strength) in [(2.4, 0.08), (1.7, 0.16)] {
                    painter.circle_filled(
                        at(x, y),
                        unit * size * wider,
                        dark.gamma_multiply(strength),
                    );
                }
                let paper = Rect::from_center_size(at(x, y), vec2(1.5, 2.0) * unit * size);
                painter.rect_filled(paper, unit * size * 0.6, dark);
                painter.rect_filled(
                    paper.shrink2(vec2(unit * size * 0.45, unit * size * 0.35)),
                    unit * size * 0.3,
                    dark.lerp_to_gamma(Color32::WHITE, 0.6),
                );
            }
        }
        Scene::Planet => {
            sky(painter, block(0.0, horizon, 1.0, 1.0), low, dark);
            for (index, x) in (0..24_u16).map(|index| (index, f32::from(index * 41 % 100) / 100.0))
            {
                let y = f32::from(index * 67 % 60) / 100.0;
                painter.circle_filled(at(x, y), unit * 0.005, Color32::WHITE);
            }
            painter.circle_filled(
                at(0.62, 0.4),
                unit * 0.23,
                low.lerp_to_gamma(Color32::WHITE, 0.35),
            );
            painter.circle_filled(at(0.68, 0.44), unit * 0.19, low.lerp_to_gamma(dark, 0.25));
            painter.line_segment(
                [at(0.2, 0.62), at(0.98, 0.2)],
                Stroke::new(unit * 0.022, Color32::from_rgb(0xFF, 0xF1, 0xD6)),
            );
            fill(
                painter,
                vec![at(-0.1, 1.0), at(0.3, 0.76), at(0.8, 0.84), at(1.1, 1.0)],
                dark,
            );
        }
        Scene::Towers => {
            painter.circle_filled(
                at(0.5, 0.36),
                unit * 0.17,
                low.lerp_to_gamma(Color32::WHITE, 0.45),
            );
            painter.rect_filled(block(0.0, horizon, 1.0, 1.0), 0, dark);
            for (x, up, half) in [
                (0.14, 0.4, 0.07),
                (0.86, 0.36, 0.07),
                (0.32, 0.3, 0.06),
                (0.68, 0.34, 0.06),
                (0.5, 0.2, 0.09),
            ] {
                let wall = far.lerp_to_gamma(dark, if half > 0.08 { 0.7 } else { 0.3 });
                painter.rect_filled(block(x - half, up + 0.12, x + half, 0.8), 0, wall);
                fill(
                    painter,
                    vec![
                        at(x - half * 1.3, up + 0.12),
                        at(x, up),
                        at(x + half * 1.3, up + 0.12),
                    ],
                    wall,
                );
                painter.rect_filled(block(x - 0.012, up + 0.2, x + 0.012, up + 0.27), 0, low);
            }
        }
    }
}

fn paint_cover(painter: &egui::Painter, rect: Rect, (name, scene, colours): Cover) {
    paint_scene(painter, rect, scene, colours.map(colour));
    let foot = Rect::from_min_max(
        pos2(rect.left(), rect.bottom() - rect.height() * 0.3),
        rect.max,
    );
    sky(
        painter,
        foot,
        Color32::TRANSPARENT,
        Color32::from_black_alpha(200),
    );
    painter.text(
        rect.center_bottom() - vec2(0.0, rect.height() * 0.06),
        Align2::CENTER_BOTTOM,
        name.to_uppercase(),
        theme::semibold_font(rect.height() * 0.095),
        Color32::WHITE,
    );
}

/// Writes the picture at `path` again with 24 bits for each pixel, as Google
/// takes no transparency in it.
fn without_alpha(path: &std::path::Path) {
    let whole = std::io::Cursor::new(fs::read(path).unwrap());
    let mut reader = png::Decoder::new(whole).read_info().unwrap();
    let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut rgba).unwrap();
    let rgb: Vec<u8> = rgba[..frame.buffer_size()]
        .chunks(4)
        .flat_map(|pixel| pixel[..3].to_vec())
        .collect();
    let file = fs::File::create(path).unwrap();
    let mut png = png::Encoder::new(file, frame.width, frame.height);
    png.set_color(png::ColorType::Rgb);
    png.write_header().unwrap().write_image_data(&rgb).unwrap();
}

fn product_id(name: &str) -> String {
    name.replace(' ', "").to_uppercase()
}

/// The library of the made-up games, with the covers in `folder`.
fn games(folder: &std::path::Path, tab: Tab) -> LibraryView {
    let mut view = LibraryView::new(Some(LibraryStore::in_folder(folder.to_owned())), None);
    let made_up = library(tab);
    view.tab = tab;
    view.console = made_up.console;
    view.cloud = made_up.cloud;
    view.games = COVERS
        .iter()
        .zip(1..)
        .map(|((name, ..), title_id)| Game {
            product_id: product_id(name),
            title_id,
            name: (*name).to_owned(),
            last_played: None,
            package: None,
            size: None,
        })
        .collect();
    view
}

fn consoles() -> Vec<ConsoleEntry> {
    vec![
        console("Living room", "XboxSeriesX", "On"),
        console("Bedroom", "XboxSeriesS", "ConnectedStandby"),
    ]
}

/// A name of a picture that stands for the cover of `game`.
fn picture_name(game: &str) -> PictureName {
    let address = format!(
        "https://images-eds-ssl.xboxlive.com/image?url={}",
        product_id(game)
    );
    PictureName::of(&address).unwrap()
}

/// The logo, and beside it the name above `line`, sized by the logo.
fn banner(painter: &egui::Painter, whole: Rect, logo: Rect, line: &str) {
    sky(painter, whole, theme::SURFACE, theme::GROUND);
    logo::paint(painter, logo);
    let scale = logo.width() / 300.0;
    let at = |x: f32, y: f32| logo.center() + vec2(x, y) * scale;
    painter.text(
        at(195.0, -35.0),
        Align2::LEFT_CENTER,
        "SeriousX",
        theme::semibold_font(92.0 * scale),
        theme::TEXT,
    );
    painter.text(
        at(200.0, 50.0),
        Align2::LEFT_CENTER,
        line,
        theme::semibold_font(34.0 * scale),
        theme::QUIET,
    );
}

/// The banner of the page in the Snap Store (#296), which asks for 3:1.
#[tokio::test]
#[ignore = "writes the banner of the app's page in the Snap Store"]
async fn snap_store_banner() {
    let folder = std::env::var_os("SERIOUSX_LISTING").expect("SERIOUSX_LISTING names a folder");
    let pictures = Pictures::into_folder(folder.into()).await;
    pictures.take("banner-720x240", (720, 240), 0, &mut |ui| {
        let whole = ui.ctx().content_rect();
        let logo = Rect::from_center_size(pos2(221.0, 120.0), vec2(180.0, 180.0));
        banner(ui.painter(), whole, logo, "Your console, on your PC");
    });
    without_alpha(&pictures.folder.join("banner-720x240.png"));
}

#[tokio::test]
#[ignore = "writes the pictures of the app's page on Google Play"]
async fn listing_pictures() {
    let folder = std::env::var_os("SERIOUSX_LISTING").expect("SERIOUSX_LISTING names a folder");
    let mut pictures = Pictures::into_folder(folder.into()).await;
    let listing = pictures.folder.clone();
    let state = std::env::temp_dir().join(format!("seriousx-listing-{}", std::process::id()));
    let art = state.join("art");
    fs::create_dir_all(&art).unwrap();
    pictures.folder = art.clone();
    for cover in COVERS {
        pictures.take(&product_id(cover.0), COVER, 0, &mut |ui| {
            paint_cover(ui.painter(), ui.ctx().content_rect(), cover);
        });
    }
    pictures.folder = listing;

    // As the phone's own icon: the logo on black, inside what is left when
    // Google rounds the corners.
    pictures.take("icon-512", (512, 512), 0, &mut |ui| {
        let whole = ui.ctx().content_rect();
        ui.painter().rect_filled(whole, 0, Color32::BLACK);
        logo::paint(ui.painter(), whole.shrink(whole.width() * 0.07));
    });
    pictures.take("feature-graphic-1024x500", (1024, 500), 0, &mut |ui| {
        let whole = ui.ctx().content_rect();
        let logo = Rect::from_center_size(pos2(255.0, 250.0), vec2(300.0, 300.0));
        banner(ui.painter(), whole, logo, "Your console, on your phone");
    });

    let battery = text::battery_percent(80);
    let battery = Some(battery.as_str());
    let screen = |name: &str, view: &mut LibraryView| {
        let mut shown = screens::picker(None, PickerStage::Choosing(consoles()));
        let mut filled = false;
        pictures.take_scaled(name, SCREEN, SCALE, 0, &mut |ui| {
            // A texture belongs to the context that draws it.
            if !std::mem::replace(&mut filled, true) {
                for (name, ..) in COVERS {
                    let png = fs::read(art.join(format!("{}.png", product_id(name)))).unwrap();
                    let picture = game_art::decode(&png);
                    view.pictures.fetched(ui.ctx(), picture_name(name), picture);
                }
            }
            screens::show(
                ui,
                &mut shown,
                &AuthState::SignedOut,
                battery,
                view,
                &mut Releases::default(),
                &mut AccountMenu::default(),
            );
        });
    };
    screen("screenshot-1-consoles", &mut games(&state, Tab::Consoles));
    screen("screenshot-2-library", &mut games(&state, Tab::Library));

    let mut bar = StreamBar::default();
    pictures.take_scaled("screenshot-3-session", SCREEN, SCALE, 0, &mut |ui| {
        let whole = ui.ctx().content_rect();
        paint_scene(ui.painter(), whole, COVERS[0].1, COVERS[0].2.map(colour));
        let state = BarState {
            replay: true,
            game: true,
            controller: true,
            volume: 70,
            battery,
            ..BarState::default()
        };
        bar.show(ui, Instant::now(), state, String::new);
    });

    let mut page = GamePage::new(PageGame {
        name: "Hollow Tide".to_owned(),
        title_id: Some(HOLLOW_TIDE),
        installed: Some(product_id("Hollow Tide")),
        size: Some(42_497_540_096),
        to_install: false,
        cloud: None,
    });
    page.take_wanted();
    let unlocked = |day: &str| AchievementState::Unlocked(Some(day.to_owned()));
    let achievement = |name: &str, what: &str, score, state, picture: &str| Achievement {
        name: Some(name.to_owned()),
        description: Some(what.to_owned()),
        score: Some(score),
        state,
        icon: Some(picture_name(picture)),
    };
    page.answered(
        HOLLOW_TIDE,
        Ok(GameProgress {
            last_played: Some("2026-11-12".to_owned()),
            minutes: Some(2_550),
            score: Some((450, 1000)),
            achievements: Some(vec![
                achievement(
                    "First Light",
                    "Leave the harbour before sunrise.",
                    15,
                    unlocked("2026-11-12"),
                    "Quiet Harbour",
                ),
                achievement(
                    "Safe Passage",
                    "Cross the reef with every sail still whole.",
                    30,
                    unlocked("2026-10-02"),
                    "Hollow Tide",
                ),
                achievement(
                    "Lamplighter",
                    "Light all twelve beacons along the coast.",
                    50,
                    AchievementState::Locked(Some(62)),
                    "Lantern Row",
                ),
            ]),
        }),
    );
    let mut view = games(&state, Tab::Library);
    // The page opens for the first game.
    view.games.remove(0);
    view.open_page(page);
    screen("screenshot-4-game", &mut view);

    let mut view = games(&state, Tab::Friends);
    let with_picture = |known: Friend, picture: &str| Friend {
        picture: Some(picture_name(picture)),
        ..known
    };
    let known = vec![
        Friend {
            game: Some(PAPER_KINGS),
            ..with_picture(friend("TidalFox", true, Some("Paper Kings")), "Vesper")
        },
        with_picture(
            friend("MapleRook", true, Some("Night Circuit")),
            "Iron Orchard",
        ),
        with_picture(friend("NorthPier", true, None), "Far Meridian"),
        with_picture(friend("QuietComet", false, None), "Glass Harvest"),
    ];
    view.friends.answered(Ok(known), Instant::now());
    screen("screenshot-5-friends", &mut view);

    fs::remove_dir_all(state).unwrap();
    for file in fs::read_dir(&pictures.folder).unwrap() {
        let path = file.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with("screenshot-") || name.starts_with("feature-") {
            without_alpha(&path);
        }
    }
}
