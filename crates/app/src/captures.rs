//! The recordings, replays and screenshots that the client saved (#261):
//! which files they are, and small pictures of the screenshots. Nothing of
//! a name or a path is logged.

use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, BufRead, BufReader, Seek},
    path::{Path, PathBuf},
};

use crate::game_art::Picture;

/// The width that a screenshot's picture is made smaller towards.
const PICTURE_WIDTH: u32 = 480;
/// The largest width or height of a screenshot that is decoded.
const MAX_SIDE: u32 = 16_384;
/// The most memory the decoder may take, in bytes. It decodes row by row.
const DECODE_LIMIT: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Screenshot,
    Replay,
    Recording,
    /// Made by a console, and saved from Xbox Live (#266).
    ConsoleScreenshot,
    ConsoleClip,
}

impl Kind {
    /// Whether it is a picture, and not a video.
    pub(crate) fn is_picture(self) -> bool {
        matches!(self, Self::Screenshot | Self::ConsoleScreenshot)
    }
}

/// The length of a date and time as `YYYYMMDD-HHMMSS`.
const STAMP: usize = 15;
/// The most characters of a console capture's ID in its file's name.
const TAG: usize = 8;

/// The start and the end of the names of each kind, between which the date
/// and the time stand.
const NAMES: [(Kind, &str, &str); 5] = [
    (Kind::Screenshot, "seriousx-screenshot-", ".png"),
    (Kind::Replay, "seriousx-replay-", ".ts"),
    (Kind::Recording, "seriousx-", ".h264"),
    (Kind::ConsoleScreenshot, "seriousx-console-", ".png"),
    (Kind::ConsoleClip, "seriousx-console-", ".mp4"),
];

/// A file that the client saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Capture {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) kind: Kind,
    /// `YYYYMMDD-HHMMSS` in UTC, from the name.
    stamp: String,
    pub(crate) bytes: u64,
}

impl Capture {
    /// The day it was saved, in UTC, as the window writes days.
    pub(crate) fn day(&self) -> String {
        day_of(&self.stamp)
    }
}

/// The day of `stamp`, which [`is_stamp`].
pub(crate) fn day_of(stamp: &str) -> String {
    let (year, rest) = stamp.split_at(4);
    let (month, rest) = rest.split_at(2);
    format!("{year}-{month}-{}", &rest[..2])
}

/// The part of the ID `id` that a console capture's file has in its name;
/// none for an ID without a letter or a digit.
pub(crate) fn tag_of(id: &str) -> Option<String> {
    let usable = id.chars().filter(char::is_ascii_alphanumeric);
    let tag: String = usable.take(TAG).collect();
    (!tag.is_empty()).then_some(tag)
}

/// The name of a file of `kind`, with `stamp` and what follows it.
pub(crate) fn name_of(kind: Kind, stamp: &str) -> String {
    let names = NAMES.into_iter();
    let (start, end) = names
        .filter(|(named, ..)| *named == kind)
        .map(|(_, start, end)| (start, end))
        .next()
        .unwrap_or_default();
    format!("{start}{stamp}{end}")
}

/// The kind of a file with the client's own `name`, and the date and time
/// in it.
fn kind_of(name: &str) -> Option<(Kind, &str)> {
    NAMES.into_iter().find_map(|(kind, start, end)| {
        let middle = name.strip_prefix(start)?.strip_suffix(end)?;
        let (stamp, tag) = middle.split_at_checked(STAMP)?;
        let named = match kind {
            // Consoles can have two captures of the same second.
            Kind::ConsoleScreenshot | Kind::ConsoleClip => {
                tag.strip_prefix('-').is_some_and(is_tag)
            }
            Kind::Screenshot | Kind::Replay | Kind::Recording => tag.is_empty(),
        };
        (named && is_stamp(stamp)).then_some((kind, stamp))
    })
}

