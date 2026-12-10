//! Decoder backend: H.264 decode through Vulkan Video, built on `gpu-video`.

// This crate needs no unsafe code of its own. `gpu-video` holds the unsafe
// calls into Vulkan.
#![forbid(unsafe_code)]

mod backend;
mod decode_error;
mod decoder;
mod video_device;

pub use backend::GpuVideoBackend;
pub use decoder::GpuVideoDecoder;
pub use video_device::request_video_device;
