//! Pictures of the client's screens, to look at after a change to them
//! (#221), with made-up consoles and games. Run on a machine with a
//! graphics adapter:
//!
//! `SERIOUSX_PICTURES=<folder> cargo test -p seriousx-app pictures -- --ignored`
//!
//! With `SERIOUSX_LANGUAGE=<tag>` they are in that language (#243). The same
//! screens are drawn without a graphics adapter in a test language, to find
//! text that is not in the language files or has no room.

use std::{
    fs,
    time::{Duration, Instant},
};

use seriousx_auth::AuthState;
use seriousx_core::{OverPainter, PaintTarget};
use seriousx_pipeline::{DelaySummary, StageDelay};

use crate::{
    account_menu::AccountMenu,
    accounts, captures_view,
    cloud_library::CloudGame,
    config::{CloudGames, CloudRegion},
    config_edit::Settings,
    console_captures_view,
    console_command::CommandError,
    console_drives::Drive,
    console_install::tests::download,
    console_library::Game,
    console_power::{PowerChange, STANDBY},
    console_uninstall::UninstallError,
    controller_access, delay_overlay,
    filter_panel::{self, FilterPanel},
    friends::Friend,
    friends_view::tests::friend,
    game_details::Genre,
    game_page::{GamePage, PageGame},
    game_page::{PageShortcut, ShortcutChange},
    game_progress::{Achievement, AchievementState, GameProgress},
    library_filter::Filter,
    library_view::{LibraryView, Place, Tab},
    loading, over_video,
    owned_library::OwnedGame,
    question::Question,
    recording_badge,
    release_check::{Releases, Version},
    remote_pictures::RemotePictures,
    save_notice,
    screens::{self, ConsoleEntry, Notes, PickerStage, SignInStage, UiScreen},
    session_settings::SessionSettings,
    settings_screen::{Offered, Section, SettingsDraft},
    state_file::tests::NewFolder,
    store_view,
    stream_bar::{BarState, StreamBar},
    text::{self, Language, marked::MARKED},
    theme,
    ui_draw::UiDraw,
    ui_pad::events_for_key,
    uninstall_question::UninstallQuestion,
    window_mode::WindowMode,
    xbox_api::ApiError,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The bytes that a row of a copied texture is a multiple of.
const ROW: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

/// Longer than egui takes to fade an area in, over the frames after the
/// last key.
const FADE: std::time::Duration = std::time::Duration::from_millis(40);

/// The title ID of the game that a friend plays.
const PLAYED: u32 = 9;

pub(crate) struct Pictures {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pub(crate) folder: std::path::PathBuf,
}

impl Pictures {
    /// Draws on the machine's graphics adapter, into `folder`.
    pub(crate) async fn into_folder(folder: std::path::PathBuf) -> Self {
        fs::create_dir_all(&folder).unwrap();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .unwrap();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .unwrap();
        Self {
            device,
            queue,
            folder,
        }
    }

    /// Draws `draw` for a few frames of `size`, with the Tab key pressed
    /// `presses` times, one a frame, and saves the last as `name`.
    pub(crate) fn take(
        &self,
        name: &str,
        size: (u32, u32),
        presses: usize,
        draw: &mut dyn FnMut(&mut egui::Ui),
    ) {
        self.take_scaled(name, size, 1.0, presses, draw);
    }

    /// As [`Self::take`], with `scale` pixels for each point.
    pub(crate) fn take_scaled(
        &self,
        name: &str,
        size: (u32, u32),
        scale: f32,
        presses: usize,
        mut draw: &mut dyn FnMut(&mut egui::Ui),
    ) {
        let mut ui = UiDraw::new(theme::new_context(), &self.device, FORMAT);
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let stride = (size.0 * 4).next_multiple_of(ROW);
        let copy = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(stride * size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        for frame in 0..presses + 5 {
            if (1..=presses).contains(&frame) {
                ui.add_events(events_for_key(egui::Key::Tab));
            }
            // What fades in has done so by the last frame.
            if frame > presses {
                std::thread::sleep(FADE);
            }
            ui.run(size, scale, &mut draw);
            let mut encoder = self.device.create_command_encoder(&Default::default());
            let _ = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.06,
                            g: 0.37,
                            b: 0.42,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let before = ui.painter().paint(PaintTarget {
                device: &self.device,
                queue: &self.queue,
                encoder: &mut encoder,
                view: &view,
                size,
            });
            encoder.copy_texture_to_buffer(
                target.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &copy,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: None,
                    },
                },
                target.size(),
            );
            self.queue
                .submit(before.into_iter().chain([encoder.finish()]));
        }
        copy.slice(..)
            .map_async(wgpu::MapMode::Read, |mapped| mapped.unwrap());
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let rows = copy.slice(..).get_mapped_range().unwrap();
        let pixels: Vec<u8> = rows
            .chunks(stride as usize)
            .flat_map(|row| row[..size.0 as usize * 4].to_vec())
            .collect();
        let file = fs::File::create(self.folder.join(format!("{name}.png"))).unwrap();
        let mut png = png::Encoder::new(file, size.0, size.1);
        png.set_color(png::ColorType::Rgba);
        png.write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
    }
}

