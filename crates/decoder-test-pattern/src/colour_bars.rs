use seriousx_core::Nv12Planes;

/// The width and height of the pattern in pixels.
pub const SIZE: (u32, u32) = (1280, 720);

/// How far the bars move to the right from one picture to the next, in
/// pixels. The number is even, so that the chroma moves with the luma.
const STEP: u32 = 8;

/// Y, Cb and Cr of each bar: white, yellow, cyan, green, magenta, red, blue
/// and black at full strength, as BT.709 values in limited range. A test of
/// a renderer can compare what it shows with these colours.
const BARS: [(u8, u8, u8); 8] = [
    (235, 128, 128),
    (219, 16, 138),
    (188, 154, 16),
    (173, 42, 26),
    (78, 214, 230),
    (63, 102, 240),
    (32, 240, 118),
    (16, 128, 128),
];

/// The number of pictures after which the pattern is where it began.
#[cfg(test)]
pub(crate) const PERIOD: u64 = (SIZE.0 / STEP) as u64;

/// Picture number `index` of the pattern.
pub(crate) fn picture(index: u64) -> Nv12Planes {
    let (width, height) = SIZE;
    let shift = u32::try_from(index % u64::from(width / STEP)).unwrap_or(0) * STEP;
    let bar_at = |x: u32| {
        let bar_width = width / BARS.len() as u32;
        BARS[((x + width - shift) % width / bar_width) as usize]
    };

    let luma_row: Vec<u8> = (0..width).map(|x| bar_at(x).0).collect();
    let chroma_row: Vec<u8> = (0..width)
        .step_by(2)
        .flat_map(|x| {
            let (_, cb, cr) = bar_at(x);
            [cb, cr]
        })
        .collect();

    let y = luma_row.repeat(height as usize);
    let uv = chroma_row.repeat(height.div_ceil(2) as usize);
    Nv12Planes::new(SIZE, y, uv).expect("the rows of the pattern fill a picture of its size")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_picture_begins_with_the_white_bar_and_ends_with_the_black_one() {
        let first = picture(0);

        assert_eq!(first.size(), SIZE);
        assert_eq!(first.y()[0], 235);
        assert_eq!(&first.uv()[..2], &[128, 128]);
        assert_eq!(first.y()[SIZE.0 as usize - 1], 16);
    }

    #[test]
    fn every_row_of_a_picture_is_the_same() {
        let first = picture(0);
        let width = SIZE.0 as usize;

        let (top, rest) = first.y().split_at(width);
        assert!(rest.chunks(width).all(|row| row == top));
        let (top, rest) = first.uv().split_at(width);
        assert!(rest.chunks(width).all(|row| row == top));
    }

    #[test]
    fn the_chroma_of_a_bar_lies_under_its_luma() {
        let first = picture(0);
        let red_starts_at = 5 * (SIZE.0 as usize / BARS.len());

        assert_eq!(first.y()[red_starts_at], 63);
        assert_eq!(&first.uv()[red_starts_at..red_starts_at + 2], &[102, 240]);
    }

    #[test]
    fn the_bars_move_to_the_right() {
        let second = picture(1);

        assert_eq!(second.y()[0], 16, "black comes in from the left");
        assert_eq!(second.y()[STEP as usize - 1], 16);
        assert_eq!(
            second.y()[STEP as usize],
            235,
            "white has moved by one step"
        );
        assert_ne!(picture(0), second);
    }

    #[test]
    fn the_pattern_returns_to_its_start_after_one_turn() {
        assert_eq!(picture(PERIOD), picture(0));
        assert_ne!(picture(PERIOD - 1), picture(0));
    }
}
