//! The window's texts in the language it shows (#243,
//! [record](../../../docs/decisions/languages.md)): one function for each
//! key of `data/languages/en.json`, made by the build script. The log, the
//! terminal commands and their errors stay in English and do not use it.

use std::fmt::Display;

use crate::system_language;

include!(concat!(env!("OUT_DIR"), "/language_texts.rs"));

/// A language that the window can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Language(usize);

impl Language {
    pub(crate) const ENGLISH: Self = Self(0);

    /// Every language, English first.
    pub(crate) fn all() -> impl Iterator<Item = Self> {
        (0..TAGS.len()).map(Self)
    }

    /// Its tag, such as `pt-BR`.
    pub(crate) fn tag(self) -> &'static str {
        TAGS.get(self.0).copied().unwrap_or("marked")
    }

    /// Its own name for itself.
    pub(crate) fn name(self) -> &'static str {
        NAMES.get(self.0).copied().unwrap_or(NAMES[0])
    }

    /// The language with `tag`, in any case of its letters.
    pub(crate) fn of_tag(tag: &str) -> Option<Self> {
        Self::all().find(|language| language.tag().eq_ignore_ascii_case(tag))
    }

    /// The language for a user who likes those of `tags`, the best first:
    /// the first of them that there is a file for, with its region or else
    /// with any; English when there is none.
    fn best_of(tags: &[String]) -> Self {
        let primary = |tag: &str| tag.split('-').next().map(str::to_ascii_lowercase);
        tags.iter()
            .find_map(|tag| {
                Self::of_tag(tag).or_else(|| {
                    Self::all().find(|language| primary(language.tag()) == primary(tag))
                })
            })
            .unwrap_or(Self::ENGLISH)
    }

    /// The language to show for the setting `chosen`; that of the system
    /// for none.
    pub(crate) fn wanted(chosen: Option<Self>) -> Self {
        chosen.unwrap_or_else(|| Self::best_of(&system_language::tags()))
    }

    /// Whether `count` takes the form for one: also none, in French and in
    /// Brazilian Portuguese.
    fn is_one(self, count: u64) -> bool {
        count == 1 || (count == 0 && matches!(self.tag(), "fr" | "pt-BR"))
    }
}

/// The language that the whole program shows. Texts are made on more than
/// one thread, so each reads it here; a test has its own instead.
#[cfg(not(test))]
mod shown {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::Language;

    static SHOWN: AtomicUsize = AtomicUsize::new(Language::ENGLISH.0);

    /// Shows the window's texts in `language` from now on.
    pub(crate) fn show_in(language: Language) {
        SHOWN.store(language.0, Ordering::Relaxed);
    }

    pub(crate) fn language() -> Language {
        Language(SHOWN.load(Ordering::Relaxed))
    }
}

/// The language that a test's thread shows, so that tests side by side do
/// not change each other's texts.
#[cfg(test)]
mod shown {
    use std::cell::Cell;

    use super::Language;

    thread_local! {
        static SHOWN: Cell<Language> = const { Cell::new(Language::ENGLISH) };
    }

    pub(crate) fn show_in(language: Language) {
        SHOWN.set(language);
    }

    pub(crate) fn language() -> Language {
        SHOWN.get()
    }
}

pub(crate) use shown::{language, show_in};

/// The text at `slot` in the language shown, or in English when that
/// language lacks it.
fn text(slot: usize) -> &'static str {
    #[cfg(test)]
    if language() == marked::MARKED {
        return marked::text(slot);
    }
    TEXTS
        .get(language().0)
        .and_then(|texts| texts[slot])
        .or(TEXTS[0][slot])
        .unwrap_or_default()
}

fn is_one(count: u64) -> bool {
    language().is_one(count)
}

/// `text` with each of its places, a name in braces, as `values` say.
fn fill(text: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        filled.push_str(before);
        // The build script has checked the places.
        let Some((place, after)) = after.split_once('}') else {
            break;
        };
        if let Some((_, value)) = values.iter().find(|(name, _)| *name == place) {
            filled.push_str(&value.to_string());
        }
        rest = after;
    }
    filled.push_str(rest);
    filled
}

/// `value` with one decimal, with the language's decimal point.
pub(crate) fn tenths(value: f64) -> String {
    format!("{value:.1}").replace('.', number_decimal_point())
}

