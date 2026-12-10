/// A picture in NV12 form in system memory.
///
/// The luma plane has one byte for each pixel. The chroma plane has one Cb
/// and one Cr byte for each block of two by two pixels, row by row. Neither
/// plane has padding at the end of a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nv12Planes {
    size: (u32, u32),
    y: Vec<u8>,
    uv: Vec<u8>,
}

/// Why planes do not form a picture of the given size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Nv12SizeError {
    #[error("a picture of {0} by {1} pixels has no size")]
    Empty(u32, u32),
    #[error("a picture of {0} by {1} pixels does not fit in memory")]
    TooLarge(u32, u32),
    #[error("the luma plane has {actual} bytes and the picture needs {expected}")]
    Luma { expected: usize, actual: usize },
    #[error("the chroma plane has {actual} bytes and the picture needs {expected}")]
    Chroma { expected: usize, actual: usize },
}

impl Nv12Planes {
    /// `size` is the width and height in pixels.
    pub fn new(size: (u32, u32), y: Vec<u8>, uv: Vec<u8>) -> Result<Self, Nv12SizeError> {
        let (luma, chroma) = Self::plane_lengths(size)?;
        if y.len() != luma {
            return Err(Nv12SizeError::Luma {
                expected: luma,
                actual: y.len(),
            });
        }
        if uv.len() != chroma {
            return Err(Nv12SizeError::Chroma {
                expected: chroma,
                actual: uv.len(),
            });
        }
        Ok(Self { size, y, uv })
    }

    /// The lengths in bytes of the luma plane and the chroma plane.
    pub fn plane_lengths(size: (u32, u32)) -> Result<(usize, usize), Nv12SizeError> {
        let (width, height) = size;
        if width == 0 || height == 0 {
            return Err(Nv12SizeError::Empty(width, height));
        }
        let too_large = Nv12SizeError::TooLarge(width, height);
        let (chroma_width, chroma_height) = Self::chroma_size_of(size);
        let luma = usize::try_from(u64::from(width) * u64::from(height)).map_err(|_| too_large)?;
        let chroma = usize::try_from(u64::from(chroma_width) * u64::from(chroma_height))
            .ok()
            .and_then(|pairs| pairs.checked_mul(2))
            .ok_or(too_large)?;
        Ok((luma, chroma))
    }

    /// The width and height in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// The width and height of the chroma plane, counted in pairs of Cb and
    /// Cr. A picture with an odd side has one more pair on that side.
    pub fn chroma_size(&self) -> (u32, u32) {
        Self::chroma_size_of(self.size)
    }

    pub fn y(&self) -> &[u8] {
        &self.y
    }

    pub fn uv(&self) -> &[u8] {
        &self.uv
    }

    fn chroma_size_of((width, height): (u32, u32)) -> (u32, u32) {
        (width.div_ceil(2), height.div_ceil(2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planes_of_an_even_picture_are_accepted() {
        let planes = Nv12Planes::new((4, 2), vec![0; 8], vec![0; 4]).unwrap();

        assert_eq!(planes.size(), (4, 2));
        assert_eq!(planes.chroma_size(), (2, 1));
        assert_eq!(planes.y().len(), 8);
        assert_eq!(planes.uv().len(), 4);
    }

    #[test]
    fn an_odd_side_has_one_more_chroma_pair() {
        let planes = Nv12Planes::new((3, 3), vec![0; 9], vec![0; 8]).unwrap();

        assert_eq!(planes.chroma_size(), (2, 2));
    }

    #[test]
    fn a_wrong_luma_length_is_refused() {
        let refused = Nv12Planes::new((4, 2), vec![0; 7], vec![0; 4]);

        assert_eq!(
            refused,
            Err(Nv12SizeError::Luma {
                expected: 8,
                actual: 7
            })
        );
    }

    #[test]
    fn a_wrong_chroma_length_is_refused() {
        let refused = Nv12Planes::new((4, 2), vec![0; 8], vec![0; 8]);

        assert_eq!(
            refused,
            Err(Nv12SizeError::Chroma {
                expected: 4,
                actual: 8
            })
        );
    }

    #[test]
    fn a_picture_without_size_is_refused() {
        assert_eq!(
            Nv12Planes::new((0, 2), Vec::new(), Vec::new()),
            Err(Nv12SizeError::Empty(0, 2))
        );
        assert_eq!(
            Nv12Planes::plane_lengths((4, 0)),
            Err(Nv12SizeError::Empty(4, 0))
        );
    }

    #[test]
    fn the_lengths_of_the_recorded_stream_size() {
        assert_eq!(
            Nv12Planes::plane_lengths((2560, 1440)),
            Ok((3_686_400, 1_843_200))
        );
    }
}
