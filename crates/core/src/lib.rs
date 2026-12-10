//! Traits, the `VideoFrame` type and error types shared by every SeriousX crate.

mod channel;
mod encoded_frame;
mod ice_candidate;
mod transport;
mod transport_error;

pub use channel::Channel;
pub use encoded_frame::EncodedVideoFrame;
pub use ice_candidate::IceCandidate;
pub use transport::{Transport, TransportEvent};
pub use transport_error::TransportError;
