//! Cutting the shown part of a picture out of a decoder's NV12 buffer.

use seriousx_core::Nv12Planes;

/// The part of a decoded picture that is shown, in pixels. H.264 codes whole
/// blocks of 16 by 16, so 1080 rows come as 1088.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Area {
    pub(crate) left: usize,
    pub(crate) top: usize,
    pub(crate) size: (u32, u32),
}

impl Area {
    /// From the bytes of Windows' `MFVideoArea`: two offsets, each of a
    /// 16-bit fraction and a 16-bit whole number, then the width and the
    /// height in 32 bits.
    pub(crate) fn of_video_area(bytes: &[u8; 16]) -> Option<Self> {
        let whole = |at: usize| usize::try_from(i16::from_le_bytes([bytes[at], bytes[at + 1]]));
        let side = |at: usize| {
            let value = [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]];
            u32::try_from(i32::from_le_bytes(value))
                .ok()
                .filter(|side| *side > 0)
        };
        Some(Self {
            left: whole(2).ok()?,
            top: whole(6).ok()?,
            size: (side(8)?, side(12)?),
        })
    }
}

/// The picture in `area` of `buffer`, which has `rows` rows of luma, each
/// `stride` bytes after the one before, and then the rows of chroma. None when
/// the area does not lie in the buffer.
pub(crate) fn cut(buffer: &[u8], stride: usize, rows: usize, area: Area) -> Option<Nv12Planes> {
    let (width, height) = (area.size.0 as usize, area.size.1 as usize);
    // A chroma pair belongs to two pixels in each direction.
    let (left, top) = (area.left & !1, area.top & !1);
    let pairs = width.div_ceil(2);
    if left.checked_add(pairs * 2)? > stride || top.checked_add(height)? > rows {
        return None;
    }
    let plane = |first: usize, count: usize, length: usize| {
        let mut plane = Vec::with_capacity(count.checked_mul(length)?);
        for row in first..first + count {
            let start = row.checked_mul(stride)?.checked_add(left)?;
            plane.extend_from_slice(buffer.get(start..start.checked_add(length)?)?);
        }
        Some(plane)
    };
    let luma = plane(top, height, width)?;
    let chroma = plane(rows + top / 2, height.div_ceil(2), pairs * 2)?;
    Nv12Planes::new(area.size, luma, chroma).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Six rows of luma and three of chroma, in rows of eight bytes. Each
    /// byte tells its own place.
    fn buffer() -> Vec<u8> {
        (0..72).collect()
    }

    fn area(left: usize, top: usize, size: (u32, u32)) -> Area {
        Area { left, top, size }
    }

    #[test]
    fn the_rows_are_cut_out_without_their_padding() {
        let planes = cut(&buffer(), 8, 6, area(0, 0, (4, 2))).unwrap();

        assert_eq!(planes.y(), [0, 1, 2, 3, 8, 9, 10, 11]);
        assert_eq!(planes.uv(), [48, 49, 50, 51]);
    }

    #[test]
    fn an_area_inside_the_picture_takes_the_chroma_beside_it() {
        let planes = cut(&buffer(), 8, 6, area(2, 2, (2, 2))).unwrap();

        assert_eq!(planes.y(), [18, 19, 26, 27]);
        assert_eq!(planes.uv(), [58, 59]);
    }

    #[test]
    fn an_area_outside_the_buffer_is_refused() {
        assert_eq!(cut(&buffer(), 8, 6, area(0, 0, (10, 2))), None);
        assert_eq!(cut(&buffer(), 8, 6, area(0, 0, (4, 8))), None);
        assert_eq!(cut(&buffer(), 8, 6, area(6, 0, (4, 2))), None);
        assert_eq!(cut(&buffer()[..50], 8, 6, area(0, 0, (4, 2))), None);
    }

    #[test]
    fn a_video_area_gives_its_whole_numbers() {
        let bytes = [0, 0, 2, 0, 0, 0, 4, 0, 0x80, 7, 0, 0, 0x38, 4, 0, 0];

        assert_eq!(Area::of_video_area(&bytes), Some(area(2, 4, (1920, 1080))));
    }

    #[test]
    fn a_video_area_with_no_size_or_a_negative_place_is_refused() {
        assert_eq!(Area::of_video_area(&[0; 16]), None);
        let left_of_it = [0, 0, 0xFF, 0xFF, 0, 0, 0, 0, 16, 0, 0, 0, 16, 0, 0, 0];
        assert_eq!(Area::of_video_area(&left_of_it), None);
    }
}
