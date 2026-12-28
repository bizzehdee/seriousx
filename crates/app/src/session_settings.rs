//! The settings window over the video of a session started from the UI
//! (#163): its draft, the folder chooser and the controller reading that it
//! opened, and what its actions do. The caller applies a save.

use std::{path::PathBuf, time::Instant};

use seriousx_input::PadInput;
use tokio::sync::oneshot;

use crate::{
    button_reader::{self, ButtonReader, read_buttons},
    config_edit::{self, SaveError, Settings},
    folder_chooser::FolderPick,
    key_bindings::Binding,
    settings_screen::{SettingsAction, SettingsDraft},
    theme,
    window_mode::WindowMode,
};

/// The share of the video's height that the panel takes, and the widest it
/// is, in points.
const SHARE_OF_HEIGHT: f32 = 0.86;
const WIDEST: f32 = 1168.0;
/// The space between the panel and the video's sides.
const SIDES: f32 = 24.0;
/// The space inside the panel's edge.
const PANEL_MARGIN: f32 = 24.0;

/// How the window closed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Closed {
    Cancelled,
    /// The settings and the window mode were saved, and are to be applied.
    /// Boxed, as the settings are large beside the other ending.
    Saved(Box<Settings>, WindowMode),
}

/// The settings window while it is open over the video.
pub(crate) struct SessionSettings {
    draft: SettingsDraft,
    /// The configuration file that Save writes; none when the system names
    /// no folder for it.
    path: Option<PathBuf>,
    /// The folder of the data of the session's account, if there is one.
    account: Option<PathBuf>,
    /// The folder chooser, while it is open: the folder chosen, or none.
    chosen: Option<oneshot::Receiver<Option<PathBuf>>>,
    /// The controller that the remapping shows, while it reads its buttons.
    reader: Option<ButtonReader>,
}

impl SessionSettings {
    pub(crate) fn new(draft: SettingsDraft, path: Option<PathBuf>) -> Self {
        Self {
            draft,
            path,
            account: None,
            chosen: None,
            reader: None,
        }
    }

    /// "Clear library" clears what `folder` keeps of the account.
    pub(crate) fn of_account(mut self, folder: Option<PathBuf>) -> Self {
        self.account = folder;
        self
    }

    /// Takes the names of the controllers listed last (#241).
    pub(crate) fn take_controllers(&mut self, names: Vec<String>) {
        self.draft.take_controllers(names);
    }

    /// Takes what arrived since the last frame, at `now`: how the setting
    /// of a key ended, the folder chosen, and the controller buttons
    /// pressed. Reads the buttons of the controller that the remapping
    /// shows, and stops reading when it no longer shows one.
    pub(crate) fn take_arrivals(&mut self, captured: Option<Option<Binding>>, now: Instant) {
        if let Some(binding) = captured {
            self.draft.take_binding(binding);
        }
        if let Some(chosen) = &mut self.chosen {
            match chosen.try_recv() {
                Ok(folder) => {
                    self.chosen = None;
                    // Never the path: it can hold the user's name.
                    tracing::info!(chosen = folder.is_some(), "the folder chooser closed");
                    if let Some(folder) = folder {
                        self.draft.take_folder(&folder);
                    }
                }
                Err(oneshot::error::TryRecvError::Empty) => {}
                Err(oneshot::error::TryRecvError::Closed) => self.chosen = None,
            }
        }
        let wanted = self.draft.read_controller();
        if self
            .reader
            .as_ref()
            .map(|reader| reader.controller.as_str())
            != wanted
        {
            self.reader = wanted.map(|controller| read_buttons(controller.to_owned()));
        }
        if let Some(reader) = &mut self.reader {
            while let Some(told) = reader.try_told() {
                button_reader::log_told(told, self.draft.waiting());
                self.draft.take_told(told, now);
            }
        }
    }

    /// Draws the window in the middle of the video. Gives what the user
    /// asked.
    pub(crate) fn show(&mut self, ui: &egui::Ui) -> Option<SettingsAction> {
        let context = ui.ctx();
        let video = context.content_rect().size();
        let size = egui::vec2(
            (video.x - 2.0 * SIDES).min(WIDEST) - 2.0 * PANEL_MARGIN,
            video.y * SHARE_OF_HEIGHT - 2.0 * PANEL_MARGIN,
        );
        egui::Area::new(egui::Id::unique("session settings"))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(context, |ui| {
                theme::over_video()
                    .inner_margin(PANEL_MARGIN)
                    .show(ui, |ui| {
                        // The draft scrolls its rows within this, above its
                        // buttons (#223).
                        ui.set_min_size(size);
                        ui.set_max_size(size);
                        self.draft.show(ui)
                    })
                    .inner
            })
            .inner
    }

