//! Sizes as the window writes them.

use crate::text;

/// `bytes` as the console's own menus write a size.
pub(crate) fn size_text(bytes: u64) -> String {
    let tenths = (bytes + 50_000_000) / 100_000_000;
    if tenths < 10 {
        return text::game_size_mb(bytes.div_ceil(1_000_000));
    }
    let point = if text::language().tag() == "en" {
        '.'
    } else {
        ','
    };
    text::game_size_gb(format!("{}{point}{}", tenths / 10, tenths % 10))
}

/// The space `bytes` of a drive: whole gigabytes, rounded down, from ten on.
pub(crate) fn free_text(bytes: u64) -> String {
    match bytes / 1_000_000_000 {
        0..10 => size_text(bytes),
        whole => text::game_size_gb(whole),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_told_in_the_unit_that_fits() {
        for (bytes, shown) in [
            (1_000, "1 MB"),
            (540_200_000, "541 MB"),
            (2_497_540_096, "2.5 GB"),
            (120_000_000_000, "120.0 GB"),
        ] {
            assert_eq!(size_text(bytes), shown);
        }
    }

    #[test]
    fn a_space_has_no_decimals_unless_it_is_small() {
        for (bytes, shown) in [
            (0, "0 MB"),
            (9_940_000_000, "9.9 GB"),
            (212_999_999_999, "212 GB"),
            (2_000_000_000_000, "2000 GB"),
        ] {
            assert_eq!(free_text(bytes), shown);
        }
    }
}
