//! Opus decode and audio output.

mod decoder;
mod dry_watch;
mod output;
mod playout;
mod reserve;
mod sound_measure;

pub use decoder::{AudioBlock, AudioDecodeError, AudioDecoder, CHANNELS, SAMPLE_RATE};
pub use output::{AudioOutput, AudioOutputError};
pub use playout::{CatchUp, Playout, PlayoutStats};
pub use sound_measure::{LevelFigures, SoundFigures};
