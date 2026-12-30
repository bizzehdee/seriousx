//! The settings screen: the client's options, changed and saved from the
//! console picker. The file and the window are changed by the caller.

use std::{
    borrow::Cow,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use seriousx_input::DeviceChoice;

use seriousx_input::{
    ALL_BUTTONS, Button, ButtonMap, ButtonMaps, Motor, MouseButton, PadInput, PadMap, PadTarget,
    RumbleReach, Stick,
};
use seriousx_transport::ReceiveBuffer;

use crate::{
    about,
    button_reader::Told,
    cloud_region_name,
    config::{
        CatchUpSetting, CloudGames, CloudRegion, EndCombination, EndHold, PresentModeSetting,
        Profile, Profiles, RelayPort, ReplaySeconds, ResolutionSetting, ScalingFilterSetting,
        SessionStart, ViewModeSetting, Volume,
    },
    config_edit::Settings,
    controller_outline,
    key_bindings::{Binding, ClientAction, KeyBindings},
    phone,
    release_check::{self, Version},
    setting_effect::{self, Setting},
    store_country::StoreCountry,
    text::{self, Language},
    theme,
    window_mode::WindowMode,
    window_title::DASHBOARD_ID,
};

/// The widest a value's list is drawn, in points.
const VALUE_WIDTH: f32 = 320.0;
/// The width of the list of sections, in points.
const SECTIONS_WIDTH: f32 = 200.0;

/// The program and its version, beneath the list of sections (#254).
pub(crate) const VERSION: &str = concat!("SeriousX ", env!("CARGO_PKG_VERSION"));
/// The width of what stands beside the controller's outline, and the width
/// from which it stands there.
const REMAP_SIDE_WIDTH: f32 = 340.0;
const SIDE_BY_SIDE: f32 = 840.0;
/// The least height of the scrolling rows, however small the window.
const MIN_ROWS_HEIGHT: f32 = 120.0;
/// The space above the buttons beneath the rows.
const BUTTONS_SPACE: f32 = 12.0;
/// The space above a failure beneath the rows.
const FAILURE_SPACE: f32 = 8.0;

/// How long the outline shows a controller button pressed.
const PRESS_SHOWN: Duration = Duration::from_millis(1200);

/// The narrowest a binding's button is drawn, in points.
const KEY_WIDTH: f32 = 200.0;

/// Which input the client follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum InputPick {
    FirstController,
    KeyboardMouse,
    VirtualPad,
    /// A controller by its name.
    Named(String),
}

impl InputPick {
    /// The pick that the stored `input_device` names.
    pub(crate) fn of(name: Option<&str>) -> Self {
        match name {
            None => Self::FirstController,
            Some(DeviceChoice::KEYBOARD_MOUSE_NAME) => Self::KeyboardMouse,
            Some(DeviceChoice::VIRTUAL_PAD_NAME) => Self::VirtualPad,
            Some(name) => Self::Named(name.to_owned()),
        }
    }

    /// The `input_device` that stores this pick.
    fn stored(&self) -> Option<String> {
        match self {
            Self::FirstController => None,
            Self::KeyboardMouse => Some(DeviceChoice::KEYBOARD_MOUSE_NAME.to_owned()),
            Self::VirtualPad => Some(DeviceChoice::VIRTUAL_PAD_NAME.to_owned()),
            Self::Named(name) => Some(name.clone()),
        }
    }

    /// The device that the session follows for this pick.
    pub(crate) fn choice(&self) -> DeviceChoice {
        match self {
            Self::FirstController => DeviceChoice::FirstController,
            Self::KeyboardMouse => DeviceChoice::KeyboardMouse,
            Self::VirtualPad => DeviceChoice::VirtualPad,
            Self::Named(name) => DeviceChoice::Named(name.clone()),
        }
    }
}

/// The parts that the settings are shown in, one at a time (#221).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Section {
    #[default]
    Video,
    Sound,
    Input,
    Keys,
    Recording,
    Network,
    Session,
    Account,
    About,
}

impl Section {
    /// Every section, in the order they are listed.
    pub(crate) const ALL: [Self; 9] = [
        Self::Video,
        Self::Sound,
        Self::Input,
        Self::Keys,
        Self::Recording,
        Self::Network,
        Self::Session,
        Self::Account,
        Self::About,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Video => text::settings_video(),
            Self::Sound => text::settings_sound(),
            Self::Input => text::settings_input(),
            Self::Keys => text::settings_keys(),
            Self::Recording => text::settings_recording(),
            Self::Network => text::settings_network(),
            Self::Session => text::settings_session(),
            Self::Account => text::settings_account(),
            Self::About => text::settings_about(),
        }
    }
}

/// The options as the screen shows and changes them, and what it lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SettingsDraft {
    /// The section shown.
    pub(crate) section: Section,
    /// The settings and the window mode as the screen opened with them.
    pub(crate) opened: Option<Box<(Settings, WindowMode)>>,
    pub(crate) input: InputPick,
    /// The connected controllers, as listed last.
    pub(crate) controllers: Vec<String>,
    pub(crate) window_mode: WindowMode,
    pub(crate) exclusive_offered: bool,
    pub(crate) decoder: Option<String>,
    pub(crate) decoders: Vec<&'static str>,
    pub(crate) renderer: Option<String>,
    pub(crate) renderers: Vec<&'static str>,
    pub(crate) present_mode: PresentModeSetting,
    /// How the picture is scaled to the window.
    pub(crate) scaling_filter: ScalingFilterSetting,
    /// How the sound catches up when it is late.
    pub(crate) audio_catch_up: CatchUpSetting,
    /// The volume in percent, and whether the sound is muted while the
    /// window is not focused (#215).
    pub(crate) volume: u8,
    pub(crate) mute_unfocused: bool,
    /// Whether the poor connection warning shows (#216).
    pub(crate) connection_warning: bool,
    /// Whether a notice tells of an unlocked achievement (#260).
    pub(crate) achievement_notice: bool,
    /// Whether the desktop is told when an install ends, and when a friend
    /// comes online (#258).
    pub(crate) notify_installs: bool,
    pub(crate) notify_friends: bool,
    /// Whether a newer release is looked for (#218), and what is stored.
    pub(crate) check_releases: bool,
    pub(crate) stored_check: Option<bool>,
    /// The release that is newer than this build, when one is known.
    pub(crate) newer_release: Option<Version>,
    /// The window's language; none for the system's (#243).
    pub(crate) language: Option<Language>,
    /// Whether "Clear library" was pressed since the screen opened (#212).
    pub(crate) library_cleared: bool,
    /// The socket's receive buffer, in KiB (#194).
    pub(crate) receive_buffer_kib: u32,
    /// The region of the cloud servers, and the names of those offered with
    /// the last cloud token (#238).
    pub(crate) cloud_region: CloudRegion,
    /// How the library shows the cloud's games (#246).
    pub(crate) cloud_games: CloudGames,
    /// The country of the store's prices; the system's for none (#291).
    pub(crate) store_country: Option<StoreCountry>,
    pub(crate) cloud_regions: Vec<String>,
    /// Whether each session relays the stream to OBS, and to which port
    /// (#206).
    pub(crate) relay: bool,
    pub(crate) relay_port: u16,
    /// Whether each session keeps an instant replay, and its length in
    /// seconds (#207).
    pub(crate) replay: bool,
    pub(crate) replay_seconds: u16,
    /// The highest stream resolution.
    pub(crate) max_resolution: ResolutionSetting,
    /// How the picture is placed in the window (#269).
    pub(crate) view_mode: ViewModeSetting,
    /// When the picker starts a session by itself.
    pub(crate) session_start: SessionStart,
    /// The recordings folder as typed; empty for the Videos folder.
    pub(crate) folder: String,
    /// The screenshots folder as typed; empty for the Pictures folder
    /// (#208).
    pub(crate) screenshots_folder: String,
    /// The field the folder chooser fills when it answers.
    pub(crate) picking: FolderField,
    /// The buttons of the end-session combination as toggled, as bits of
    /// `Button`, checked on Save (#210).
    pub(crate) end_buttons: u16,
    /// How long the combination is held, in seconds (#239).
    pub(crate) end_hold: u8,
    /// Whether the console is turned off after a session the user ended
    /// (#211).
    pub(crate) turn_off_after: bool,
    pub(crate) keys: KeyBindings,
    /// The action whose binding is being set by pressing it.
    pub(crate) capturing: Option<ClientAction>,
    /// The controllers' mappings; a controller at the default has none.
    pub(crate) button_maps: ButtonMaps,
    /// The remapping of a controller's buttons, while it is shown.
    pub(crate) remap: Option<Remap>,
    /// The virtual pad's mapping (#202).
    pub(crate) virtual_pad: PadMap,
    /// Why the last save failed.
    pub(crate) failure: Option<Cow<'static, str>>,
    /// The settings the client runs with, in a session; none from the
    /// picker. A setting that waits for the next session or start is
    /// marked once the draft differs from them (#163).
    pub(crate) session: Option<Settings>,
    /// The settings of each game, as stored (#214).
    pub(crate) profiles: Profiles,
    /// The game that runs, by title ID, in a session; none outside one or
    /// with the dashboard.
    pub(crate) game: Option<String>,
    /// Whether the controller buttons, the virtual pad and the scaling
    /// filter shown are the game's own.
    pub(crate) for_game: bool,
    /// The normal values of those three settings, put back when the switch
    /// is turned off and kept while it is on.
    pub(crate) normal: Normal,
}

/// The normal values of the settings a game's profile holds (#214).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Normal {
    scaling_filter: ScalingFilterSetting,
    button_maps: ButtonMaps,
    virtual_pad: PadMap,
}

/// `maps` without the controllers whose mapping is the default.
fn without_defaults(maps: &ButtonMaps) -> ButtonMaps {
    maps.iter()
        .filter(|(_, map)| !map.is_default())
        .map(|(name, map)| (name.clone(), *map))
        .collect()
}

/// A field of the screen that the folder chooser can fill.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum FolderField {
    #[default]
    Recordings,
    /// The screenshots folder (#208).
    Screenshots,
}

/// What a click on the outline waits to give a controller button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// The console button that the controller button pressed will send.
    Sends(Button),
    /// The controller button pressed will send nothing.
    Nothing,
}

/// The remapping of one controller's buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Remap {
    /// The controller whose mapping is shown; none when no controller is
    /// connected or mapped.
    pub(crate) controller: Option<String>,
    /// What the next controller button pressed is set to, while waiting.
    pub(crate) waiting: Option<Target>,
    /// The controller button pressed last, and when, which the outline
    /// shows for a moment.
    pub(crate) last_press: Option<(Button, Instant)>,
    /// The motors of the controller that a test reaches, once its reader
    /// has told; none while it is not connected (#230).
    pub(crate) reach: Option<RumbleReach>,
    /// Whether the virtual pad is shown in place of a controller (#202).
    pub(crate) pad: bool,
    /// The part of the virtual pad that the next key or mouse button
    /// pressed is set to, while waiting.
    pub(crate) pad_waiting: Option<PadTarget>,
}

/// What the user asked of the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SettingsAction {
    /// Save these options and this window mode.
    /// Boxed, as the settings are large beside the other actions.
    Save(Box<Settings>, WindowMode),
    /// Why the options cannot be saved as they are.
    Refused(Cow<'static, str>),
    /// Choose a folder in the system's folder chooser, for the field
    /// [`SettingsDraft::picking`] names.
    PickFolder,
    /// Run this motor of the controller that the remapping shows (#230).
    TestMotor(Motor),
    /// Set the binding of this action by pressing it.
    CaptureKey(ClientAction),
    /// Delete the library's kept games and art, at once (#212).
    ClearLibrary,
    /// Sign out, as the user confirmed.
    SignOut,
    /// Open the list of accounts (#286).
    Accounts,
    Cancel,
}

/// What the screen lists besides the stored options.
pub(crate) struct Offered {
    pub(crate) controllers: Vec<String>,
    pub(crate) window_mode: WindowMode,
    pub(crate) exclusive_offered: bool,
    pub(crate) decoders: Vec<&'static str>,
    pub(crate) renderers: Vec<&'static str>,
    /// The names of the cloud's regions (#238).
    pub(crate) cloud_regions: Vec<String>,
}

impl SettingsDraft {
    /// The draft of the stored `settings`.
    pub(crate) fn new(settings: &Settings, offered: Offered) -> Self {
        let mut draft = Self {
            section: Section::default(),
            opened: None,
            input: InputPick::of(settings.input_device.as_deref()),
            controllers: offered.controllers,
            window_mode: offered.window_mode,
            exclusive_offered: offered.exclusive_offered,
            decoder: settings.decoder.clone(),
            decoders: offered.decoders,
            renderer: settings.renderer.clone(),
            renderers: offered.renderers,
            present_mode: settings
                .present_mode
                .unwrap_or(PresentModeSetting::NoTearing),
            session_start: settings.session_start.unwrap_or_default(),
            max_resolution: settings.max_resolution.unwrap_or_default(),
            view_mode: settings.view_mode.unwrap_or_default(),
            scaling_filter: settings.scaling_filter.unwrap_or_default(),
            audio_catch_up: settings.audio_catch_up.unwrap_or_default(),
            volume: settings.volume.unwrap_or_default().percent(),
            mute_unfocused: settings.mute_unfocused,
            connection_warning: !settings.connection_warning_off,
            achievement_notice: settings.achievement_notice,
            notify_installs: !settings.notify_installs_off,
            notify_friends: settings.notify_friends,
            check_releases: settings.check_releases.unwrap_or_default(),
            stored_check: settings.check_releases,
            newer_release: None,
            language: settings.language,
            library_cleared: false,
            receive_buffer_kib: settings.receive_buffer.unwrap_or_default().kib(),
            cloud_region: settings.cloud_region.clone(),
            cloud_games: settings.cloud_games,
            store_country: settings.store_country,
            cloud_regions: offered.cloud_regions,
            relay: settings.relay,
            relay_port: settings.relay_port.unwrap_or_default().number(),
            replay: settings.replay,
            replay_seconds: settings.replay_seconds.unwrap_or_default().seconds(),
            folder: settings
                .recordings_folder
                .as_ref()
                .map(|folder| folder.display().to_string())
                .unwrap_or_default(),
            screenshots_folder: settings
                .screenshots_folder
                .as_ref()
                .map(|folder| folder.display().to_string())
                .unwrap_or_default(),
            picking: FolderField::default(),
            end_buttons: settings.end_combination.unwrap_or_default().bits(),
            end_hold: settings.end_hold.unwrap_or_default().seconds(),
            turn_off_after: settings.turn_off_after,
            keys: settings.keys,
            capturing: None,
            button_maps: settings.button_maps.clone(),
            remap: None,
            virtual_pad: settings.virtual_pad.clone(),
            failure: None,
            session: None,
            profiles: settings.profiles.clone(),
            game: None,
            for_game: false,
            normal: Normal {
                scaling_filter: settings.scaling_filter.unwrap_or_default(),
                button_maps: settings.button_maps.clone(),
                virtual_pad: settings.virtual_pad.clone(),
            },
        };
        draft.opened = Some(Box::new((draft.values(), draft.window_mode)));
        draft
    }

