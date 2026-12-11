//! Decoder backend for FFmpeg's H.264 decoder, which the client loads at
//! run time from an FFmpeg the user has installed (T128, T129). The client
//! is built and shipped without FFmpeg, and offers this decoder only where
//! FFmpeg is found.

#![deny(unsafe_op_in_unsafe_fn)]

mod backend;
mod convert;
mod decoder;
mod library;

pub use backend::{FfmpegBackend, installed};
pub use decoder::FfmpegDecoder;
