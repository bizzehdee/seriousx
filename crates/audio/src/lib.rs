//! Opus decode and audio output.

mod decoder;
mod output;
mod playout;

pub use decoder::{AudioBlock, AudioDecodeError, AudioDecoder, CHANNELS, SAMPLE_RATE};
pub use output::{AudioOutput, AudioOutputError};
pub use playout::{CatchUp, Playout, PlayoutStats};
