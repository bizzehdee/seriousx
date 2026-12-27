//! Where the planes of a decoded picture are in the decoder's buffer. Phones
//! differ in this, so the decoder is asked, and each layout becomes NV12.

use seriousx_core::Nv12Planes;

/// `COLOR_FormatYUV420Planar`: Y, Cb and Cr each on their own.
const PLANAR: i32 = 19;

/// One plane, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Plane {
    /// Of its first sample.
    offset: usize,
    /// From one sample to the next.
    step: usize,
    /// From one row to the next.
    row: usize,
}

/// The layout of a picture with 8 bits a sample, and the colour at half the
/// size in both directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Layout {
    y: Plane,
    cb: Plane,
    cr: Plane,
}

impl Layout {
    /// Reads `image-data` of the output format: Android's `MediaImage2`, of
    /// 32-bit numbers. None when it is not a layout that is taken.
    pub(crate) fn of_image_data(data: &[u8]) -> Option<Self> {
        let number = |index: usize| {
            let bytes = data.get(index * 4..index * 4 + 4)?;
            Some(u32::from_ne_bytes(bytes.try_into().ok()?))
        };
        // The kind, where 1 is YUV; the planes; the width and height; the
        // bits of a sample, and the bits that it takes.
        if (number(0)?, number(1)?, number(4)?, number(5)?) != (1, 3, 8, 8) {
            return None;
        }
        let plane = |index: usize, halved: u32| {
            let at = 6 + index * 5;
            // A picture stored bottom up has a row below zero.
            let size = |index: usize| i32::try_from(number(index)?).ok()?.try_into().ok();
            ((number(at + 3)?, number(at + 4)?) == (halved, halved)).then_some(())?;
            Some(Plane {
                offset: size(at)?,
                step: size(at + 1)?,
                row: size(at + 2)?,
            })
        };
        Some(Self {
            y: plane(0, 1)?,
            cb: plane(1, 2)?,
            cr: plane(2, 2)?,
        })
    }

    /// The layout by the output format's `color-format`, `stride` and
    /// `slice-height`, of a decoder that gives no `image-data`.
    pub(crate) fn of_format(colour: i32, stride: usize, rows: usize) -> Self {
        let y = Plane {
            offset: 0,
            step: 1,
            row: stride,
        };
        let after = stride * rows;
        if colour == PLANAR {
            let row = stride.div_ceil(2);
            let plane = |offset| Plane {
                offset,
                step: 1,
                row,
            };
            return Self {
                y,
                cb: plane(after),
                cr: plane(after + row * rows.div_ceil(2)),
            };
        }
        // Semi-planar, which nearly every phone gives.
        let plane = |offset| Plane {
            offset,
            step: 2,
            row: stride,
        };
        Self {
            y,
            cb: plane(after),
            cr: plane(after + 1),
        }
    }

    /// The picture of `size` that starts at `from` pixels into the buffer,
    /// as NV12. None when the buffer is too short for it.
    pub(crate) fn picture(
        &self,
        buffer: &[u8],
        from: (usize, usize),
        size: (u32, u32),
    ) -> Option<Nv12Planes> {
        let (width, height) = (size.0 as usize, size.1 as usize);
        let (pairs, chroma_rows) = (width.div_ceil(2), height.div_ceil(2));
        let row_of = |plane: Plane, row: usize, column: usize, samples: usize| {
            let start = plane.offset + row * plane.row + column * plane.step;
            let last = samples.checked_sub(1)? * plane.step;
            buffer.get(start..=start + last)
        };
        let mut y = Vec::with_capacity(width * height);
        for row in 0..height {
            let samples = row_of(self.y, row + from.1, from.0, width)?;
            if self.y.step == 1 {
                y.extend_from_slice(samples);
            } else {
                y.extend(samples.iter().step_by(self.y.step));
            }
        }
        let in_pairs = self.cb.step == 2 && self.cr == self.cb.next_byte();
        let mut uv = Vec::with_capacity(pairs * 2 * chroma_rows);
        for row in 0..chroma_rows {
            let (row, column) = (row + from.1 / 2, from.0 / 2);
            if in_pairs {
                let bytes = Plane { step: 1, ..self.cb };
                uv.extend_from_slice(row_of(bytes, row, column * 2, pairs * 2)?);
                continue;
            }
            let cb = row_of(self.cb, row, column, pairs)?;
            let cr = row_of(self.cr, row, column, pairs)?;
            let samples = cb.iter().step_by(self.cb.step.max(1));
            for (cb, cr) in samples.zip(cr.iter().step_by(self.cr.step.max(1))) {
                uv.extend([*cb, *cr]);
            }
        }
        Nv12Planes::new(size, y, uv).ok()
    }
}

