//! The SeriousX application: window, UI and wiring.

mod app_icon;
pub mod args;
mod battery;
mod button_reader;
pub mod capture;
pub mod cli;
mod combo_watch;
pub mod config;
mod config_edit;
mod connection_watch;
mod console_command;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the command line uses it from #212's unit 5")
)]
mod console_library;
mod console_power;
pub mod console_prompt;
pub mod consoles;
mod controller_hold;
mod controller_outline;
pub mod controllers;
mod decode_thread;
mod delay_overlay;
mod folder_chooser;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the command line uses it from #212's unit 5")
)]
mod game_art;
mod gamepad_link;
mod h264_units;
pub mod input_delay;
mod key_bindings;
mod keyboard_mouse_window;
mod last_console;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the command line uses it from #212's unit 5")
)]
mod library_store;
pub mod live_session;
mod loading;
pub mod logging;
mod logo;
mod mode_notice;
mod overlay_log;
pub mod performance;
mod platform_output;
pub mod play;
mod profile;
mod reconnect;
pub mod record;
mod recording;
mod recording_badge;
mod relay;
mod replay;
mod save_notice;
mod screens;
mod screenshot;
pub mod session;
mod session_end;
mod session_progress;
mod session_settings;
mod setting_effect;
mod settings_screen;
pub mod sign_in;
pub mod sign_out;
mod sound_level;
mod stall_watch;
mod startup_error;
pub mod store;
pub mod stored_sign_in;
mod stream_bar;
mod system_font;
mod title_hub;
pub mod title_info;
mod transport_stream;
mod ui_draw;
mod ui_pad;
mod ui_painter;
// The build script's icon resource, compiled here for its tests.
#[cfg(test)]
#[path = "../build/icon_resource.rs"]
mod icon_resource;
mod user_dirs;
mod utc_time;
mod virtual_keys;
mod window_mode;
mod window_title;