/// Whether `text` is what tells two captures of a console apart.
fn is_tag(text: &str) -> bool {
    (1..=TAG).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// Whether `text` is a date and time as `YYYYMMDD-HHMMSS`.
pub(crate) fn is_stamp(text: &str) -> bool {
    text.len() == STAMP
        && text.bytes().enumerate().all(|(at, byte)| match at {
            8 => byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}

/// The client's files in `folders`, the newest first, and whether a folder
/// could not be read. One that is not there yet holds none.
pub(crate) fn list(folders: &[PathBuf]) -> (Vec<Capture>, bool) {
    let mut found = Vec::new();
    let mut failed = false;
    let mut seen = HashSet::new();
    for folder in folders.iter().filter(|folder| seen.insert(*folder)) {
        match read(folder) {
            Ok(captures) => found.extend(captures),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                tracing::info!(kind = ?error.kind(), "a folder of captures could not be read");
                failed = true;
            }
        }
    }
    found.sort_by(|a, b| b.stamp.cmp(&a.stamp).then_with(|| a.name.cmp(&b.name)));
    (found, failed)
}

fn read(folder: &Path) -> io::Result<Vec<Capture>> {
    let entries = fs::read_dir(folder)?;
    Ok(entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let (kind, stamp) = kind_of(&name)?;
            let stamp = stamp.to_owned();
            // This does not follow a link.
            let about = entry.metadata().ok().filter(fs::Metadata::is_file)?;
            Some(Capture {
                path: entry.path(),
                name,
                kind,
                stamp,
                bytes: about.len(),
            })
        })
        .collect())
}

/// Whether `path` is still a file, and not a link in its place.
pub(crate) fn is_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|about| about.is_file())
}

/// A small picture of the screenshot at `path`.
pub(crate) fn picture(path: &Path) -> Option<Picture> {
    if !is_file(path) {
        return None;
    }
    shrink(BufReader::new(File::open(path).ok()?))
}