impl Plane {
    /// The same plane, one byte on.
    fn next_byte(self) -> Self {
        Self {
            offset: self.offset + 1,
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `image-data` of a 4 by 2 picture with rows of 8 bytes.
    fn image_data(planes: [[u32; 5]; 3]) -> Vec<u8> {
        let head = [1, 3, 4, 2, 8, 8];
        let numbers = head.into_iter().chain(planes.into_iter().flatten());
        numbers.flat_map(u32::to_ne_bytes).collect()
    }

    const Y: [u32; 5] = [0, 1, 8, 1, 1];

    /// A buffer whose luma is 1 to 8, with 99 where there is no picture.
    fn buffer(chroma: &[u8]) -> Vec<u8> {
        let mut bytes = vec![1, 2, 3, 4, 99, 99, 99, 99, 5, 6, 7, 8, 99, 99, 99, 99];
        bytes.extend_from_slice(chroma);
        bytes
    }

    fn picture(layout: Layout, chroma: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
        let picture = layout.picture(&buffer(chroma), (0, 0), (4, 2))?;
        Some((picture.y().to_vec(), picture.uv().to_vec()))
    }

    #[test]
    fn every_order_of_the_colours_becomes_nv12() {
        let wanted = Some(((1..=8).collect(), vec![10, 20, 11, 21]));
        for (planes, chroma) in [
            ([Y, [16, 2, 8, 2, 2], [17, 2, 8, 2, 2]], [10, 20, 11, 21]),
            ([Y, [17, 2, 8, 2, 2], [16, 2, 8, 2, 2]], [20, 10, 21, 11]),
            ([Y, [16, 1, 2, 2, 2], [18, 1, 2, 2, 2]], [10, 11, 20, 21]),
        ] {
            let layout = Layout::of_image_data(&image_data(planes)).unwrap();
            assert_eq!(picture(layout, &chroma), wanted, "{planes:?}");
        }
        assert_eq!(
            picture(Layout::of_format(21, 8, 2), &[10, 20, 11, 21]),
            wanted
        );
        assert_eq!(
            picture(Layout::of_format(PLANAR, 8, 2), &[10, 11, 9, 9, 20, 21]),
            wanted
        );
    }

    #[test]
    fn a_picture_inside_the_buffer_is_cut_out() {
        let layout = Layout::of_format(21, 8, 2);
        let cut = layout.picture(&buffer(&[10, 20, 11, 21]), (2, 0), (2, 2));
        let cut = cut.unwrap();
        assert_eq!((cut.y(), cut.uv()), (&[3, 4, 7, 8][..], &[11, 21][..]));
    }

    #[test]
    fn what_is_not_taken_or_too_short_gives_no_picture() {
        let chroma = [Y, [16, 2, 8, 2, 2], [17, 2, 8, 2, 2]];
        let good = image_data(chroma);
        for (index, value) in [(0, 2), (1, 4), (5, 16), (9, 2), (14, 1), (8, u32::MAX)] {
            let mut data = good.clone();
            data[index * 4..index * 4 + 4].copy_from_slice(&u32::to_ne_bytes(value));
            assert_eq!(Layout::of_image_data(&data), None, "{index}");
        }
        assert_eq!(Layout::of_image_data(&good[..40]), None);
        let layout = Layout::of_image_data(&good).unwrap();
        assert_eq!(picture(layout, &[10, 20, 11]), None);
    }
}