    /// Whether anything that Save stores was changed since the screen
    /// opened.
    pub(crate) fn changed(&self) -> bool {
        self.opened
            .as_deref()
            .is_some_and(|(settings, mode)| *settings != self.values() || *mode != self.window_mode)
    }

    /// Opens the screen in a session in which the console runs the title
    /// `id` (#214). A game, not the dashboard, gets the switch; with a
    /// profile, the switch is on and the three settings show its values.
    pub(crate) fn in_game(&mut self, id: &str) {
        if id == DASHBOARD_ID {
            return;
        }
        self.game = Some(id.to_owned());
        if let Some(profile) = self.profiles.get(id) {
            self.for_game = true;
            self.scaling_filter = profile.scaling_filter.unwrap_or_default();
            self.button_maps = profile.button_maps.clone();
            self.virtual_pad = profile.virtual_pad.clone();
        }
    }

    /// Puts the normal values of the three settings back, as turning the
    /// switch off does.
    fn show_normal(&mut self) {
        self.scaling_filter = self.normal.scaling_filter;
        self.button_maps = self.normal.button_maps.clone();
        self.virtual_pad = self.normal.virtual_pad.clone();
    }

    /// The options to save, or why not; `is_dir` tells whether a folder
    /// exists.
    pub(crate) fn settings(
        &self,
        is_dir: impl Fn(&Path) -> bool,
    ) -> Result<Settings, Cow<'static, str>> {
        if let Some(path) = typed(&self.folder) {
            if !path.is_absolute() {
                return Err(text::settings_recordings_folder_whole_path().into());
            }
            if !is_dir(&path) {
                return Err(text::settings_recordings_folder_missing().into());
            }
        }
        if let Some(path) = typed(&self.screenshots_folder) {
            if !path.is_absolute() {
                return Err(text::settings_screenshots_folder_whole_path().into());
            }
            if !is_dir(&path) {
                return Err(text::settings_screenshots_folder_missing().into());
            }
        }
        EndCombination::new(&buttons_of(self.end_buttons))
            .map_err(|error| Cow::from(error.shown()))?;
        self.keys.check().map_err(|error| error.shown())?;
        // The software adapter has no video decoder of its own (T130's record).
        if seriousx_pipeline::is_software_renderer(self.renderer.as_deref())
            && self.decoder.as_deref() == Some(GPU_DECODER)
        {
            return Err(text::settings_software_renderer().into());
        }
        Ok(self.values())
    }

    /// The settings that the screen shows, unchecked. With the switch on,
    /// the three settings go into the game's profile and the normal ones
    /// stay; with it off, the game's profile is deleted (#214).
    fn values(&self) -> Settings {
        let shown = self.shown_values();
        let mut profiles = self.profiles.clone();
        match (&self.game, self.for_game) {
            (Some(id), true) => {
                profiles.insert(
                    id.clone(),
                    Profile {
                        scaling_filter: shown.scaling_filter,
                        button_maps: shown.button_maps.clone(),
                        virtual_pad: shown.virtual_pad.clone(),
                    },
                );
                Settings {
                    scaling_filter: (self.normal.scaling_filter != ScalingFilterSetting::default())
                        .then_some(self.normal.scaling_filter),
                    button_maps: without_defaults(&self.normal.button_maps),
                    virtual_pad: self.normal.virtual_pad.clone(),
                    profiles,
                    ..shown
                }
            }
            (Some(id), false) => {
                profiles.remove(id);
                Settings { profiles, ..shown }
            }
            (None, _) => Settings { profiles, ..shown },
        }
    }

    /// The settings as the screen shows them, the profiles as stored.
    fn shown_values(&self) -> Settings {
        Settings {
            keys: self.keys,
            button_maps: without_defaults(&self.button_maps),
            input_device: self.input.stored(),
            virtual_pad: self.virtual_pad.clone(),
            decoder: self.decoder.clone(),
            renderer: self.renderer.clone(),
            present_mode: Some(self.present_mode),
            recordings_folder: typed(&self.folder),
            screenshots_folder: typed(&self.screenshots_folder),
            // The default is stored as no key.
            end_combination: EndCombination::new(&buttons_of(self.end_buttons))
                .ok()
                .filter(|combination| *combination != EndCombination::default()),
            end_hold: EndHold::new(self.end_hold).filter(|hold| *hold != EndHold::default()),
            turn_off_after: self.turn_off_after,
            max_resolution: (self.max_resolution != ResolutionSetting::default())
                .then_some(self.max_resolution),
            view_mode: (self.view_mode != ViewModeSetting::default()).then_some(self.view_mode),
            scaling_filter: (self.scaling_filter != ScalingFilterSetting::default())
                .then_some(self.scaling_filter),
            audio_catch_up: (self.audio_catch_up != CatchUpSetting::default())
                .then_some(self.audio_catch_up),
            // The default is stored as no key.
            volume: Volume::new(self.volume).filter(|volume| *volume != Volume::default()),
            mute_unfocused: self.mute_unfocused,
            connection_warning_off: !self.connection_warning,
            achievement_notice: self.achievement_notice,
            notify_installs_off: !self.notify_installs,
            notify_friends: self.notify_friends,
            // Not asked yet stays so, unless the user chose here.
            check_releases: (self.check_releases || self.stored_check.is_some())
                .then_some(self.check_releases),
            language: self.language,
            profiles: self.profiles.clone(),
            cloud_region: self.cloud_region.clone(),
            cloud_games: self.cloud_games,
            store_country: self.store_country,
            receive_buffer: ReceiveBuffer::from_kib(self.receive_buffer_kib)
                .filter(|size| *size != ReceiveBuffer::default()),
            relay: self.relay,
            relay_port: RelayPort::new(self.relay_port)
                .filter(|port| *port != RelayPort::default()),
            replay: self.replay,
            replay_seconds: ReplaySeconds::new(self.replay_seconds)
                .filter(|seconds| *seconds != ReplaySeconds::default()),
            // The default is stored as no key.
            session_start: (self.session_start != SessionStart::default())
                .then_some(self.session_start),
        }
    }

    /// The settings that wait, in a session, for the next session or the
    /// next start; none from the picker.
    fn waits(&self) -> Vec<Setting> {
        self.session
            .as_ref()
            .map(|running| setting_effect::waiting(&self.values(), running))
            .unwrap_or_default()
    }

    /// The controllers whose mapping can be shown: those connected,
    /// then those with a stored mapping.
    pub(crate) fn remap_controllers(&self) -> Vec<String> {
        let mut names = self.controllers.clone();
        for name in self.button_maps.keys() {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        names
    }

    /// Takes the names of the connected controllers, which are listed while
    /// the screen is open (#241). A remapping that had no controller to
    /// show takes the first.
    pub(crate) fn take_controllers(&mut self, names: Vec<String>) {
        self.controllers = names;
        let first = self.remap_controllers().into_iter().next();
        if let Some(remap) = &mut self.remap
            && remap.controller.is_none()
        {
            remap.controller = first;
        }
    }

    /// Shows the remapping: of the input device's controller when it names
    /// one, else of the first listed.
    pub(crate) fn open_remap(&mut self) {
        let listed = self.remap_controllers();
        let controller = match &self.input {
            InputPick::Named(name) if listed.contains(name) => Some(name.clone()),
            _ => listed.into_iter().next(),
        };
        self.remap = Some(Remap {
            controller,
            waiting: None,
            last_press: None,
            reach: None,
            pad: self.input == InputPick::VirtualPad,
            pad_waiting: None,
        });
    }

    /// Whether a key or mouse button is waited for, to set a part of the
    /// virtual pad.
    pub(crate) fn capturing_pad(&self) -> bool {
        self.remap
            .as_ref()
            .is_some_and(|remap| remap.pad && remap.pad_waiting.is_some())
    }

    /// Takes the key or mouse button pressed for the part of the virtual pad
    /// waited for; none when the wait was cancelled. One of the client's
    /// own keys is refused, as the pad would never get it.
    pub(crate) fn take_pad_input(&mut self, input: Option<PadInput>) {
        let Some(remap) = &mut self.remap else {
            return;
        };
        let Some(target) = remap.pad_waiting.take() else {
            return;
        };
        let Some(input) = input else {
            return;
        };
        if let PadInput::Key(name) = &input
            && self.keys.act_on_key_alone(name)
        {
            self.failure = Some(text::remap_client_key().into());
            return;
        }
        self.virtual_pad.set(input, target);
        self.failure = None;
    }

    /// The mapping of `controller`, the default when it has none.
    pub(crate) fn map_of(&self, controller: &str) -> ButtonMap {
        self.button_maps
            .get(controller)
            .copied()
            .unwrap_or_default()
    }

    /// The controller whose buttons are read: the one shown, while the
    /// remapping is.
    pub(crate) fn read_controller(&self) -> Option<&str> {
        let remap = self.remap.as_ref().filter(|remap| !remap.pad)?;
        remap.controller.as_deref()
    }

    /// What a press is set to now, while one is waited for.
    pub(crate) fn waiting(&self) -> Option<Target> {
        self.remap.as_ref()?.waiting
    }

    /// Whether the outline shows a press at `now`.
    pub(crate) fn shows_press(&self, now: Instant) -> bool {
        self.remap
            .as_ref()
            .and_then(|remap| remap.last_press)
            .is_some_and(|(_, at)| now.duration_since(at) < PRESS_SHOWN)
    }

    /// Takes what the reader of the controller told at `now`; none means
    /// that the controllers could not be read.
    pub(crate) fn take_told(&mut self, told: Option<Told>, now: Instant) {
        match told {
            Some(Told::Pressed(button)) => self.take_press(Some(button), now),
            Some(Told::Reach(reach)) => {
                if let Some(remap) = &mut self.remap {
                    remap.reach = reach;
                }
            }
            None => {
                if let Some(remap) = &mut self.remap {
                    remap.reach = None;
                }
                self.take_press(None, now);
            }
        }
    }

    /// Takes a controller button pressed at `now`: the outline shows it,
    /// and, while a press is waited for, it is set to what was clicked.
    /// None means the controllers could not be read.
    pub(crate) fn take_press(&mut self, pressed: Option<Button>, now: Instant) {
        let Some(remap) = &mut self.remap else {
            return;
        };
        let Some(pressed) = pressed else {
            remap.waiting = None;
            self.failure = Some(text::settings_controllers_not_read().into());
            return;
        };
        remap.last_press = Some((pressed, now));
        let (Some(target), Some(controller)) = (remap.waiting.take(), remap.controller.clone())
        else {
            return;
        };
        let mut map = self.map_of(&controller);
        map.set(
            pressed,
            match target {
                Target::Sends(button) => Some(button),
                Target::Nothing => None,
            },
        );
        self.button_maps.insert(controller, map);
        self.failure = None;
    }

    /// A click on the outline or "Nothing": the next press is set to that.
    /// A second click on the same keeps waiting, so that a click taken
    /// twice cannot stop the wait; "Cancel" stops it.
    fn click(&mut self, target: Target) {
        if let Some(remap) = &mut self.remap {
            remap.waiting = Some(target);
        }
    }

    fn show_remap(&mut self, ui: &mut egui::Ui) -> Option<SettingsAction> {
        let listed = self.remap_controllers();
        let remap = self.remap.clone()?;
        // None for the virtual pad.
        let mut pick = (!remap.pad).then(|| remap.controller.clone());
        // The outline at the left, as large as it can be, and the rest at
        // the right, or beneath on a narrow window. The failure and the
        // buttons stay beneath both (#223).
        let area = ui.available_rect_before_wrap();
        let height = (area.height() - self.beneath_height(ui)).max(MIN_ROWS_HEIGHT);
        let area = egui::Rect::from_min_size(area.min, egui::vec2(area.width(), height));
        let (outline, side) = if area.width() >= SIDE_BY_SIDE {
            let (left, right) = area.split_left_right_at_x(area.right() - REMAP_SIDE_WIDTH);
            (left.with_max_x(left.right() - 24.0), right)
        } else {
            let (top, bottom) = area.split_top_bottom_at_fraction(0.6);
            (top, bottom.with_min_y(bottom.top() + 8.0))
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(outline), |ui| match &pick {
            Some(controller) => self.show_controller_outline(ui, controller.as_deref(), &remap),
            None => self.show_pad_outline(ui),
        });
        let before = pick.clone();
        let mut tested = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(side), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("remap rows")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    ui.heading(text::settings_controller_buttons());
                    self.remap_choice(ui, &listed, &mut pick);
                    match &before {
                        Some(controller) => {
                            self.controller_remap_rows(ui, controller.as_deref(), &remap);
                            tested = self.rumble_test(ui, controller.as_deref(), remap.reach);
                        }
                        None => self.pad_remap_rows(ui),
                    }
                });
        });
        if pick != before
            && let Some(shown) = &mut self.remap
        {
            shown.pad = pick.is_none();
            if let Some(controller) = &pick {
                shown.controller = controller.clone();
            }
            shown.waiting = None;
            shown.last_press = None;
            shown.reach = None;
            shown.pad_waiting = None;
        }
        ui.advance_cursor_after_rect(area);
        self.show_failure(ui);
        ui.add_space(BUTTONS_SPACE);
        match pick {
            Some(controller) => self.controller_remap_buttons(ui, controller),
            None => self.pad_remap_buttons(ui),
        }
        .or(tested.map(SettingsAction::TestMotor))
    }

    /// The list of what can be remapped: the controllers `listed` and the
    /// virtual pad, which is `pick` of none.
    fn remap_choice(
        &self,
        ui: &mut egui::Ui,
        listed: &[String],
        pick: &mut Option<Option<String>>,
    ) {
        egui::ComboBox::from_id_salt("remap controller")
            .width(ui.available_width().min(VALUE_WIDTH))
            .selected_text(match &*pick {
                Some(controller) => controller.clone().unwrap_or_default(),
                None => text::settings_virtual_pad().to_owned(),
            })
            .show_ui(ui, |ui| {
                for name in listed {
                    let text = if self.controllers.contains(name) {
                        name.clone()
                    } else {
                        text::settings_not_connected(name)
                    };
                    ui.selectable_value(pick, Some(Some(name.clone())), text);
                }
                ui.selectable_value(pick, None, text::settings_virtual_pad());
            });
    }

    /// The map that the controller `controller` has, or the default one.
    fn map_shown(&self, controller: Option<&str>) -> ButtonMap {
        controller.map(|name| self.map_of(name)).unwrap_or_default()
    }

    /// The button that the controller has just sent, while it is shown.
    fn press_shown(&self, remap: &Remap) -> Option<Button> {
        remap
            .last_press
            .filter(|_| self.shows_press(Instant::now()))
            .map(|(pressed, _)| pressed)
    }

    /// The outline of the controller `controller`, none when no controller
    /// is listed, as `remap` was when the frame began.
    fn show_controller_outline(
        &mut self,
        ui: &mut egui::Ui,
        controller: Option<&str>,
        remap: &Remap,
    ) {
        let map = self.map_shown(controller);
        let clicked = controller_outline::show(
            ui,
            &controller_outline::Shown {
                map: &map,
                waiting: match remap.waiting {
                    Some(Target::Sends(button)) => Some(button),
                    _ => None,
                },
                lit: self
                    .press_shown(remap)
                    .and_then(|pressed| map.sends(pressed)),
                enabled: controller.is_some(),
            },
        );
        if let Some(button) = clicked {
            self.click(Target::Sends(button));
        }
    }

    /// What stands beside the outline of the controller `controller`.
    fn controller_remap_rows(
        &mut self,
        ui: &mut egui::Ui,
        controller: Option<&str>,
        remap: &Remap,
    ) {
        let waiting = self.remap.as_ref().and_then(|remap| remap.waiting);
        ui.label(remap_line(
            controller,
            waiting,
            controller.is_some_and(|name| self.controllers.iter().any(|known| known == name)),
        ));
        if ui
            .add_enabled(
                controller.is_some(),
                egui::Button::selectable(waiting == Some(Target::Nothing), text::remap_nothing())
                    .fill(theme::RAISED),
            )
            .clicked()
        {
            self.click(Target::Nothing);
        }
        let map = self.map_shown(controller);
        if let Some(pressed) = self.press_shown(remap) {
            ui.label(match map.sends(pressed) {
                Some(sent) => text::remap_pressed(
                    controller_outline::label(pressed),
                    controller_outline::label(sent),
                ),
                None => text::remap_pressed_nothing(controller_outline::label(pressed)),
            });
        }
        let changes = map.changes();
        if !changes.is_empty() {
            let lines: Vec<String> = changes
                .into_iter()
                .map(|(from, to)| match to {
                    Some(to) => text::remap_sends(
                        controller_outline::label(from),
                        controller_outline::label(to),
                    ),
                    None => text::remap_sends_nothing(controller_outline::label(from)),
                })
                .collect();
            ui.label(lines.join(", "));
        }
    }

    /// The test of the motors of the controller `controller`, of which
    /// `reach` can be reached (#230). Gives the motor to run.
    fn rumble_test(
        &self,
        ui: &mut egui::Ui,
        controller: Option<&str>,
        reach: Option<RumbleReach>,
    ) -> Option<Motor> {
        let mut tested = None;
        ui.add_space(12.0);
        ui.label(theme::semibold(text::rumble_test(), theme::BODY));
        let body = !matches!(reach, None | Some(RumbleReach::Nothing));
        let triggers = reach == Some(RumbleReach::BodyAndTriggers);
        let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
        for (motors, enabled) in [
            (
                [
                    (Motor::Strong, text::rumble_strong()),
                    (Motor::Weak, text::rumble_weak()),
                ],
                body,
            ),
            (
                [
                    (Motor::LeftTrigger, text::rumble_left_trigger()),
                    (Motor::RightTrigger, text::rumble_right_trigger()),
                ],
                triggers,
            ),
        ] {
            ui.horizontal(|ui| {
                for (motor, text) in motors {
                    let button =
                        egui::Button::new(text).min_size(egui::vec2(width, theme::CONTROL));
                    if ui.add_enabled(enabled, button).clicked() {
                        tested = Some(motor);
                    }
                }
            });
        }
        let connected =
            controller.is_some_and(|name| self.controllers.iter().any(|known| known == name));
        if let Some(line) = rumble_line(connected, reach) {
            ui.label(theme::quiet(line));
        }
        tested
    }

    /// The buttons beneath the remapping of the controller `controller`.
    /// Gives what the user asked.
    fn controller_remap_buttons(
        &mut self,
        ui: &mut egui::Ui,
        controller: Option<String>,
    ) -> Option<SettingsAction> {
        let waiting = self.remap.as_ref().and_then(|remap| remap.waiting);
        let mut action = None;
        buttons_row(ui, |ui| {
            if ui.add(theme::main_button(text::button_save())).clicked() {
                action = Some(self.save_action());
            }
            if waiting.is_some()
                && ui.button(text::button_cancel()).clicked()
                && let Some(remap) = &mut self.remap
            {
                remap.waiting = None;
            }
            if ui
                .add_enabled(
                    controller.is_some(),
                    egui::Button::new(text::button_default()),
                )
                .clicked()
                && let Some(name) = &controller
            {
                self.button_maps.remove(name);
                if let Some(remap) = &mut self.remap {
                    remap.waiting = None;
                }
            }
            if ui.button(text::button_back()).clicked() {
                self.remap = None;
            }
        });
        action
    }

    /// The outline of the virtual pad (#202): click a part, then press a
    /// key or mouse button.
    fn show_pad_outline(&mut self, ui: &mut egui::Ui) {
        let clicked = controller_outline::show_pad(
            ui,
            &controller_outline::PadShown {
                map: &self.virtual_pad,
                waiting: self.remap.as_ref().and_then(|remap| remap.pad_waiting),
            },
        );
        if let (Some(target), Some(remap)) = (clicked, &mut self.remap) {
            remap.pad_waiting = Some(target);
        }
    }

    /// What stands beside the virtual pad's outline. A left click, which
    /// the screen takes itself, is a button while a part waits.
    fn pad_remap_rows(&mut self, ui: &mut egui::Ui) {
        let waiting = self.remap.as_ref().and_then(|remap| remap.pad_waiting);
        ui.label(pad_remap_line(waiting));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    waiting.is_some(),
                    egui::Button::new(text::controller_left_click()),
                )
                .clicked()
            {
                self.take_pad_input(Some(PadInput::Mouse(MouseButton::Left)));
            }
            if ui
                .add_enabled(waiting.is_some(), egui::Button::new(text::remap_nothing()))
                .clicked()
                && let Some(target) = self
                    .remap
                    .as_mut()
                    .and_then(|remap| remap.pad_waiting.take())
            {
                self.virtual_pad.set_inputs(target, Vec::new());
            }
        });
        ui.add_space(8.0);
        ui.label(text::remap_mouse_moves());
        let mut stick = self.virtual_pad.mouse();
        egui::ComboBox::from_id_salt("virtual pad stick")
            .width(ui.available_width().min(VALUE_WIDTH))
            .selected_text(stick_text(stick))
            .show_ui(ui, |ui| {
                for choice in [Stick::Left, Stick::Right] {
                    ui.selectable_value(&mut stick, choice, stick_text(choice));
                }
            });
        self.virtual_pad.set_mouse(stick);
        ui.label(text::remap_mouse_sensitivity());
        let mut sensitivity = self.virtual_pad.sensitivity();
        ui.horizontal(|ui| {
            let range = PadMap::MIN_SENSITIVITY..=PadMap::MAX_SENSITIVITY;
            theme::slider(ui, &mut sensitivity, range, 0.1, "");
        });
        self.virtual_pad.set_sensitivity(sensitivity);
        let changes = self.virtual_pad.changes();
        if !changes.is_empty() {
            ui.label(pad_changes_line(&changes));
        }
    }

    /// The buttons beneath the virtual pad's remapping. Gives what the
    /// user asked.
    fn pad_remap_buttons(&mut self, ui: &mut egui::Ui) -> Option<SettingsAction> {
        let waiting = self.remap.as_ref().and_then(|remap| remap.pad_waiting);
        let mut action = None;
        buttons_row(ui, |ui| {
            if ui.add(theme::main_button(text::button_save())).clicked() {
                action = Some(self.save_action());
            }
            if waiting.is_some()
                && ui.button(text::button_cancel()).clicked()
                && let Some(remap) = &mut self.remap
            {
                remap.pad_waiting = None;
            }
            if ui.button(text::button_default()).clicked() {
                self.virtual_pad.reset_layout();
                if let Some(remap) = &mut self.remap {
                    remap.pad_waiting = None;
                }
            }
            if ui.button(text::button_back()).clicked() {
                self.remap = None;
            }
        });
        action
    }

    /// Save's action: the options to save, or why not.
    fn save_action(&self) -> SettingsAction {
        match self.settings(Path::is_dir) {
            Ok(settings) => SettingsAction::Save(Box::new(settings), self.window_mode),
            Err(failure) => SettingsAction::Refused(failure),
        }
    }

    /// Takes the end of setting a binding: the binding, or none when it
    /// was cancelled.
    pub(crate) fn take_binding(&mut self, binding: Option<Binding>) {
        if let (Some(action), Some(binding)) = (self.capturing, binding) {
            self.keys.set(action, binding);
        }
        self.capturing = None;
    }

    /// Takes `path`, chosen in the folder chooser, as the folder of the
    /// field being picked; a name that is not text is refused, as the file
    /// needs text.
    pub(crate) fn take_folder(&mut self, path: &Path) {
        let (field, refused) = match self.picking {
            FolderField::Recordings => (
                &mut self.folder,
                text::settings_recordings_folder_not_text(),
            ),
            FolderField::Screenshots => (
                &mut self.screenshots_folder,
                text::settings_screenshots_folder_not_text(),
            ),
        };
        match path.to_str() {
            Some(text) => {
                *field = text.to_owned();
                self.failure = None;
            }
            None => self.failure = Some(refused.into()),
        }
    }

    /// Where the folder chooser opens: the folder typed in the field being
    /// picked when it is a whole path, else none.
    pub(crate) fn folder_to_open(&self) -> Option<PathBuf> {
        let typed = match self.picking {
            FolderField::Recordings => &self.folder,
            FolderField::Screenshots => &self.screenshots_folder,
        };
        let path = PathBuf::from(typed.trim());
        path.is_absolute().then_some(path)
    }

    /// Draws the screen in `ui`. Gives what the user asked.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) -> Option<SettingsAction> {
        // Escape, or B on a controller, goes back one step (#209).
        if back_pressed(ui) && !sign_out_asked(ui) {
            match &mut self.remap {
                Some(remap) if remap.waiting.is_some() => remap.waiting = None,
                Some(remap) if remap.pad_waiting.is_some() => remap.pad_waiting = None,
                Some(_) => self.remap = None,
                None => return Some(SettingsAction::Cancel),
            }
        }
        if self.remap.is_some() {
            return self.show_remap(ui);
        }
        let mut action = None;
        let area = ui.available_rect_before_wrap();
        let (sections, main) = area.split_left_right_at_x(area.left() + SECTIONS_WIDTH);
        // On the line of the buttons, which have the room of the help beneath.
        let line = sections.bottom() - help_beyond_buttons(ui) - ui.spacing().item_spacing.y;
        let (sections, version) = sections
            .with_max_y(line)
            .split_top_bottom_at_y(line - button_height(ui));
        ui.put(
            version.with_min_x(version.left() + ui.spacing().button_padding.x),
            |ui: &mut egui::Ui| {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(theme::quiet(VERSION)).selectable(true))
                })
                .inner
            },
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(sections), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("settings sections")
                .show(ui, |ui| self.show_sections(ui));
        });
        let main = main.with_min_x((main.left() + 32.0).min(main.right()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(main), |ui| {
            // The rows scroll; the help, the failure and the buttons stay
            // beneath (#223).
            let height = (ui.available_height() - self.footer_height(ui)).max(MIN_ROWS_HEIGHT);
            let mut rows = Rows::default();
            action = egui::ScrollArea::vertical()
                .id_salt(("settings rows", self.section as usize))
                .auto_shrink([false, false])
                .max_height(height)
                .show(ui, |ui| self.show_rows(ui, &mut rows))
                .inner;
            self.show_failure(ui);
            ui.add_space(BUTTONS_SPACE);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(theme::main_button(text::button_save())).clicked() {
                        action = Some(self.save_action());
                    }
                    if ui.button(text::button_cancel()).clicked() {
                        action = Some(SettingsAction::Cancel);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(theme::quiet(rows.help)).wrap());
                    });
                });
            });
        });
        // Last, so that a controller comes to it last.
        if let Some(release) = self.newer_release {
            let height = ui.text_style_height(&egui::TextStyle::Small);
            // Above the version, as there is no room beside it.
            let bottom = version.center().y - height / 2.0 - 4.0;
            let above = egui::Rect::from_min_max(
                egui::pos2(
                    version.left() + ui.spacing().button_padding.x,
                    bottom - height,
                ),
                egui::pos2(version.right(), bottom),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(above), |ui| {
                release_check::link(ui, release, text::release_available_short(release));
            });
        }
        action
    }

    /// The list of sections; choosing one shows it.
    fn show_sections(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 4.0;
        for section in Section::ALL {
            // The client's keys are a keyboard's.
            if phone::IS_PHONE && section == Section::Keys {
                continue;
            }
            let shown = section == self.section;
            let (fill, colour) = if shown {
                (theme::RAISED, theme::TEXT)
            } else {
                (egui::Color32::TRANSPARENT, theme::QUIET)
            };
            let button =
                egui::Button::new(theme::semibold(section.name(), theme::BODY).color(colour))
                    .fill(fill)
                    // At the left of the button, not in its middle.
                    .right_text("")
                    .min_size(egui::vec2(SECTIONS_WIDTH, theme::CONTROL));
            if ui.add(button).clicked() {
                self.section = section;
                self.capturing = None;
            }
        }
    }

    /// The height of what is drawn beneath the rows: the failure, if any,
    /// and the buttons, with the help beside them, of up to three lines.
    fn footer_height(&self, ui: &egui::Ui) -> f32 {
        self.beneath_height(ui) + help_beyond_buttons(ui)
    }

    /// The height of the failure, if any, and the buttons.
    fn beneath_height(&self, ui: &egui::Ui) -> f32 {
        let spacing = ui.spacing();
        let mut height = 2.0 * spacing.item_spacing.y + BUTTONS_SPACE + button_height(ui);
        if let Some(failure) = &self.failure {
            let galley = egui::WidgetText::from(failure.as_ref()).into_galley(
                ui,
                Some(egui::TextWrapMode::Wrap),
                ui.available_width(),
                egui::TextStyle::Body,
            );
            height += spacing.item_spacing.y + FAILURE_SPACE + galley.size().y;
        }
        height
    }

    /// The failure of the last save, beneath the rows.
    fn show_failure(&self, ui: &mut egui::Ui) {
        if let Some(failure) = &self.failure {
            ui.add_space(FAILURE_SPACE);
            ui.label(failure.as_ref());
        }
    }

    /// Draws the rows of the section shown. Gives what the user asked.
    fn show_rows(&mut self, ui: &mut egui::Ui, rows: &mut Rows) -> Option<SettingsAction> {
        ui.spacing_mut().item_spacing.y = 8.0;
        rows.waits = self.waits();
        match self.section {
            Section::Video => self.video_rows(ui, rows),
            Section::Sound => self.sound_rows(ui, rows),
            Section::Input => self.input_rows(ui, rows),
            Section::Keys => return self.key_rows(ui, rows),
            Section::Recording => return self.recording_rows(ui, rows),
            Section::Network => self.network_rows(ui, rows),
            Section::Session => self.session_rows(ui, rows),
            Section::Account => return self.account_rows(ui, rows),
            // Opening a page leaves the Android app, which ends its session.
            Section::About => about_rows(ui, rows, !phone::IS_PHONE || self.session.is_none()),
        }
        None
    }

    fn video_rows(&mut self, ui: &mut egui::Ui, rows: &mut Rows) {
        self.for_game_row(ui, rows);
        rows.row(
            ui,
            text::settings_resolution(),
            text::settings_resolution_help(),
            Some(Setting::MaxResolution),
            |ui| self.resolution_row(ui),
        );
        if !phone::IS_PHONE {
            rows.row(
                ui,
                text::settings_window_mode(),
                text::settings_window_mode_help(),
                None,
                |ui| self.window_mode_row(ui),
            );
        }
        rows.row(
            ui,
            text::settings_view_mode(),
            text::settings_view_mode_help(),
            Some(Setting::ViewMode),
            |ui| self.view_mode_row(ui),
        );
        rows.row(
            ui,
            text::settings_scaling_filter(),
            text::settings_scaling_filter_help(),
            Some(Setting::ScalingFilter),
            |ui| self.scaling_filter_row(ui),
        );
        rows.row(
            ui,
            text::settings_present_mode(),
            text::settings_present_mode_help(),
            Some(Setting::PresentMode),
            |ui| self.present_mode_row(ui),
        );
        rows.row(
            ui,
            text::settings_decoder(),
            text::settings_decoder_help(),
            Some(Setting::Decoder),
            |ui| backend_row(ui, "decoder", &mut self.decoder, &self.decoders),
        );
        rows.row(
            ui,
            text::settings_renderer(),
            text::settings_renderer_help(),
            Some(Setting::Renderer),
            |ui| backend_row(ui, "renderer", &mut self.renderer, &self.renderers),
        );
        let label = text::settings_connection_warning();
        rows.row(
            ui,
            label,
            text::settings_connection_warning_help(),
            None,
            |ui| {
                theme::switch(ui, &mut self.connection_warning, label);
            },
        );
    }

    fn sound_rows(&mut self, ui: &mut egui::Ui, rows: &mut Rows) {
        rows.row(
            ui,
            text::settings_volume(),
            text::settings_volume_help(),
            None,
            |ui| {
                theme::slider(ui, &mut self.volume, 0..=Volume::FULL.percent(), 1.0, " %");
            },
        );
        let label = text::settings_mute_unfocused();
        rows.row(
            ui,
            label,
            text::settings_mute_unfocused_help(),
            None,
            |ui| {
                theme::switch(ui, &mut self.mute_unfocused, label);
            },
        );
        rows.row(
            ui,
            text::settings_catch_up(),
            text::settings_catch_up_help(),
            Some(Setting::AudioCatchUp),
            |ui| self.audio_catch_up_row(ui),
        );
    }

    fn input_rows(&mut self, ui: &mut egui::Ui, rows: &mut Rows) {
        self.for_game_row(ui, rows);
        rows.row(
            ui,
            text::settings_input_device(),
            text::settings_input_device_help(),
            Some(Setting::InputDevice),
            |ui| self.input_row(ui),
        );
        rows.row(
            ui,
            text::settings_controller_buttons(),
            text::settings_controller_buttons_help(),
            Some(Setting::ButtonMaps),
            |ui| {
                if ui.button(text::button_change()).clicked() {
                    self.open_remap();
                }
            },
        );
        rows.block(
            ui,
            text::settings_end_combination(),
            text::settings_end_combination_help(),
            Some(Setting::EndCombination),
            |ui| self.end_combination_row(ui),
        );
        rows.row(
            ui,
            text::settings_end_hold(),
            text::settings_end_hold_help(),
            Some(Setting::EndHold),
            |ui| {
                theme::slider(ui, &mut self.end_hold, EndHold::LIMITS, 1.0, " s");
            },
        );
    }

    fn key_rows(&mut self, ui: &mut egui::Ui, rows: &mut Rows) -> Option<SettingsAction> {
        let mut capture = None;
        for action in ClientAction::ALL {
            rows.row(ui, action.name(), text::settings_keys_help(), None, |ui| {
                if ui.button(text::button_default()).clicked() {
                    self.keys.set(action, action.default_binding());
                    self.capturing = None;
                }
                let text = if self.capturing == Some(action) {
                    text::settings_press_key().to_owned()
                } else {
                    self.keys.of(action).shown()
                };
                if ui
                    .add(egui::Button::new(text).min_size(egui::vec2(KEY_WIDTH, 0.0)))
                    .clicked()
                {
                    capture = Some(action);
                }
            });
        }
        capture.map(SettingsAction::CaptureKey)
    }

    fn recording_rows(&mut self, ui: &mut egui::Ui, rows: &mut Rows) -> Option<SettingsAction> {
        let mut picked = false;
        for (label, help, setting, field, hint) in [
            (
                text::settings_recordings_folder(),
                text::settings_recordings_folder_help(),
                Setting::RecordingsFolder,
                FolderField::Recordings,
                text::settings_videos_folder(),
            ),
            (
                text::settings_screenshots_folder(),
                text::settings_screenshots_folder_help(),
                Setting::ScreenshotsFolder,
                FolderField::Screenshots,
                text::settings_pictures_folder(),
            ),
        ] {
            // The app writes only to its own folders there.
            if phone::IS_PHONE {
                continue;
            }
            rows.row(ui, label, help, Some(setting), |ui| {
                if ui.button(text::settings_select_folder()).clicked() {
                    self.picking = field;
                    picked = true;
                }
                let text = match field {
                    FolderField::Recordings => &mut self.folder,
                    FolderField::Screenshots => &mut self.screenshots_folder,
                };
                ui.add(
                    egui::TextEdit::singleline(text)
                        .hint_text(hint)
                        .align(egui::Align2::LEFT_CENTER)
                        .min_size(egui::vec2(0.0, theme::CONTROL))
                        .desired_width(VALUE_WIDTH),
                );
            });
        }
        rows.row(
            ui,
            text::settings_replay(),
            text::settings_replay_help(),
            Some(Setting::Replay),
            |ui| {
                theme::switch(ui, &mut self.replay, text::settings_replay());
                ui.add(
                    egui::DragValue::new(&mut self.replay_seconds)
                        .range(ReplaySeconds::LIMITS)
                        .suffix(" s"),
                );
            },
        );
        // OBS runs on a computer.
        if phone::IS_PHONE {
            return None;
        }
        rows.row(
            ui,
            text::settings_relay(),
            text::settings_relay_help(),
            Some(Setting::Relay),
            |ui| {
                theme::switch(ui, &mut self.relay, text::settings_relay());
                ui.add(
                    egui::DragValue::new(&mut self.relay_port)
                        .range(RelayPort::LIMITS)
                        .prefix(format!("{} ", text::settings_port())),
                );
                ui.add(
                    egui::Label::new(theme::quiet(relay_address(self.relay_port))).selectable(true),
                )
                .on_hover_text(text::settings_relay_address_help());
            },
        );
        picked.then_some(SettingsAction::PickFolder)
    }

    fn network_rows(&mut self, ui: &mut egui::Ui, rows: &mut Rows) {
        rows.row(
            ui,
            text::settings_receive_buffer(),
            text::settings_receive_buffer_help(),
            Some(Setting::ReceiveBuffer),
            |ui| {
                ui.add(
                    egui::DragValue::new(&mut self.receive_buffer_kib)
                        .range(ReceiveBuffer::LIMITS)
                        .speed(16)
                        .suffix(" KiB"),
                );
            },
        );
        rows.row(
            ui,
            text::settings_cloud_region(),
            text::settings_cloud_region_help(),
            Some(Setting::CloudRegion),
            |ui| self.cloud_region_row(ui),
        );
        if release_check::OFFERED {
            let label = text::settings_check_releases();
            rows.row(
                ui,
                label,
                text::settings_check_releases_help(),
                Some(Setting::CheckReleases),
                |ui| {
                    theme::switch(ui, &mut self.check_releases, label);
                },
            );
        }
    }

    fn session_rows(&mut self, ui: &mut egui::Ui, rows: &mut Rows) {
        rows.row(
            ui,
            text::settings_session_start(),
            text::settings_session_start_help(),
            Some(Setting::SessionStart),
            |ui| self.session_start_row(ui),
        );
        rows.row(
            ui,
            text::settings_cloud_games(),
            text::settings_cloud_games_help(),
            Some(Setting::CloudGames),
            |ui| self.cloud_games_row(ui),
        );
        // The Android app has no store.
        if !phone::IS_PHONE {
            rows.row(
                ui,
                text::settings_store_country(),
                text::settings_store_country_help(),
                Some(Setting::StoreCountry),
                |ui| self.store_country_row(ui),
            );
        }
        let label = text::settings_turn_off_after();
        rows.row(
            ui,
            label,
            text::settings_turn_off_after_help(),
            Some(Setting::TurnOffAfter),
            |ui| {
                theme::switch(ui, &mut self.turn_off_after, label);
            },
        );
        for (setting, on, label, help) in [
            (
                Setting::AchievementNotice,
                &mut self.achievement_notice,
                text::settings_achievement_notice(),
                text::settings_achievement_notice_help(),
            ),
            (
                Setting::NotifyInstalls,
                &mut self.notify_installs,
                text::settings_notify_installs(),
                text::settings_notify_installs_help(),
            ),
            (
                Setting::NotifyFriends,
                &mut self.notify_friends,
                text::settings_notify_friends(),
                text::settings_notify_friends_help(),
            ),
        ] {
            rows.row(ui, label, help, Some(setting), |ui| {
                theme::switch(ui, on, label);
            });
        }
        rows.row(
            ui,
            text::settings_language(),
            text::settings_language_help(),
            Some(Setting::Language),
            |ui| self.language_row(ui),
        );
    }

    fn account_rows(&mut self, ui: &mut egui::Ui, rows: &mut Rows) -> Option<SettingsAction> {
        let mut action = None;
        rows.row(
            ui,
            text::settings_library(),
            text::settings_clear_library_help(),
            None,
            |ui| {
                if self.library_cleared {
                    ui.label(text::settings_library_cleared());
                } else if ui.button(text::settings_clear_library()).clicked() {
                    self.library_cleared = true;
                    action = Some(SettingsAction::ClearLibrary);
                }
            },
        );
        // Not while a session runs on the account.
        if self.session.is_none() {
            rows.row(
                ui,
                text::accounts_title(),
                text::accounts_help(),
                None,
                |ui| {
                    if ui.button(text::accounts_switch()).clicked() {
                        action = Some(SettingsAction::Accounts);
                    }
                },
            );
            rows.row(
                ui,
                text::settings_account_section(),
                text::settings_sign_out_help(),
                None,
                |ui| {
                    if sign_out_control(ui) {
                        action = Some(SettingsAction::SignOut);
                    }
                },
            );
        }
        action
    }

    fn input_row(&mut self, ui: &mut egui::Ui) {
        let picks = self.input_picks();
        let shown = picks
            .iter()
            .find(|(pick, _)| *pick == self.input)
            .map(|(_, text)| text.clone())
            .unwrap_or_default();
        egui::ComboBox::from_id_salt("input device")
            .width(VALUE_WIDTH)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (pick, text) in picks {
                    ui.selectable_value(&mut self.input, pick, text);
                }
            });
    }

    /// The input devices listed, with their names.
    fn input_picks(&self) -> Vec<(InputPick, String)> {
        let mut picks = vec![
            (
                InputPick::FirstController,
                text::settings_first_controller().to_owned(),
            ),
            (
                InputPick::KeyboardMouse,
                text::settings_keyboard_mouse().to_owned(),
            ),
            (
                InputPick::VirtualPad,
                text::settings_virtual_pad().to_owned(),
            ),
        ];
        picks.extend(
            self.controllers
                .iter()
                .map(|name| (InputPick::Named(name.clone()), name.clone())),
        );
        if let InputPick::Named(name) = &self.input
            && !self.controllers.contains(name)
        {
            picks.push((self.input.clone(), text::settings_not_connected(name)));
        }
        picks
    }

    fn window_mode_row(&mut self, ui: &mut egui::Ui) {
        let mut modes = vec![
            (WindowMode::Windowed, WindowMode::Windowed.label()),
            (WindowMode::FillScreen, WindowMode::FillScreen.label()),
        ];
        if self.exclusive_offered {
            modes.push((WindowMode::Exclusive, WindowMode::Exclusive.label()));
        }
        let shown = modes
            .iter()
            .find(|(mode, _)| *mode == self.window_mode)
            .map_or("", |(_, text)| text);
        egui::ComboBox::from_id_salt("window mode")
            .width(VALUE_WIDTH)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (mode, text) in modes {
                    ui.selectable_value(&mut self.window_mode, mode, text);
                }
            });
    }

    /// The switch of the game's own settings (#214).
    fn for_game_row(&mut self, ui: &mut egui::Ui, rows: &mut Rows) {
        if self.game.is_none() {
            return;
        }
        let mut switched = false;
        let label = text::settings_for_game();
        rows.row(ui, label, text::settings_for_game_help(), None, |ui| {
            switched = theme::switch(ui, &mut self.for_game, label).changed();
        });
        if switched && !self.for_game {
            self.show_normal();
        }
    }

    fn view_mode_row(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("view mode")
            .width(VALUE_WIDTH)
            .selected_text(view_mode_text(self.view_mode))
            .show_ui(ui, |ui| {
                for mode in ViewModeSetting::ALL {
                    ui.selectable_value(&mut self.view_mode, mode, view_mode_text(mode));
                }
            });
    }

    fn scaling_filter_row(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("scaling filter")
            .width(VALUE_WIDTH)
            .selected_text(scaling_filter_text(self.scaling_filter))
            .show_ui(ui, |ui| {
                for filter in ScalingFilterSetting::ALL {
                    ui.selectable_value(
                        &mut self.scaling_filter,
                        filter,
                        scaling_filter_text(filter),
                    );
                }
            });
    }

    fn audio_catch_up_row(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("audio catch up")
            .width(VALUE_WIDTH)
            .selected_text(catch_up_text(self.audio_catch_up))
            .show_ui(ui, |ui| {
                for catch_up in CatchUpSetting::ALL {
                    ui.selectable_value(
                        &mut self.audio_catch_up,
                        catch_up,
                        catch_up_text(catch_up),
                    );
                }
            });
    }

    /// What the combination does and how long it is held, above a toggle
    /// for each controller button but the guide button.
    fn end_combination_row(&mut self, ui: &mut egui::Ui) {
        let line = text::settings_end_combination_line(self.end_hold);
        ui.add(egui::Label::new(theme::quiet(&line)).wrap());
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for button in ALL_BUTTONS
                .into_iter()
                .filter(|&button| button != Button::Nexus)
            {
                let mut on = self.end_buttons & button as u16 != 0;
                if ui
                    .toggle_value(&mut on, controller_outline::label(button))
                    .changed()
                {
                    self.end_buttons ^= button as u16;
                }
            }
        });
    }

    fn resolution_row(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("highest resolution")
            .width(VALUE_WIDTH)
            .selected_text(resolution_text(self.max_resolution))
            .show_ui(ui, |ui| {
                for level in ResolutionSetting::ALL {
                    ui.selectable_value(&mut self.max_resolution, level, resolution_text(level));
                }
            });
    }

    fn session_start_row(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("session start")
            .width(VALUE_WIDTH)
            .selected_text(session_start_text(self.session_start))
            .show_ui(ui, |ui| {
                for start in SessionStart::ALL {
                    ui.selectable_value(&mut self.session_start, start, session_start_text(start));
                }
            });
    }

    fn cloud_games_row(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("cloud games")
            .width(VALUE_WIDTH)
            .selected_text(cloud_games_text(self.cloud_games))
            .show_ui(ui, |ui| {
                for games in CloudGames::ALL {
                    ui.selectable_value(&mut self.cloud_games, games, cloud_games_text(games));
                }
            });
    }

    fn store_country_row(&mut self, ui: &mut egui::Ui) {
        let name = |country: Option<StoreCountry>| match country {
            Some(country) => country.name(),
            None => text::settings_automatic(),
        };
        egui::ComboBox::from_id_salt("store country")
            .width(VALUE_WIDTH)
            .selected_text(name(self.store_country))
            .show_ui(ui, |ui| {
                let countries = StoreCountry::by_name().into_iter().map(Some);
                for country in std::iter::once(None).chain(countries) {
                    ui.selectable_value(&mut self.store_country, country, name(country));
                }
            });
    }

    /// Microsoft's choice first, then each region that the service offered,
    /// and the stored one, which it may not have, by their places (#238).
    fn cloud_region_row(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("cloud region")
            .width(VALUE_WIDTH)
            .selected_text(region_text(&self.cloud_region).to_owned())
            .show_ui(ui, |ui| {
                for region in self.offered_regions() {
                    let text = region_text(&region).to_owned();
                    ui.selectable_value(&mut self.cloud_region, region, text);
                }
            });
    }

    fn offered_regions(&self) -> Vec<CloudRegion> {
        let mut regions = vec![CloudRegion::AUTOMATIC];
        let offered = self.cloud_regions.iter();
        regions.extend(offered.filter_map(|name| CloudRegion::new(name)));
        if !regions.contains(&self.cloud_region) {
            regions.push(self.cloud_region.clone());
        }
        regions[1..]
            .sort_by_cached_key(|region| cloud_region_name::by_country(region_text(region)));
        regions
    }

    /// The system's language first, then each by its own name.
    fn language_row(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("language")
            .width(VALUE_WIDTH)
            .selected_text(language_text(self.language))
            .show_ui(ui, |ui| {
                for language in std::iter::once(None).chain(Language::all().map(Some)) {
                    ui.selectable_value(&mut self.language, language, language_text(language));
                }
            });
    }

    fn present_mode_row(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("present mode")
            .width(VALUE_WIDTH)
            .selected_text(present_mode_text(self.present_mode))
            .show_ui(ui, |ui| {
                for mode in PresentModeSetting::ALL {
                    ui.selectable_value(&mut self.present_mode, mode, present_mode_text(mode));
                }
            });
    }
}

