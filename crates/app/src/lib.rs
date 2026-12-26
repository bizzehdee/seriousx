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
mod console_library;
mod console_power;
pub mod console_prompt;
mod console_view;
pub mod consoles;
mod controller_hold;
mod controller_list;
mod controller_outline;
pub mod controllers;
mod decode_thread;
mod delay_overlay;
mod folder_chooser;
mod game_art;
mod gamepad_link;
mod h264_units;
pub mod input_delay;
#[cfg(test)]
mod interface_pictures;
mod key_bindings;
mod key_names;
mod keyboard_mouse_window;
mod last_console;
mod library;
mod library_store;
mod library_view;
pub mod live_session;
mod loading;
pub mod logging;
mod logo;
mod main_frame;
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
mod store_catalog;
pub mod stored_sign_in;
mod stream_bar;
mod system_font;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        unused_imports,
        reason = "the language setting chooses the language"
    )
)]
mod text;
mod theme;
mod title_hub;
pub mod title_info;
mod transport_stream;
mod ui_draw;
mod ui_pad;
mod ui_painter;
// The build script's own modules, compiled here for their tests.
#[cfg(test)]
#[path = "../build/icon_resource.rs"]
mod icon_resource;
#[cfg(test)]
#[path = "../build/language_texts.rs"]
mod language_texts;
mod user_dirs;
mod utc_time;
mod virtual_keys;
mod window_mode;
mod window_title;