/// The PNG in `png`, made smaller by a whole number while it is decoded, so
/// that a whole screenshot is never held.
pub(crate) fn shrink(png: impl BufRead + Seek) -> Option<Picture> {
    let limits = png::Limits {
        bytes: DECODE_LIMIT,
    };
    let mut decoder = png::Decoder::new_with_limits(png, limits);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let (wide, high) = (reader.info().width, reader.info().height);
    let samples = reader.output_color_type().0.samples();
    // The client writes colour, and not interlaced.
    if wide > MAX_SIDE || high > MAX_SIDE || reader.info().interlaced || samples < 3 {
        return None;
    }
    let by = wide.div_ceil(PICTURE_WIDTH);
    let (width, height) = (wide / by, high / by);
    if height == 0 {
        return None;
    }
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    let mut sums = vec![[0u32; 3]; width as usize];
    for row in 0..height * by {
        let line = reader.next_row().ok()??;
        let pixels = line.data().chunks_exact(samples);
        for (index, pixel) in pixels.take((width * by) as usize).enumerate() {
            let sum = &mut sums[index / by as usize];
            for (sum, value) in sum.iter_mut().zip(pixel) {
                *sum += u32::from(*value);
            }
        }
        if row % by == by - 1 {
            for sum in &mut sums {
                let mean = std::mem::take(sum).map(|sum| (sum / (by * by)) as u8);
                rgba.extend(mean);
                rgba.push(u8::MAX);
            }
        }
    }
    Some(Picture {
        width,
        height,
        rgba,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Cursor;

    use super::*;

    /// A capture named for `stamp`, in a folder that is not there.
    pub(crate) fn capture(kind: Kind, stamp: &str, bytes: u64) -> Capture {
        let name = name_of(kind, stamp);
        Capture {
            path: Path::new("captures").join(&name),
            name,
            kind,
            stamp: stamp.to_owned(),
            bytes,
        }
    }

    /// An empty folder of the test `name`.
    pub(crate) fn folder(name: &str) -> PathBuf {
        let name = format!("seriousx-captures-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn png(size: (u32, u32), colour: png::ColorType, pixel: impl Fn(u32) -> Vec<u8>) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, size.0, size.1);
        encoder.set_color(colour);
        let bytes: Vec<u8> = (0..size.0 * size.1).flat_map(pixel).collect();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&bytes).unwrap();
        writer.finish().unwrap();
        out
    }

    #[test]
    fn only_the_clients_own_files_are_listed_the_newest_first() {
        let videos = folder("videos");
        let pictures = folder("pictures");
        for (folder, name) in [
            (&videos, "seriousx-20261226-101112.h264"),
            (&videos, "seriousx-replay-20261226-101113.ts"),
            (&videos, "holiday.ts"),
            (&videos, "seriousx-replay-20261226-10111x.ts"),
            (&videos, "seriousx-notes.h264"),
            (&videos, "seriousx-console-20261224-080000-1a2b3c4d.mp4"),
            (
                &videos,
                "seriousx-console-20261224-080000-1a2b3c4d.mp4.part",
            ),
            (&videos, "seriousx-console-20261224-080000.mp4"),
            (&videos, "seriousx-20261226-101112-1a2b3c4d.h264"),
            (&pictures, "seriousx-screenshot-20261225-235959.png"),
            (&pictures, "seriousx-screenshot-20261225-235959.png.part"),
        ] {
            fs::write(folder.join(name), "1234").unwrap();
        }
        fs::create_dir(videos.join("seriousx-20261226-101114.h264")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            videos.join("holiday.ts"),
            videos.join("seriousx-replay-20261226-101115.ts"),
        )
        .unwrap();

        let none = videos.join("none");
        let folders = [videos.clone(), pictures.clone(), videos.clone(), none];
        let (found, failed) = list(&folders);

        assert!(!failed);
        let told: Vec<_> = found
            .iter()
            .map(|one| (one.kind, one.day(), one.bytes))
            .collect();
        assert_eq!(
            told,
            [
                (Kind::Replay, "2026-12-26".to_owned(), 4),
                (Kind::Recording, "2026-12-26".to_owned(), 4),
                (Kind::Screenshot, "2026-12-25".to_owned(), 4),
                (Kind::ConsoleClip, "2026-12-24".to_owned(), 4),
            ]
        );
        assert!(found.iter().all(|one| is_file(&one.path)));
        fs::remove_dir_all(videos).unwrap();
        fs::remove_dir_all(pictures).unwrap();
    }

    #[test]
    fn what_can_be_read_shows_beside_a_folder_that_cannot() {
        let folder = folder("unread");
        let file = folder.join("seriousx-20261226-101112.h264");
        fs::write(&file, "").unwrap();
        // A file in the place of the folder.
        let (found, failed) = list(&[file, folder.clone()]);
        assert_eq!((found.len(), failed), (1, true));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_screenshot_is_made_smaller_by_the_mean_of_its_pixels() {
        let striped = png((960, 5), png::ColorType::Rgb, |at| {
            vec![if at % 2 == 0 { 0 } else { 200 }, 10, 20]
        });
        let small = shrink(Cursor::new(striped)).unwrap();
        assert_eq!((small.width, small.height), (480, 2));
        assert_eq!(small.rgba.len(), 480 * 2 * 4);
        assert!(
            small
                .rgba
                .chunks(4)
                .all(|pixel| pixel == [100, 10, 20, 255])
        );

        let little = png((3, 1), png::ColorType::Rgb, |at| vec![at as u8; 3]);
        let same = shrink(Cursor::new(little)).unwrap();
        assert_eq!(same.rgba, [0, 0, 0, 255, 1, 1, 1, 255, 2, 2, 2, 255]);
    }

    #[test]
    fn what_is_not_a_screenshot_of_ours_has_no_picture() {
        let grey = png((4, 4), png::ColorType::Grayscale, |_| vec![1]);
        let wide = png((MAX_SIDE + 1, 1), png::ColorType::Rgb, |_| vec![1; 3]);
        let flat = png((2000, 1), png::ColorType::Rgb, |_| vec![1; 3]);
        let mut cut = png((40, 40), png::ColorType::Rgb, |at| vec![at as u8; 3]);
        cut.truncate(cut.len() / 2);
        for bytes in [grey, wide, flat, cut, b"no picture".to_vec()] {
            assert_eq!(shrink(Cursor::new(bytes)), None);
        }
        assert_eq!(picture(Path::new("/no/such/file.png")), None);
    }
}