/// The name of the decoder that decodes on the GPU, which the software
/// renderer cannot draw from.
const GPU_DECODER: &str = "gpu-video";

fn region_text(region: &CloudRegion) -> &str {
    match region.name() {
        Some(name) => cloud_region_name::place(name),
        None => text::settings_cloud_region_automatic(),
    }
}

fn language_text(language: Option<Language>) -> &'static str {
    language.map_or_else(text::settings_language_system, Language::name)
}

/// The line above the outline.
fn remap_line(controller: Option<&str>, waiting: Option<Target>, connected: bool) -> String {
    match (controller, waiting) {
        (None, _) => text::remap_connect().to_owned(),
        (Some(name), Some(_)) if !connected => text::remap_connect_named(name),
        (Some(_), Some(Target::Sends(button))) => {
            text::remap_press_to_send(controller_outline::label(button))
        }
        (Some(_), Some(Target::Nothing)) => text::remap_press_for_nothing().to_owned(),
        (Some(_), None) => text::remap_click_button().to_owned(),
    }
}

/// The line beneath the rumble test: why a motor cannot be tested. Nothing
/// until the reader has told what it reaches.
fn rumble_line(connected: bool, reach: Option<RumbleReach>) -> Option<&'static str> {
    match reach {
        None if connected => None,
        None => Some(text::rumble_connect()),
        Some(RumbleReach::Nothing) => Some(text::rumble_unreachable()),
        Some(RumbleReach::Body) => Some(text::rumble_no_triggers()),
        Some(RumbleReach::BodyAndTriggers) => None,
    }
}

