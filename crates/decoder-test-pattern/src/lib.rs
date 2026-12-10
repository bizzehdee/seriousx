//! Decoder backend that ignores its input and returns moving colour bars
//! in system memory. It shows that a renderer handles such frames, and it
//! lets the window be tested without a console.

// This backend needs no unsafe code, although a backend crate may hold some.
#![forbid(unsafe_code)]

mod backend;
mod colour_bars;
mod decoder;

pub use backend::TestPatternBackend;
pub use colour_bars::SIZE;
pub use decoder::TestPatternDecoder;
