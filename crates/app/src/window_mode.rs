//! The window's modes: windowed, filling the screen, and exclusive full
//! screen; the order in which F11 goes through them; and the state file
//! that remembers the last one.

#[cfg(unix)]
use std::os::unix::fs::DirBuilderExt;
use std::{
    fs::{self, DirBuilder},
    io,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use winit::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event_loop::ActiveEventLoop,
    monitor::MonitorHandle,
    window::{Fullscreen, Window},
};

use crate::{text, user_dirs};

/// The state file's name, in the client's state folder.
const FILE_NAME: &str = "window.toml";

/// The folder holds only the client's own state, for the user alone.
#[cfg(unix)]
const FOLDER_MODE: u32 = 0o700;

/// How the window shows.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum WindowMode {
    /// A window with the desktop's frame.
    #[default]
    Windowed,
    /// A borderless window that fills its monitor.
    FillScreen,
    /// Exclusive full screen at the monitor's current video mode.
    Exclusive,
}

impl WindowMode {
    /// The mode that F11 goes to from this one; exclusive is skipped where
    /// the platform does not offer it.
    pub(crate) fn next(self, exclusive_offered: bool) -> Self {
        match self {
            Self::Windowed => Self::FillScreen,
            Self::FillScreen if exclusive_offered => Self::Exclusive,
            Self::FillScreen | Self::Exclusive => Self::Windowed,
        }
    }

    /// The mode as it is used where exclusive is or is not offered.
    pub(crate) fn offered(self, exclusive_offered: bool) -> Self {
        if self == Self::Exclusive && !exclusive_offered {
            Self::FillScreen
        } else {
            self
        }
    }

    /// The mode as a number, for an atomic.
    pub(crate) fn index(self) -> u8 {
        match self {
            Self::Windowed => 0,
            Self::FillScreen => 1,
            Self::Exclusive => 2,
        }
    }

    /// The mode of `index`; windowed for any other number.
    pub(crate) fn from_index(index: u8) -> Self {
        match index {
            1 => Self::FillScreen,
            2 => Self::Exclusive,
            _ => Self::Windowed,
        }
    }

    /// The mode's name for the user, in the settings window and the notice
    /// after a switch.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Windowed => text::window_windowed(),
            Self::FillScreen => text::window_fill_screen(),
            Self::Exclusive => text::window_exclusive(),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Windowed => "windowed",
            Self::FillScreen => "fill_screen",
            Self::Exclusive => "exclusive",
        }
    }
}

/// One video mode of a monitor: its size, its refresh rate in
/// millihertz, and its bits per pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct VideoMode {
    pub(crate) size: (u32, u32),
    pub(crate) refresh_millihertz: u32,
    pub(crate) bit_depth: u16,
}

/// The index in `modes` of the one that matches the monitor's current
/// `size` and `refresh_millihertz`, with the most bits per pixel.
pub(crate) fn current_video_mode(
    modes: &[VideoMode],
    size: (u32, u32),
    refresh_millihertz: Option<u32>,
) -> Option<usize> {
    modes
        .iter()
        .enumerate()
        .filter(|(_, mode)| mode.size == size)
        .filter(|(_, mode)| refresh_millihertz.is_none_or(|rate| mode.refresh_millihertz == rate))
        .max_by_key(|(_, mode)| mode.bit_depth)
        .map(|(index, _)| index)
}

/// The state file's content.
#[derive(Deserialize)]
struct StateFile {
    mode: WindowMode,
}

fn parse(text: &str) -> Option<WindowMode> {
    toml_edit::de::from_str::<StateFile>(text)
        .ok()
        .map(|file| file.mode)
}

fn text(mode: WindowMode) -> String {
    format!("mode = \"{}\"\n", mode.name())
}

/// The path of the state file in the client's state folder `state_dir`.
pub(crate) fn state_file(state_dir: &Path) -> PathBuf {
    state_dir.join("seriousx").join(FILE_NAME)
}

