//! Backend selection, fallback and keyframe recovery.

mod candidates;
mod data_rate;
mod delay_meter;
mod graphics;
mod recovery;
mod selection;

pub use candidates::{
    decoder_names, decodes_on_processor, is_software_renderer, renderer_choices, renderer_names,
};
pub use data_rate::{DataRate, bitrate_line, resolution_line};
pub use delay_meter::{DelayMeter, DelaySummary, StageDelay};
pub use graphics::{GraphicsError, create_graphics, create_instance};
pub use recovery::{Decoded, RecoveringDecoder, RecoveryError};
pub use selection::{PassedOver, SelectionError, select_decoder, select_renderer};
