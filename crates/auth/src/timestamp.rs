//! Parsing of the UTC timestamps in Xbox token responses.

use std::time::{Duration, SystemTime};

const SECONDS_PER_DAY: u64 = 86_400;

/// Parses `YYYY-MM-DDTHH:MM:SS`, an optional fraction, and `Z`.
///
/// The form is the only one the Xbox services are known to send. Every
/// other form gives `None`, so an unexpected format is reported instead of
/// being read as a wrong expiry time. The fraction is dropped.
pub(crate) fn parse_utc(text: &str) -> Option<SystemTime> {
    let bytes = text.as_bytes();
    let (date_time, rest) = bytes.split_at_checked(19)?;
    let fraction = rest.strip_suffix(b"Z")?;
    let fraction_is_valid = match fraction.split_first() {
        None => true,
        Some((b'.', digits)) => !digits.is_empty() && digits.iter().all(u8::is_ascii_digit),
        Some(_) => false,
    };
    let separators = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    if !fraction_is_valid
        || separators
            .iter()
            .any(|&(index, byte)| date_time[index] != byte)
    {
        return None;
    }

    let number = |range: std::ops::Range<usize>| {
        date_time[range].iter().try_fold(0u64, |value, byte| {
            byte.is_ascii_digit()
                .then(|| value * 10 + u64::from(byte - b'0'))
        })
    };
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);

    let valid = year >= 1970
        && (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day)
        && hour < 24
        && minute < 60
        && second < 60;
    if !valid {
        return None;
    }

    let seconds =
        days_since_epoch(year, month, day) * SECONDS_PER_DAY + hour * 3600 + minute * 60 + second;
    Some(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
}

fn is_leap_year(year: u64) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

fn days_in_month(year: u64, month: u64) -> u64 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days from 1970-01-01 to the given date, which must not be earlier.
fn days_since_epoch(year: u64, month: u64, day: u64) -> u64 {
    let leap_years_before = |year: u64| (year - 1) / 4 - (year - 1) / 100 + (year - 1) / 400;
    let whole_years = (year - 1970) * 365 + leap_years_before(year) - leap_years_before(1970);
    let whole_months: u64 = (1..month).map(|month| days_in_month(year, month)).sum();
    whole_years + whole_months + day - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_times() {
        // Expected values from GNU `date -u -d <time> +%s`.
        for (text, expected) in [
            ("1970-01-01T00:00:00Z", 0),
            ("2000-02-29T23:59:59Z", 951_868_799),
            ("2000-03-01T00:00:00Z", 951_868_800),
            ("2026-12-10T12:34:56.1234567Z", 1_796_906_096),
            ("2100-03-01T00:00:00Z", 4_107_542_400),
            ("9999-12-31T23:59:59Z", 253_402_300_799),
        ] {
            assert_eq!(
                parse_utc(text),
                Some(SystemTime::UNIX_EPOCH + Duration::from_secs(expected)),
                "{text}"
            );
        }
    }

    #[test]
    fn rejects_every_other_form() {
        for text in [
            "",
            "2100-02-29T00:00:00Z",
            "2026-13-01T00:00:00Z",
            "2026-12-10T24:00:00Z",
            "2026-12-10T12:34:56+01:00",
            "2026-12-10T12:34:56",
            "2026-12-10T12:34:56.Z",
            "2026-12-10T12:34:56,5Z",
            "2026-12-10 12:34:56Z",
            "1969-12-31T23:59:59Z",
            "2026-12-1\u{0660}T12:34:56Z",
            "+026-12-10T12:34:56Z",
        ] {
            assert_eq!(parse_utc(text), None, "{text:?}");
        }
    }
}
