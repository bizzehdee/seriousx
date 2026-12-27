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
