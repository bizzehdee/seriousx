/// Why a renderer did not present a frame.
///
/// The text comes from the renderer backend.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    /// The frame is in GPU memory and this renderer takes frames in system
    /// memory only.
    #[error("the renderer does not take a frame in GPU memory")]
    GpuFrameNotAccepted,
    #[error("the renderer failed: {0}")]
    Failed(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_names_the_reason() {
        assert_eq!(
            RenderError::GpuFrameNotAccepted.to_string(),
            "the renderer does not take a frame in GPU memory"
        );
        assert_eq!(
            RenderError::Failed("the surface was lost".into()).to_string(),
            "the renderer failed: the surface was lost"
        );
    }
}
