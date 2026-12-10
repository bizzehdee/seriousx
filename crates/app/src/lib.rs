//! The SeriousX application: window, UI and wiring.

pub mod capture;
pub mod cli;
pub mod config;
pub mod console_prompt;
pub mod consoles;
pub mod controllers;
mod delay_overlay;
mod gamepad_link;
mod keyboard_mouse_window;
pub mod live_session;
pub mod logging;
mod platform_output;
pub mod play;
pub mod record;
mod screens;
pub mod session;
pub mod sign_in;
pub mod sign_out;
pub mod store;
pub mod stored_sign_in;
mod system_font;
mod ui_draw;
mod ui_painter;
mod user_dirs;
mod utc_time;
mod virtual_keys;
