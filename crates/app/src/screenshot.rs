//! Screenshots (#208): the console's picture at the stream's own size, as
//! the renderer snapshots it, saved as a PNG file on a thread of its own so
//! that the frames that follow are not held up.

use std::{
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    thread::{self, JoinHandle},
    time::{Instant, SystemTime},
};

use seriousx_core::{RenderError, Snapshot};

use crate::{recording, user_dirs, utc_time};

/// What became of a request for a screenshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ScreenshotOutcome {
    /// Saved, in the file of this name.
    Saved(String),
    /// The last screenshot is still being taken or saved.
    Busy,
    /// No folder to save into: none set, and no Pictures folder or home.
    NoFolder,
    /// Not saved, for this reason, as the user is told.
    Failed(&'static str),
}

/// The reason given when the renderer cannot take a snapshot.
pub(crate) const CANNOT_TAKE: &str = "The renderer cannot take one.";

/// The folder for screenshots when none is set: the Pictures folder, or
/// home.
pub(crate) fn folder() -> Option<PathBuf> {
    user_dirs::user_pictures_dir(
        |name| std::env::var_os(name),
        |path| std::fs::read_to_string(path).ok(),
        Path::is_dir,
    )
}

/// Where a screenshot is: asked of the renderer, or being saved.
#[derive(Debug, Default)]
enum Stage {
    #[default]
    Idle,
    /// The renderer was asked for a snapshot.
    Waiting,
    Saving(JoinHandle<()>),
}

/// The screenshots of one window: one at a time, from the request to the
/// saved file.
#[derive(Debug)]
pub(crate) struct Screenshots {
    stage: Stage,
    outcome: mpsc::Sender<ScreenshotOutcome>,
    outcomes: Receiver<ScreenshotOutcome>,
}

impl Default for Screenshots {
    fn default() -> Self {
        let (outcome, outcomes) = mpsc::channel();
        Self {
            stage: Stage::Idle,
            outcome,
            outcomes,
        }
    }
}

impl Screenshots {
    /// Starts a screenshot, which waits for the renderer's snapshot; busy
    /// while the last one is still being taken or saved.
    pub(crate) fn ask(&mut self) -> Result<(), ScreenshotOutcome> {
        self.finish_saving();
        match self.stage {
            Stage::Idle => {
                self.stage = Stage::Waiting;
                Ok(())
            }
            Stage::Waiting | Stage::Saving(_) => Err(ScreenshotOutcome::Busy),
        }
    }

    /// Drops the screenshot asked for, as the renderer cannot take it.
    pub(crate) fn cannot_take(&mut self) {
        self.stage = Stage::Idle;
        self.report(ScreenshotOutcome::Failed(CANNOT_TAKE));
    }

    /// Whether a snapshot is awaited from the renderer.
    pub(crate) fn waiting(&self) -> bool {
        matches!(self.stage, Stage::Waiting)
    }

    /// Takes the renderer's answer and saves the snapshot in `folder`, or
    /// the Pictures folder when none, on a thread of its own.
    pub(crate) fn take(
        &mut self,
        snapshot: Result<Snapshot, RenderError>,
        folder: Option<PathBuf>,
    ) {
        let snapshot = match snapshot {
            Ok(snapshot) => snapshot,
            Err(error) => {
                tracing::warn!(%error, "the screenshot was not read back");
                self.stage = Stage::Idle;
                self.report(ScreenshotOutcome::Failed(
                    "The picture could not be read from the GPU.",
                ));
                return;
            }
        };
        let outcome = self.outcome.clone();
        let saving = thread::Builder::new()
            .name("screenshot-save".to_owned())
            .spawn(move || {
                // The receiver is gone only when the window closed.
                let folder = folder.or_else(self::folder);
                let _ = outcome.send(save(&snapshot, folder, SystemTime::now()));
            });
        match saving {
            Ok(thread) => self.stage = Stage::Saving(thread),
            Err(error) => {
                tracing::warn!(%error, "the screenshot's thread did not start");
                self.stage = Stage::Idle;
                self.report(ScreenshotOutcome::Failed(
                    "No thread could be started for it.",
                ));
            }
        }
    }