/// The line above the virtual pad's outline.
fn pad_remap_line(waiting: Option<PadTarget>) -> String {
    match waiting {
        Some(target) => text::remap_press_for_part(controller_outline::pad_label(target)),
        None => text::remap_click_part().to_owned(),
    }
}

/// The parts of the virtual pad that differ from the default layout, with
/// what drives them.
fn pad_changes_line(changes: &[(PadTarget, Vec<PadInput>)]) -> String {
    let parts: Vec<String> = changes
        .iter()
        .map(|(target, inputs)| {
            let inputs: Vec<String> = inputs.iter().map(controller_outline::input_label).collect();
            let part = controller_outline::pad_label(*target);
            if inputs.is_empty() {
                text::remap_driven_by_nothing(part)
            } else {
                text::remap_driven_by(part, inputs.join(text::remap_or()))
            }
        })
        .collect();
    text::remap_changed(parts.join(", "))
}

/// A stick as the virtual pad's settings name it.
fn stick_text(stick: Stick) -> &'static str {
    match stick {
        Stick::Left => text::controller_left_stick(),
        Stick::Right => text::controller_right_stick(),
    }
}

/// Whether the sign-out question shows.
fn sign_out_asked(ui: &egui::Ui) -> bool {
    ui.data(|data| data.get_temp::<bool>(sign_out_id()))
        .unwrap_or(false)
}