    /// Does `action`. The folder chooser opens with `open_chooser`, given
    /// the folder it opens at. Gives how the window closed, if it did.
    pub(crate) fn act(
        &mut self,
        action: SettingsAction,
        open_chooser: impl FnOnce(Option<PathBuf>) -> FolderPick,
    ) -> Option<Closed> {
        match action {
            SettingsAction::Save(settings, mode) => match self.save(&settings) {
                Ok(()) => {
                    tracing::info!("the settings were saved in a session");
                    return Some(Closed::Saved(settings, mode));
                }
                Err(failure) => self.draft.failure = Some(failure.into()),
            },
            SettingsAction::Refused(failure) => self.draft.failure = Some(failure),
            // A second press while the chooser is open is ignored.
            SettingsAction::PickFolder if self.chosen.is_none() => {
                tracing::info!("the folder chooser opened");
                let pick = open_chooser(self.draft.folder_to_open());
                let (sender, chosen) = oneshot::channel();
                // On the draw thread's runtime, which runs it between frames.
                tokio::spawn(async move {
                    let folder = pick.await;
                    // The window has closed when nothing waits for it.
                    let _ = sender.send(folder);
                });
                self.chosen = Some(chosen);
            }
            SettingsAction::PickFolder => {}
            SettingsAction::TestMotor(motor) => {
                if let Some(reader) = &self.reader {
                    reader.test(motor);
                }
            }
            SettingsAction::CaptureKey(action) => self.draft.capturing = Some(action),
            SettingsAction::ClearLibrary => {
                if let Some(folder) = &self.account {
                    crate::library::clear_kept(folder);
                }
            }
            // Not offered in a session, which runs on the account.
            SettingsAction::SignOut | SettingsAction::Accounts => {}
            SettingsAction::Cancel => return Some(Closed::Cancelled),
        }
        None
    }

