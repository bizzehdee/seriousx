//! Writing the settings window's options into `seriousx.toml`, which the
//! user also edits: only the window's keys change, and every other key,
//! comment and blank line stays ([desk check](../../../docs/decisions/m7-settings-file-desk-check.md)).

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use seriousx_input::{Button, ButtonMaps, PadInput, PadMap};
use seriousx_transport::ReceiveBuffer;
use toml_edit::{Array, DocumentMut, Item, Table, value};

use crate::{
    config::{
        CatchUpSetting, CloudGames, CloudRegion, Config, EndCombination, EndHold,
        PresentModeSetting, Profile, Profiles, RelayPort, ReplaySeconds, ResolutionSetting,
        SENDS_NOTHING, ScalingFilterSetting, SessionStart, ViewModeSetting, Volume,
    },
    key_bindings::{ClientAction, KeyBindings},
    store_country::StoreCountry,
    text::{self, Language},
};

/// A new configuration folder and file are for the user alone.
#[cfg(unix)]
const FOLDER_MODE: u32 = 0o700;
#[cfg(unix)]
const FILE_MODE: u32 = 0o600;

/// The options that the settings window stores in the file. A `None`
/// removes its key, so that the default applies.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Settings {
    pub(crate) input_device: Option<String>,
    pub(crate) decoder: Option<String>,
    pub(crate) renderer: Option<String>,
    pub(crate) present_mode: Option<PresentModeSetting>,
    pub(crate) max_resolution: Option<ResolutionSetting>,
    pub(crate) scaling_filter: Option<ScalingFilterSetting>,
    pub(crate) view_mode: Option<ViewModeSetting>,
    pub(crate) audio_catch_up: Option<CatchUpSetting>,
    /// The socket's receive buffer; `None` for the default (#194).
    pub(crate) receive_buffer: Option<ReceiveBuffer>,
    /// The region of the cloud servers (#238).
    pub(crate) cloud_region: CloudRegion,
    /// How "My library" shows the cloud's games (#246).
    pub(crate) cloud_games: CloudGames,
    /// The country of the store's prices; the system's for none (#291).
    pub(crate) store_country: Option<StoreCountry>,
    pub(crate) recordings_folder: Option<PathBuf>,
    pub(crate) keys: KeyBindings,
    /// The controllers' mappings; a controller at the default has none.
    pub(crate) button_maps: ButtonMaps,
    /// When the picker starts a session by itself; `None` for the default.
    pub(crate) session_start: Option<SessionStart>,
    /// The virtual pad's mapping (#202).
    pub(crate) virtual_pad: PadMap,
    /// Whether each session relays the stream to OBS (#206).
    pub(crate) relay: bool,
    /// The relay's port; `None` for the default.
    pub(crate) relay_port: Option<RelayPort>,
    /// Whether each session keeps an instant replay (#207).
    pub(crate) replay: bool,
    /// The replay's length; `None` for the default.
    pub(crate) replay_seconds: Option<ReplaySeconds>,
    /// The folder screenshots go to; `None` for the Pictures folder (#208).
    pub(crate) screenshots_folder: Option<PathBuf>,
    /// The end-session combination; `None` for the default (#210).
    pub(crate) end_combination: Option<EndCombination>,
    /// How long it is held; `None` for the default (#239).
    pub(crate) end_hold: Option<EndHold>,
    /// Whether the console is turned off after a session the user ended
    /// (#211).
    pub(crate) turn_off_after: bool,
    /// The volume; `None` for the default (#215).
    pub(crate) volume: Option<Volume>,
    /// Whether the sound is muted while the window is not focused (#215).
    pub(crate) mute_unfocused: bool,
    /// Whether the poor connection warning is turned off (#216).
    pub(crate) connection_warning_off: bool,
    /// Whether a notice tells of an unlocked achievement (#260).
    pub(crate) achievement_notice: bool,
    /// Whether the desktop is not told when an install ends (#258).
    pub(crate) notify_installs_off: bool,
    /// Whether it is told when a friend comes online (#258).
    pub(crate) notify_friends: bool,
    /// Whether a newer release is looked for; `None` while the user has not
    /// been asked (#218).
    pub(crate) check_releases: Option<bool>,
    /// The window's language; `None` for the system's (#243).
    pub(crate) language: Option<Language>,
    /// The settings of each game, by title ID (#214).
    pub(crate) profiles: Profiles,
}