/// The mode remembered at `path`: windowed when there is none, and, with a
/// note in the log, when the file cannot be read or holds anything else.
pub(crate) fn load(path: &Path) -> WindowMode {
    match fs::read_to_string(path) {
        Ok(text) => parse(&text).unwrap_or_else(|| {
            tracing::info!("the window state file holds no known mode; the window is windowed");
            WindowMode::Windowed
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => WindowMode::Windowed,
        Err(error) => {
            tracing::info!(kind = ?error.kind(), "the window state file could not be read");
            WindowMode::Windowed
        }
    }
}

/// Remembers `mode` at `path`, through a temporary file renamed over it.
pub(crate) fn save(path: &Path, mode: WindowMode) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        folder_builder().create(folder)?;
    }
    let temporary = path.with_extension("toml.new");
    fs::write(&temporary, text(mode))?;
    fs::rename(&temporary, path)
}

/// A builder of the client's state folder, for the user alone on Unix; the
/// other state files use it too.
#[cfg(unix)]
pub(crate) fn folder_builder() -> DirBuilder {
    let mut builder = DirBuilder::new();
    builder.recursive(true).mode(FOLDER_MODE);
    builder
}

#[cfg(not(unix))]
pub(crate) fn folder_builder() -> DirBuilder {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    builder
}

/// Where a windowed window was: its inner size and outer position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) size: PhysicalSize<u32>,
    /// None where the system does not tell it, as on Wayland.
    pub(crate) position: Option<PhysicalPosition<i32>>,
}

/// The place of the window while it was last windowed, to go back to
/// after full screen (B18): the system's own memory of it can be the
/// full-screen size.
#[derive(Debug, Default)]
pub(crate) struct WindowedPlace {
    saved: Option<Place>,
}

impl WindowedPlace {
    /// Before a switch away from `from`: keeps `current` when the window
    /// is leaving windowed.
    pub(crate) fn before_switch(&mut self, from: WindowMode, current: impl FnOnce() -> Place) {
        if from == WindowMode::Windowed {
            self.saved = Some(current());
        }
    }

    /// The place to give the window back in windowed; none when it was
    /// never windowed, for the default size.
    pub(crate) fn saved(&self) -> Option<Place> {
        self.saved
    }
}

/// The window's mode, where it is remembered, and whether the platform
/// offers exclusive full screen.
pub(crate) struct ModeSwitch {
    mode: WindowMode,
    /// None when the environment names no state folder.
    path: Option<PathBuf>,
    exclusive_offered: bool,
    windowed: WindowedPlace,
    /// The size of a window that was never windowed, in windowed.
    default_size: LogicalSize<f64>,
}

impl ModeSwitch {
    /// The remembered mode, as it is used on this platform.
    pub(crate) fn new(event_loop: &ActiveEventLoop, default_size: LogicalSize<f64>) -> Self {
        let exclusive_offered = exclusive_offered(event_loop);
        let path =
            user_dirs::user_state_dir(|name| std::env::var_os(name)).map(|dir| state_file(&dir));
        let mode = path.as_deref().map_or(WindowMode::Windowed, load);
        Self {
            mode: mode.offered(exclusive_offered),
            path,
            exclusive_offered,
            windowed: WindowedPlace::default(),
            default_size,
        }
    }

    /// Gives `window` the remembered mode.
    pub(crate) fn apply(&self, window: &Window) {
        if self.mode != WindowMode::Windowed {
            window.set_fullscreen(fullscreen(self.mode, window));
        }
    }

    /// The window's mode.
    pub(crate) fn mode(&self) -> WindowMode {
        self.mode
    }

    /// Whether the platform offers exclusive full screen.
    pub(crate) fn exclusive_offered(&self) -> bool {
        self.exclusive_offered
    }

    /// Gives `window` the next mode, and remembers it.
    pub(crate) fn switch(&mut self, window: &Window) {
        self.set(self.mode.next(self.exclusive_offered), window);
    }

