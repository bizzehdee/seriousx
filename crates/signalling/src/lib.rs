//! Console list, session start, and SDP and ICE exchange with the xHome streaming service.

mod client;
mod console;
mod device_info;
mod error;
mod text;

pub use client::SignallingClient;
pub use console::{Console, ConsoleList};
pub use error::SignallingError;
