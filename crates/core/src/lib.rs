//! Traits, the `VideoFrame` type and error types shared by every SeriousX crate.

mod channel;
mod encoded_frame;
mod frame_data;
mod gpu_texture;
mod ice_candidate;
mod nv12_planes;
mod transport;
mod transport_error;
mod video_frame;

pub use channel::Channel;
pub use encoded_frame::EncodedVideoFrame;
pub use frame_data::FrameData;
pub use gpu_texture::GpuTexture;
pub use ice_candidate::IceCandidate;
pub use nv12_planes::{Nv12Planes, Nv12SizeError};
pub use transport::{Transport, TransportEvent};
pub use transport_error::TransportError;
pub use video_frame::VideoFrame;