    /// Gives `window` `mode`, as it is used on this platform, and
    /// remembers it. Nothing changes when it has that mode.
    pub(crate) fn set(&mut self, mode: WindowMode, window: &Window) {
        let mode = mode.offered(self.exclusive_offered);
        if mode == self.mode {
            return;
        }
        self.windowed.before_switch(self.mode, || Place {
            size: window.inner_size(),
            position: window.outer_position().ok(),
        });
        self.mode = mode;
        window.set_fullscreen(fullscreen(self.mode, window));
        if self.mode == WindowMode::Windowed {
            self.restore_windowed(window);
        }
        tracing::info!(mode = self.mode.name(), "the window mode changed");
        if let Some(path) = &self.path
            && let Err(error) = save(path, self.mode)
        {
            tracing::warn!(kind = ?error.kind(), "the window mode could not be remembered");
        }
    }
}

impl ModeSwitch {
    /// Gives a window that is windowed again its earlier place, or the
    /// default size when it never was windowed.
    fn restore_windowed(&self, window: &Window) {
        match self.windowed.saved() {
            Some(place) => {
                // The size comes with a later resize event; none to use here.
                let _ = window.request_inner_size(place.size);
                if let Some(position) = place.position {
                    window.set_outer_position(position);
                }
            }
            None => {
                let _ = window.request_inner_size(self.default_size);
            }
        }
    }
}

/// `winit` ignores exclusive full screen on Wayland.
#[cfg(target_os = "linux")]
fn exclusive_offered(event_loop: &ActiveEventLoop) -> bool {
    use winit::platform::wayland::ActiveEventLoopExtWayland;
    !event_loop.is_wayland()
}

#[cfg(not(target_os = "linux"))]
fn exclusive_offered(_: &ActiveEventLoop) -> bool {
    true
}

/// What `winit` is given for `mode` on the monitor of `window`.
fn fullscreen(mode: WindowMode, window: &Window) -> Option<Fullscreen> {
    let monitor = window.current_monitor();
    match mode {
        WindowMode::Windowed => None,
        WindowMode::FillScreen => Some(Fullscreen::Borderless(monitor)),
        WindowMode::Exclusive => Some(monitor.as_ref().and_then(exclusive).unwrap_or_else(|| {
            tracing::info!("no video mode for exclusive full screen; the window fills the screen");
            Fullscreen::Borderless(monitor)
        })),
    }
}

