//! The OAuth client ID that the sign-in requests send.

use serde::{Deserialize, Deserializer, de};

const MAX_LENGTH: usize = 64;

/// A validated OAuth client ID.
///
/// The value comes from the user's configuration file, so it is checked
/// once here and trusted afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientId(String);

/// A client ID value was rejected.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error(
    "the client ID must be 1 to {} characters, each a letter, a digit or a hyphen",
    MAX_LENGTH
)]
pub struct InvalidClientId;

impl ClientId {
    /// Validates a client ID value.
    pub fn new(value: &str) -> Result<Self, InvalidClientId> {
        let valid = (1..=MAX_LENGTH).contains(&value.len())
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        if valid {
            Ok(Self(value.to_owned()))
        } else {
            Err(InvalidClientId)
        }
    }

    /// Returns the client ID value.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for ClientId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        ClientId::new(&value).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_guid_and_hexadecimal_shapes() {
        for value in ["00000000-0000-0000-0000-000000000000", "0000000000000000"] {
            assert_eq!(ClientId::new(value).unwrap().as_str(), value);
        }
    }

    #[test]
    fn rejects_values_outside_the_rule() {
        let too_long = "a".repeat(MAX_LENGTH + 1);
        for value in ["", too_long.as_str(), "abc def", "abc\"def", "abcd\u{e9}f"] {
            assert_eq!(ClientId::new(value), Err(InvalidClientId), "{value:?}");
        }
    }

    #[test]
    fn deserialises_through_the_same_rule() {
        let accepted: ClientId = serde_json::from_str("\"0000-test\"").unwrap();
        assert_eq!(accepted.as_str(), "0000-test");

        assert!(serde_json::from_str::<ClientId>("\"has space\"").is_err());
    }
}
