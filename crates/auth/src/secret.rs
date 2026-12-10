//! A credential value that cannot be printed.

use std::fmt;

use serde::{Deserialize, Deserializer, de};

/// A token or other credential.
///
/// The type has no `Display` and no `Serialize` implementation, and its
/// `Debug` output never contains the value. A token therefore cannot reach a
/// log line, an error message or a serialised fixture by accident. Code that
/// must send the value calls [`Secret::expose`], so every use is visible in
/// review.
#[derive(Clone)]
pub struct Secret(String);

/// A credential value was empty.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("the credential value is empty")]
pub struct EmptySecret;

impl Secret {
    /// Wraps a credential value. An empty value is rejected.
    pub fn new(value: String) -> Result<Self, EmptySecret> {
        if value.is_empty() {
            Err(EmptySecret)
        } else {
            Ok(Self(value))
        }
    }

    /// Returns the credential value, for the code that sends or stores it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret([REDACTED])")
    }
}

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Secret::new(value).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALUE: &str = "fake-token-value-for-tests";

    #[derive(Debug)]
    #[allow(dead_code, reason = "the field is read only through the derived Debug")]
    struct Holder {
        token: Secret,
    }

    #[test]
    fn debug_output_never_contains_the_value() {
        let secret = Secret::new(VALUE.to_owned()).unwrap();
        let holder = Holder {
            token: secret.clone(),
        };

        for output in [
            format!("{secret:?}"),
            format!("{secret:#?}"),
            format!("{holder:?}"),
            format!("{holder:#?}"),
        ] {
            assert!(!output.contains(VALUE), "value leaked into: {output}");
            assert!(output.contains("[REDACTED]"));
        }
    }

    #[test]
    fn deserialises_from_a_json_string() {
        let secret: Secret = serde_json::from_str(&format!("\"{VALUE}\"")).unwrap();

        assert_eq!(secret.expose(), VALUE);
    }

    #[test]
    fn rejects_an_empty_value() {
        assert_eq!(Secret::new(String::new()).unwrap_err(), EmptySecret);

        let error = serde_json::from_str::<Secret>("\"\"").unwrap_err();
        assert!(error.to_string().contains("the credential value is empty"));
    }

    #[test]
    fn rejects_a_json_value_that_is_not_a_string() {
        assert!(serde_json::from_str::<Secret>("12345").is_err());
    }
}
