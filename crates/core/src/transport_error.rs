use crate::Channel;

/// Why a transport operation failed.
///
/// The texts come from the transport backend. They can hold a line of SDP
/// or a network address, and never a token.
#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    #[error("the transport could not write the offer: {0}")]
    Offer(String),
    #[error("the transport did not accept the answer: {0}")]
    Answer(String),
    #[error("the transport did not accept a candidate: {0}")]
    Candidate(String),
    #[error("the {0} channel is not open")]
    ChannelNotOpen(Channel),
    #[error("the network socket failed")]
    Socket(#[source] std::io::Error),
    #[error("the connection failed: {0}")]
    Connection(String),
}
