//! Decoder backend: H.264 decode through Windows' Media Foundation (#283),
//! on the GPU of any maker, or on the processor where the GPU cannot. It is
//! empty on other systems, but for the tests of how a picture is cut out.

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(any(windows, test))]
mod picture;

#[cfg(windows)]
mod backend;
#[cfg(windows)]
mod decoder;
#[cfg(windows)]
mod gpu;
#[cfg(windows)]
mod platform;

#[cfg(windows)]
pub use backend::{MediaFoundationBackend, installed};
#[cfg(windows)]
pub use decoder::MediaFoundationDecoder;
