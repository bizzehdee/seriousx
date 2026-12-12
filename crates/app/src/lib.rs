//! The SeriousX application: window, UI and wiring.

mod app_icon;
pub mod args;
pub mod capture;
pub mod cli;
pub mod config;
mod config_edit;
pub mod console_prompt;
pub mod consoles;
mod controller_outline;
pub mod controllers;
mod decode_thread;
mod delay_overlay;
mod gamepad_link;
pub mod input_delay;
mod key_bindings;
mod keyboard_mouse_window;
mod last_console;
pub mod live_session;
mod loading;
pub mod logging;
mod logo;
mod mode_notice;
mod overlay_log;
pub mod performance;
mod platform_output;
pub mod play;
mod reconnect;
pub mod record;
mod recording;
mod recording_badge;
mod screens;
pub mod session;
mod session_end;
mod session_progress;
mod settings_screen;
pub mod sign_in;
pub mod sign_out;
mod stall_watch;
mod startup_error;
pub mod store;
pub mod stored_sign_in;
mod stream_bar;
mod system_font;
mod title_hub;
pub mod title_info;
mod ui_draw;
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
