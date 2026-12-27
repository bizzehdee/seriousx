//! What goes between the client and its Android activity,
//! `com.bizzeh.seriousx.MainActivity` (#267): the controllers and their
//! rumble, the clipboard, links, the screen kept on, and the dialogs that
//! the client cannot draw itself. It is empty on other systems.
//! It knows no other crate of the project.

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(target_os = "android")]
mod activity;
#[cfg(target_os = "android")]
mod controllers;
#[cfg(target_os = "android")]
mod log;

#[cfg(target_os = "android")]
pub use activity::{
    Place, ask_text, close, copy_text, is_ready, keep_screen_on, kept_clear, open_file, open_link,
    place, rumble, show_error, take_text_with,
};
#[cfg(target_os = "android")]
pub use controllers::{AXES, Device, DeviceEvent, follow};
#[cfg(target_os = "android")]
pub use log::{is_verbose, write_log};
