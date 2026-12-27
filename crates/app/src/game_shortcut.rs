//! The shortcut of a game of the library (#257): what it starts, and its
//! icon, made from the game's art.

use std::path::PathBuf;

use seriousx_game_shortcuts::{Game, ShortcutError, Shortcuts};

use crate::{game_art, user_dirs};

/// The most pixels of an icon each way: Windows takes no more.
const SIDE: u32 = 256;
/// What Linux adds to the path of a running program whose file was replaced,
/// as an update does.
const REPLACED: &str = " (deleted)";

/// Where a shortcut starts its game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartsOn<'a> {
    /// The console of this server ID.
    Console(&'a str),
    Cloud,
}

/// Makes and removes the shortcuts of games.
#[derive(Debug, Clone)]
pub(crate) struct GameShortcuts {
    shortcuts: Shortcuts,
    /// The program that they start.
    program: PathBuf,
}

impl GameShortcuts {
    /// The user's own; none when the system names no place for them.
    pub(crate) fn of_user() -> Option<Self> {
        if crate::phone::IS_PHONE {
            return None;
        }
        let program = std::env::current_exe().ok()?;
        #[cfg(windows)]
        let shortcuts = {
            let state = user_dirs::user_state_dir(crate::user_dirs::environment)?;
            Shortcuts::on_desktop(&state.join("seriousx"))
                .inspect_err(|error| tracing::info!(%error, "no shortcuts can be made"))
                .ok()?
        };
        #[cfg(not(windows))]
        let shortcuts =
            Shortcuts::in_menu_of(&user_dirs::user_data_dir(crate::user_dirs::environment)?);
        Some(Self::new(shortcuts, program))
    }

    pub(crate) fn new(shortcuts: Shortcuts, program: PathBuf) -> Self {
        let replaced = program
            .to_str()
            .and_then(|path| path.strip_suffix(REPLACED))
            .map(PathBuf::from)
            .filter(|path| path.exists());
        Self {
            shortcuts,
            program: replaced.unwrap_or(program),
        }
    }

    pub(crate) fn exists(&self, product_id: &str, name: &str) -> bool {
        self.shortcuts.exists(product_id, name)
    }

    /// Makes the shortcut of the game `product_id`, with its art `png` as
    /// the icon when there is any.
    pub(crate) fn create(
        &self,
        product_id: &str,
        name: &str,
        on: StartsOn<'_>,
        png: Option<&[u8]>,
    ) -> Result<(), ShortcutError> {
        let icon = png.and_then(icon);
        let arguments = match on {
            StartsOn::Console(server_id) => {
                vec!["play", "--console", server_id, "--game", product_id]
            }
            StartsOn::Cloud => vec!["play", "--cloud", product_id],
        };
        let game = Game {
            id: product_id,
            name,
            arguments: &arguments,
            icon: icon.as_deref(),
        };
        self.shortcuts.create(&game, &self.program)
    }

    pub(crate) fn remove(&self, product_id: &str, name: &str) -> Result<(), ShortcutError> {
        self.shortcuts.remove(product_id, name)
    }
}

/// The picture `png` as a square PNG of [`SIDE`] pixels; none when it cannot
/// be read.
fn icon(png: &[u8]) -> Option<Vec<u8>> {
    let picture = game_art::decode(png)?;
    let (width, height) = (picture.width as usize, picture.height as usize);
    if width == 0 || height == 0 {
        return None;
    }
    let side = SIDE as usize;
    let mut rgba = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            rgba.extend(average(&picture.rgba, (width, height), (x, y), side));
        }
    }
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, SIDE, SIDE);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&rgba).ok()?;
    writer.finish().ok()?;
    Some(file)
}

/// The colour of the pixel `at` of a square `side` wide: the average of the
/// pixels of `rgba`, `size` large, that it covers, at least one.
fn average(
    rgba: &[u8],
    (width, height): (usize, usize),
    at: (usize, usize),
    side: usize,
) -> [u8; 4] {
    let covered = |at: usize, length: usize| {
        let from = at * length / side;
        from..((at + 1) * length / side).max(from + 1)
    };
    let mut sums = [0_usize; 4];
    let mut count = 0;
    for y in covered(at.1, height) {
        for x in covered(at.0, width) {
            let pixel = &rgba[(y * width + x) * 4..][..4];
            for (sum, part) in sums.iter_mut().zip(pixel) {
                *sum += usize::from(*part);
            }
            count += 1;
        }
    }
    sums.map(|sum| (sum / count) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG of `width` by `height`, white on its left half, else black.
    fn halves(width: u32, height: u32) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let pixels: Vec<u8> = (0..width * height)
            .map(|at| if at % width < width / 2 { 255 } else { 0 })
            .collect();
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        file
    }

    #[test]
    fn an_icon_is_the_art_at_the_size_of_an_icon() {
        for (width, height) in [(600, 600), (100, 50), (2, 2)] {
            let icon = game_art::decode(&icon(&halves(width, height)).unwrap()).unwrap();
            assert_eq!((icon.width, icon.height), (SIDE, SIDE));
            assert_eq!(icon.rgba[..4], [255, 255, 255, 255]);
            assert_eq!(icon.rgba[(SIDE as usize - 1) * 4..][..4], [0, 0, 0, 255]);
        }
        assert_eq!(icon(b"not a png"), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_shortcut_starts_the_game_where_it_is_played() {
        use std::fs;
        let folder = crate::state_file::tests::NewFolder::new("game-shortcut");
        let program = folder.0.join("client");
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(&program, "").unwrap();
        // The program was updated while it runs.
        let running = PathBuf::from(format!("{} (deleted)", program.display()));
        let shortcuts = GameShortcuts::new(Shortcuts::in_menu_of(&folder.0), running);
        for (on, arguments) in [
            (StartsOn::Console("F400"), "play --console F400 --game AAA1"),
            (StartsOn::Cloud, "play --cloud AAA1"),
        ] {
            shortcuts.create("AAA1", "One", on, None).unwrap();
            assert!(shortcuts.exists("AAA1", "One"));
            let entry = fs::read_dir(folder.0.join("applications"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap();
            let text = fs::read_to_string(entry.path()).unwrap();
            let command = format!("Exec=\"{}\" {arguments}\n", program.display());
            assert!(text.contains(&command), "{text}");

            // What it starts is a command that the client takes.
            let words = ["seriousx"].into_iter().chain(arguments.split(' '));
            assert!(crate::cli::Cli::try_parse_from(words).is_ok());
        }
        shortcuts.remove("AAA1", "One").unwrap();
        assert!(!shortcuts.exists("AAA1", "One"));
    }
}
