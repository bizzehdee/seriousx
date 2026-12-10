//! Opus decode and audio output.

mod decoder;

pub use decoder::{AudioBlock, AudioDecodeError, AudioDecoder, CHANNELS, SAMPLE_RATE};