impl Settings {
    /// The options that `config` holds.
    pub(crate) fn of(config: &Config) -> Self {
        Self {
            input_device: config
                .input
                .input_device
                .as_ref()
                .map(|name| name.as_str().to_owned()),
            decoder: config
                .video
                .decoder
                .as_ref()
                .map(|name| name.as_str().to_owned()),
            renderer: config
                .video
                .renderer
                .as_ref()
                .map(|name| name.as_str().to_owned()),
            present_mode: config.video.present_mode,
            max_resolution: config.video.max_resolution,
            scaling_filter: config.video.scaling_filter,
            view_mode: config.video.view_mode,
            audio_catch_up: config.audio.catch_up,
            receive_buffer: config.network.receive_buffer_kib,
            cloud_region: config.cloud.region.clone(),
            cloud_games: config.cloud.library,
            store_country: config.store.country(),
            recordings_folder: config
                .recording
                .folder
                .as_ref()
                .map(|folder| folder.path().to_owned()),
            keys: config.keys.bindings(),
            button_maps: config.buttons.maps(),
            session_start: config.session.start,
            virtual_pad: config.virtual_pad.map(),
            relay: config.relay.enabled,
            relay_port: config.relay.port,
            replay: config.replay.enabled,
            replay_seconds: config.replay.seconds,
            screenshots_folder: config
                .screenshot
                .folder
                .as_ref()
                .map(|folder| folder.path().to_owned()),
            end_combination: config.controller.end_session,
            end_hold: config.controller.end_session_hold,
            turn_off_after: config.session.turn_off_after,
            volume: config.audio.volume,
            mute_unfocused: config.audio.mute_unfocused,
            connection_warning_off: !config.session.connection_warning,
            achievement_notice: config.session.achievement_notice,
            notify_installs_off: !config.notifications.installs,
            notify_friends: config.notifications.friends,
            check_releases: config.updates.check,
            language: config.interface.language(),
            profiles: config.profiles.profiles(),
        }
    }
}

/// Why the settings were not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SaveError {
    /// The file exists and could not be read or parsed, so it is kept.
    Unreadable,
    /// The settings would make a file that the client refuses.
    Invalid,
    /// The file could not be written.
    Unwritable,
}

impl SaveError {
    /// The line that the settings screen shows.
    pub(crate) fn line(&self) -> &'static str {
        match self {
            Self::Unreadable => text::settings_file_not_read(),
            Self::Invalid => text::settings_invalid(),
            Self::Unwritable => text::settings_not_saved(),
        }
    }
}

/// Stores `settings` in the file at `path`, creating it and its folder
/// when missing. The file is written beside and renamed over the old one,
/// whose permissions it keeps.
pub(crate) fn save(path: &Path, settings: &Settings) -> Result<(), SaveError> {
    edit(path, |document| apply(document, settings))
}

/// Stores `volume` in the file at `path`, as [`save`] does, changing only
/// `[audio] volume` (#215): the stream bar's slider sets it.
pub(crate) fn save_volume(path: &Path, volume: Volume) -> Result<(), SaveError> {
    edit(path, |document| {
        set_volume(document, volume);
        Some(())
    })
}

/// Stores the answer to whether a newer release is looked for in the file at
/// `path`, as [`save`] does, changing only that (#218).
pub(crate) fn save_release_check(path: &Path, check: bool) -> Result<(), SaveError> {
    edit(path, |document| {
        set(document, "updates", "check", Some(check));
        Some(())
    })
}

/// Reads the file at `path`, or an empty one when it is missing, changes it
/// with `change`, and writes it back when the client would still load it.
fn edit(path: &Path, change: impl FnOnce(&mut DocumentMut) -> Option<()>) -> Result<(), SaveError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            tracing::warn!(kind = ?error.kind(), "the configuration file could not be read");
            return Err(SaveError::Unreadable);
        }
    };
    let mut document: DocumentMut = text.parse().map_err(|_| SaveError::Unreadable)?;
    change(&mut document).ok_or(SaveError::Invalid)?;
    let text = document.to_string();
    // Never write a file that the next start would refuse.
    toml_edit::de::from_str::<Config>(&text).map_err(|_| SaveError::Invalid)?;
    write(path, &text).map_err(|error| {
        tracing::warn!(kind = ?error.kind(), "the configuration file could not be written");
        SaveError::Unwritable
    })
}

