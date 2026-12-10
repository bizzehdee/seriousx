//! The path of a session on the streaming service.

const MAX_PATH_BYTES: usize = 256;

/// The path that the service gave a session, checked.
///
/// The requests of a session go to this path and carry the streaming
/// token. The check keeps a response from naming anything that is not a
/// plain path: each segment holds only letters, digits, `-` and `_`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SessionPath(String);

impl SessionPath {
    /// Checks a `sessionPath` value, which has no leading `/`.
    pub(crate) fn new(value: &str) -> Option<Self> {
        let plain_segment = |segment: &str| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        };
        (value.len() <= MAX_PATH_BYTES && value.split('/').all(plain_segment))
            .then(|| Self(format!("/{value}")))
    }

    /// The path of the session, with its leading `/`.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_path_is_accepted_and_gets_a_leading_slash() {
        let path =
            SessionPath::new("v5/sessions/home/00000000-0000-0000-0000-000000000000").unwrap();

        assert_eq!(
            path.as_str(),
            "/v5/sessions/home/00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn a_path_that_could_leave_the_session_is_rejected() {
        for value in [
            "",
            "/v5/sessions/home/abc",
            "v5/sessions/home/abc/",
            "v5//sessions",
            "v5/../admin",
            "v5/sessions/home/abc?x=1",
            "v5/sessions/home/abc#x",
            "v5/sessions/home/%2e%2e",
            "//other.example.test/v5",
            "https://other.example.test/v5",
            "user@other.example.test",
            "v5\\sessions",
            "v5/sessions/home/a b",
            "v5/sessions/home/caf\u{e9}",
        ] {
            assert_eq!(SessionPath::new(value), None, "{value:?}");
        }
    }

    #[test]
    fn a_path_over_the_length_limit_is_rejected() {
        let at_limit = format!("v5/{}", "a".repeat(MAX_PATH_BYTES - 3));
        let over_limit = format!("v5/{}", "a".repeat(MAX_PATH_BYTES - 2));

        assert!(SessionPath::new(&at_limit).is_some());
        assert_eq!(SessionPath::new(&over_limit), None);
    }
}
