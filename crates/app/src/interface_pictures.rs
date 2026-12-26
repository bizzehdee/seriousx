//! Pictures of the client's screens, to look at after a change to them
//! (#221), with made-up consoles and games. Run on a machine with a
//! graphics adapter:
//!
//! `SERIOUSX_PICTURES=<folder> cargo test -p seriousx-app pictures -- --ignored`

use std::{fs, path::Path, time::Instant};

use seriousx_auth::AuthState;
use seriousx_core::{OverPainter, PaintTarget};

use crate::{
    config_edit::Settings,
    console_library::Game,
    delay_overlay,
    library_view::{LibraryView, Tab},
    loading, recording_badge, save_notice,
    screens::{self, ConsoleEntry, PickerStage, SignInStage, UiScreen},
    session_settings::SessionSettings,
    settings_screen::{Offered, Section, SettingsDraft},
    stream_bar::{BarState, StreamBar},
    theme,
    ui_draw::UiDraw,
    ui_pad::events_for_key,
    window_mode::WindowMode,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The bytes that a row of a copied texture is a multiple of.
const ROW: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

/// Longer than egui takes to fade an area in, over the frames after the
/// last key.
const FADE: std::time::Duration = std::time::Duration::from_millis(40);

struct Pictures {
    device: wgpu::Device,
    queue: wgpu::Queue,
    folder: std::path::PathBuf,
}

impl Pictures {
    /// Draws `draw` for a few frames of `size`, with the Tab key pressed
    /// `presses` times, one a frame, and saves the last as `name`.
    fn take(
        &self,
        name: &str,
        size: (u32, u32),
        presses: usize,
        mut draw: impl FnMut(&mut egui::Ui),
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
            ui.run(size, 1.0, &mut draw);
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

fn console(name: &str, model: &str, power_state: &str) -> ConsoleEntry {
    ConsoleEntry {
        name: name.to_owned(),
        server_id: name.to_owned(),
        console_type: model.to_owned(),
        power_state: power_state.to_owned(),
        turn_off: crate::console_power::TurnOff::NotAsked,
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
        },
    )
}

fn library(tab: Tab) -> LibraryView {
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
            product_id: name.to_owned(),
            title_id: 1,
            name: name.to_owned(),
            last_played: None,
            package: None,
        })
        .collect();
    library
}

#[tokio::test]
#[ignore = "writes pictures of every screen to look at"]
async fn pictures() {
    let folder = std::env::var_os("SERIOUSX_PICTURES").expect("SERIOUSX_PICTURES names a folder");
    fs::create_dir_all(Path::new(&folder)).unwrap();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .unwrap();
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await
        .unwrap();
    let pictures = Pictures {
        device,
        queue,
        folder: folder.into(),
    };
    let window = (1280, 720);
    let battery = Some("Controller 80 %");
    let consoles = vec![
        console("Living room", "XboxSeriesX", "On"),
        console("Bedroom", "XboxSeriesS", "ConnectedStandby"),
        console("Loft", "XboxOneX", "Off"),
    ];
    let choosing =
        |entries: &[ConsoleEntry]| screens::picker(None, PickerStage::Choosing(entries.to_vec()));
    let signed_out = AuthState::SignedOut;

    for (name, size, entries) in [
        ("consoles", window, &consoles[..]),
        ("consoles-one", window, &consoles[..1]),
        ("consoles-1080p", (1920, 1080), &consoles[..]),
        ("consoles-narrow", (800, 600), &consoles[..]),
    ] {
        let (mut screen, mut library) = (choosing(entries), library(Tab::Consoles));
        // The fourth control is the panel's main button.
        pictures.take(name, size, 4, |ui| {
            screens::show(ui, &mut screen, &signed_out, battery, &mut library);
        });
    }
    for (name, size) in [("library", window), ("library-1080p", (1920, 1080))] {
        let (mut screen, mut library) = (choosing(&consoles), library(Tab::Library));
        pictures.take(name, size, 6, |ui| {
            screens::show(ui, &mut screen, &signed_out, battery, &mut library);
        });
    }
    let mut settings = Vec::new();
    for section in Section::ALL {
        let mut draft = draft();
        draft.section = section;
        settings.push((format!("settings-{section:?}").to_lowercase(), draft));
    }
    let mut remap = draft();
    remap.open_remap();
    // The longest line beneath the rumble test.
    remap.remap.as_mut().unwrap().reach = Some(seriousx_input::RumbleReach::Body);
    settings.push(("settings-remap".to_owned(), remap));
    let mut remap = draft();
    remap.open_remap();
    remap.remap.as_mut().unwrap().pad = true;
    settings.push(("settings-remap-pad".to_owned(), remap));
    for (name, draft) in settings {
        let mut screen = screens::open_settings(&choosing(&consoles), draft);
        let mut library = library(Tab::Consoles);
        pictures.take(&name, window, 13, |ui| {
            screens::show(ui, &mut screen, &signed_out, battery, &mut library);
        });
    }
    let mut over_video = SessionSettings::new(draft(), None);
    pictures.take("session-settings", window, 0, |ui| {
        over_video.show(ui);
    });
    let mut in_session = library(Tab::Library);
    pictures.take("session-library", window, 1, |ui| {
        in_session.show_overlay(ui);
    });
    for (name, size) in [("session", window), ("session-1080p", (1920, 1080))] {
        let mut bar = StreamBar::default();
        pictures.take(name, size, 2, |ui| {
            let state = BarState {
                recording: true,
                replay: true,
                controller: true,
                volume: 70,
                battery,
                ..BarState::default()
            };
            bar.show(ui, Instant::now(), state, String::new);
            recording_badge::show(ui, "Recording 02:14");
            let place = (egui::Align2::CENTER_TOP, egui::vec2(0.0, 84.0));
            save_notice::panel(ui, "notice", place, "Screenshot saved");
            delay_overlay::show(ui, &["decode 1.4 ms".to_owned(), "60 fps".to_owned()]);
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
    pictures.take("sign-in", window, 2, |ui| {
        screens::show(
            ui,
            &mut sign_in,
            &waiting,
            None,
            &mut LibraryView::default(),
        );
    });
    let progress = [
        "Waking the console: 4 s".to_owned(),
        "Starting: 1 s".to_owned(),
    ];
    pictures.take("loading", window, 0, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            loading::show(ui, Some(&loading::connecting_to("Living room")), &progress)
        });
    });
}