    /// The outcome of a screenshot, once each, when one has come.
    pub(crate) fn outcome(&mut self) -> Option<ScreenshotOutcome> {
        let outcome = self.outcomes.try_recv().ok()?;
        self.finish_saving();
        Some(outcome)
    }

    fn report(&self, outcome: ScreenshotOutcome) {
        // The receiver is this value's own.
        let _ = self.outcome.send(outcome);
    }

    /// Back to idle once the saving thread has ended.
    fn finish_saving(&mut self) {
        if matches!(&self.stage, Stage::Saving(thread) if thread.is_finished())
            && let Stage::Saving(thread) = std::mem::take(&mut self.stage)
        {
            let _ = thread.join();
        }
    }
}

impl Drop for Screenshots {
    /// Lets a save that still runs finish its file.
    fn drop(&mut self) {
        if let Stage::Saving(thread) = std::mem::take(&mut self.stage) {
            let _ = thread.join();
        }
    }
}

/// The name of a screenshot taken at `now`:
/// `seriousx-screenshot-<date>-<time>.png` in UTC.
fn file_name(now: SystemTime) -> String {
    format!(
        "seriousx-screenshot-{}.png",
        utc_time::stamp_utc(now).unwrap_or_default()
    )
}

/// Saves `snapshot` in a new file in `folder`, named for `now`; no folder
/// when neither a set folder nor the Pictures folder or home was found.
fn save(snapshot: &Snapshot, folder: Option<PathBuf>, now: SystemTime) -> ScreenshotOutcome {
    let started = Instant::now();
    let Some(folder) = folder else {
        tracing::info!("the screenshot was not saved: no folder");
        return ScreenshotOutcome::NoFolder;
    };
    let name = file_name(now);
    let file = match recording::create(&folder.join(&name)) {
        Ok(file) => file,
        Err(error) => {
            // Not the path: it can hold the user's name.
            tracing::info!(kind = ?error.kind(), "a screenshot file was not created");
            return ScreenshotOutcome::Failed(recording::create_failure(&error));
        }
    };
    match encode(snapshot, BufWriter::new(file)) {
        Ok(()) => {
            tracing::info!(
                width = snapshot.size.0,
                height = snapshot.size.1,
                took_ms = started.elapsed().as_millis(),
                "a screenshot was saved"
            );
            ScreenshotOutcome::Saved(name)
        }
        Err(error) => {
            tracing::warn!(%error, "the screenshot file could not be written");
            ScreenshotOutcome::Failed("The file could not be written.")
        }
    }
}

