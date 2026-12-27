//! The window's texts as Rust code, made from the language files in
//! `data/languages` (#243): one function for each key of the English file,
//! which takes the text's places as arguments, and one table with every
//! language's texts. A key or a place that the code gets wrong does not
//! compile, and a key that nothing uses is dead code to the compiler.
//!
//! The build script includes this file, and the app compiles it for its
//! tests.

use std::{collections::BTreeMap, fmt::Write};

use serde::Deserialize;

/// The language that every text exists in.
pub(crate) const ENGLISH: &str = "en";
/// The key of a language's own name for itself, which is no text of the
/// window's own.
const NAME: &str = "language.name";
/// The place that chooses between the two forms of a [`Text::Counted`].
const COUNT: &str = "count";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub(crate) enum Text {
    Plain(String),
    /// A text about a number: for one, and for any other.
    Counted(Forms),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Forms {
    one: String,
    other: String,
}

impl Text {
    fn forms(&self) -> Vec<&str> {
        match self {
            Self::Plain(text) => vec![text],
            Self::Counted(forms) => vec![&forms.one, &forms.other],
        }
    }
}

/// One language file.
#[derive(Debug, Clone)]
pub(crate) struct Language {
    /// The file's name without its extension, such as `pt-BR`.
    pub(crate) tag: String,
    pub(crate) texts: BTreeMap<String, Text>,
}

impl Language {
    pub(crate) fn read(tag: &str, json: &str) -> Result<Self, String> {
        let texts = serde_json::from_str(json).map_err(|error| format!("{tag}.json: {error}"))?;
        Ok(Self {
            tag: tag.to_owned(),
            texts,
        })
    }
}

/// The names in braces in `text`, in order, each once.
pub(crate) fn places(text: &str) -> Vec<&str> {
    let mut places = Vec::new();
    let mut rest = text;
    while let Some((_, after)) = rest.split_once('{') {
        let Some((place, after)) = after.split_once('}') else {
            break;
        };
        if !places.contains(&place) {
            places.push(place);
        }
        rest = after;
    }
    places
}

fn sorted(mut places: Vec<&str>) -> Vec<&str> {
    places.sort_unstable();
    places
}

/// Why `language` does not fit `english`: a key that English lacks, another
/// kind of text, other places, or no name.
fn check(language: &Language, english: &Language) -> Result<(), String> {
    let tag = &language.tag;
    if !matches!(language.texts.get(NAME), Some(Text::Plain(_))) {
        return Err(format!("{tag}.json has no \"{NAME}\""));
    }
    for (key, text) in &language.texts {
        let Some(wanted) = english.texts.get(key) else {
            return Err(format!("{tag}.json: English has no \"{key}\""));
        };
        let (forms, wanted) = (text.forms(), wanted.forms());
        if forms.len() != wanted.len() {
            return Err(format!("{tag}.json: \"{key}\" needs the forms of English"));
        }
        for form in forms {
            if sorted(places(form)) != sorted(places(wanted[0])) {
                return Err(format!("{tag}.json: \"{key}\" needs the places of English"));
            }
        }
    }
    Ok(())
}

/// An Android app has no use for a few of the texts.
const UNUSED: &str = "#[cfg_attr(target_os = \"android\", allow(dead_code))]\n";

/// The code for `languages`, or why their files are not right.
pub(crate) fn code(mut languages: Vec<Language>) -> Result<String, String> {
    // English first, as the language that others fall back to, then by tag.
    languages.sort_by_key(|language| (language.tag != ENGLISH, language.tag.clone()));
    let english = languages
        .first()
        .filter(|language| language.tag == ENGLISH)
        .cloned()
        .ok_or("there is no en.json")?;
    for language in &languages {
        check(language, &english)?;
    }
    let mut out = String::new();
    let mut write = |line: String| {
        // Writing to a string does not fail.
        let _ = writeln!(out, "{line}");
    };
    let mut slots = Vec::new();
    for (key, text) in &english.texts {
        if key == NAME {
            continue;
        }
        write(function(key, text, slots.len()));
        slots.extend((0..text.forms().len()).map(|form| (key, form)));
    }
    let count = languages.len();
    let tags: Vec<&str> = languages.iter().map(|one| one.tag.as_str()).collect();
    write(format!("static TAGS: [&str; {count}] = {tags:?};"));
    let names: Vec<&str> = languages
        .iter()
        .map(|language| language.texts[NAME].forms()[0])
        .collect();
    write(format!("static NAMES: [&str; {count}] = {names:?};"));
    write(format!(
        "static TEXTS: [[Option<&str>; {}]; {count}] = [",
        slots.len()
    ));
    for language in &languages {
        let texts: Vec<Option<&str>> = slots
            .iter()
            .map(|(key, form)| Some(language.texts.get(*key)?.forms()[*form]))
            .collect();
        write(format!("{texts:?},"));
    }
    write("];".to_owned());
    Ok(out)
}

/// The function that gives the text of `key`, whose first form is at `slot`
/// of a language's texts.
fn function(key: &str, text: &Text, slot: usize) -> String {
    let name = key.replace('.', "_");
    let first = text.forms()[0];
    let places = places(first);
    let help = format!("/// {first:?}\n");
    if places.is_empty() {
        return format!("{help}{UNUSED}pub(crate) fn {name}() -> &'static str {{ text({slot}) }}");
    }
    let (arguments, slot) = match text {
        Text::Plain(_) => (
            places
                .iter()
                .map(|place| format!("{place}: impl std::fmt::Display"))
                .collect::<Vec<_>>(),
            slot.to_string(),
        ),
        Text::Counted(_) => (
            places
                .iter()
                .map(|place| match *place {
                    COUNT => format!("{COUNT}: u64"),
                    place => format!("{place}: impl std::fmt::Display"),
                })
                .collect(),
            format!("if is_one({COUNT}) {{ {slot} }} else {{ {} }}", slot + 1),
        ),
    };
    let values: Vec<String> = places
        .iter()
        .map(|place| format!("({place:?}, &{place} as &dyn std::fmt::Display)"))
        .collect();
    format!(
        "{help}{UNUSED}pub(crate) fn {name}({}) -> String {{ fill(text({slot}), &[{}]) }}",
        arguments.join(", "),
        values.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN: &str = r#"{"language.name": "English", "a.b": "Hello {who}",
        "a.c": {"one": "{count} thing", "other": "{count} things"}, "a.d": "Bye"}"#;

    fn made(other: &str) -> Result<String, String> {
        code(vec![
            Language::read("xx", other)?,
            Language::read(ENGLISH, EN)?,
        ])
    }

    #[test]
    fn each_key_is_a_function_with_its_places() {
        let code = made(r#"{"language.name": "X", "a.b": "{who}, hi"}"#).unwrap();

        for wanted in [
            "fn a_b(who: impl std::fmt::Display) -> String",
            "fn a_c(count: u64) -> String { fill(text(if is_one(count) { 1 } else { 2 })",
            "fn a_d() -> &'static str { text(3) }",
            r#"static TAGS: [&str; 2] = ["en", "xx"];"#,
            r#"static NAMES: [&str; 2] = ["English", "X"];"#,
            r#"[Some("{who}, hi"), None, None, None],"#,
        ] {
            assert!(code.contains(wanted), "{wanted}\n{code}");
        }
        assert!(!code.contains("language_name"));
    }

    #[test]
    fn a_file_that_does_not_fit_english_is_refused() {
        for (other, why) in [
            (r#"{"a.d": "x"}"#, "has no \"language.name\""),
            (r#"{"language.name": "X", "a.x": "x"}"#, "English has no"),
            (r#"{"language.name": "X", "a.b": "x"}"#, "needs the places"),
            (
                r#"{"language.name": "X", "a.b": "{you}"}"#,
                "needs the places",
            ),
            (r#"{"language.name": "X", "a.c": "x"}"#, "needs the forms"),
            (r#"{"language.name": "X", "a.c": {"one": "x"}}"#, "xx.json"),
            ("{", "xx.json"),
        ] {
            let error = made(other).unwrap_err();
            assert!(error.contains(why), "{other}: {error}");
        }
        assert!(code(vec![Language::read("xx", "{}").unwrap()]).is_err());
    }
}
