//! Backend selection, fallback and keyframe recovery.

mod candidates;
mod graphics;
mod selection;

pub use graphics::{GraphicsError, create_graphics, create_instance};
pub use selection::{PassedOver, SelectionError, select_decoder, select_renderer};