/// Writes `snapshot` to `out` as an 8-bit RGB PNG: its alpha is always
/// opaque, so it is left out.
fn encode(snapshot: &Snapshot, out: impl Write) -> Result<(), png::EncodingError> {
    let (width, height) = snapshot.size;
    let mut encoder = png::Encoder::new(out, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    // The window shows the bytes as they are, so they are sRGB to a viewer.
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header()?;
    let rgb: Vec<u8> = snapshot
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| &pixel[..3])
        .copied()
        .collect();
    writer.write_image_data(&rgb)?;
    writer.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{fs, io, time::Duration};

    use super::*;

    /// A temporary folder of the test's own, removed afterwards.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "seriousx-screenshot-test-{name}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Two by two pixels: red, green, blue and white.
    fn snapshot() -> Snapshot {
        Snapshot {
            size: (2, 2),
            rgba: vec![
                255, 0, 0, 255, 0, 255, 0, 255, //
                0, 0, 255, 255, 255, 255, 255, 255,
            ],
        }
    }

    /// 2026-12-20 10:20:30 UTC.
    fn now() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_797_762_030)
    }

    fn decoded(bytes: &[u8]) -> ((u32, u32), png::ColorType, Vec<u8>) {
        let mut reader = png::Decoder::new(io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        pixels.truncate(info.buffer_size());
        ((info.width, info.height), info.color_type, pixels)
    }

    /// Waits for the outcome of the save that runs.
    fn wait(screenshots: &mut Screenshots) -> ScreenshotOutcome {
        for _ in 0..500 {
            if let Some(outcome) = screenshots.outcome() {
                return outcome;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("no outcome came");
    }

    #[test]
    fn the_name_holds_the_utc_date_and_time() {
        assert_eq!(file_name(now()), "seriousx-screenshot-20261220-102030.png");
    }

    #[test]
    fn the_png_decodes_to_the_snapshots_size_and_colours_without_alpha() {
        let mut bytes = Vec::new();

        encode(&snapshot(), &mut bytes).unwrap();

        assert_eq!(
            decoded(&bytes),
            (
                (2, 2),
                png::ColorType::Rgb,
                vec![255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]
            )
        );
    }

    #[test]
    fn a_save_writes_a_new_file_and_refuses_an_existing_name() {
        let folder = Folder::new("save");

        let first = save(&snapshot(), Some(folder.0.clone()), now());
        let second = save(&snapshot(), Some(folder.0.clone()), now());

        let name = "seriousx-screenshot-20261220-102030.png";
        assert_eq!(first, ScreenshotOutcome::Saved(name.to_owned()));
        assert_eq!(
            second,
            ScreenshotOutcome::Failed("A file with that name exists.")
        );
        let bytes = fs::read(folder.0.join(name)).unwrap();
        assert_eq!(decoded(&bytes).0, (2, 2));
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_read_the_file() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("mode");

        save(&snapshot(), Some(folder.0.clone()), now());

        let file = folder.0.join("seriousx-screenshot-20261220-102030.png");
        let mode = fs::metadata(file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_folder_that_does_not_exist_is_named_as_the_reason() {
        let folder = Folder::new("missing");

        let outcome = save(&snapshot(), Some(folder.0.join("gone")), now());

        assert_eq!(
            outcome,
            ScreenshotOutcome::Failed("That folder does not exist.")
        );
    }

    #[test]
    fn no_folder_is_its_own_outcome() {
        assert_eq!(save(&snapshot(), None, now()), ScreenshotOutcome::NoFolder);
    }

    #[test]
    fn a_screenshot_goes_from_the_request_to_the_file() {
        let folder = Folder::new("whole");
        let mut screenshots = Screenshots::default();

        screenshots.ask().unwrap();
        assert!(screenshots.waiting());
        screenshots.take(Ok(snapshot()), Some(folder.0.clone()));

        assert!(!screenshots.waiting());
        assert!(matches!(
            wait(&mut screenshots),
            ScreenshotOutcome::Saved(_)
        ));
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1);
        screenshots.ask().unwrap();
    }

    #[test]
    fn a_second_request_while_one_is_waiting_is_busy() {
        let mut screenshots = Screenshots::default();

        screenshots.ask().unwrap();

        assert_eq!(screenshots.ask(), Err(ScreenshotOutcome::Busy));
    }

    #[test]
    fn a_renderer_that_cannot_take_one_ends_the_request() {
        let mut screenshots = Screenshots::default();

        screenshots.ask().unwrap();
        screenshots.cannot_take();

        assert_eq!(
            screenshots.outcome(),
            Some(ScreenshotOutcome::Failed(CANNOT_TAKE))
        );
        assert!(screenshots.ask().is_ok());
    }

    #[test]
    fn a_failed_read_back_ends_the_request() {
        let mut screenshots = Screenshots::default();

        screenshots.ask().unwrap();
        screenshots.take(Err(RenderError::Failed("lost".into())), None);

        assert_eq!(
            screenshots.outcome(),
            Some(ScreenshotOutcome::Failed(
                "The picture could not be read from the GPU."
            ))
        );
        assert!(screenshots.ask().is_ok());
    }
}
