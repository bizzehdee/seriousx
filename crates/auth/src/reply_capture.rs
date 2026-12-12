//! The capture of the replies of the token chain, as material for test
//! fixtures.
//!
//! A reply holds tokens, and a refresh token gives access to the account
//! until it is revoked. So the capture is never handed a token: every string
//! value is replaced with a placeholder of the same shape, except those of
//! the fields that hold no secret.

use serde_json::{Value, json};

/// Receives the name of a reply and its redacted body.
pub(crate) type ReplyCapture = Box<dyn Fn(&'static str, &[u8]) + Send + Sync>;

/// The fields whose string values are kept. Any other string, in a field
/// the client knows or not, is replaced.
const KEPT_FIELDS: &[&str] = &[
    "verification_uri",
    "token_type",
    "scope",
    "error",
    "IssueInstant",
    "NotAfter",
    "tokenType",
    "name",
    "baseUri",
    "networkTestHostname",
];

/// The body with every string replaced, except those of [`KEPT_FIELDS`].
/// A body that is not JSON is replaced whole, by its length.
pub(crate) fn redact(body: &[u8]) -> Vec<u8> {
    let value = match serde_json::from_slice::<Value>(body) {
        Ok(mut value) => {
            redact_value(&mut value, false);
            value
        }
        Err(_) => json!({ "capture": "the body was not JSON", "bytes": body.len() }),
    };
    value.to_string().into_bytes()
}

/// Replaces the strings in `value`, unless `kept`. A field's own name
/// decides for the value under it, and an array's items take the decision
/// of the array.
fn redact_value(value: &mut Value, kept: bool) {
    match value {
        Value::String(text) if !kept => *text = placeholder(text),
        Value::Array(items) => {
            for item in items {
                redact_value(item, kept);
            }
        }
        Value::Object(fields) => {
            for (name, field) in fields {
                redact_value(field, KEPT_FIELDS.contains(&name.as_str()));
            }
        }
        _ => {}
    }
}

/// A string of the same length and shape: an ASCII letter becomes `x` or
/// `X` by its case, a digit becomes `0`, and ASCII punctuation and spaces
/// are kept, so a JWT keeps its dots and a user ID its digits. Any other
/// character becomes `x`, so that a name in another script does not show
/// through.
fn placeholder(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            'a'..='z' => 'x',
            'A'..='Z' => 'X',
            '0'..='9' => '0',
            other if other.is_ascii_punctuation() || other == ' ' => other,
            _ => 'x',
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn redacted(body: &Value) -> Value {
        serde_json::from_slice(&redact(body.to_string().as_bytes())).unwrap()
    }

    #[test]
    fn a_token_keeps_its_shape_and_loses_its_value() {
        let body = json!({ "access_token": "eyJhb.Gci0-Oi_J9=", "expires_in": 3600 });

        assert_eq!(
            redacted(&body),
            json!({ "access_token": "xxXxx.Xxx0-Xx_X0=", "expires_in": 3600 })
        );
    }

    #[test]
    fn the_kept_fields_keep_their_values() {
        let body = json!({
            "verification_uri": "https://login.example.test/device",
            "error": "authorization_pending",
            "NotAfter": "2026-12-10T12:34:56.0000000Z",
            "scope": ["one", "two"],
        });

        assert_eq!(redacted(&body), body);
    }

    #[test]
    fn nested_strings_are_replaced_unless_their_own_field_is_kept() {
        let body = json!({
            "DisplayClaims": { "xui": [{ "uhs": "1234", "gtg": "Name" }] },
            "offeringSettings": { "regions": [
                { "name": "RegionOne", "baseUri": "https://one.example.test", "isDefault": true }
            ] },
        });

        assert_eq!(
            redacted(&body),
            json!({
                "DisplayClaims": { "xui": [{ "uhs": "0000", "gtg": "Xxxx" }] },
                "offeringSettings": { "regions": [
                    { "name": "RegionOne", "baseUri": "https://one.example.test", "isDefault": true }
                ] },
            })
        );
    }

    #[test]
    fn a_character_outside_ascii_does_not_show_through() {
        assert_eq!(placeholder("Zoë 7·"), "Xxx 0x");
    }

    #[test]
    fn a_body_that_is_not_json_is_replaced_by_its_length() {
        assert_eq!(
            redact(b"<html>secret</html>"),
            br#"{"bytes":19,"capture":"the body was not JSON"}"#
        );
        assert_eq!(
            redact(b""),
            br#"{"bytes":0,"capture":"the body was not JSON"}"#
        );
    }
}