pub(crate) fn console(name: &str, model: &str, power_state: &str) -> ConsoleEntry {
    ConsoleEntry {
        name: name.to_owned(),
        server_id: name.to_owned(),
        console_type: model.to_owned(),
        power_state: power_state.to_owned(),
        change: crate::console_power::PowerChange::NotAsked,
    }
}

fn draft() -> SettingsDraft {
    SettingsDraft::new(
        &Settings::default(),
        Offered {
            controllers: vec!["Generic pad".to_owned()],
            window_mode: WindowMode::Windowed,
            exclusive_offered: true,
            decoders: vec!["gpu-video"],
            renderers: vec!["wgpu"],
            cloud_regions: Vec::new(),
        },
    )
}

pub(crate) fn library(tab: Tab) -> LibraryView {
    let names = [
        "Night Circuit",
        "Hollow Tide",
        "Iron Orchard",
        "Skyhook",
        "Quiet Harbour: The Complete Edition",
        "Paper Kings",
        "Lantern Row",
        "Far Meridian",
        "Copper Run",
        "Two Rivers",
        "Glass Harvest",
        "Old Signal",
        "Longshore",
        "Vesper",
    ];
    let mut library = LibraryView::default();
    library.tab = tab;
    library.console = Some("Living room".to_owned());
    library.games = names
        .into_iter()
        .map(|name| Game {
            product_id: name.replace(' ', "").to_uppercase(),
            title_id: 1,
            name: name.to_owned(),
            last_played: None,
            package: None,
            size: None,
        })
        .collect();
    let cloud = |product_id: &str, name: &str| CloudGame {
        title_id: "GAME".to_owned(),
        product_id: product_id.to_owned(),
        name: name.to_owned(),
        art: None,
    };
    library.cloud = vec![
        cloud("SKYHOOK", "Skyhook"),
        cloud("PAPERKINGS", "Paper Kings"),
        cloud("CINDER", "Cinder Coast"),
        cloud("DRIFT", "Drift Kingdom"),
    ];
    library
}

/// Two drives, the first with this much free.
fn drives(free: u64) -> Vec<Drive> {
    [
        (true, free, 802_000_000_000),
        (false, 1_540_000_000_000, 2_000_000_000_000),
    ]
    .into_iter()
    .map(|(is_default, free, total)| Drive {
        name: if is_default { "Hollow Tide" } else { "Skyhook" }.to_owned(),
        is_default,
        free,
        total,
    })
    .collect()
}