/// Sets or removes each key of `settings`; none when a path is not text.
fn apply(document: &mut DocumentMut, settings: &Settings) -> Option<()> {
    let folder = match &settings.recordings_folder {
        Some(folder) => Some(folder.to_str()?.to_owned()),
        None => None,
    };
    let screenshots_folder = match &settings.screenshots_folder {
        Some(folder) => Some(folder.to_str()?.to_owned()),
        None => None,
    };
    set(
        document,
        "input",
        "input_device",
        settings.input_device.clone(),
    );
    // The input system's key, which the client no longer reads (#193).
    set(document, "input", "system", None::<String>);
    set(document, "video", "decoder", settings.decoder.clone());
    set(document, "video", "renderer", settings.renderer.clone());
    set(
        document,
        "video",
        "present_mode",
        settings.present_mode.map(|mode| mode.name().to_owned()),
    );
    set(
        document,
        "video",
        "max_resolution",
        settings.max_resolution.map(|level| level.name().to_owned()),
    );
    set(
        document,
        "video",
        "scaling_filter",
        settings
            .scaling_filter
            .map(|filter| filter.name().to_owned()),
    );
    set(
        document,
        "video",
        "view_mode",
        settings.view_mode.map(|mode| mode.name().to_owned()),
    );
    set(
        document,
        "audio",
        "catch_up",
        settings
            .audio_catch_up
            .map(|catch_up| catch_up.name().to_owned()),
    );
    set_volume(document, settings.volume.unwrap_or_default());
    set(
        document,
        "audio",
        "mute_unfocused",
        settings.mute_unfocused.then_some(true),
    );
    set(
        document,
        "network",
        "receive_buffer_kib",
        settings.receive_buffer.map(|size| i64::from(size.kib())),
    );
    set(document, "recording", "folder", folder);
    set(document, "screenshot", "folder", screenshots_folder);
    set(
        document,
        "controller",
        "end_session",
        settings
            .end_combination
            .filter(|combination| *combination != EndCombination::default())
            .map(|combination| {
                combination
                    .buttons()
                    .into_iter()
                    .map(Button::name)
                    .collect::<Array>()
            }),
    );
    set(
        document,
        "controller",
        "end_session_hold",
        settings
            .end_hold
            .filter(|hold| *hold != EndHold::default())
            .map(|hold| i64::from(hold.seconds())),
    );
    set(
        document,
        "cloud",
        "region",
        settings.cloud_region.name().map(str::to_owned),
    );
    set(
        document,
        "cloud",
        "library",
        (settings.cloud_games != CloudGames::default())
            .then(|| settings.cloud_games.name().to_owned()),
    );
    set(
        document,
        "store",
        "country",
        settings
            .store_country
            .map(|country| country.code().to_owned()),
    );
    set(document, "relay", "enabled", settings.relay.then_some(true));
    set(
        document,
        "relay",
        "port",
        settings.relay_port.map(|port| i64::from(port.number())),
    );
    set(
        document,
        "replay",
        "enabled",
        settings.replay.then_some(true),
    );
    set(
        document,
        "replay",
        "seconds",
        settings
            .replay_seconds
            .map(|seconds| i64::from(seconds.seconds())),
    );
    for action in ClientAction::ALL {
        let binding = settings.keys.of(action);
        set(
            document,
            "keys",
            key_name(action),
            (binding != action.default_binding()).then(|| binding.to_string()),
        );
    }
    set(
        document,
        "session",
        "start",
        settings.session_start.map(|start| start.name().to_owned()),
    );
    set(
        document,
        "session",
        "turn_off_after",
        settings.turn_off_after.then_some(true),
    );
    set(
        document,
        "session",
        "connection_warning",
        settings.connection_warning_off.then_some(false),
    );
    set(
        document,
        "session",
        "achievement_notice",
        settings.achievement_notice.then_some(true),
    );
    set(
        document,
        "notifications",
        "installs",
        settings.notify_installs_off.then_some(false),
    );
    set(
        document,
        "notifications",
        "friends",
        settings.notify_friends.then_some(true),
    );
    set(document, "updates", "check", settings.check_releases);
    set(
        document,
        "interface",
        "language",
        settings.language.map(|language| language.tag().to_owned()),
    );
    set_table(document, "buttons", buttons_table(&settings.button_maps));
    set_table(
        document,
        "virtual_pad",
        virtual_pad_table(&settings.virtual_pad),
    );
    set_table(document, "profiles", profiles_table(&settings.profiles));
    Some(())
}