/// The rows of the section "About". Without `usable`, the pages do not open.
fn about_rows(ui: &mut egui::Ui, rows: &mut Rows, usable: bool) {
    for page in about::pages() {
        rows.row(ui, page.name, page.help, None, |ui| {
            let open = egui::Button::new(text::about_open());
            if ui.add_enabled(usable, open).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(page.address));
            }
        });
    }
    ui.add(egui::Label::new(theme::quiet(text::about_independent())).wrap());
}

fn sign_out_id() -> egui::Id {
    egui::Id::unique("sign-out asked")
}

/// A "Sign out" button that asks first, in its place. True when the user
/// confirms. Drawn from the right.
pub(crate) fn sign_out_control(ui: &mut egui::Ui) -> bool {
    if !sign_out_asked(ui) {
        if ui.button(text::button_sign_out()).clicked() {
            ui.data_mut(|data| data.insert_temp(sign_out_id(), true));
        }
        return false;
    }
    // Escape, or B on a controller, cancels (#209).
    let escaped = back_pressed(ui);
    let cancelled = ui.button(text::button_cancel()).clicked();
    let confirmed = ui
        .add(theme::danger_button(text::button_sign_out()))
        .clicked();
    ui.label(text::settings_sign_out_question());
    if confirmed || cancelled || escaped {
        ui.data_mut(|data| data.insert_temp(sign_out_id(), false));
    }
    confirmed && !escaped
}

/// The rows of a section as they are drawn: which settings wait, and the
/// help of the row in use, which shows beneath them.
#[derive(Default)]
struct Rows {
    waits: Vec<Setting>,
    /// The help of the row under the pointer, else of the one that has the
    /// focus, else none.
    help: &'static str,
    pointed: bool,
}

impl Rows {
    /// A row: `label` at the left, and the control that `control` draws,
    /// from the right.
    fn row(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        help: &'static str,
        setting: Option<Setting>,
        control: impl FnOnce(&mut egui::Ui),
    ) {
        let note = self.note(setting);
        self.framed(ui, help, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(theme::CONTROL);
                ui.label(label);
                if let Some(note) = note {
                    ui.label(theme::quiet(note));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
            });
        });
    }

    /// A row whose control is too large to stand beside its label.
    fn block(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        help: &'static str,
        setting: Option<Setting>,
        control: impl FnOnce(&mut egui::Ui),
    ) {
        let note = self.note(setting);
        self.framed(ui, help, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.set_min_height(theme::CONTROL);
                ui.label(label);
                if let Some(note) = note {
                    ui.label(theme::quiet(note));
                }
            });
            control(ui);
            ui.add_space(8.0);
        });
    }

    /// When `setting` applies, if it was changed and waits (#163).
    fn note(&self, setting: Option<Setting>) -> Option<&'static str> {
        setting
            .filter(|setting| self.waits.contains(setting))
            .and_then(|setting| setting.effect().note())
    }

    fn framed(
        &mut self,
        ui: &mut egui::Ui,
        help: &'static str,
        contents: impl FnOnce(&mut egui::Ui),
    ) {
        let row = egui::Frame::new()
            .fill(theme::SURFACE)
            .corner_radius(theme::BUTTON_CORNER)
            .inner_margin(egui::Margin::symmetric(18, 6))
            .show(ui, contents)
            .response;
        if row.contains_pointer() {
            self.help = help;
            self.pointed = true;
        } else if !self.pointed && has_focus_inside(ui, row.rect) {
            self.help = help;
        }
    }
}

/// The buttons beneath a view, from the right.
fn buttons_row(ui: &mut egui::Ui, buttons: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), buttons);
    });
}

/// How much higher three lines of help are than the buttons beside them.
fn help_beyond_buttons(ui: &egui::Ui) -> f32 {
    let help = 3.0 * ui.text_style_height(&egui::TextStyle::Small);
    (help - button_height(ui)).max(0.0)
}

/// The height that a button takes.
fn button_height(ui: &egui::Ui) -> f32 {
    let spacing = ui.spacing();
    spacing
        .interact_size
        .y
        .max(ui.text_style_height(&egui::TextStyle::Button) + 2.0 * spacing.button_padding.y)
}

/// Whether the control that has the focus is in `rect`.
fn has_focus_inside(ui: &egui::Ui, rect: egui::Rect) -> bool {
    ui.memory(|memory| memory.focused())
        .and_then(|id| ui.ctx().read_response(id))
        .is_some_and(|control| rect.contains(control.rect.center()))
}

/// A row that picks a backend by name, or "Automatic".
fn backend_row(ui: &mut egui::Ui, id: &str, chosen: &mut Option<String>, names: &[&'static str]) {
    let shown = chosen
        .clone()
        .map_or(text::settings_automatic().to_owned(), |name| {
            backend_text(&name).to_owned()
        });
    egui::ComboBox::from_id_salt(id)
        .width(VALUE_WIDTH)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            ui.selectable_value(chosen, None, text::settings_automatic());
            for name in names {
                ui.selectable_value(chosen, Some((*name).to_owned()), backend_text(name));
            }
            // A stored name that this build does not hold stays choosable.
            if let Some(stored) = chosen.clone()
                && !names.contains(&stored.as_str())
            {
                ui.selectable_value(chosen, Some(stored.clone()), stored);
            }
        });
}

/// The name on the screen of the decoder or renderer that the configuration
/// file and the command line call `name` (#248); `name` itself when the
/// client has none for it.
fn backend_text(name: &str) -> &str {
    match name {
        GPU_DECODER => text::settings_decoder_internal(),
        "ffmpeg" => text::settings_decoder_ffmpeg(),
        "mediacodec" => text::settings_decoder_mediacodec(),
        "media-foundation" => text::settings_decoder_media_foundation(),
        "wgpu" => text::settings_renderer_hardware(),
        "software" => text::settings_renderer_software(),
        name => name,
    }
}

/// A present mode as the screen names it, with what `--present-mode` says
/// of it.
fn resolution_text(level: ResolutionSetting) -> &'static str {
    match level {
        ResolutionSetting::Full => text::settings_resolution_full(),
        ResolutionSetting::Reduced => text::settings_resolution_reduced(),
    }
}

fn view_mode_text(mode: ViewModeSetting) -> &'static str {
    match mode {
        ViewModeSetting::Native => text::settings_view_mode_native(),
        ViewModeSetting::Stretch => text::settings_view_mode_stretch(),
        ViewModeSetting::Crop => text::settings_view_mode_crop(),
    }
}

fn scaling_filter_text(filter: ScalingFilterSetting) -> Cow<'static, str> {
    // The names of the filters are not translated.
    let name = match filter {
        ScalingFilterSetting::Bilinear => "Bilinear",
        ScalingFilterSetting::CatmullRom => "Catmull-Rom",
        ScalingFilterSetting::Fsr1 => "FSR 1",
        ScalingFilterSetting::Fsr1Sharpened => return text::settings_sharpened("FSR 1").into(),
        ScalingFilterSetting::Lanczos3 => "Lanczos-3",
        ScalingFilterSetting::Nis => "NIS",
        ScalingFilterSetting::NisSharpened => return text::settings_sharpened("NIS").into(),
    };
    name.into()
}

fn catch_up_text(catch_up: CatchUpSetting) -> &'static str {
    match catch_up {
        CatchUpSetting::Drop => text::settings_catch_up_drop(),
        CatchUpSetting::SpeedUp => text::settings_catch_up_speed(),
    }
}

fn session_start_text(start: SessionStart) -> &'static str {
    match start {
        SessionStart::OnlyConsole => text::settings_session_start_only(),
        SessionStart::LastConsole => text::settings_session_start_last(),
        SessionStart::Never => text::settings_off(),
    }
}

fn cloud_games_text(games: CloudGames) -> &'static str {
    match games {
        CloudGames::Show => text::settings_cloud_games_show(),
        CloudGames::Split => text::settings_cloud_games_split(),
        CloudGames::Hide => text::settings_cloud_games_hide(),
    }
}