/// The library with games to install, one of them `percent` far when there
/// is any.
fn with_owned(percent: Option<f64>) -> LibraryView {
    let mut library = library(Tab::Library);
    let games = [("HOLLOW", "Hollow Tide"), ("SKYHOOK", "Skyhook")];
    library.open_owned(
        games
            .into_iter()
            .map(|(product_id, name)| OwnedGame {
                product_id: product_id.to_owned(),
                name: name.to_owned(),
                art: None,
            })
            .collect(),
    );
    library.owned_given_up();
    // In standby, where a download can be slow.
    library.console = Some("Bedroom".to_owned());
    let now = Instant::now();
    library.installs.open("Bedroom", now);
    for at in [now, now + Duration::from_secs(30)] {
        let downloads = percent
            .map(|percent| download("HOLLOW", "1", "Running", percent * 10.0))
            .into_iter()
            .collect();
        library.installs_answered("Bedroom", Ok(downloads), at);
    }
    library
}

/// Gives `take` each screen: its name, the window's size, how many times Tab
/// is pressed, and what draws it.
fn every_screen(mut take: impl FnMut(&str, (u32, u32), usize, &mut dyn FnMut(&mut egui::Ui))) {
    let window = (1280, 720);
    let battery = text::battery_percent(80);
    let battery = Some(battery.as_str());
    let consoles = vec![
        console("Living room", "XboxSeriesX", "On"),
        console("Bedroom", "XboxSeriesS", "ConnectedStandby"),
        console("Loft", "XboxOneX", "Off"),
    ];
    let choosing =
        |entries: &[ConsoleEntry]| screens::picker(None, PickerStage::Choosing(entries.to_vec()));
    let signed_out = AuthState::SignedOut;
    let asleep = [
        ("consoles-standby", PowerChange::NotAsked),
        ("consoles-turning-on", PowerChange::TurningOn),
    ];
    for (name, change) in asleep {
        let mut sleeps = console("Living room", "XboxSeriesX", STANDBY);
        sleeps.change = change;
        let mut screen = UiScreen::Consoles {
            ended: None,
            stage: PickerStage::Choosing(vec![sleeps]),
        };
        take(name, window, 6, &mut |ui| {
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                None,
                &mut library(Tab::Consoles),
                &mut Notes::default(),
                &mut AccountMenu::default(),
            );
        });
    }

    for (name, size, entries) in [
        ("consoles", window, &consoles[..]),
        ("consoles-one", window, &consoles[..1]),
        ("consoles-1080p", (1920, 1080), &consoles[..]),
        ("consoles-narrow", (800, 600), &consoles[..]),
    ] {
        let (mut screen, mut library) = (choosing(entries), library(Tab::Consoles));
        // The fourth control is the panel's main button.
        take(name, size, 4, &mut |ui| {
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut library,
                &mut Notes::default(),
                &mut AccountMenu::default(),
            );
        });
    }
    for (name, size) in [
        ("library", window),
        ("library-narrow", (800, 600)),
        ("library-1080p", (1920, 1080)),
    ] {
        let (mut screen, mut library) = (choosing(&consoles), library(Tab::Library));
        take(name, size, 6, &mut |ui| {
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut library,
                &mut Notes::default(),
                &mut AccountMenu::default(),
            );
        });
    }
    let (mut screen, mut found) = (choosing(&consoles), library(Tab::Library));
    found.search = "KI".to_owned();
    take("library-search", window, 0, &mut |ui| {
        screens::show(
            ui,
            &mut screen,
            &signed_out,
            battery,
            &mut found,
            &mut Notes::default(),
            &mut AccountMenu::default(),
        );
    });
    let mut split = library(Tab::Library);
    split.show_cloud_games(CloudGames::Split);
    split.games.truncate(9);
    take("library-split", window, 6, &mut |ui| {
        screens::show(
            ui,
            &mut screen,
            &signed_out,
            battery,
            &mut split,
            &mut Notes::default(),
            &mut AccountMenu::default(),
        );
    });
    let genres = [
        Genre::ActionAdventure,
        Genre::CardBoard,
        Genre::Classics,
        Genre::FamilyKids,
        Genre::Fighting,
        Genre::Moba,
        Genre::Music,
        Genre::Platformer,
        Genre::PuzzleTrivia,
        Genre::RacingFlying,
        Genre::RolePlaying,
        Genre::Shooter,
        Genre::Simulation,
        Genre::Sports,
        Genre::Strategy,
        Genre::Tools,
        Genre::Other,
    ]
    .into();
    for (name, size) in [
        ("library-filter", window),
        ("library-filter-1080p", (1920, 1080)),
    ] {
        let mut panel = FilterPanel::new();
        let mut filter = Filter {
            installed: Some(true),
            xbox_one: true,
            ..Filter::default()
        };
        take(name, size, 0, &mut |ui| {
            panel.show(
                ui,
                &mut filter,
                filter_panel::Offered {
                    genres: &genres,
                    cloud: true,
                    others: true,
                    hidden: true,
                },
            );
        });
    }
    let unlocked = |day: &str| AchievementState::Unlocked(Some(day.to_owned()));
    let achievement = |name: Option<&str>, state| Achievement {
        name: name.map(str::to_owned),
        description: name.map(|_| ACHIEVEMENT.to_owned()),
        score: name.map(|_| 15),
        state,
        icon: None,
    };
    let known = GameProgress {
        last_played: Some("2026-11-12".to_owned()),
        minutes: Some(2_550),
        score: Some((450, 1000)),
        achievements: Some(vec![
            achievement(Some("Night Circuit"), unlocked("2026-11-12")),
            achievement(Some("Hollow Tide"), unlocked("2026-10-02")),
            achievement(Some("Iron Orchard"), AchievementState::Locked(Some(62))),
            achievement(Some("Skyhook"), AchievementState::Locked(None)),
            achievement(None, AchievementState::Locked(None)),
        ]),
    };
    let achieved = known.clone();
    for (name, size, installed, progress) in [
        ("game-asking", window, false, None),
        ("game", window, true, Some(Ok(known.clone()))),
        ("game-narrow", (800, 600), true, Some(Ok(known.clone()))),
        ("game-1080p", (1920, 1080), true, Some(Ok(known))),
        (
            "game-failed",
            window,
            true,
            Some(Err(ApiError::Unreachable)),
        ),
    ] {
        let mut page = GamePage::new(PageGame {
            name: "Quiet Harbour: The Complete Edition".to_owned(),
            title_id: Some(1),
            installed: installed.then(|| "SKYHOOK".to_owned()),
            size: installed.then_some(2_497_540_096),
            to_install: false,
            cloud: Some(library(Tab::Library).cloud[0].clone()),
        });
        page.picked = name != "game";
        page.shortcut = Some(PageShortcut {
            exists: name != "game",
            done: (name != "game").then_some((ShortcutChange::Create, true)),
        });
        page.take_wanted();
        if let Some(progress) = progress {
            page.answered(1, progress);
        }
        let mut found = library(Tab::Library);
        found.open_page(page);
        let mut screen = choosing(&consoles);
        take(name, size, 0, &mut |ui| {
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut found,
                &mut Notes::default(),
                &mut AccountMenu::default(),
            );
        });
    }
    // An owned game, before and while it is installed.
    for (name, percent) in [("library-owned", None), ("library-installing", Some(42.0))] {
        let mut found = with_owned(percent);
        found.games.truncate(3);
        found.mark_favourite("SKYHOOK");
        found.drives_listed("Bedroom", drives(212_000_000_000));
        let mut screen = choosing(&consoles);
        take(name, window, 0, &mut |ui| {
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut found,
                &mut Notes::default(),
                &mut AccountMenu::default(),
            );
        });
    }
    for (name, percent, refused) in [
        ("game-to-install", None, false),
        ("game-installing", Some(42.0), false),
        ("game-not-installed", None, true),
    ] {
        let mut found = with_owned(percent);
        found.drives_listed("Bedroom", drives(42_000_000_000));
        if refused {
            let error = Err(CommandError::RemoteOff);
            found.installs.ask("HOLLOW");
            found
                .installs
                .taken("Bedroom", "HOLLOW", error, Instant::now());
        }
        let mut page = GamePage::new(PageGame {
            name: "Quiet Harbour: The Complete Edition".to_owned(),
            title_id: Some(1),
            installed: None,
            size: None,
            to_install: true,
            cloud: Some(library(Tab::Library).cloud[0].clone()),
        });
        page.take_wanted();
        page.answered(1, Ok(GameProgress::default()));
        found.open_page(page);
        let mut screen = choosing(&consoles);
        take(name, window, 0, &mut |ui| {
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut found,
                &mut Notes::default(),
                &mut AccountMenu::default(),
            );
        });
    }
    let mut releases = Releases {
        question: Some(Question::new()),
        newer: None,
    };
    take("release-question", window, 0, &mut |ui| {
        releases.ask(ui);
    });
    for (name, size) in [
        ("consoles-release", window),
        ("consoles-release-narrow", (800, 600)),
    ] {
        let (mut screen, mut library) = (choosing(&consoles), library(Tab::Consoles));
        let mut notes = Notes::default();
        notes.releases.newer = Version::of("9.10.0");
        take(name, size, 0, &mut |ui| {
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut library,
                &mut notes,
                &mut AccountMenu::default(),
            );
        });
    }
    for (name, size) in [
        ("consoles-blocked", window),
        ("consoles-blocked-narrow", (800, 600)),
    ] {
        let (mut screen, mut library) = (choosing(&consoles), library(Tab::Consoles));
        let mut notes = Notes::default();
        notes.controllers.blocked = true;
        take(name, size, 0, &mut |ui| {
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut library,
                &mut notes,
                &mut AccountMenu::default(),
            );
        });
    }
    let folder = NewFolder::new("pictures-accounts");
    let mut accounts = accounts::tests::two(&folder);
    let used = accounts.current().clone();
    let mut menu = AccountMenu::default();
    menu.follow(&accounts, &used);
    for (name, size) in [
        ("consoles-account", window),
        ("consoles-account-narrow", (800, 600)),
    ] {
        let (mut screen, mut library) = (choosing(&consoles), library(Tab::Consoles));
        take(name, size, 0, &mut |ui| {
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut library,
                &mut Notes::default(),
                &mut menu,
            );
        });
    }
    menu.open();
    for (name, size) in [("accounts", window), ("accounts-narrow", (800, 600))] {
        take(name, size, 0, &mut |ui| {
            menu.show(ui);
        });
    }
    menu.close();
    let adding = accounts.add().unwrap();
    menu.follow(&accounts, &adding);
    let mut question = UninstallQuestion::new();
    let mut found = library(Tab::Library);
    let mut screen = choosing(&consoles);
    // Alone, as it is drawn over the page.
    take("uninstall-question", window, 0, &mut |ui| {
        question.show(ui, "Night Circuit", "Living room", Some("2.5 GB"));
    });
    found.open_page(GamePage::new(PageGame {
        name: "Night Circuit".to_owned(),
        title_id: None,
        installed: Some("NIGHTCIRCUIT".to_owned()),
        size: Some(2_497_540_096),
        to_install: false,
        cloud: None,
    }));
    let failed = Err(UninstallError::Command(CommandError::RemoteOff));
    found.uninstalled("Living room", "NIGHTCIRCUIT", failed, Instant::now());
    take("game-not-uninstalled", window, 0, &mut |ui| {
        screens::show(
            ui,
            &mut screen,
            &signed_out,
            battery,
            &mut found,
            &mut Notes::default(),
            &mut AccountMenu::default(),
        );
    });
    let friends = || {
        vec![
            Friend {
                game: Some(PLAYED),
                ..friend("TidalFox", true, Some("Paper Kings"))
            },
            friend("MapleRook#4821", true, None),
            friend("NorthPier", false, None),
            friend("QuietComet", false, None),
        ]
    };
    for (name, answer) in [
        ("friends-asking", None),
        ("friends", Some(Ok(friends()))),
        ("friends-none", Some(Ok(Vec::new()))),
        ("friends-failed", Some(Err(ApiError::Unreachable))),
    ] {
        let (mut screen, mut library) = (choosing(&consoles), library(Tab::Friends));
        if let Some(answer) = answer {
            library.friends.answered(answer, std::time::Instant::now());
            library.games[0].title_id = PLAYED;
        }
        take(name, window, 5, &mut |ui| {
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut library,
                &mut Notes::default(),
                &mut AccountMenu::default(),
            );
        });
    }
    for (name, size, presses, delete) in [
        ("captures", window, 6, None),
        ("captures-narrow", (800, 600), 6, None),
        ("captures-panel", window, 1, Some(false)),
        ("captures-delete", window, 1, Some(true)),
    ] {
        let (mut screen, mut library) = (choosing(&consoles), library(Tab::Captures));
        let mut filled = false;
        take(name, size, presses, &mut |ui| {
            // The picture belongs to the context that draws it.
            if !std::mem::replace(&mut filled, true) {
                library.captures = captures_view::tests::filled(ui.ctx());
                if let Some(delete) = delete {
                    library.captures.open_for_picture(delete);
                }
            }
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut library,
                &mut Notes::default(),
                &mut AccountMenu::default(),
            );
        });
    }
    for (name, size, presses, panel) in [
        ("console-captures", window, 8, None),
        ("console-captures-narrow", (800, 600), 8, None),
        ("console-captures-panel", window, 0, Some(false)),
        ("console-captures-saving", window, 0, Some(true)),
    ] {
        let (mut screen, mut library) = (choosing(&consoles), library(Tab::Captures));
        let mut filled = false;
        take(name, size, presses, &mut |ui| {
            if !std::mem::replace(&mut filled, true) {
                let mut captures = console_captures_view::tests::filled(ui.ctx());
                if let Some(saving) = panel {
                    captures.open_for_picture(saving);
                }
                library.captures.show_xbox_live(captures);
            }
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut library,
                &mut Notes::default(),
                &mut AccountMenu::default(),
            );
        });
    }
    for (name, size, presses) in [
        ("store", window, 1),
        ("store-narrow", (800, 600), 1),
        ("store-failed", window, 0),
    ] {
        let (mut screen, mut library) = (choosing(&consoles), library(Tab::Library));
        library.place = Place::Store;
        let mut filled = false;
        take(name, size, presses, &mut |ui| {
            if !std::mem::replace(&mut filled, true) {
                library.store_view = store_view::tests::filled(ui.ctx());
                if name == "store-failed" {
                    library.store_view.fail_for_picture();
                }
            }
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut library,
                &mut Notes::default(),
                &mut menu,
            );
        });
    }
    // Alone, as it covers the tiles.
    for (name, size, index) in [
        ("store-panel", window, 1),
        ("store-panel-narrow", (800, 600), 5),
    ] {
        let mut store = None;
        take(name, size, 0, &mut |ui| {
            let store = store.get_or_insert_with(|| {
                let mut store = store_view::tests::filled(ui.ctx());
                store.open_for_picture(index);
                store
            });
            store.show_panel_for_picture(ui);
        });
    }
    let mut settings = Vec::new();
    for section in Section::ALL {
        let mut draft = draft();
        draft.section = section;
        if section == Section::Network {
            draft.cloud_region = CloudRegion::new("MEXICOCENTRAL").unwrap();
        }
        settings.push((format!("settings-{section:?}").to_lowercase(), draft));
    }
    let mut newer = draft();
    newer.newer_release = Version::of("9.10.0");
    settings.push(("settings-release".to_owned(), newer));
    let mut remap = draft();
    remap.open_remap();
    // The longest line beneath the rumble test.
    remap.remap.as_mut().unwrap().reach = Some(seriousx_input::RumbleReach::Body);
    settings.push(("settings-remap".to_owned(), remap));
    let mut remap = draft();
    remap.open_remap();
    remap.remap.as_mut().unwrap().pad = true;
    settings.push(("settings-remap-pad".to_owned(), remap));
    let mut remap = draft();
    remap.open_remap();
    settings.push(("settings-remap-phone".to_owned(), remap));
    for (name, draft) in settings {
        // The height that a phone's UI has, in points.
        let size = if name.ends_with("-phone") {
            (960, 540)
        } else {
            window
        };
        let mut screen = screens::open_settings(&choosing(&consoles), draft);
        let mut library = library(Tab::Consoles);
        take(&name, size, 13, &mut |ui| {
            screens::show(
                ui,
                &mut screen,
                &signed_out,
                battery,
                &mut library,
                &mut Notes::default(),
                &mut AccountMenu::default(),
            );
        });
    }
    let mut over_video = SessionSettings::new(draft(), None);
    take("session-settings", window, 0, &mut |ui| {
        over_video.show(ui);
    });
    let stage = StageDelay {
        mean: Duration::from_micros(1400),
        max: Duration::from_micros(2100),
    };
    let figures = delay_overlay::lines(&DelaySummary {
        frames: 60,
        period: Duration::from_secs(1),
        decode: stage,
        present: stage,
        total: stage,
    });
    let mut in_session = library(Tab::Library);
    let mut progress = GamePage::of_title(1);
    progress.take_wanted();
    progress.answered(1, Ok(achieved));
    take("session-achievements", window, 0, &mut |ui| {
        let heading = |ui: &mut egui::Ui| {
            ui.heading(text::game_achievements());
        };
        over_video::show(ui, "session achievements", heading, |ui| {
            progress.show_progress(ui, &mut RemotePictures::default());
        });
    });
    take("session-library", window, 1, &mut |ui| {
        in_session.show_overlay(ui);
    });
    for (name, size) in [("session", window), ("session-1080p", (1920, 1080))] {
        let mut bar = StreamBar::default();
        take(name, size, 2, &mut |ui| {
            let state = BarState {
                recording: true,
                replay: true,
                game: true,
                controller: true,
                volume: 70,
                battery,
                ..BarState::default()
            };
            bar.show(ui, Instant::now(), state, String::new);
            recording_badge::show(ui, &text::badge_recording("02:14"));
            let place = save_notice::place(ui.ctx());
            save_notice::panel(ui, "notice", place, &text::notice_screenshot_saved("a.png"));
            delay_overlay::show(ui, &figures);
        });
    }
    let waiting = AuthState::AwaitingUser {
        url: "https://www.microsoft.com/link".to_owned(),
        code: "ABCD1234".to_owned(),
        expires_at: std::time::SystemTime::now() + std::time::Duration::from_secs(880),
    };
    let mut sign_in = UiScreen::SignIn {
        note: None,
        stage: SignInStage::Waiting,
    };
    take("sign-in", window, 2, &mut |ui| {
        screens::show(
            ui,
            &mut sign_in,
            &waiting,
            None,
            &mut LibraryView::default(),
            &mut Notes::default(),
            &mut AccountMenu::default(),
        );
    });
    take("sign-in-adding", window, 2, &mut |ui| {
        screens::show(
            ui,
            &mut sign_in,
            &waiting,
            None,
            &mut LibraryView::default(),
            &mut Notes::default(),
            &mut menu,
        );
    });
    let progress = [
        text::progress_ready(text::tenths(4.0)),
        text::progress_connecting(text::tenths(1.0)),
    ];
    take("loading", window, 0, &mut |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            loading::show(ui, Some(&loading::connecting_to("Living room")), &progress)
        });
    });
    let queue = [
        text::loading_queue().to_owned(),
        text::loading_queue_minutes(4),
    ];
    take("loading-cloud", window, 0, &mut |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            loading::show_with_cancel(ui, Some(&loading::starting_in_cloud("Game One")), &queue)
        });
    });
}