/// Puts `table` in `document` as `name`, in place of the one there, or
/// removes it when it is empty.
fn set_table(document: &mut DocumentMut, name: &str, table: Table) {
    if table.is_empty() {
        document.remove(name);
    } else {
        document.insert(name, Item::Table(table));
    }
}

/// The `[profiles]` table: a table for each game, by title ID, with its
/// scaling filter when not the default and its `buttons` and
/// `virtual_pad` tables when not empty (#214). The tables are the window's
/// alone, so the comments in them do not stay.
fn profiles_table(profiles: &Profiles) -> Table {
    let mut tables = Table::new();
    tables.set_implicit(true);
    for (id, profile) in profiles {
        tables.insert(id, Item::Table(profile_table(profile)));
    }
    tables
}

fn profile_table(profile: &Profile) -> Table {
    let mut table = Table::new();
    if let Some(filter) = profile
        .scaling_filter
        .filter(|filter| *filter != ScalingFilterSetting::default())
    {
        table["scaling_filter"] = value(filter.name());
    }
    let buttons = buttons_table(&profile.button_maps);
    if !buttons.is_empty() {
        table.insert("buttons", Item::Table(buttons));
    }
    let pad = virtual_pad_table(&profile.virtual_pad);
    if !pad.is_empty() {
        table.insert("virtual_pad", Item::Table(pad));
    }
    table
}

/// Sets `[audio] volume`, or removes it at the default.
fn set_volume(document: &mut DocumentMut, volume: Volume) {
    set(
        document,
        "audio",
        "volume",
        (volume != Volume::default()).then(|| i64::from(volume.percent())),
    );
}

/// The `[virtual_pad]` table: what differs from the default, the mouse's
/// stick, the sensitivity, and in `keys` each target whose inputs differ;
/// empty when nothing differs. The table is the window's alone, so the
/// comments in it do not stay.
fn virtual_pad_table(map: &PadMap) -> Table {
    let default = PadMap::default();
    let mut pad = Table::new();
    if map.mouse() != default.mouse() {
        pad["mouse"] = value(map.mouse().name());
    }
    if map.sensitivity() != default.sensitivity() {
        // In tenths, so that 1.3 is written as 1.3.
        pad["sensitivity"] = value((f64::from(map.sensitivity()) * 10.0).round() / 10.0);
    }
    let mut keys = Table::new();
    for (target, inputs) in map.changes() {
        let names: Array = inputs.iter().map(PadInput::name).collect();
        keys[&target.name()] = value(names);
    }
    if !keys.is_empty() {
        pad.insert("keys", Item::Table(keys));
    }
    pad
}

/// The `[buttons]` table: a table per controller whose mapping is not the
/// default; empty when there is none. The tables are the window's alone,
/// so the comments in them do not stay.
fn buttons_table(maps: &ButtonMaps) -> Table {
    let mut buttons = Table::new();
    buttons.set_implicit(true);
    for (name, map) in maps.iter().filter(|(_, map)| !map.is_default()) {
        let mut table = Table::new();
        for (from, to) in map.changes() {
            table[from.name()] = value(to.map_or(SENDS_NOTHING, Button::name));
        }
        buttons.insert(name, Item::Table(table));
    }
    buttons
}

/// The key of `action` in the `[keys]` table.
fn key_name(action: ClientAction) -> &'static str {
    match action {
        ClientAction::NextWindowMode => "window_mode",
        ClientAction::LetGoPointer => "let_go_pointer",
        ClientAction::ShowOverlay => "show_overlay",
        ClientAction::SaveReplay => "save_replay",
        ClientAction::SaveScreenshot => "save_screenshot",
        ClientAction::Mute => "mute",
    }
}

