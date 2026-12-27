//! Decoder backend: H.264 decode through Android's MediaCodec (#267). It is
//! empty on other systems, but for the tests of its picture layouts.

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(any(target_os = "android", test))]
mod layout;

#[cfg(target_os = "android")]
mod backend;
#[cfg(target_os = "android")]
mod decoder;
#[cfg(target_os = "android")]
mod memory;

#[cfg(target_os = "android")]
pub use backend::MediaCodecBackend;
#[cfg(target_os = "android")]
pub use decoder::MediaCodecDecoder;
