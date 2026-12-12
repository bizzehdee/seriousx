//! A decoded picture's planes, as FFmpeg gives them, to NV12 in system
//! memory.

use seriousx_core::{Nv12Planes, Nv12SizeError};

/// One plane: its bytes, from its first row, and the bytes from one row to
/// the next, which can be more than the row's width.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Plane<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) stride: usize,
}

/// The layouts of a decoded picture that the decoder takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layout {
    /// Three planes, Y, Cb and Cr, the chroma at half the size each way:
    /// `yuv420p`, and `yuvj420p`, the same with full-range values.
    Planar,
    /// Y, then Cb and Cr interleaved: `nv12`.
    Nv12,
}

impl Layout {
    /// The layout of FFmpeg's pixel format named `name`; none for any other.
    pub(crate) fn of(name: &str) -> Option<Self> {
        match name {
            "yuv420p" | "yuvj420p" => Some(Self::Planar),
            "nv12" => Some(Self::Nv12),
            _ => None,
        }
    }
}

/// Why planes could not be converted.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ConvertError {
    /// The picture's size is not one of NV12.
    #[error(transparent)]
    Size(Nv12SizeError),
    /// A plane is shorter than its rows need.
    #[error("a plane of the picture is shorter than its rows")]
    Short,
}

/// Rows of `width` bytes from `plane`, `rows` of them, one after the other.
fn rows(
    plane: Plane<'_>,
    width: usize,
    rows: usize,
    out: &mut Vec<u8>,
) -> Result<(), ConvertError> {
    for row in 0..rows {
        let line = row_of(plane, row, width).ok_or(ConvertError::Short)?;
        out.extend_from_slice(line);
    }
    Ok(())
}

/// Row `row` of `plane`, `width` bytes.
fn row_of(plane: Plane<'_>, row: usize, width: usize) -> Option<&[u8]> {
    let start = row.checked_mul(plane.stride)?;
    plane.bytes.get(start..start.checked_add(width)?)
}

