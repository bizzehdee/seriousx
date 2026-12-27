//! Traits, the `VideoFrame` type and error types shared by every SeriousX crate.

mod channel;
mod decode_error;
mod decoder_backend;
mod encoded_audio;
mod encoded_frame;
mod frame_data;
mod gpu_texture;
mod graphics_context;
#[cfg(any(test, feature = "test-support"))]
mod graphics_without_gpu;
mod ice_candidate;
mod nv12_planes;
mod present_mode;
mod render_error;
mod renderer;
mod renderer_backend;
mod scaling_filter;
mod snapshot;
mod spread;
mod transport;
mod transport_error;
mod unsupported;
mod video_decoder;
mod video_frame;
mod view_mode;
mod window_surface;

pub use channel::Channel;
pub use decode_error::DecodeError;
pub use decoder_backend::DecoderBackend;
pub use encoded_audio::EncodedAudioPacket;
pub use encoded_frame::EncodedVideoFrame;
pub use frame_data::FrameData;
pub use gpu_texture::GpuTexture;
pub use graphics_context::GraphicsContext;
#[cfg(any(test, feature = "test-support"))]
pub use graphics_without_gpu::graphics_without_gpu;
pub use ice_candidate::IceCandidate;
pub use nv12_planes::{Nv12Planes, Nv12SizeError};
pub use present_mode::PresentMode;
pub use render_error::RenderError;
pub use renderer::{
    GPU_TIMER_FEATURES, GpuDone, NoPainter, OverPainter, PaintTarget, PresentSteps, Renderer,
    RendererMeasures, SLOW_PRESENT_STEP,
};
pub use renderer_backend::RendererBackend;
pub use scaling_filter::ScalingFilter;
pub use snapshot::Snapshot;
pub use spread::{Spread, SpreadFigures};
pub use transport::{ConnectionFigures, Transport, TransportEvent};
pub use transport_error::TransportError;
pub use unsupported::Unsupported;
pub use video_decoder::VideoDecoder;
pub use video_frame::VideoFrame;
pub use view_mode::ViewMode;
pub use window_surface::{HeldSurface, WindowSurface};
