//! Renderer backend: presents video frames through `wgpu`.

// This backend needs no unsafe code, although a backend crate may hold some.
#![forbid(unsafe_code)]

mod backend;
mod fit;
mod frame_measure;
mod gpu_timer;
mod nis;
mod nv12_painter;
mod present_mode_choice;
mod renderer;
mod snapshot;
#[cfg(test)]
mod test_gpu;

pub use backend::{SoftwareRendererBackend, WgpuRendererBackend};
pub use fit::{Viewport, fit};
pub use nv12_painter::Nv12Painter;
pub use renderer::WgpuRenderer;