/// The picture of `size` in `layout`, from its planes (two for NV12, three
/// for planar), as NV12.
pub(crate) fn to_nv12(
    size: (u32, u32),
    layout: Layout,
    planes: &[Plane<'_>],
) -> Result<Nv12Planes, ConvertError> {
    let (luma_length, chroma_length) =
        Nv12Planes::plane_lengths(size).map_err(ConvertError::Size)?;
    let (width, height) = (size.0 as usize, size.1 as usize);
    let (chroma_width, chroma_height) = (width.div_ceil(2), height.div_ceil(2));

    let mut y = Vec::with_capacity(luma_length);
    rows(
        *planes.first().ok_or(ConvertError::Short)?,
        width,
        height,
        &mut y,
    )?;

    let uv = match layout {
        Layout::Nv12 => {
            let plane = *planes.get(1).ok_or(ConvertError::Short)?;
            let mut uv = Vec::with_capacity(chroma_length);
            rows(plane, chroma_width * 2, chroma_height, &mut uv)?;
            uv
        }
        Layout::Planar => interleave(
            *planes.get(1).ok_or(ConvertError::Short)?,
            *planes.get(2).ok_or(ConvertError::Short)?,
            (chroma_width, chroma_height),
        )?,
    };
    Nv12Planes::new(size, y, uv).map_err(ConvertError::Size)
}

/// The Cb and Cr planes, `width` by `height` each, as NV12's one plane of
/// pairs. It writes into a buffer of its full size, two bytes a step, which
/// the compiler can vectorise: pushing a byte at a time took 1.87 ms a
/// frame at 1440p, this 0.06 ms (T155).
fn interleave(
    cb: Plane<'_>,
    cr: Plane<'_>,
    (width, height): (usize, usize),
) -> Result<Vec<u8>, ConvertError> {
    let mut uv = vec![0; width * 2 * height];
    if width == 0 {
        return Ok(uv);
    }
    for (row, out) in uv.chunks_exact_mut(width * 2).enumerate() {
        let (cb_line, cr_line) = (
            row_of(cb, row, width).ok_or(ConvertError::Short)?,
            row_of(cr, row, width).ok_or(ConvertError::Short)?,
        );
        for ((pair, b), r) in out
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(cb_line)
            .zip(cr_line)
        {
            pair[0] = *b;
            pair[1] = *r;
        }
    }
    Ok(uv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pixel_formats_taken_are_named() {
        assert_eq!(Layout::of("yuv420p"), Some(Layout::Planar));
        assert_eq!(Layout::of("yuvj420p"), Some(Layout::Planar));
        assert_eq!(Layout::of("nv12"), Some(Layout::Nv12));
        assert_eq!(Layout::of("yuv444p"), None);
        assert_eq!(Layout::of("yuv420p10le"), None);
    }

    #[test]
    fn planar_chroma_is_interleaved_and_the_padding_dropped() {
        // 4 by 2, rows padded to 8 bytes; chroma 2 by 1, padded to 4.
        let y = [1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8, 0, 0, 0, 0];
        let cb = [10, 11, 0, 0];
        let cr = [20, 21, 0, 0];
        let planes = [
            Plane {
                bytes: &y,
                stride: 8,
            },
            Plane {
                bytes: &cb,
                stride: 4,
            },
            Plane {
                bytes: &cr,
                stride: 4,
            },
        ];

        let nv12 = to_nv12((4, 2), Layout::Planar, &planes).unwrap();

        assert_eq!(nv12.y(), [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(nv12.uv(), [10, 20, 11, 21]);
    }

    #[test]
    fn an_odd_size_rounds_the_chroma_up() {
        // 3 by 3: chroma 2 by 2.
        let y = [1, 2, 3, 4, 5, 6, 7, 8, 9];
        let cb = [10, 11, 12, 13];
        let cr = [20, 21, 22, 23];
        let planes = [
            Plane {
                bytes: &y,
                stride: 3,
            },
            Plane {
                bytes: &cb,
                stride: 2,
            },
            Plane {
                bytes: &cr,
                stride: 2,
            },
        ];

        let nv12 = to_nv12((3, 3), Layout::Planar, &planes).unwrap();

        assert_eq!(nv12.uv(), [10, 20, 11, 21, 12, 22, 13, 23]);
    }

    #[test]
    fn nv12_rows_are_copied_without_their_padding() {
        let y = [1, 2, 0, 3, 4, 0];
        let uv = [9, 8, 0, 0];
        let planes = [
            Plane {
                bytes: &y,
                stride: 3,
            },
            Plane {
                bytes: &uv,
                stride: 4,
            },
        ];

        let nv12 = to_nv12((2, 2), Layout::Nv12, &planes).unwrap();

        assert_eq!(nv12.y(), [1, 2, 3, 4]);
        assert_eq!(nv12.uv(), [9, 8]);
    }

    /// The interleave of T155 gives the bytes of the plain loop it
    /// replaced, at 1440p with padded rows.
    #[test]
    fn the_interleave_matches_a_byte_at_a_time_at_1440p() {
        let (width, height, stride) = (1280, 720, 1312);
        let cb_bytes: Vec<u8> = (0..stride * height).map(|i| (i % 251) as u8).collect();
        let cr_bytes: Vec<u8> = (0..stride * height).map(|i| (i % 241) as u8).collect();
        let cb = Plane {
            bytes: &cb_bytes,
            stride,
        };
        let cr = Plane {
            bytes: &cr_bytes,
            stride,
        };

        let mut expected = Vec::new();
        for row in 0..height {
            let line = row * stride..row * stride + width;
            for (b, r) in cb_bytes[line.clone()].iter().zip(&cr_bytes[line]) {
                expected.extend([*b, *r]);
            }
        }
        assert_eq!(interleave(cb, cr, (width, height)).unwrap(), expected);
    }

    #[test]
    fn a_short_plane_is_refused() {
        let y = [1, 2, 3];
        let planes = [
            Plane {
                bytes: &y,
                stride: 2,
            },
            Plane {
                bytes: &[],
                stride: 2,
            },
        ];

        assert_eq!(
            to_nv12((2, 2), Layout::Nv12, &planes).err(),
            Some(ConvertError::Short)
        );
    }
}
