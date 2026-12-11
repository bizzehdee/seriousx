//! Display of a point in time as UTC.

use std::time::SystemTime;

const SECONDS_PER_DAY: u64 = 86_400;
const MAX_YEAR: u64 = 9999;
/// The text shown in place of a time that cannot be represented.
pub const OUT_OF_RANGE: &str = "a time that cannot be shown";

/// Formats a time as `YYYY-MM-DD HH:MM:SS UTC`.
///
/// A time before 1970 or after the year 9999 gives a fixed text: such a
/// value can only come from a wrong response, and it must not stop the
/// command that prints it.
pub fn format_utc(time: SystemTime) -> String {
    parts(time).map_or_else(
        || OUT_OF_RANGE.to_owned(),
        |[year, month, day, hour, minute, second]| {
            format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
        },
    )
}

/// Formats a time as `YYYYMMDD-HHMMSS` in UTC, for a file name; none for
/// a time before 1970 or after the year 9999.
pub fn stamp_utc(time: SystemTime) -> Option<String> {
    parts(time).map(|[year, month, day, hour, minute, second]| {
        format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
    })
}

/// Formats a time as `YYYY-MM-DDTHH:MM:SS.ffffffZ` in UTC, with microseconds,
/// for a log line; none for a time before 1970 or after the year 9999.
pub fn log_stamp_utc(time: SystemTime) -> Option<String> {
    let micros = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()?
        .subsec_micros();
    parts(time).map(|[year, month, day, hour, minute, second]| {
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{micros:06}Z")
    })
}

/// The year, month, day, hour, minute and second of a time in UTC.
fn parts(time: SystemTime) -> Option<[u64; 6]> {
    let seconds = time.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs();
    let (year, month, day) = civil_from_days(seconds / SECONDS_PER_DAY);
    if year > MAX_YEAR {
        return None;
    }
    let second_of_day = seconds % SECONDS_PER_DAY;
    Some([
        year,
        month,
        day,
        second_of_day / 3600,
        second_of_day % 3600 / 60,
        second_of_day % 60,
    ])
}

/// Converts days since 1970-01-01 to a year, month and day.
///
/// The algorithm is "civil_from_days" from Howard Hinnant's paper
/// "chrono-Compatible Low-Level Date Algorithms", for dates from 1970 on.
/// It counts from 0000-03-01 so that a leap day is the last day of a year.
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    const DAYS_FROM_0000_03_01_TO_1970: u64 = 719_468;
    const DAYS_PER_ERA: u64 = 146_097;

    let shifted = days + DAYS_FROM_0000_03_01_TO_1970;
    let era = shifted / DAYS_PER_ERA;
    let day_of_era = shifted % DAYS_PER_ERA;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);

    (year, month, day)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn formats_known_times() {
        // Unix times from GNU `date -u -d <time> +%s`.
        for (seconds, expected) in [
            (0, "1970-01-01 00:00:00 UTC"),
            (951_868_799, "2000-02-29 23:59:59 UTC"),
            (951_868_800, "2000-03-01 00:00:00 UTC"),
            (1_796_906_096, "2026-12-10 12:34:56 UTC"),
            (4_107_542_400, "2100-03-01 00:00:00 UTC"),
            (253_402_300_799, "9999-12-31 23:59:59 UTC"),
        ] {
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);

            assert_eq!(format_utc(time), expected);
        }
    }

    #[test]
    fn a_time_outside_the_range_gives_the_fixed_text() {
        let before_1970 = SystemTime::UNIX_EPOCH - Duration::from_secs(1);
        let after_9999 = SystemTime::UNIX_EPOCH + Duration::from_secs(253_402_300_800);

        assert_eq!(format_utc(before_1970), OUT_OF_RANGE);
        assert_eq!(format_utc(after_9999), OUT_OF_RANGE);
    }

    #[test]
    fn a_log_stamp_gives_the_time_with_microseconds() {
        let time = SystemTime::UNIX_EPOCH + Duration::new(1_796_906_096, 264_619_999);

        assert_eq!(
            log_stamp_utc(time).as_deref(),
            Some("2026-12-10T12:34:56.264619Z")
        );
        assert_eq!(
            log_stamp_utc(SystemTime::UNIX_EPOCH - Duration::from_secs(1)),
            None
        );
    }

    #[test]
    fn a_stamp_gives_the_date_and_time_without_separators() {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_906_096);

        assert_eq!(stamp_utc(time).as_deref(), Some("20261210-123456"));
        assert_eq!(
            stamp_utc(SystemTime::UNIX_EPOCH - Duration::from_secs(1)),
            None
        );
    }
}
