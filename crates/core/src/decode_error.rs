/// Why a decoder did not take a frame.
///
/// The texts come from the decoder backend.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    /// The decoder lost its reference pictures. It works again from the
    /// next keyframe.
    #[error("the decoder needs a new keyframe: {0}")]
    KeyframeRequired(String),
    /// The decoder cannot go on, with or without a keyframe.
    #[error("the decoder failed: {0}")]
    Failed(String),
}

impl DecodeError {
    /// True when the same decoder works again once a keyframe arrives.
    pub fn keyframe_required(&self) -> bool {
        matches!(self, DecodeError::KeyframeRequired(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_keyframe_kind_asks_for_a_keyframe() {
        assert!(DecodeError::KeyframeRequired("a frame was lost".into()).keyframe_required());
        assert!(!DecodeError::Failed("the device was lost".into()).keyframe_required());
    }

    #[test]
    fn the_text_names_the_reason() {
        assert_eq!(
            DecodeError::KeyframeRequired("a frame was lost".into()).to_string(),
            "the decoder needs a new keyframe: a frame was lost"
        );
        assert_eq!(
            DecodeError::Failed("the device was lost".into()).to_string(),
            "the decoder failed: the device was lost"
        );
    }
}