/// Exclusive full screen at the current video mode of `monitor`.
fn exclusive(monitor: &MonitorHandle) -> Option<Fullscreen> {
    let handles: Vec<_> = monitor.video_modes().collect();
    let modes: Vec<VideoMode> = handles
        .iter()
        .map(|handle| VideoMode {
            size: handle.size().into(),
            refresh_millihertz: handle.refresh_rate_millihertz(),
            bit_depth: handle.bit_depth(),
        })
        .collect();
    let index = current_video_mode(
        &modes,
        monitor.size().into(),
        monitor.refresh_rate_millihertz(),
    )?;
    handles.into_iter().nth(index).map(Fullscreen::Exclusive)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f11_goes_through_three_modes_where_exclusive_is_offered() {
        let mut mode = WindowMode::Windowed;
        let mut seen = Vec::new();
        for _ in 0..3 {
            mode = mode.next(true);
            seen.push(mode);
        }

        assert_eq!(
            seen,
            [
                WindowMode::FillScreen,
                WindowMode::Exclusive,
                WindowMode::Windowed
            ]
        );
    }

    #[test]
    fn f11_skips_exclusive_where_it_is_not_offered() {
        assert_eq!(WindowMode::Windowed.next(false), WindowMode::FillScreen);
        assert_eq!(WindowMode::FillScreen.next(false), WindowMode::Windowed);
        assert_eq!(WindowMode::Exclusive.next(false), WindowMode::Windowed);
    }

    #[test]
    fn a_remembered_exclusive_mode_fills_the_screen_where_it_is_not_offered() {
        assert_eq!(WindowMode::Exclusive.offered(false), WindowMode::FillScreen);
        assert_eq!(WindowMode::Exclusive.offered(true), WindowMode::Exclusive);
        assert_eq!(WindowMode::Windowed.offered(false), WindowMode::Windowed);
    }

    fn place(width: u32) -> Place {
        Place {
            size: PhysicalSize::new(width, 720),
            position: Some(PhysicalPosition::new(40, 30)),
        }
    }

    #[test]
    fn the_place_before_full_screen_is_the_one_kept() {
        let mut windowed = WindowedPlace::default();

        windowed.before_switch(WindowMode::Windowed, || place(1280));
        // Fill the screen, then exclusive: the full-screen size is not kept.
        windowed.before_switch(WindowMode::FillScreen, || place(2560));
        windowed.before_switch(WindowMode::Exclusive, || place(2560));

        assert_eq!(windowed.saved(), Some(place(1280)));
    }

    #[test]
    fn a_window_that_started_full_screen_has_no_place() {
        let mut windowed = WindowedPlace::default();

        windowed.before_switch(WindowMode::FillScreen, || place(2560));

        assert_eq!(windowed.saved(), None);
    }

    #[test]
    fn each_mode_is_written_and_read_back() {
        for mode in [
            WindowMode::Windowed,
            WindowMode::FillScreen,
            WindowMode::Exclusive,
        ] {
            assert_eq!(parse(&text(mode)), Some(mode));
        }
        assert_eq!(text(WindowMode::FillScreen), "mode = \"fill_screen\"\n");
    }

    #[test]
    fn other_text_is_no_mode() {
        assert_eq!(parse("mode = \"maximised\"\n"), None);
        assert_eq!(parse("not toml ="), None);
        assert_eq!(parse(""), None);
    }

    const FHD_60: VideoMode = VideoMode {
        size: (1920, 1080),
        refresh_millihertz: 60_000,
        bit_depth: 24,
    };

    #[test]
    fn the_current_video_mode_is_the_deepest_with_the_monitors_size_and_rate() {
        let deeper = VideoMode {
            bit_depth: 32,
            ..FHD_60
        };
        let faster = VideoMode {
            refresh_millihertz: 144_000,
            ..FHD_60
        };
        let smaller = VideoMode {
            size: (1280, 720),
            ..FHD_60
        };
        let modes = [smaller, FHD_60, faster, deeper];

        assert_eq!(
            current_video_mode(&modes, (1920, 1080), Some(60_000)),
            Some(3)
        );
        assert_eq!(
            current_video_mode(&modes, (1920, 1080), Some(144_000)),
            Some(2)
        );
    }

    #[test]
    fn no_listed_mode_of_the_monitors_size_gives_none() {
        assert_eq!(
            current_video_mode(&[FHD_60], (2560, 1440), Some(60_000)),
            None
        );
        assert_eq!(current_video_mode(&[], (1920, 1080), None), None);
    }

    /// A folder in the temporary folder of the system that does not exist,
    /// removed when this is dropped.
    struct NewFolder(PathBuf);

    impl NewFolder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "seriousx-window-mode-{}-{name}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for NewFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_missing_file_gives_windowed() {
        let folder = NewFolder::new("missing");

        assert_eq!(load(&state_file(&folder.0)), WindowMode::Windowed);
    }

    #[test]
    fn an_invalid_file_gives_windowed() {
        let folder = NewFolder::new("invalid");
        let path = state_file(&folder.0);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "mode = 3").unwrap();

        assert_eq!(load(&path), WindowMode::Windowed);
    }

    #[test]
    fn a_saved_mode_is_loaded_and_no_temporary_file_is_left() {
        let folder = NewFolder::new("saved");
        let path = state_file(&folder.0);

        save(&path, WindowMode::FillScreen).unwrap();
        save(&path, WindowMode::Exclusive).unwrap();

        assert_eq!(load(&path), WindowMode::Exclusive);
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, [FILE_NAME]);
    }

    #[cfg(unix)]
    #[test]
    fn the_state_folder_is_the_users_alone() {
        use std::os::unix::fs::PermissionsExt;
        let folder = NewFolder::new("mode");
        let path = state_file(&folder.0);

        save(&path, WindowMode::Windowed).unwrap();

        let mode = fs::metadata(path.parent().unwrap())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, FOLDER_MODE);
    }
}
