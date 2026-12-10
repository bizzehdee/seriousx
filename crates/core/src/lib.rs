//! Traits, the `VideoFrame` type and error types shared by every SeriousX crate.

mod channel;
mod decode_error;
mod encoded_frame;
mod frame_data;
mod gpu_texture;
mod ice_candidate;
mod nv12_planes;
mod render_error;
mod transport;
mod transport_error;
mod unsupported;
mod video_frame;

pub use channel::Channel;
pub use decode_error::DecodeError;
pub use encoded_frame::EncodedVideoFrame;
pub use frame_data::FrameData;
pub use gpu_texture::GpuTexture;
pub use ice_candidate::IceCandidate;
pub use nv12_planes::{Nv12Planes, Nv12SizeError};
pub use render_error::RenderError;
pub use transport::{Transport, TransportEvent};
pub use transport_error::TransportError;
pub use unsupported::Unsupported;
pub use video_frame::VideoFrame;
