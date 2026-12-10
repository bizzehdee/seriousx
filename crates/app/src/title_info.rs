//! The console's `/streaming/properties/titleinfo` message: which title
//! runs, by its ID and its application ID
//! ([record](../../../docs/decisions/m3-console-messages.md)).

use serde::Deserialize;

const TARGET: &str = "/streaming/properties/titleinfo";

/// A message larger than this is not read.
const MAX_MESSAGE_BYTES: usize = 64 * 1024;

/// A title as the console names it. It tells what the user plays, so it
/// is never logged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleInfo {
    /// The title ID, as the eight hexadecimal digits the console sends.
    pub id: String,
    /// The package family name: the application ID up to its `!`, when the
    /// console gives one.
    pub package: Option<String>,
}

impl TitleInfo {
    /// The title ID as a number, as Xbox Live's title service takes it.
    pub fn number(&self) -> u32 {
        // `parse` accepted only eight hexadecimal digits.
        u32::from_str_radix(&self.id, 16).unwrap_or_default()
    }
}

#[derive(Deserialize)]
struct Outer {
    target: Option<String>,
    content: Option<String>,
}

#[derive(Deserialize)]
struct Content {
    titleid: String,
    titleaumid: Option<String>,
}

/// The title of a message on the message channel, when it is a
/// `titleinfo` message with a valid title ID.
pub fn parse(data: &[u8]) -> Option<TitleInfo> {
    if data.len() > MAX_MESSAGE_BYTES {
        return None;
    }
    let outer: Outer = serde_json::from_slice(data).ok()?;
    if outer.target.as_deref() != Some(TARGET) {
        return None;
    }
    let content: Content = serde_json::from_str(&outer.content?).ok()?;
    let id = content.titleid;
    if id.len() != 8 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let package = content
        .titleaumid
        .as_deref()
        .and_then(|aumid| aumid.split('!').next())
        .filter(|package| is_package_name(package))
        .map(str::to_owned);
    Some(TitleInfo {
        id: id.to_ascii_uppercase(),
        package,
    })
}

/// A package family name: `<name>_<publisher ID>`, of letters, digits,
/// dots, dashes and underscores.
fn is_package_name(text: &str) -> bool {
    (1..=256).contains(&text.len())
        && text.contains('_')
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A message of the shape the console sends, with made-up values.
    fn message(content: serde_json::Value) -> Vec<u8> {
        json!({
            "content": content.to_string(),
            "cv": "AAAA.1.2",
            "id": "{00000000-0000-0000-0000-000000000000}",
            "target": TARGET,
            "type": "Message"
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn a_title_message_gives_the_id_and_the_package_name() {
        let data = message(json!({
            "focused": true,
            "state": 1,
            "titleaumid": "Contoso.Game_8wekyb3d8bbwe!App",
            "titleid": "66591171"
        }));

        let title = parse(&data).unwrap();

        assert_eq!(title.id, "66591171");
        assert_eq!(title.number(), 1_717_113_201);
        assert_eq!(title.package.as_deref(), Some("Contoso.Game_8wekyb3d8bbwe"));
    }

    #[test]
    fn an_empty_application_id_gives_no_package_name() {
        let data = message(json!({ "titleaumid": "", "titleid": "abcdef01" }));

        let title = parse(&data).unwrap();

        assert_eq!(title.id, "ABCDEF01");
        assert_eq!(title.package, None);
    }

    #[test]
    fn other_messages_and_bad_ids_give_nothing() {
        let other = json!({ "target": "/streaming/touchcontrols/showlayoutv2", "content": "{}" });

        assert_eq!(parse(other.to_string().as_bytes()), None);
        assert_eq!(parse(b"not json"), None);
        assert_eq!(parse(&message(json!({ "titleid": "1234" }))), None);
        assert_eq!(parse(&message(json!({ "titleid": "../../x0" }))), None);
    }

    #[test]
    fn a_package_name_with_other_characters_is_not_kept() {
        let data = message(json!({ "titleaumid": "a/b_c!App", "titleid": "00000001" }));

        assert_eq!(parse(&data).unwrap().package, None);
    }
}