fn present_mode_text(mode: PresentModeSetting) -> &'static str {
    match mode {
        PresentModeSetting::NoTearing => text::settings_present_no_tearing(),
        PresentModeSetting::Vsync => text::settings_present_vsync(),
        PresentModeSetting::Mailbox => text::settings_present_mailbox(),
        PresentModeSetting::Immediate => text::settings_present_immediate(),
    }
}

/// The address for OBS's Media Source: the relay's port on this computer.
fn relay_address(port: u16) -> String {
    format!("udp://127.0.0.1:{port}")
}

/// Whether Escape was pressed, as B on a controller gives it, to go back
/// (#209); not while a popup is open, which egui closes with it.
pub(crate) fn back_pressed(ui: &egui::Ui) -> bool {
    ui.input(|input| input.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ui.ctx())
}

/// The buttons whose bits `bits` holds.
fn buttons_of(bits: u16) -> Vec<Button> {
    ALL_BUTTONS
        .into_iter()
        .filter(|&button| bits & button as u16 != 0)
        .collect()
}

/// A folder as typed in a field; none when the field is empty.
fn typed(folder: &str) -> Option<PathBuf> {
    let folder = folder.trim();
    (!folder.is_empty()).then(|| PathBuf::from(folder))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The texts drawn, with their rectangles, by the last of a few frames
    /// of `draw` in a window `width` by `height`: the first frames size the
    /// areas.
    pub(crate) fn texts_in_window(
        width: f32,
        height: f32,
        mut draw: impl FnMut(&mut egui::Ui),
    ) -> Vec<(String, egui::Rect)> {
        let context = crate::theme::new_context();
        let mut texts = Vec::new();
        for _ in 0..10 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, height),
                )),
                ..egui::RawInput::default()
            };
            let mut output = context.run_ui(input, &mut draw);
            output.textures_delta.clear();
            let mut shapes: Vec<egui::Shape> = output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect();
            texts.clear();
            while let Some(shape) = shapes.pop() {
                match shape {
                    egui::Shape::Vec(inner) => shapes.extend(inner),
                    egui::Shape::Text(text) => {
                        let rect = text.galley.rect.translate(text.pos.to_vec2());
                        texts.push((text.galley.text().to_owned(), rect));
                    }
                    _ => {}
                }
            }
        }
        texts
    }

    /// The rectangle of the text `wanted` among `texts`, which must be
    /// drawn inside a window `width` by `height`.
    pub(crate) fn drawn_inside(
        texts: &[(String, egui::Rect)],
        wanted: &str,
        width: f32,
        height: f32,
    ) -> egui::Rect {
        let rect = texts
            .iter()
            .find(|(text, _)| text == wanted)
            .unwrap_or_else(|| panic!("{wanted:?} is not drawn"))
            .1;
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
        assert!(window.contains_rect(rect), "{wanted:?} at {rect:?}");
        rect
    }

    /// A whole path on this platform, as text that needs no escaping in TOML.
    const CLIPS: &str = if cfg!(windows) {
        "C:/data/clips"
    } else {
        "/data/clips"
    };
    const SHOTS: &str = if cfg!(windows) {
        "C:/data/shots"
    } else {
        "/data/shots"
    };

    fn offered() -> Offered {
        Offered {
            controllers: vec!["Pad A".to_owned()],
            window_mode: WindowMode::FillScreen,
            exclusive_offered: false,
            decoders: vec!["gpu-video"],
            renderers: vec!["wgpu"],
            cloud_regions: vec!["UKSOUTH".to_owned(), "CENTRALINDIA".to_owned()],
        }
    }

    fn stored() -> Settings {
        Settings {
            input_device: Some("Pad B".to_owned()),
            decoder: Some("gpu-video".to_owned()),
            renderer: None,
            present_mode: Some(PresentModeSetting::Mailbox),
            recordings_folder: Some(PathBuf::from(CLIPS)),
            keys: KeyBindings {
                window_mode: "F12".parse().unwrap(),
                let_go_pointer: "Ctrl+Alt".parse().unwrap(),
                show_overlay: "F3".parse().unwrap(),
                save_replay: "F9".parse().unwrap(),
                save_screenshot: "F11".parse().unwrap(),
                mute: "F7".parse().unwrap(),
            },
            button_maps: ButtonMaps::new(),
            session_start: Some(SessionStart::Never),
            max_resolution: Some(ResolutionSetting::Reduced),
            view_mode: Some(ViewModeSetting::Crop),
            scaling_filter: Some(ScalingFilterSetting::Lanczos3),
            audio_catch_up: Some(CatchUpSetting::SpeedUp),
            receive_buffer: ReceiveBuffer::from_kib(512),
            virtual_pad: PadMap::default(),
            relay: true,
            relay_port: RelayPort::new(40_000),
            replay: true,
            replay_seconds: ReplaySeconds::new(90),
            screenshots_folder: Some(PathBuf::from(SHOTS)),
            end_combination: EndCombination::new(&[Button::Menu, Button::A]).ok(),
            end_hold: EndHold::new(7),
            cloud_region: CloudRegion::new("CENTRALINDIA").unwrap(),
            cloud_games: CloudGames::Split,
            store_country: StoreCountry::of_code("CA"),
            turn_off_after: true,
            volume: Volume::new(60),
            mute_unfocused: true,
            connection_warning_off: true,
            achievement_notice: true,
            notify_installs_off: true,
            notify_friends: true,
            check_releases: Some(true),
            language: Some(Language::ENGLISH),
            profiles: Profiles::new(),
        }
    }

    /// The texts drawn by every section of `draft`, or by its remapping, in
    /// a 1280 by 720 window.
    fn drawn_texts(draft: &mut SettingsDraft) -> Vec<String> {
        let context = theme::new_context();
        let mut texts = Vec::new();
        for section in Section::ALL {
            draft.section = section;
            for last in [false, true] {
                let drawn =
                    theme::testing::frame(&context, egui::vec2(1280.0, 720.0), Vec::new(), |ui| {
                        egui::CentralPanel::default().show(ui, |ui| draft.show(ui));
                    });
                // The second frame, once egui knows every widget's size.
                if last {
                    texts.extend(drawn.into_iter().map(|(text, _)| text));
                }
            }
        }
        texts
    }

    #[test]
    fn a_change_is_known_until_it_is_undone() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        assert!(!draft.changed());

        draft.volume = 10;
        assert!(draft.changed());
        draft.volume = 60;
        assert!(!draft.changed());
        draft.window_mode = WindowMode::Windowed;
        assert!(draft.changed());
    }

    #[test]
    fn choosing_a_section_shows_its_rows_only() {
        let context = theme::new_context();
        let mut draft = SettingsDraft::new(&stored(), offered());
        let mut frame = |events| {
            theme::testing::frame(&context, egui::vec2(1280.0, 720.0), events, |ui| {
                egui::CentralPanel::default().show(ui, |ui| draft.show(ui));
            })
        };
        let texts = frame(Vec::new());
        let has = |texts: &[(String, egui::Rect)], wanted: &str| {
            texts.iter().any(|(text, _)| text == wanted)
        };
        assert!(has(&texts, "Decoder") && !has(&texts, "Receive buffer"));

        frame(theme::testing::click_on(&texts, "Network"));
        let texts = frame(Vec::new());
        assert!(has(&texts, "Receive buffer") && !has(&texts, "Decoder"));
    }

    #[test]
    fn the_check_for_releases_is_not_answered_by_saving_other_settings() {
        let stored = Settings {
            check_releases: None,
            ..stored()
        };
        let mut draft = SettingsDraft::new(&stored, offered());
        assert_eq!(draft.settings(|_| true).unwrap().check_releases, None);

        draft.check_releases = true;
        assert_eq!(draft.settings(|_| true).unwrap().check_releases, Some(true));

        let mut draft = SettingsDraft::new(&super::tests::stored(), offered());
        draft.check_releases = false;
        assert_eq!(
            draft.settings(|_| true).unwrap().check_releases,
            Some(false)
        );
    }

    #[test]
    fn a_newer_release_shows_above_the_version() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        let line = "9.9.9 is available".to_owned();
        assert!(!drawn_texts(&mut draft).contains(&line));

        draft.newer_release = Version::of("9.9.9");
        assert!(drawn_texts(&mut draft).contains(&line));
    }

    #[test]
    fn every_section_shows_the_version_of_the_command_line() {
        let wanted = format!("SeriousX {}", crate::cli::PROGRAM.version);
        for section in Section::ALL {
            let mut draft = SettingsDraft::new(&stored(), offered());
            draft.section = section;
            assert!(drawn_texts(&mut draft).contains(&wanted), "{section:?}");
        }
    }

    #[test]
    fn the_account_offers_to_sign_out_but_not_in_a_session() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        assert!(drawn_texts(&mut draft).contains(&"Sign out".to_owned()));

        draft.session = Some(stored());
        assert!(!drawn_texts(&mut draft).contains(&"Sign out".to_owned()));
    }

    /// The addresses that open when Enter is pressed on each button of the
    /// section "About" in turn.
    fn pages_opened(usable: bool) -> Vec<String> {
        let context = theme::new_context();
        let mut opened = Vec::new();
        let keys = [egui::Key::Tab, egui::Key::Enter].repeat(about::pages().len());
        for key in std::iter::once(None).chain(keys.into_iter().map(Some)) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 720.0),
                )),
                events: key.map(crate::ui_pad::events_for_key).unwrap_or_default(),
                ..egui::RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                egui::CentralPanel::default()
                    .show(ui, |ui| about_rows(ui, &mut Rows::default(), usable));
            });
            output.textures_delta.clear();
            let commands =
                crate::platform_output::take_commands(output.platform_output.commands, |_| {});
            opened.extend(commands.into_iter().filter_map(|command| match command {
                egui::OutputCommand::OpenUrl(open) => Some(open.url),
                _ => None,
            }));
        }
        opened
    }

    #[test]
    fn each_page_about_the_client_opens_in_the_browser() {
        let addresses = about::pages().map(|page| page.address.to_owned());

        assert_eq!(pages_opened(true), addresses);
    }

    #[test]
    fn no_page_opens_while_leaving_would_end_the_session() {
        assert!(pages_opened(false).is_empty());
    }

    /// Runs one frame of `draft` with the key `key` pressed, and a popup
    /// open first when `popup`. Gives what the screen asked.
    fn frame_with_key(
        context: &egui::Context,
        draft: &mut SettingsDraft,
        key: Option<egui::Key>,
        popup: bool,
    ) -> Option<SettingsAction> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            events: key.map(crate::ui_pad::events_for_key).unwrap_or_default(),
            ..egui::RawInput::default()
        };
        let mut action = None;
        let mut output = context.run_ui(input, |ui| {
            if popup {
                egui::Popup::open_id(ui.ctx(), egui::Id::unique("a drop-down"));
            }
            egui::CentralPanel::default().show(ui, |ui| action = draft.show(ui));
        });
        output.textures_delta.clear();
        action
    }

    #[test]
    fn escape_cancels_the_settings_but_not_while_a_popup_is_open() {
        let context = crate::theme::new_context();
        let mut draft = SettingsDraft::new(&stored(), offered());
        frame_with_key(&context, &mut draft, None, false);

        assert_eq!(
            frame_with_key(&context, &mut draft, Some(egui::Key::Escape), true),
            None
        );
        // As a real drop-down closes itself on Escape.
        egui::Popup::close_id(&context, egui::Id::unique("a drop-down"));
        assert_eq!(
            frame_with_key(&context, &mut draft, Some(egui::Key::Escape), false),
            Some(SettingsAction::Cancel)
        );
    }

    #[test]
    fn escape_stops_a_remap_wait_then_leaves_the_outline() {
        let context = crate::theme::new_context();
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.open_remap();
        draft.remap.as_mut().unwrap().waiting = Some(Target::Nothing);
        frame_with_key(&context, &mut draft, None, false);

        frame_with_key(&context, &mut draft, Some(egui::Key::Escape), false);
        assert_eq!(draft.remap.as_ref().unwrap().waiting, None);
        frame_with_key(&context, &mut draft, Some(egui::Key::Escape), false);
        assert_eq!(draft.remap, None);
        assert_eq!(
            frame_with_key(&context, &mut draft, Some(egui::Key::Escape), false),
            Some(SettingsAction::Cancel)
        );
    }

    const NEXT_SESSION: &str = "Applies to the next session";
    const NEXT_START: &str = "Applies when SeriousX next starts";

    fn notes(draft: &mut SettingsDraft) -> Vec<String> {
        drawn_texts(draft)
            .into_iter()
            .filter(|text| text == NEXT_SESSION || text == NEXT_START)
            .collect()
    }

    #[test]
    fn in_a_session_an_unchanged_draft_marks_nothing() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.session = Some(stored());

        assert_eq!(notes(&mut draft), Vec::<String>::new());
    }

    #[test]
    fn in_a_session_a_changed_setting_that_waits_is_marked_with_when() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.session = Some(stored());
        draft.input = InputPick::KeyboardMouse;

        assert_eq!(notes(&mut draft), [NEXT_SESSION]);

        draft.input = InputPick::Named("Pad B".to_owned());
        draft.decoder = None;
        assert_eq!(notes(&mut draft), [NEXT_START]);
    }

    #[test]
    fn a_setting_that_applies_at_once_is_not_marked() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.session = Some(stored());
        draft.scaling_filter = ScalingFilterSetting::Bilinear;
        draft.view_mode = ViewModeSetting::Stretch;
        draft.audio_catch_up = CatchUpSetting::Drop;
        draft.folder = String::new();

        assert_eq!(notes(&mut draft), Vec::<String>::new());
    }

    #[test]
    fn from_the_picker_nothing_is_marked() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.input = InputPick::KeyboardMouse;
        draft.decoder = None;

        assert_eq!(notes(&mut draft), Vec::<String>::new());
    }

    #[test]
    fn a_draft_of_the_stored_options_saves_them_back() {
        let draft = SettingsDraft::new(&stored(), offered());

        assert_eq!(draft.input, InputPick::Named("Pad B".to_owned()));
        assert_eq!(draft.folder, CLIPS);
        assert_eq!(draft.window_mode, WindowMode::FillScreen);
        assert_eq!(draft.settings(|_| true), Ok(stored()));
    }

    #[test]
    fn the_relay_row_shows_the_address_for_obs() {
        let mut draft = SettingsDraft::new(&stored(), offered());

        let texts = drawn_texts(&mut draft);

        assert!(texts.iter().any(|text| text == "Relay to OBS"), "{texts:?}");
        assert!(
            texts.iter().any(|text| text == "udp://127.0.0.1:40000"),
            "{texts:?}"
        );
    }

    #[test]
    fn the_volume_row_shows_the_volume_and_the_mute_while_not_focused() {
        let mut draft = SettingsDraft::new(&stored(), offered());

        let texts = drawn_texts(&mut draft);

        assert!(texts.iter().any(|text| text == "Volume"), "{texts:?}");
        assert!(texts.iter().any(|text| text.starts_with("60")), "{texts:?}");
        assert!(
            texts
                .iter()
                .any(|text| text == "Mute when the window is not focused"),
            "{texts:?}"
        );
    }

    #[test]
    fn the_connection_warning_row_shows_and_turns_the_warning_off() {
        let mut draft = SettingsDraft::new(&Settings::default(), offered());
        assert!(draft.connection_warning, "on by default");

        let texts = drawn_texts(&mut draft);
        assert!(
            texts.iter().any(|text| text == "Poor connection warning"),
            "{texts:?}"
        );
        draft.connection_warning = false;
        assert!(draft.settings(|_| true).unwrap().connection_warning_off);
    }

    /// Stored settings with a mapping, a filter and a profile for the game
    /// `6659117A` (#214).
    fn with_profile() -> Settings {
        let mut swapped = ButtonMap::default();
        swapped.set(Button::X, Some(Button::Y));
        Settings {
            scaling_filter: Some(ScalingFilterSetting::Fsr1),
            profiles: Profiles::from([(
                "6659117A".to_owned(),
                Profile {
                    scaling_filter: Some(ScalingFilterSetting::Lanczos3),
                    button_maps: ButtonMaps::from([("Pad B".to_owned(), swapped)]),
                    virtual_pad: PadMap::default(),
                },
            )]),
            ..Settings::default()
        }
    }

    #[test]
    fn the_games_switch_shows_only_while_a_game_runs() {
        let switch = "Use for this game only";
        let mut picker = SettingsDraft::new(&with_profile(), offered());
        assert!(!drawn_texts(&mut picker).iter().any(|text| text == switch));

        let mut dashboard = SettingsDraft::new(&with_profile(), offered());
        dashboard.in_game("00000000");
        assert_eq!(dashboard.game, None);

        let mut game = SettingsDraft::new(&with_profile(), offered());
        game.in_game("12345678");
        assert!(drawn_texts(&mut game).iter().any(|text| text == switch));
        assert!(!game.for_game, "off without a profile");
    }

    #[test]
    fn a_game_with_a_profile_shows_its_values_with_the_switch_on() {
        let mut draft = SettingsDraft::new(&with_profile(), offered());

        draft.in_game("6659117A");

        assert!(draft.for_game);
        assert_eq!(draft.scaling_filter, ScalingFilterSetting::Lanczos3);
        assert!(draft.button_maps.contains_key("Pad B"));
    }

    #[test]
    fn saving_with_the_switch_on_writes_the_profile_and_keeps_the_normal_values() {
        let mut draft = SettingsDraft::new(&with_profile(), offered());
        draft.in_game("12345678");
        draft.for_game = true;
        draft.scaling_filter = ScalingFilterSetting::Nis;

        let saved = draft.settings(|_| true).unwrap();

        assert_eq!(saved.scaling_filter, Some(ScalingFilterSetting::Fsr1));
        assert_eq!(
            saved.profiles["12345678"].scaling_filter,
            Some(ScalingFilterSetting::Nis)
        );
        assert!(saved.profiles.contains_key("6659117A"), "others stay");
    }

    #[test]
    fn turning_the_switch_off_puts_the_normal_values_back_and_deletes_the_profile() {
        let mut draft = SettingsDraft::new(&with_profile(), offered());
        draft.in_game("6659117A");
        draft.for_game = false;
        draft.show_normal();

        let saved = draft.settings(|_| true).unwrap();

        assert_eq!(draft.scaling_filter, ScalingFilterSetting::Fsr1);
        assert!(draft.button_maps.is_empty());
        assert!(!saved.profiles.contains_key("6659117A"));
        assert_eq!(saved.scaling_filter, Some(ScalingFilterSetting::Fsr1));
    }

    #[test]
    fn the_games_own_settings_are_not_marked_as_waiting() {
        let mut draft = SettingsDraft::new(&with_profile(), offered());
        draft.session = Some(with_profile());
        draft.in_game("6659117A");

        draft.virtual_pad.set_mouse(Stick::Left);

        assert!(!draft.waits().contains(&Setting::VirtualPad));
        draft.for_game = false;
        assert!(draft.waits().contains(&Setting::VirtualPad));
    }

    #[test]
    fn the_full_volume_stores_no_volume() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.volume = 100;

        let saved = draft.settings(|_| true).unwrap();

        assert_eq!(saved.volume, None);
        assert!(saved.mute_unfocused);
    }

    #[test]
    fn the_relay_at_its_default_port_stores_no_port() {
        let mut draft = SettingsDraft::new(&Settings::default(), offered());
        draft.relay = true;

        let saved = draft.settings(|_| true).unwrap();

        assert!(saved.relay);
        assert_eq!(saved.relay_port, None);
    }

    #[test]
    fn the_replay_row_shows_its_length() {
        let mut draft = SettingsDraft::new(&stored(), offered());

        let texts = drawn_texts(&mut draft);

        assert!(
            texts.iter().any(|text| text == "Instant replay"),
            "{texts:?}"
        );
        // The value and its suffix are drawn as two texts.
        assert!(texts.iter().any(|text| text.starts_with("90")), "{texts:?}");
    }

    #[test]
    fn the_replay_at_its_default_length_stores_no_length() {
        let mut draft = SettingsDraft::new(&Settings::default(), offered());
        draft.replay = true;

        let saved = draft.settings(|_| true).unwrap();

        assert!(saved.replay);
        assert_eq!(saved.replay_seconds, None);
    }

    #[test]
    fn the_decoders_and_renderers_have_plain_names_and_are_stored_by_their_own() {
        for name in seriousx_pipeline::decoder_names()
            .into_iter()
            .chain(seriousx_pipeline::renderer_choices())
        {
            assert_ne!(backend_text(name), name, "{name} has a plain name");
        }
        assert_eq!(backend_text("something-else"), "something-else");

        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.renderer = Some("wgpu".to_owned());
        let texts = drawn_texts(&mut draft);
        for shown in ["Internal", "Hardware"] {
            assert!(texts.iter().any(|text| text == shown), "{texts:?}");
        }
        let saved = draft.settings(|_| true).unwrap();
        assert_eq!(saved.decoder.as_deref(), Some("gpu-video"));
        assert_eq!(saved.renderer.as_deref(), Some("wgpu"));
    }

    #[test]
    fn the_software_renderer_is_refused_with_the_gpu_decoder() {
        let mut draft = SettingsDraft::new(&Settings::default(), offered());
        draft.renderer = Some("software".to_owned());
        draft.decoder = Some("gpu-video".to_owned());

        assert_eq!(
            draft.settings(|_| true),
            Err(text::settings_software_renderer().into())
        );

        draft.decoder = None;
        assert!(draft.settings(|_| true).is_ok());
    }

    #[test]
    fn nothing_stored_gives_the_defaults() {
        let draft = SettingsDraft::new(&Settings::default(), offered());

        assert_eq!(draft.input, InputPick::FirstController);
        assert_eq!(draft.present_mode, PresentModeSetting::NoTearing);
        assert_eq!(draft.receive_buffer_kib, 2048);
        assert!(!draft.relay);
        assert_eq!(draft.relay_port, 23_550);
        assert!(!draft.replay);
        assert_eq!(draft.replay_seconds, 30);
        assert_eq!(draft.session_start, SessionStart::OnlyConsole);
        assert_eq!(draft.scaling_filter, ScalingFilterSetting::Bilinear);
        assert_eq!(draft.audio_catch_up, CatchUpSetting::Drop);
        assert_eq!(
            draft.settings(|_| true),
            Ok(Settings {
                present_mode: Some(PresentModeSetting::NoTearing),
                ..Settings::default()
            })
        );
    }

    #[test]
    fn each_decoder_is_shown_by_its_own_name() {
        let names = ["gpu-video", "ffmpeg", "mediacodec", "media-foundation"].map(backend_text);

        assert_eq!(
            names,
            ["Internal", "FFmpeg", "MediaCodec", "Media Foundation"]
        );
    }

    #[test]
    fn the_scaling_filters_are_listed_with_the_owners_names() {
        let names: Vec<_> = ScalingFilterSetting::ALL
            .into_iter()
            .map(scaling_filter_text)
            .collect();

        assert_eq!(
            names,
            [
                "Bilinear",
                "Catmull-Rom",
                "FSR 1",
                "FSR 1 (sharpened)",
                "Lanczos-3",
                "NIS",
                "NIS (sharpened)"
            ]
        );
    }

    #[test]
    fn the_catch_ups_are_listed_with_the_owners_names() {
        let names: Vec<&str> = CatchUpSetting::ALL.into_iter().map(catch_up_text).collect();

        assert_eq!(names, ["Drop late audio", "Speed up audio"]);
    }

    #[test]
    fn the_input_picks_are_stored_as_the_file_names_them() {
        for (stored, pick) in [
            (None, InputPick::FirstController),
            (Some("keyboard and mouse"), InputPick::KeyboardMouse),
            (Some("virtual pad"), InputPick::VirtualPad),
            (
                Some("Virtual Pad"),
                InputPick::Named("Virtual Pad".to_owned()),
            ),
            (Some("Pad A"), InputPick::Named("Pad A".to_owned())),
        ] {
            assert_eq!(InputPick::of(stored), pick);
            assert_eq!(pick.stored().as_deref(), stored);
        }
        assert_eq!(
            InputPick::KeyboardMouse.choice(),
            DeviceChoice::KeyboardMouse
        );
        assert_eq!(InputPick::VirtualPad.choice(), DeviceChoice::VirtualPad);
    }

    #[test]
    fn a_folder_must_be_a_whole_path_that_exists() {
        let mut draft = SettingsDraft::new(&Settings::default(), offered());

        draft.folder = "clips".to_owned();
        assert_eq!(
            draft.settings(|_| true),
            Err("Name the recordings folder with its whole path.".into())
        );
        draft.folder = format!("{CLIPS}/no-such-folder");
        assert_eq!(
            draft.settings(|_| false),
            Err("The recordings folder does not exist.".into())
        );
        draft.folder = "  ".to_owned();
        assert_eq!(draft.settings(|_| false).unwrap().recordings_folder, None);
    }

    #[test]
    fn a_chosen_folder_fills_the_field_and_clears_the_reason() {
        let mut draft = SettingsDraft::new(&Settings::default(), offered());
        draft.folder = "clips".to_owned();
        draft.failure = Some("Name the recordings folder with its whole path.".into());

        assert_eq!(draft.folder_to_open(), None);
        draft.take_folder(Path::new(CLIPS));

        assert_eq!(draft.folder, CLIPS);
        assert_eq!(draft.failure, None);
        assert_eq!(draft.folder_to_open(), Some(PathBuf::from(CLIPS)));
    }

    #[test]
    fn the_screenshots_folder_is_checked_like_the_recordings_folder() {
        let mut draft = SettingsDraft::new(&Settings::default(), offered());

        draft.screenshots_folder = "shots".to_owned();
        assert_eq!(
            draft.settings(|_| true),
            Err("Name the screenshots folder with its whole path.".into())
        );
        draft.screenshots_folder = format!("{SHOTS}/no-such-folder");
        assert_eq!(
            draft.settings(|_| false),
            Err("The screenshots folder does not exist.".into())
        );
        draft.screenshots_folder = SHOTS.to_owned();
        assert_eq!(
            draft.settings(|_| true).unwrap().screenshots_folder,
            Some(PathBuf::from(SHOTS))
        );
        draft.screenshots_folder = String::new();
        assert_eq!(draft.settings(|_| false).unwrap().screenshots_folder, None);
    }

    #[test]
    fn the_chooser_fills_the_field_it_was_opened_for() {
        let mut draft = SettingsDraft::new(&stored(), offered());

        draft.picking = FolderField::Screenshots;
        assert_eq!(draft.folder_to_open(), Some(PathBuf::from(SHOTS)));
        draft.take_folder(Path::new(CLIPS));

        assert_eq!(draft.screenshots_folder, CLIPS);
        assert_eq!(draft.folder, CLIPS);
        draft.picking = FolderField::Recordings;
        draft.take_folder(Path::new(SHOTS));
        assert_eq!(draft.folder, SHOTS);
        assert_eq!(draft.screenshots_folder, CLIPS);
    }

    #[test]
    fn save_checks_the_end_session_combination_and_stores_only_a_change() {
        let mut draft = SettingsDraft::new(&Settings::default(), offered());
        assert_eq!(draft.settings(|_| true).unwrap().end_combination, None);

        draft.end_buttons = Button::A as u16;
        assert_eq!(
            draft.settings(|_| true),
            Err("Choose at least two buttons for the end-session combination.".into())
        );
        draft.end_buttons = Button::View as u16 | Button::Menu as u16;
        assert_eq!(
            draft.settings(|_| true),
            Err(
                "View and Menu together are the guide button, so they cannot be the combination."
                    .into()
            )
        );
        draft.end_buttons = Button::Menu as u16 | Button::A as u16;
        assert_eq!(
            draft.settings(|_| true).unwrap().end_combination,
            EndCombination::new(&[Button::A, Button::Menu]).ok()
        );
    }

    #[test]
    fn the_end_session_rows_say_how_long_to_hold_and_store_only_a_change() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        let texts = drawn_texts(&mut draft);
        for text in [
            "Hold these together for 7 seconds to end the session. After 1 second they open the stream bar.",
            "Hold time to end session",
        ] {
            assert!(texts.iter().any(|drawn| drawn == text), "{text}: {texts:?}");
        }

        let mut draft = SettingsDraft::new(&Settings::default(), offered());
        assert_eq!(draft.end_hold, 3);
        assert_eq!(draft.settings(|_| true).unwrap().end_hold, None);
        draft.end_hold = 5;
        assert_eq!(draft.settings(|_| true).unwrap().end_hold, EndHold::new(5));
    }

    #[test]
    fn the_end_session_row_shows_a_toggle_for_each_button_but_the_guide() {
        let mut draft = SettingsDraft::new(&stored(), offered());

        let texts = drawn_texts(&mut draft);

        assert!(
            texts.iter().any(|text| text == "End session combination"),
            "{texts:?}"
        );
        assert!(
            texts
                .iter()
                .any(|text| text == "Turn the console off after a session"),
            "{texts:?}"
        );
        for button in ALL_BUTTONS {
            let label = controller_outline::label(button).to_owned();
            assert_eq!(
                texts.contains(&label),
                button != Button::Nexus,
                "{label}: {texts:?}"
            );
        }
    }

    #[test]
    fn the_screenshots_folder_row_shows_its_folder() {
        let mut draft = SettingsDraft::new(&stored(), offered());

        let texts = drawn_texts(&mut draft);

        assert!(
            texts.iter().any(|text| text == "Screenshots folder"),
            "{texts:?}"
        );
        assert!(texts.iter().any(|text| text == SHOTS), "{texts:?}");
    }

    #[cfg(unix)]
    #[test]
    fn a_chosen_folder_whose_name_is_not_text_is_refused() {
        use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
        let mut draft = SettingsDraft::new(&stored(), offered());

        draft.take_folder(Path::new(OsStr::from_bytes(b"/data/\xff")));

        assert_eq!(draft.folder, CLIPS);
        assert_eq!(
            draft.failure,
            Some("The recordings folder's name cannot be stored.".into())
        );
    }

    #[test]
    fn a_binding_set_by_pressing_fills_its_row_and_a_cancel_keeps_it() {
        let mut draft = SettingsDraft::new(&stored(), offered());

        draft.capturing = Some(ClientAction::NextWindowMode);
        draft.take_binding(Some("Ctrl+KeyM".parse().unwrap()));
        assert_eq!(draft.keys.window_mode.to_string(), "Ctrl+KeyM");
        assert_eq!(draft.capturing, None);

        draft.capturing = Some(ClientAction::LetGoPointer);
        draft.take_binding(None);
        assert_eq!(draft.keys.let_go_pointer.to_string(), "Ctrl+Alt");
        assert_eq!(draft.capturing, None);
    }

    #[test]
    fn the_same_key_twice_is_refused_on_save() {
        let mut draft = SettingsDraft::new(&stored(), offered());

        draft.keys.let_go_pointer = draft.keys.window_mode;
        assert_eq!(
            draft.settings(|_| true),
            Err("Next window mode and Let go of the pointer have the same key.".into())
        );
        draft.keys.let_go_pointer = "Ctrl+Alt".parse().unwrap();
        draft.keys.show_overlay = draft.keys.window_mode;
        assert_eq!(
            draft.settings(|_| true),
            Err("Next window mode and Show or hide the delay overlay have the same key.".into())
        );
    }

    #[test]
    fn the_remapping_opens_on_the_input_devices_controller() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft
            .button_maps
            .insert("Pad B".to_owned(), ButtonMap::default());

        assert_eq!(draft.remap_controllers(), ["Pad A", "Pad B"]);
        draft.open_remap();
        assert_eq!(
            draft.remap.as_ref().unwrap().controller.as_deref(),
            Some("Pad B")
        );

        draft.input = InputPick::FirstController;
        draft.open_remap();
        assert_eq!(
            draft.remap.as_ref().unwrap().controller.as_deref(),
            Some("Pad A")
        );
    }

    /// A draft whose remapping shows the virtual pad, waiting for a key or
    /// mouse button for `target`.
    fn waiting_pad(target: PadTarget) -> SettingsDraft {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.input = InputPick::VirtualPad;
        draft.open_remap();
        draft.remap.as_mut().unwrap().pad_waiting = Some(target);
        draft
    }

    #[test]
    fn the_regions_of_the_last_cloud_token_are_offered_after_automatic() {
        let names = |draft: &SettingsDraft| -> Vec<Option<String>> {
            let regions = draft.offered_regions().into_iter();
            regions
                .map(|region| region.name().map(str::to_owned))
                .collect()
        };
        let mut settings = Settings::default();
        let mut draft = SettingsDraft::new(&settings, offered());
        let all = [
            None,
            // By country: India comes before the United Kingdom.
            Some("CENTRALINDIA".to_owned()),
            Some("UKSOUTH".to_owned()),
        ];
        assert_eq!(names(&draft), all);
        assert_eq!(
            draft.settings(|_| true).unwrap().cloud_region,
            CloudRegion::AUTOMATIC
        );

        draft.cloud_region = CloudRegion::new("centralindia").unwrap();
        settings = draft.settings(|_| true).unwrap();
        assert_eq!(settings.cloud_region.name(), Some("CENTRALINDIA"));

        // Before the first token: Automatic and the stored one.
        let before = Offered {
            cloud_regions: Vec::new(),
            ..offered()
        };
        let draft = SettingsDraft::new(&settings, before);
        assert_eq!(names(&draft), all[..2]);
        assert!(!draft.changed());
    }

    #[test]
    fn controllers_listed_after_the_screen_opened_are_offered() {
        let mut draft = SettingsDraft::new(
            &Settings::default(),
            Offered {
                controllers: Vec::new(),
                ..offered()
            },
        );
        draft.open_remap();
        assert_eq!(draft.read_controller(), None);

        draft.take_controllers(vec!["Pad A".to_owned(), "Pad B".to_owned()]);

        assert_eq!(draft.remap_controllers(), ["Pad A", "Pad B"]);
        assert_eq!(draft.read_controller(), Some("Pad A"));
        assert!(!draft.changed());
        // A later list does not take the controller shown away.
        draft.take_controllers(vec!["Pad B".to_owned()]);
        assert_eq!(draft.read_controller(), Some("Pad A"));
    }

    #[test]
    fn the_input_devices_list_the_virtual_pad_after_keyboard_and_mouse() {
        let draft = SettingsDraft::new(&stored(), offered());

        let names: Vec<String> = draft
            .input_picks()
            .into_iter()
            .map(|(_, name)| name)
            .collect();

        assert_eq!(
            names,
            [
                "First controller",
                "Keyboard and mouse",
                "Virtual pad",
                "Pad A",
                "Pad B (not connected)"
            ]
        );
    }

    #[test]
    fn the_remapping_opens_on_the_virtual_pad_when_it_is_the_input_device() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.input = InputPick::VirtualPad;

        draft.open_remap();

        assert!(draft.remap.as_ref().unwrap().pad);
        assert_eq!(draft.read_controller(), None);
        assert!(!draft.capturing_pad());
        draft.remap.as_mut().unwrap().pad_waiting = Some(PadTarget::LeftTrigger);
        assert!(draft.capturing_pad());
    }

    #[test]
    fn a_key_pressed_for_a_part_of_the_pad_moves_there() {
        let mut draft = waiting_pad(PadTarget::Button(Button::A));

        draft.take_pad_input(Some(PadInput::key("KeyR")));

        assert!(!draft.capturing_pad());
        assert_eq!(
            draft.virtual_pad.target_of(&PadInput::key("KeyR")),
            Some(PadTarget::Button(Button::A))
        );
        assert_eq!(
            draft.virtual_pad.inputs_of(PadTarget::Button(Button::X)),
            []
        );
        let saved = draft.settings(|_| true).unwrap();
        assert_eq!(saved.virtual_pad, draft.virtual_pad);
    }

    #[test]
    fn a_client_key_is_refused_for_the_pad_and_a_cancel_changes_nothing() {
        let mut draft = waiting_pad(PadTarget::Button(Button::A));

        // F12 is "Next window mode" in the stored settings.
        draft.take_pad_input(Some(PadInput::key("F12")));
        assert_eq!(draft.failure, Some(text::remap_client_key().into()));
        assert_eq!(draft.virtual_pad, PadMap::default());

        let mut draft = waiting_pad(PadTarget::Button(Button::A));
        draft.take_pad_input(None);
        assert!(!draft.capturing_pad());
        assert_eq!(draft.virtual_pad, PadMap::default());
    }

    #[test]
    fn the_pads_outline_names_its_parts_keys_and_mouse_settings() {
        let mut draft = waiting_pad(PadTarget::LeftTrigger);

        let texts = drawn_texts(&mut draft);

        for text in [
            "Virtual pad",
            "Press the key or mouse button for LT.",
            "LT",
            "RMB",
            "Space",
            "W",
            "Left click",
            "Nothing",
            "Mouse moves",
            "Right stick",
            "Mouse sensitivity",
            "Cancel",
            "Default",
        ] {
            assert!(texts.iter().any(|drawn| drawn == text), "{text}: {texts:?}");
        }
    }

    #[test]
    fn the_pads_changes_are_listed_by_part() {
        let mut map = PadMap::default();
        map.set(
            PadInput::Mouse(MouseButton::Middle),
            PadTarget::Button(Button::Nexus),
        );
        map.set_inputs(PadTarget::Button(Button::Menu), Vec::new());

        assert_eq!(
            pad_changes_line(&map.changes()),
            "Changed: Menu: nothing, Guide: Middle click"
        );
    }

    /// The remapping of Pad A, whose reader told of `reach`, drawn; then
    /// what a click on each button of the rumble test asks for.
    fn rumble_tests(reach: Option<RumbleReach>) -> (Vec<String>, Vec<Option<Motor>>) {
        use crate::theme::testing::{click_on, frame};

        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.input = InputPick::FirstController;
        draft.open_remap();
        draft.take_told(Some(Told::Reach(reach)), Instant::now());
        let size = egui::vec2(1280.0, 720.0);
        let context = theme::new_context();
        let mut draw = |events| {
            let mut action = None;
            let texts = frame(&context, size, events, |ui| action = draft.show(ui));
            (action, texts)
        };
        for _ in 0..3 {
            draw(Vec::new());
        }
        let (_, texts) = draw(Vec::new());
        let asked = ["Strong", "Weak", "Left trigger", "Right trigger"]
            .into_iter()
            .map(|text| match draw(click_on(&texts, text)).0 {
                Some(SettingsAction::TestMotor(motor)) => Some(motor),
                None => None,
                other => panic!("{text}: {other:?}"),
            })
            .collect();
        (texts.into_iter().map(|(text, _)| text).collect(), asked)
    }

    #[test]
    fn the_rumble_test_offers_the_motors_that_can_be_reached() {
        let body = [Some(Motor::Strong), Some(Motor::Weak)];
        let all = [
            body[0],
            body[1],
            Some(Motor::LeftTrigger),
            Some(Motor::RightTrigger),
        ];
        for (reach, asked) in [
            (Some(RumbleReach::BodyAndTriggers), all),
            (Some(RumbleReach::Body), [body[0], body[1], None, None]),
            (Some(RumbleReach::Nothing), [None; 4]),
            (None, [None; 4]),
        ] {
            assert_eq!(rumble_tests(reach).1, asked, "{reach:?}");
        }
    }

    #[test]
    fn the_rumble_test_says_why_a_motor_cannot_be_tested() {
        let (texts, _) = rumble_tests(Some(RumbleReach::Body));
        assert!(
            texts
                .iter()
                .any(|text| text.starts_with("The trigger motors cannot")),
            "{texts:?}"
        );

        assert_eq!(rumble_line(true, None), None, "until the reader has told");
        assert_eq!(
            rumble_line(false, None),
            Some("Connect the controller to test its rumble.")
        );
        assert_eq!(rumble_line(true, Some(RumbleReach::BodyAndTriggers)), None);
        assert!(rumble_line(true, Some(RumbleReach::Nothing)).is_some());
    }

    #[test]
    fn a_failed_read_ends_the_rumble_test() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.input = InputPick::FirstController;
        draft.open_remap();
        let now = Instant::now();
        draft.take_told(Some(Told::Reach(Some(RumbleReach::Body))), now);

        draft.take_told(None, now);

        assert_eq!(draft.remap.as_ref().unwrap().reach, None);
        assert_eq!(
            draft.failure,
            Some("The controllers could not be read.".into())
        );
    }

    #[test]
    fn a_press_sets_the_clicked_button_or_nothing() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.input = InputPick::FirstController;
        draft.open_remap();

        draft.click(Target::Sends(Button::X));
        assert_eq!(draft.waiting(), Some(Target::Sends(Button::X)));
        draft.take_press(Some(Button::Y), Instant::now());
        draft.click(Target::Nothing);
        draft.take_press(Some(Button::Nexus), Instant::now());

        let map = draft.map_of("Pad A");
        assert_eq!(map.sends(Button::Y), Some(Button::X));
        assert_eq!(map.sends(Button::Nexus), None);
        assert_eq!(draft.waiting(), None);
        assert_eq!(draft.settings(|_| true).unwrap().button_maps["Pad A"], map);
    }

    #[test]
    fn a_second_click_keeps_waiting_and_a_failed_read_says_so() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.input = InputPick::FirstController;
        draft.open_remap();
        assert_eq!(draft.read_controller(), Some("Pad A"));

        draft.click(Target::Sends(Button::A));
        draft.click(Target::Sends(Button::A));
        assert_eq!(draft.waiting(), Some(Target::Sends(Button::A)));

        draft.click(Target::Sends(Button::A));
        draft.take_press(None, Instant::now());
        assert_eq!(
            draft.failure,
            Some("The controllers could not be read.".into())
        );
        assert!(draft.map_of("Pad A").is_default());
    }

    #[test]
    fn a_default_mapping_is_not_saved() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft
            .button_maps
            .insert("Pad A".to_owned(), ButtonMap::default());

        assert!(draft.settings(|_| true).unwrap().button_maps.is_empty());
    }

    #[test]
    fn a_press_without_a_wait_is_only_shown_for_a_moment() {
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.input = InputPick::FirstController;
        draft.open_remap();
        let now = Instant::now();

        draft.take_press(Some(Button::B), now);

        assert!(draft.map_of("Pad A").is_default());
        assert!(draft.shows_press(now + Duration::from_millis(500)));
        assert!(!draft.shows_press(now + PRESS_SHOWN));
    }

    #[test]
    fn clear_library_asks_once_and_says_it_was_cleared() {
        let context = crate::theme::new_context();
        let mut draft = SettingsDraft::new(&stored(), offered());
        draft.section = Section::Account;
        let frame = |draft: &mut SettingsDraft, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 4000.0),
                )),
                events,
                ..egui::RawInput::default()
            };
            let mut action = None;
            let mut output = context.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| action = draft.show(ui));
            });
            output.textures_delta.clear();
            let mut shapes: Vec<egui::Shape> = output.shapes.into_iter().map(|c| c.shape).collect();
            let mut texts = Vec::new();
            while let Some(shape) = shapes.pop() {
                match shape {
                    egui::Shape::Vec(inner) => shapes.extend(inner),
                    egui::Shape::Text(text) => {
                        let rect = text.galley.rect.translate(text.pos.to_vec2());
                        texts.push((text.galley.text().to_owned(), rect));
                    }
                    _ => {}
                }
            }
            (action, texts)
        };

        let (_, texts) = frame(&mut draft, Vec::new());
        let at = texts
            .iter()
            .find(|(text, _)| text == "Clear library")
            .unwrap_or_else(|| panic!("no Clear library: {texts:?}"))
            .1
            .center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let (action, _) = frame(
            &mut draft,
            vec![egui::Event::PointerMoved(at), button(true), button(false)],
        );
        assert_eq!(action, Some(SettingsAction::ClearLibrary));

        let (_, texts) = frame(&mut draft, Vec::new());
        assert!(
            texts
                .iter()
                .any(|(text, _)| text == text::settings_library_cleared()),
            "{texts:?}"
        );
        assert!(!texts.iter().any(|(text, _)| text == "Clear library"));
    }
}
