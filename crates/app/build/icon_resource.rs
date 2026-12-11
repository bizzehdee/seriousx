//! A Windows icon resource in its compiled form, the `.res` file that the
//! resource compiler makes from an `ICON` statement, and that MSVC's linker
//! takes as an input (B28).
//!
//! The file is a run of entries, each a 32-byte header and its data padded
//! to four bytes, after an empty first entry that marks the format. An icon
//! is one `RT_ICON` entry for each image and one `RT_GROUP_ICON` entry that
//! lists them. Each image is a 32-bit bitmap with its alpha, followed by the
//! one-bit mask that older Windows reads.
//!
//! Standard library only: the build script includes this file, and the app
//! compiles it for its tests.

/// The resource types of an image and of its group.
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
/// The memory flags that the resource compiler gives each type.
const ICON_FLAGS: u16 = 0x1010;
const GROUP_FLAGS: u16 = 0x1030;
const HEADER_LENGTH: u32 = 32;
const BITMAP_HEADER_LENGTH: u32 = 40;

/// The resource file for one icon with the group ID `group_id`, from its
/// images: each a size and that many rows of that many pixels, from the top,
/// in red, green, blue and alpha. Each image takes the ID of its place in
/// the list, from 1.
pub(crate) fn resource(group_id: u16, images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    entry(&mut out, 0, 0, 0, &[]);
    let mut group = Vec::new();
    group.extend(0u16.to_le_bytes());
    group.extend(1u16.to_le_bytes());
    group.extend((images.len() as u16).to_le_bytes());
    for (index, (size, rgba)) in images.iter().enumerate() {
        let id = index as u16 + 1;
        let image = bitmap(*size, rgba);
        // A size of 256 is written as 0, as one byte cannot hold it.
        let side = if *size >= 256 { 0 } else { *size as u8 };
        group.extend([side, side, 0, 0]);
        group.extend(1u16.to_le_bytes());
        group.extend(32u16.to_le_bytes());
        group.extend((image.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
        entry(&mut out, RT_ICON, id, ICON_FLAGS, &image);
    }
    entry(&mut out, RT_GROUP_ICON, group_id, GROUP_FLAGS, &group);
    out
}

/// Adds one entry, with its type and name given by number and a neutral
/// language.
fn entry(out: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(HEADER_LENGTH.to_le_bytes());
    for number in [kind, name] {
        out.extend(0xFFFFu16.to_le_bytes());
        out.extend(number.to_le_bytes());
    }
    // The data version, the flags, the language, the version and the
    // characteristics.
    out.extend(0u32.to_le_bytes());
    out.extend(flags.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

/// One image of an icon: a bitmap header whose height counts the colour
/// rows and the mask's, the colour rows from the bottom in blue, green, red
/// and alpha, then the mask, with a set bit for each transparent pixel.
fn bitmap(size: u32, rgba: &[u8]) -> Vec<u8> {
    let side = size as usize;
    let mask_stride = side.div_ceil(32) * 4;
    let length = side * side * 4 + mask_stride * side;
    let mut out = Vec::with_capacity(BITMAP_HEADER_LENGTH as usize + length);
    out.extend(BITMAP_HEADER_LENGTH.to_le_bytes());
    out.extend((size as i32).to_le_bytes());
    out.extend((2 * size as i32).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    // No compression, the image's length, no resolution and no palette.
    out.extend(0u32.to_le_bytes());
    out.extend((length as u32).to_le_bytes());
    out.extend([0; 16]);
    for row in rgba.chunks_exact(side * 4).rev() {
        for pixel in row.as_chunks::<4>().0 {
            out.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    for row in rgba.chunks_exact(side * 4).rev() {
        let mut mask = vec![0u8; mask_stride];
        for (column, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
            if pixel[3] == 0 {
                mask[column / 8] |= 0x80 >> (column % 8);
            }
        }
        out.extend(mask);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(bytes: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([bytes[at], bytes[at + 1]])
    }

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    /// The entries of a resource file: type, name, flags and data.
    fn entries(file: &[u8]) -> Vec<(u16, u16, u16, &[u8])> {
        let mut entries = Vec::new();
        let mut at = 0;
        while at < file.len() {
            let length = u32_at(file, at) as usize;
            assert_eq!(u32_at(file, at + 4), HEADER_LENGTH);
            assert_eq!(u16_at(file, at + 8), 0xFFFF);
            assert_eq!(u16_at(file, at + 12), 0xFFFF);
            let data = &file[at + 32..at + 32 + length];
            entries.push((
                u16_at(file, at + 10),
                u16_at(file, at + 14),
                u16_at(file, at + 20),
                data,
            ));
            at += (32 + length).next_multiple_of(4);
        }
        assert_eq!(at, file.len());
        entries
    }

    /// An image of `size` whose top left pixel is opaque red and the rest
    /// transparent.
    fn image(size: u32) -> (u32, Vec<u8>) {
        let mut rgba = vec![0; (size * size * 4) as usize];
        rgba[..4].copy_from_slice(&[255, 0, 0, 255]);
        (size, rgba)
    }

    #[test]
    fn the_file_holds_the_empty_entry_each_image_and_the_group() {
        let file = resource(7, &[image(16), image(256)]);

        let entries = entries(&file);

        assert_eq!(entries.len(), 4);
        assert_eq!((entries[0].0, entries[0].1, entries[0].3.len()), (0, 0, 0));
        assert_eq!(
            (entries[1].0, entries[1].1, entries[1].2),
            (RT_ICON, 1, ICON_FLAGS)
        );
        assert_eq!((entries[2].0, entries[2].1), (RT_ICON, 2));
        assert_eq!(
            (entries[3].0, entries[3].1, entries[3].2),
            (RT_GROUP_ICON, 7, GROUP_FLAGS)
        );
    }

    #[test]
    fn the_group_names_each_image_with_its_size_and_length() {
        let file = resource(1, &[image(16), image(256)]);
        let entries = entries(&file);
        let group = entries[3].3;

        assert_eq!(
            (u16_at(group, 0), u16_at(group, 2), u16_at(group, 4)),
            (0, 1, 2)
        );
        assert_eq!(group.len(), 6 + 2 * 14);
        // The first image: 16 by 16, one plane, 32 bits, its length and ID 1.
        assert_eq!(&group[6..10], &[16, 16, 0, 0]);
        assert_eq!((u16_at(group, 10), u16_at(group, 12)), (1, 32));
        assert_eq!(u32_at(group, 14) as usize, entries[1].3.len());
        assert_eq!(u16_at(group, 18), 1);
        // The second: 256 is written as 0.
        assert_eq!(&group[20..22], &[0, 0]);
        assert_eq!(u32_at(group, 28) as usize, entries[2].3.len());
        assert_eq!(u16_at(group, 32), 2);
    }

    #[test]
    fn an_image_is_a_bitmap_from_the_bottom_with_its_mask() {
        let (size, rgba) = image(16);

        let bitmap = bitmap(size, &rgba);

        assert_eq!(u32_at(&bitmap, 0), BITMAP_HEADER_LENGTH);
        assert_eq!((u32_at(&bitmap, 4), u32_at(&bitmap, 8)), (16, 32));
        assert_eq!((u16_at(&bitmap, 12), u16_at(&bitmap, 14)), (1, 32));
        // 16 rows of 16 pixels, and a mask of 16 rows of 4 bytes.
        assert_eq!(bitmap.len(), 40 + 16 * 16 * 4 + 16 * 4);
        assert_eq!(u32_at(&bitmap, 20) as usize, bitmap.len() - 40);
        // The top left pixel is the first of the last colour row, in blue,
        // green, red and alpha.
        let top_row = 40 + 15 * 16 * 4;
        assert_eq!(&bitmap[top_row..top_row + 4], &[0, 0, 255, 255]);
        // In the mask, the top row's first pixel is clear and the rest set.
        let mask = 40 + 16 * 16 * 4;
        assert_eq!(&bitmap[mask + 15 * 4..mask + 16 * 4], &[0x7F, 0xFF, 0, 0]);
        assert_eq!(&bitmap[mask..mask + 4], &[0xFF, 0xFF, 0, 0]);
    }
}