#[tokio::test]
#[ignore = "writes pictures of every screen to look at"]
async fn pictures() {
    let folder = std::env::var_os("SERIOUSX_PICTURES").expect("SERIOUSX_PICTURES names a folder");
    let pictures = Pictures::into_folder(folder.into()).await;
    if let Some(tag) = std::env::var_os("SERIOUSX_LANGUAGE") {
        let language = tag.to_str().and_then(Language::of_tag);
        text::show_in(language.expect("SERIOUSX_LANGUAGE names a language"));
    }
    every_screen(|name, size, presses, draw| pictures.take(name, size, presses, draw));
}

/// What an achievement asks for, as a service writes it.
const ACHIEVEMENT: &str =
    "Reach the far harbour before the lanterns go out, with every sail still whole.";

/// What the screens show that is not the client's text: names, and what is
/// written the same in every language.
const NAMES: [&str; 41] = [
    "GBR",
    "coast",
    crate::settings_screen::VERSION,
    "TidalFox",
    "MapleRook#4821",
    "NorthPier",
    "QuietComet",
    ACHIEVEMENT,
    "Bilinear",
    "https://www.microsoft.com/link",
    "udp://127.0.0.1:23550",
    " s",
    " KiB",
    "F3",
    "F8",
    "F9",
    "F11",
    "F12",
    "F7",
    "SeriousX",
    "Living room",
    "Bedroom",
    "Loft",
    "Xbox Series X",
    "Xbox Series S",
    "Xbox One X",
    "Generic pad",
    "One",
    "Two",
    "FSR 1",
    "NIS",
    "LB",
    "RB",
    "LT",
    "RT",
    "A",
    "B",
    "X",
    "Y",
    "ABCD1234",
    controller_access::COMMAND,
];

