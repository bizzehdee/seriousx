/// Why a backend cannot work on this machine. The selection writes the
/// reason to the log and tries the next backend.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{reason}")]
pub struct Unsupported {
    pub reason: String,
}

impl Unsupported {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_is_the_reason() {
        let unsupported = Unsupported::new("the GPU has no H.264 decode");

        assert_eq!(unsupported.to_string(), "the GPU has no H.264 decode");
    }
}