    fn save(&self, settings: &Settings) -> Result<(), &'static str> {
        let path = self
            .path
            .as_deref()
            .ok_or_else(|| SaveError::Unwritable.line())?;
        config_edit::save(path, settings).map_err(|error| error.line())
    }

    /// Whether a key's binding is being set by pressing it.
    pub(crate) fn capturing(&self) -> bool {
        self.draft.capturing.is_some()
    }

    /// Whether a key or mouse button is waited for, for the virtual pad.
    pub(crate) fn capturing_pad(&self) -> bool {
        self.draft.capturing_pad()
    }

    /// Takes the key or mouse button pressed for the virtual pad, when one
    /// arrived: the input, or none when the wait was cancelled.
    pub(crate) fn take_pad_arrival(&mut self, captured: Option<Option<PadInput>>) {
        if let Some(input) = captured {
            self.draft.take_pad_input(input);
        }
    }

    /// Whether the remapping waits for a controller button, which holds the
    /// session's controller back from the console.
    pub(crate) fn waits_for_press(&self) -> bool {
        self.draft.waiting().is_some()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::{
        config::ScalingFilterSetting,
        key_bindings::ClientAction,
        settings_screen::{Offered, Target},
    };

    fn draft() -> SettingsDraft {
        SettingsDraft::new(&Settings::default(), draft_offer())
    }

    fn draft_offer() -> Offered {
        Offered {
            controllers: Vec::new(),
            window_mode: WindowMode::Windowed,
            exclusive_offered: false,
            decoders: Vec::new(),
            renderers: Vec::new(),
            cloud_regions: Vec::new(),
        }
    }

    /// The settings window over the video, drawn in a window `width` by
    /// `height`, with the remap view open when `remap`.
    fn window_texts(width: f32, height: f32, remap: bool) -> Vec<(String, egui::Rect)> {
        window_texts_of(draft(), width, height, remap)
    }

    fn window_texts_of(
        mut draft: SettingsDraft,
        width: f32,
        height: f32,
        remap: bool,
    ) -> Vec<(String, egui::Rect)> {
        if remap {
            draft.open_remap();
        }
        let mut window = SessionSettings::new(draft, None);
        crate::settings_screen::tests::texts_in_window(width, height, |ui| {
            window.show(ui);
        })
    }

    #[test]
    fn the_buttons_show_in_the_default_window() {
        use crate::settings_screen::tests::drawn_inside;

        let texts = window_texts(1280.0, 720.0, false);
        drawn_inside(&texts, "Save", 1280.0, 720.0);
        drawn_inside(&texts, "Cancel", 1280.0, 720.0);
        let texts = window_texts(1280.0, 720.0, true);
        drawn_inside(&texts, "Back", 1280.0, 720.0);
        let pad = SettingsDraft::new(
            &Settings {
                input_device: Some(seriousx_input::DeviceChoice::VIRTUAL_PAD_NAME.to_owned()),
                ..Settings::default()
            },
            draft_offer(),
        );
        let texts = window_texts_of(pad, 1280.0, 720.0, true);
        drawn_inside(&texts, "Mouse sensitivity", 1280.0, 720.0);
        drawn_inside(&texts, "Back", 1280.0, 720.0);
    }

    #[test]
    fn the_buttons_are_at_the_bottom_of_a_tall_window() {
        use crate::settings_screen::tests::drawn_inside;

        let texts = window_texts(1280.0, 2400.0, false);
        let save = drawn_inside(&texts, "Save", 1280.0, 2400.0);
        assert!(save.top() > 2400.0 * 0.8, "{save:?}");
    }

    #[test]
    fn a_press_on_the_background_shows_nothing() {
        let size = egui::vec2(1280.0, 720.0);
        let mut window = SessionSettings::new(draft(), None);

        theme::testing::only_controls_look_pressed(size, |ui| {
            window.show(ui);
        });
    }

    fn no_chooser(_: Option<PathBuf>) -> FolderPick {
        unreachable!("no folder chooser is opened")
    }

    /// A configuration file in the system's temporary folder that does not
    /// exist yet, removed when this is dropped.
    struct NewFile(PathBuf);

    impl NewFile {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "seriousx-session-settings-{}-{name}.toml",
                std::process::id()
            ));
            let _ = fs::remove_file(&path);
            Self(path)
        }
    }

    impl Drop for NewFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn a_save_writes_the_file_and_gives_the_settings_to_apply() {
        let file = NewFile::new("save");
        let mut window = SessionSettings::new(draft(), Some(file.0.clone()));
        let settings = Settings {
            scaling_filter: Some(ScalingFilterSetting::Lanczos3),
            ..Settings::default()
        };

        let closed = window.act(
            SettingsAction::Save(Box::new(settings.clone()), WindowMode::FillScreen),
            no_chooser,
        );

        assert_eq!(
            closed,
            Some(Closed::Saved(Box::new(settings), WindowMode::FillScreen))
        );
        let text = fs::read_to_string(&file.0).unwrap();
        assert!(text.contains("scaling_filter = \"lanczos3\""), "{text}");
    }

    #[test]
    fn a_save_with_no_file_keeps_the_window_open_with_why() {
        let mut window = SessionSettings::new(draft(), None);

        let closed = window.act(
            SettingsAction::Save(Box::default(), WindowMode::Windowed),
            no_chooser,
        );

        assert_eq!(closed, None);
        assert_eq!(
            window.draft.failure,
            Some(SaveError::Unwritable.line().into())
        );
    }

    #[test]
    fn a_refused_save_keeps_the_window_open_with_why() {
        let file = NewFile::new("refused");
        let mut window = SessionSettings::new(draft(), Some(file.0.clone()));

        let closed = window.act(
            SettingsAction::Refused("The recordings folder does not exist.".into()),
            no_chooser,
        );

        assert_eq!(closed, None);
        assert_eq!(
            window.draft.failure,
            Some("The recordings folder does not exist.".into())
        );
        assert!(!file.0.exists());
    }

    #[test]
    fn cancel_closes_the_window_and_writes_nothing() {
        let file = NewFile::new("cancel");
        let mut window = SessionSettings::new(draft(), Some(file.0.clone()));

        let closed = window.act(SettingsAction::Cancel, no_chooser);

        assert_eq!(closed, Some(Closed::Cancelled));
        assert!(!file.0.exists());
    }

    #[test]
    fn a_key_being_set_is_captured_until_its_end_arrives() {
        let mut window = SessionSettings::new(draft(), None);

        window.act(
            SettingsAction::CaptureKey(ClientAction::ShowOverlay),
            no_chooser,
        );
        assert!(window.capturing());

        let f4 = Binding::try_from("F4".to_owned()).unwrap();
        window.take_arrivals(Some(Some(f4)), Instant::now());

        assert!(!window.capturing());
        assert_eq!(window.draft.keys.of(ClientAction::ShowOverlay), f4);
    }

    #[test]
    fn the_controller_is_held_only_while_a_press_is_waited_for() {
        let mut draft = draft();
        draft.open_remap();
        let mut window = SessionSettings::new(draft, None);
        assert!(!window.waits_for_press());

        if let Some(remap) = &mut window.draft.remap {
            remap.waiting = Some(Target::Nothing);
        }

        assert!(window.waits_for_press());
    }
}