/// What a screen shows in its last frame.
struct Shown {
    screen: String,
    width: f32,
    texts: Vec<(String, egui::Rect)>,
}

/// Draws each screen as its picture is taken.
fn texts_of_every_screen() -> Vec<Shown> {
    let mut screens = Vec::new();
    every_screen(|name, size, presses, draw| {
        let context = theme::new_context();
        let mut texts = Vec::new();
        for frame in 0..presses + 5 {
            let events = if (1..=presses).contains(&frame) {
                events_for_key(egui::Key::Tab)
            } else {
                Vec::new()
            };
            let size = egui::vec2(size.0 as f32, size.1 as f32);
            texts = theme::testing::frame(&context, size, events, &mut *draw);
        }
        screens.push(Shown {
            screen: name.to_owned(),
            width: size.0 as f32,
            texts,
        });
    });
    screens
}

#[test]
fn every_text_of_the_window_is_in_the_language_files() {
    text::show_in(MARKED);
    let library = library(Tab::Library);
    let games: Vec<String> = library
        .games
        .into_iter()
        .map(|game| game.name)
        .chain(library.cloud.into_iter().map(|game| game.name))
        .collect();
    let mut unmarked = Vec::new();
    for Shown { screen, texts, .. } in texts_of_every_screen() {
        for (text, _) in texts {
            let known = text.contains('«')
                || !text.chars().any(char::is_alphabetic)
                // The initials of a game without art.
                || (text.len() <= 2 && text.chars().all(char::is_uppercase))
                || NAMES.contains(&text.as_str())
                || games.contains(&text)
                // The file of a capture, and a day alone.
                || text.starts_with("seriousx-");
            if !known {
                unmarked.push(format!("{screen}: {text}"));
            }
        }
    }
    assert!(unmarked.is_empty(), "{unmarked:#?}");
}

/// What has no room in `language`: a text outside the window, or over
/// another.
fn without_room(language: Language) -> Vec<String> {
    text::show_in(language);
    let tag = language.tag();
    let mut wrong = Vec::new();
    for Shown {
        screen,
        width,
        texts,
    } in texts_of_every_screen()
    {
        for (index, (text, rect)) in texts.iter().enumerate() {
            if rect.left() < 0.0 || rect.right() > width {
                wrong.push(format!("{tag} {screen}: {text} is cut: {rect:?}"));
            }
            for (other, place) in &texts[index + 1..] {
                let shared = rect.intersect(*place);
                if shared.width() >= 1.0 && shared.height() >= 6.0 {
                    wrong.push(format!("{tag} {screen}: {text} is over {other}"));
                }
            }
        }
    }
    wrong
}

#[test]
fn every_language_has_room_in_the_window() {
    let wrong: Vec<String> = std::thread::scope(|scope| {
        let languages: Vec<_> = Language::all()
            .chain([MARKED])
            .map(|language| scope.spawn(move || without_room(language)))
            .collect();
        languages
            .into_iter()
            .flat_map(|language| language.join().unwrap())
            .collect()
    });
    assert!(wrong.is_empty(), "{wrong:#?}");
}