/// `line`, if it is one of the window's texts in any language, in the
/// language shown now: for a line kept from before the language changed.
/// A line with values in it stays as it was.
pub(crate) fn again(line: &'static str) -> &'static str {
    TEXTS
        .iter()
        .find_map(|texts| texts.iter().position(|text| *text == Some(line)))
        .map_or(line, text)
}

/// A made-up language for tests, in which each text is marked and about 40%
/// longer than in English.
#[cfg(test)]
pub(crate) mod marked {
    use std::sync::OnceLock;

    use super::{Language, TEXTS};

    pub(crate) const MARKED: Language = Language(usize::MAX);

    pub(super) fn text(slot: usize) -> &'static str {
        static MARKED_TEXTS: OnceLock<Vec<&'static str>> = OnceLock::new();
        MARKED_TEXTS.get_or_init(|| {
            TEXTS[0]
                .iter()
                .map(|text| &*mark(text.unwrap_or_default()).leak())
                .collect()
        })[slot]
    }

    /// `text` in quotation marks, with words that make it longer.
    fn mark(text: &str) -> String {
        let more = (text.chars().count() * 2).div_ceil(5).saturating_sub(2);
        let words: String = (0..more)
            .map(|at| if at % 7 == 0 { ' ' } else { 'x' })
            .collect();
        format!("«{text}{words}»")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_first_and_lacks_nothing() {
        assert_eq!(Language::ENGLISH.tag(), "en");
        assert_eq!(Language::ENGLISH.name(), "English");
        assert!(TEXTS[0].iter().all(Option::is_some));
        assert_eq!(button_cancel(), "Cancel");
    }

    #[test]
    fn the_places_of_a_text_are_filled_once() {
        assert_eq!(
            loading_reconnecting("{tries}", 2, 3),
            "Reconnecting to {tries}, try 2 of 3"
        );
    }

    #[test]
    fn a_number_chooses_its_form() {
        assert_eq!(sign_in_code_minutes(1), "The code works for 1 more minute.");
        assert_eq!(
            sign_in_code_minutes(7),
            "The code works for 7 more minutes."
        );
    }

    #[test]
    fn none_takes_the_form_for_one_where_the_language_says_so() {
        for (tag, line) in [
            ("en", "The code works for 0 more minutes."),
            ("es", "El código sirve durante 0 minutos más."),
            ("fr", "Le code est valable encore 0 minute."),
            ("pt-BR", "O código vale por mais 0 minuto."),
        ] {
            show_in(Language::of_tag(tag).unwrap());
            assert_eq!(sign_in_code_minutes(0), line);
        }
    }

    #[test]
    fn a_decimal_number_has_the_languages_point() {
        assert_eq!(tenths(1.25), "1.2");
        show_in(Language::of_tag("fr").unwrap());
        assert_eq!(tenths(1.25), "1,2");
    }

    #[test]
    fn a_marked_text_is_longer() {
        show_in(marked::MARKED);
        let text = settings_receive_buffer();
        assert!(text.starts_with("«Receive buffer "), "{text}");
        assert!(text.chars().count() >= 19, "{text}");
    }

    #[test]
    fn the_systems_language_is_matched_with_its_region_and_then_without() {
        for (tags, wanted) in [
            (vec!["en-GB"], "en"),
            (vec!["de-DE"], "en"),
            (vec!["de-DE", "fr-CA", "en-US"], "fr"),
            (vec!["fr-FR"], "fr"),
            (vec!["es-MX"], "es"),
            (vec!["pt-br"], "pt-BR"),
            (vec!["pt-PT"], "pt-BR"),
            (vec!["C"], "en"),
            (vec![], "en"),
        ] {
            let tags: Vec<String> = tags.into_iter().map(str::to_owned).collect();
            assert_eq!(Language::best_of(&tags).tag(), wanted, "{tags:?}");
        }
        assert_eq!(Language::wanted(Some(Language::ENGLISH)), Language::ENGLISH);
    }

    #[test]
    fn a_kept_line_follows_the_language() {
        let line = end_connection_lost();
        assert_eq!(again(line), line);
        assert_eq!(again("No text of the window."), "No text of the window.");
        show_in(marked::MARKED);
        assert_eq!(again(line), end_connection_lost());
        assert_ne!(again(line), line);
    }

    /// The texts that a language lacks show in English; they are listed
    /// here, with `--nocapture`, and fail nothing.
    #[test]
    fn a_text_that_a_language_lacks_shows_in_english() {
        for language in Language::all() {
            show_in(language);
            for (slot, own) in TEXTS[language.0].iter().enumerate() {
                assert_eq!(text(slot), own.or(TEXTS[0][slot]).unwrap());
                if own.is_none() {
                    println!("{} lacks {:?}", language.tag(), TEXTS[0][slot]);
                }
            }
        }
    }
}