/// Sets `key` of the table `table` to `text`, or removes it. A table that
/// is missing is made only for a value.
fn set<V: Into<toml_edit::Value>>(
    document: &mut DocumentMut,
    table: &str,
    key: &str,
    given: Option<V>,
) {
    match given {
        Some(given) => {
            if document.get(table).is_none() {
                document.insert(table, toml_edit::table());
            }
            document[table][key] = value(given);
        }
        None => {
            if let Some(table) = document.get_mut(table).and_then(Item::as_table_like_mut) {
                table.remove(key);
            }
        }
    }
}

fn write(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        folder_builder().create(folder)?;
    }
    let temporary = path.with_extension("toml.new");
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(FILE_MODE);
    let mut file = options.open(&temporary)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    if let Ok(old) = fs::metadata(path) {
        fs::set_permissions(&temporary, old.permissions())?;
    }
    fs::rename(&temporary, path)
}

#[cfg(unix)]
fn folder_builder() -> DirBuilder {
    let mut builder = DirBuilder::new();
    builder.recursive(true).mode(FOLDER_MODE);
    builder
}

#[cfg(not(unix))]
fn folder_builder() -> DirBuilder {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    builder
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// A folder in the temporary folder of the system that does not exist,
    /// removed when this is dropped.
    struct NewFolder(PathBuf);

    impl NewFolder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "seriousx-config-edit-{}-{name}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }

        fn file(&self) -> PathBuf {
            self.0.join("seriousx").join("seriousx.toml")
        }

        fn with(&self, text: &str) -> PathBuf {
            let path = self.file();
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }
    }

    impl Drop for NewFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn all() -> Settings {
        Settings {
            input_device: Some("Generic X-Box pad".to_owned()),
            decoder: Some("gpu-video".to_owned()),
            renderer: Some("wgpu".to_owned()),
            present_mode: Some(PresentModeSetting::Vsync),
            max_resolution: Some(ResolutionSetting::Reduced),
            scaling_filter: Some(ScalingFilterSetting::Fsr1Sharpened),
            view_mode: Some(ViewModeSetting::Crop),
            audio_catch_up: Some(CatchUpSetting::SpeedUp),
            receive_buffer: ReceiveBuffer::from_kib(4096),
            cloud_region: CloudRegion::new("RegionOne").unwrap(),
            cloud_games: CloudGames::Split,
            store_country: StoreCountry::of_code("PL"),
            recordings_folder: Some(PathBuf::from(CLIPS)),
            keys: KeyBindings {
                window_mode: "Ctrl+KeyM".parse().unwrap(),
                let_go_pointer: "Pause".parse().unwrap(),
                show_overlay: "Ctrl+F3".parse().unwrap(),
                save_replay: "Ctrl+KeyR".parse().unwrap(),
                save_screenshot: "Ctrl+KeyP".parse().unwrap(),
                mute: "Ctrl+KeyU".parse().unwrap(),
            },
            button_maps: {
                let mut map = seriousx_input::ButtonMap::default();
                map.set(Button::X, Some(Button::Y));
                map.set(Button::Y, Some(Button::X));
                map.set(Button::Nexus, None);
                ButtonMaps::from([("Generic X-Box pad".to_owned(), map)])
            },
            session_start: Some(SessionStart::LastConsole),
            virtual_pad: changed_pad(),
            relay: true,
            relay_port: RelayPort::new(40_000),
            replay: true,
            replay_seconds: ReplaySeconds::new(120),
            screenshots_folder: Some(PathBuf::from(SHOTS)),
            end_combination: EndCombination::new(&[Button::Menu, Button::A]).ok(),
            end_hold: EndHold::new(5),
            turn_off_after: true,
            volume: Volume::new(40),
            mute_unfocused: true,
            connection_warning_off: true,
            achievement_notice: true,
            notify_installs_off: true,
            notify_friends: true,
            check_releases: Some(false),
            language: Some(Language::ENGLISH),
            profiles: Profiles::from([(
                "6659117A".to_owned(),
                Profile {
                    scaling_filter: Some(ScalingFilterSetting::Lanczos3),
                    button_maps: {
                        let mut map = seriousx_input::ButtonMap::default();
                        map.set(Button::A, Some(Button::B));
                        ButtonMaps::from([("Generic X-Box pad".to_owned(), map)])
                    },
                    virtual_pad: changed_pad(),
                },
            )]),
        }
    }

    fn changed_pad() -> PadMap {
        let mut map = PadMap::default();
        map.set_mouse(seriousx_input::Stick::Left);
        map.set_sensitivity(1.3);
        map.set(
            PadInput::key("KeyR"),
            seriousx_input::PadTarget::Button(Button::A),
        );
        map
    }

    const HAND_WRITTEN: &str = "# My settings\n\n[auth]\n# The app's ID\nclient_id = \"00000000-0000-0000-0000-000000000000\"\n\n[input]\ninput_device = \"Old pad\" # the old one\n";

    #[test]
    fn saved_settings_load_back_and_the_comments_and_other_keys_stay() {
        let folder = NewFolder::new("keep");
        let path = folder.with(HAND_WRITTEN);

        save(&path, &all()).unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# My settings\n\n[auth]\n# The app's ID\nclient_id = "));
        let config = crate::config::load(&path).unwrap();
        assert_eq!(Settings::of(&config), all());
        assert_eq!(
            config.auth.client_id.as_str(),
            "00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn what_a_newer_version_wrote_stays() {
        let folder = NewFolder::new("newer");
        let newer = "[session]\nnewer = 7\n\n[newer_table]\nkey = \"value\"\n";
        let path = folder.with(newer);

        save(&path, &all()).unwrap();
        save(&path, &Settings::default()).unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("newer = 7"), "{text}");
        assert!(text.contains("[newer_table]\nkey = \"value\""), "{text}");
        assert!(crate::config::load(&path).is_ok());
    }

    #[test]
    fn the_answer_about_releases_changes_nothing_else() {
        let folder = NewFolder::new("releases");
        let path = folder.with(HAND_WRITTEN);
        save(&path, &all()).unwrap();

        save_release_check(&path, true).unwrap();

        let config = crate::config::load(&path).unwrap();
        let wanted = Settings {
            check_releases: Some(true),
            ..all()
        };
        assert_eq!(Settings::of(&config), wanted);
    }

    #[test]
    fn a_default_removes_its_key() {
        let folder = NewFolder::new("remove");
        let path = folder.with(HAND_WRITTEN);
        save(&path, &all()).unwrap();

        save(&path, &Settings::default()).unwrap();

        let config = crate::config::load(&path).unwrap();
        assert_eq!(Settings::of(&config), Settings::default());
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("input_device") && !text.contains("decoder"));
        assert!(!text.contains("window_mode") && !text.contains("let_go_pointer"));
        assert!(!text.contains("show_overlay") && !text.contains("save_replay"));
        assert!(!text.contains("save_screenshot") && !text.contains(SHOTS));
        assert!(!text.contains("end_session") && !text.contains("turn_off_after"));
        assert!(!text.contains("achievement_notice"));
        assert!(!text.contains("country"));
        assert!(!text.contains("[buttons"));
        assert!(!text.contains("[virtual_pad"));
        assert!(!text.contains("start ="));
        assert!(!text.contains("max_resolution"));
        assert!(!text.contains("scaling_filter"));
        assert!(!text.contains("view_mode"));
        assert!(!text.contains("catch_up"));
        assert!(!text.contains("volume") && !text.contains("mute"));
        assert!(!text.contains("connection_warning") && !text.contains("language ="));
        assert!(!text.contains("receive_buffer_kib") && !text.contains("region ="));
        assert!(!text.contains("enabled =") && !text.contains("port ="));
        assert!(!text.contains("seconds =") && !text.contains("check ="));
        assert!(!text.contains("installs =") && !text.contains("friends ="));
        assert!(!text.contains("system ="));
        assert!(text.contains("client_id"));
    }

    #[test]
    fn profiles_are_written_as_a_table_of_each_game_and_load_back() {
        let folder = NewFolder::new("profiles");
        let path = folder.with(HAND_WRITTEN);

        save(&path, &all()).unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("[profiles.6659117A]\nscaling_filter = \"lanczos3\""),
            "{text}"
        );
        assert!(
            text.contains("[profiles.6659117A.buttons.\"Generic X-Box pad\"]"),
            "{text}"
        );
        assert!(text.contains("[profiles.6659117A.virtual_pad]"), "{text}");
        assert!(text.contains("# The app's ID"), "the comments stay: {text}");
        let config = crate::config::load(&path).unwrap();
        assert_eq!(config.profiles.profiles(), all().profiles);
    }

    #[test]
    fn no_profiles_remove_the_table() {
        let folder = NewFolder::new("no-profiles");
        let path = folder.with(HAND_WRITTEN);
        save(&path, &all()).unwrap();

        save(
            &path,
            &Settings {
                profiles: Profiles::new(),
                ..all()
            },
        )
        .unwrap();

        assert!(!fs::read_to_string(&path).unwrap().contains("profiles"));
    }

    #[test]
    fn the_bars_volume_changes_only_its_key() {
        let folder = NewFolder::new("volume");
        let path = folder.with(HAND_WRITTEN);

        save_volume(&path, Volume::new(35).unwrap()).unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with(HAND_WRITTEN), "{text}");
        assert!(text.ends_with("\n[audio]\nvolume = 35\n"), "{text}");
        save_volume(&path, Volume::FULL).unwrap();
        let config = crate::config::load(&path).unwrap();
        assert_eq!(config.audio.volume, None);
    }

    #[test]
    fn saving_drops_the_old_input_system_key_and_keeps_the_rest() {
        let folder = NewFolder::new("old-system");
        let path = folder.with("[input]\ninput_device = \"Old pad\"\nsystem = \"compatible\"\n");
        let settings = Settings {
            input_device: Some("Old pad".to_owned()),
            ..Settings::default()
        };

        save(&path, &settings).unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("system"), "{text}");
        assert!(text.contains("input_device = \"Old pad\""), "{text}");
    }

    #[test]
    fn a_missing_file_and_folder_are_made_and_no_temporary_file_is_left() {
        let folder = NewFolder::new("new");
        let path = folder.file();

        save(&path, &all()).unwrap();

        assert_eq!(Settings::of(&crate::config::load(&path).unwrap()), all());
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["seriousx.toml"]);
    }

    #[test]
    fn an_invalid_file_is_kept() {
        let folder = NewFolder::new("invalid");
        let path = folder.with("this is = = not toml");

        assert_eq!(save(&path, &all()), Err(SaveError::Unreadable));
        assert_eq!(fs::read_to_string(&path).unwrap(), "this is = = not toml");
    }

    #[test]
    fn settings_that_the_loader_refuses_are_not_written() {
        let folder = NewFolder::new("refused");
        let path = folder.with(HAND_WRITTEN);
        let empty_decoder = Settings {
            decoder: Some(String::new()),
            ..all()
        };

        assert_eq!(save(&path, &empty_decoder), Err(SaveError::Invalid));
        assert_eq!(fs::read_to_string(&path).unwrap(), HAND_WRITTEN);
    }

    #[cfg(unix)]
    #[test]
    fn a_new_file_is_the_users_alone_and_an_old_file_keeps_its_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let folder = NewFolder::new("mode");
        let path = folder.file();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;

        save(&path, &all()).unwrap();
        assert_eq!(mode(&path), FILE_MODE);
        assert_eq!(mode(path.parent().unwrap()), FOLDER_MODE);

        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        save(&path, &Settings::default()).unwrap();
        assert_eq!(mode(&path), 0o640);
    }

    #[test]
    fn a_mapping_is_written_as_a_table_of_its_controller() {
        let folder = NewFolder::new("buttons");
        let path = folder.file();

        save(&path, &all()).unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert!(
            text.contains(
                "[buttons.\"Generic X-Box pad\"]\nx = \"y\"\ny = \"x\"\nguide = \"none\"\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn the_virtual_pad_is_written_as_what_differs_from_its_default() {
        let folder = NewFolder::new("virtual-pad");
        let path = folder.file();

        save(&path, &all()).unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert!(
            text.contains(
                "[virtual_pad]\nmouse = \"left_stick\"\nsensitivity = 1.3\n\n[virtual_pad.keys]\na = [\"KeyR\", \"Space\"]\nx = []\n"
            ),
            "{text}"
        );
    }
}
