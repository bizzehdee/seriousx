/// One ICE candidate, as the client and the streaming server exchange it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IceCandidate {
    /// The candidate attribute, for example `candidate:1 1 udp ...`.
    pub candidate: String,
    /// The identifier of the media section the candidate belongs to.
    pub sdp_mid: Option<String>,
    /// The index of the media section the candidate belongs to.
    pub sdp_m_line_index: Option<u32>,
    /// The ICE user name fragment of the side that found the candidate.
    pub username_fragment: Option<String>,
}
