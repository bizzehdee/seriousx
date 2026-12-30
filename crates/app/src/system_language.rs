//! The languages of the user's operating system, as language tags such as
//! `en-GB` (#243).

/// The user's languages, the one they like most first. Empty when the
/// system names none.
#[cfg(not(any(windows, target_os = "android")))]
pub(crate) fn tags() -> Vec<String> {
    from_env(|name| std::env::var_os(name))
        .into_iter()
        .collect()
}

/// The phone's languages, the one the user likes most first.
#[cfg(target_os = "android")]
pub(crate) fn tags() -> Vec<String> {
    seriousx_android_host::place().languages
}

/// The user's languages, the one they like most first. Empty when Windows
/// does not give them.
#[cfg(windows)]
pub(crate) fn tags() -> Vec<String> {
    use windows::System::UserProfile::GlobalizationPreferences;

    match GlobalizationPreferences::Languages() {
        Ok(tags) => tags.into_iter().map(|tag| tag.to_string()).collect(),
        Err(error) => {
            tracing::warn!(%error, "Windows gave no list of the user's languages");
            Vec::new()
        }
    }
}

/// The regions that the user's system is set to, as codes such as `GB`, the
/// likeliest first (#291). Empty when the system names none.
#[cfg(not(any(windows, target_os = "android")))]
pub(crate) fn regions() -> Vec<String> {
    regions_from_env(|name| std::env::var_os(name))
}

/// The regions of the phone's languages.
#[cfg(target_os = "android")]
pub(crate) fn regions() -> Vec<String> {
    tags().iter().filter_map(|tag| region_of(tag)).collect()
}

/// The country that the user chose in Windows, and then the regions of the
/// languages.
#[cfg(windows)]
pub(crate) fn regions() -> Vec<String> {
    use windows::System::UserProfile::GlobalizationPreferences;

    let home = GlobalizationPreferences::HomeGeographicRegion()
        .inspect_err(|error| tracing::warn!(%error, "Windows gave no country of the user"))
        .ok()
        .map(|region| region.to_string());
    let languages = tags();
    let of_languages = languages.iter().filter_map(|tag| region_of(tag));
    home.into_iter().chain(of_languages).collect()
}

/// The regions of the locale on Unix: that of the money first, as many use
/// a language of another country.
#[cfg_attr(any(windows, target_os = "android"), allow(dead_code))]
fn regions_from_env(get_env: impl Fn(&str) -> Option<std::ffi::OsString>) -> Vec<String> {
    ["LC_ALL", "LC_MONETARY", "LANG"]
        .into_iter()
        .filter_map(|name| region_of(&of_locale(get_env(name)?.to_str()?)?))
        .collect()
}

/// `en-GB` and `zh-Hant-TW` give `GB` and `TW`; `en` gives none.
fn region_of(tag: &str) -> Option<String> {
    let mut parts = tag.split('-').skip(1);
    parts
        .find(|part| part.len() == 2 && part.bytes().all(|b| b.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase)
}

/// The language of the user's locale on Unix: that of `LC_ALL`, else
/// `LC_MESSAGES`, else `LANG`.
pub(crate) fn from_env(get_env: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| get_env(name)?.into_string().ok())
        .find(|value| !value.is_empty())
        .and_then(|value| of_locale(&value))
}

/// `en_GB.UTF-8@euro` gives `en-GB`; `C` and `POSIX` give none.
fn of_locale(locale: &str) -> Option<String> {
    let base = locale.split(['.', '@']).next()?;
    let mut parts = base.split('_');
    let language = parts.next()?;
    let region = parts.next();
    let letters = |text: &str, len: std::ops::RangeInclusive<usize>| {
        len.contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphabetic())
    };
    if !letters(language, 2..=3) {
        return None;
    }
    Some(match region.filter(|region| letters(region, 2..=2)) {
        Some(region) => format!(
            "{}-{}",
            language.to_ascii_lowercase(),
            region.to_ascii_uppercase()
        ),
        None => language.to_ascii_lowercase(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_region_of_the_money_goes_before_that_of_the_language() {
        let regions = |set: &[(&str, &str)]| {
            regions_from_env(|name| {
                let (_, value) = set.iter().find(|(own, _)| *own == name)?;
                Some((*value).into())
            })
        };

        assert_eq!(
            regions(&[("LANG", "en_US.UTF-8"), ("LC_MONETARY", "en_GB.UTF-8")]),
            ["GB", "US"]
        );
        assert_eq!(regions(&[("LANG", "de_AT@euro"), ("LC_ALL", "")]), ["AT"]);
        assert_eq!(regions(&[("LANG", "C.UTF-8")]), [""; 0]);
        assert_eq!(regions(&[("LANG", "en")]), [""; 0]);
    }

    #[test]
    fn a_tag_gives_its_region() {
        assert_eq!(region_of("en-gb").as_deref(), Some("GB"));
        assert_eq!(region_of("zh-Hant-TW").as_deref(), Some("TW"));
        assert_eq!(region_of("es-419"), None);
        assert_eq!(region_of("en"), None);
    }
}
