//! The user's `seriousx.toml` configuration file.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Deserializer, de::Error as _};
use seriousx_audio::CatchUp;
use seriousx_auth::{ClientId, is_region_name};
use seriousx_core::{PresentMode, ScalingFilter, ViewMode};
use seriousx_input::{
    ALL_BUTTONS, Button, ButtonMap, ButtonMaps, MouseButton, PadInput, PadMap, PadTarget, Stick,
};
use seriousx_signalling::StreamResolution;
use seriousx_transport::ReceiveBuffer;

use crate::{
    key_bindings::{Binding, ClientAction, KeyBindings, KeysError, is_pad_key},
    store_country::StoreCountry,
    text::{self, Language},
    user_dirs::user_config_dir,
};

const APP_DIR: &str = "seriousx";
const FILE_NAME: &str = "seriousx.toml";
const MAX_FILE_BYTES: u64 = 64 * 1024;
/// The longest controller name that `input_device` takes, in bytes.
const MAX_INPUT_DEVICE_BYTES: usize = 256;
/// The longest decoder or renderer name that the file takes, in bytes.
const MAX_BACKEND_NAME_BYTES: usize = 64;

/// The client ID that sign-in uses when the configuration names none.
///
/// It is the client ID that the reference project `xal-node` signs in with:
/// `_clientId` in `src/msal.ts` at commit `c59ae43b` (see `NOTICE`). The owner decided on 2026-12-10 to build it in. This is
/// the one place that holds it: when Microsoft blocks it (risk K1),
/// `client_id` in the configuration file replaces it without a new build.
const DEFAULT_CLIENT_ID: &str = "1f907974-e22b-4810-a9de-d9647380c97e";

/// The content of the configuration file. Every part is optional, and a
/// table or key that the client does not know is ignored: a newer version
/// may have written it (#265). A known key with a wrong value is an error.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Config {
    /// The `[auth]` table.
    #[serde(default)]
    pub auth: AuthSection,
    /// The `[input]` table.
    #[serde(default)]
    pub input: InputSection,
    /// The `[video]` table.
    #[serde(default)]
    pub video: VideoSection,
    /// The `[recording]` table.
    #[serde(default)]
    pub recording: RecordingSection,
    /// The `[keys]` table.
    #[serde(default)]
    pub keys: KeysSection,
    /// The `[buttons]` table: a table per controller.
    #[serde(default)]
    pub buttons: ButtonsSection,
    /// The `[virtual_pad]` table (#202).
    #[serde(default)]
    pub virtual_pad: VirtualPadSection,
    /// The `[session]` table.
    #[serde(default)]
    pub session: SessionSection,
    /// The `[audio]` table.
    #[serde(default)]
    pub audio: AudioSection,
    /// The `[network]` table (#194).
    #[serde(default)]
    pub network: NetworkSection,
    /// The `[cloud]` table (#238).
    #[serde(default)]
    pub cloud: CloudSection,
    /// The `[store]` table (#291).
    #[serde(default)]
    pub store: StoreSection,
    /// The `[notifications]` table (#258).
    #[serde(default)]
    pub notifications: NotificationsSection,
    /// The `[updates]` table (#218).
    #[serde(default)]
    pub updates: UpdatesSection,
    /// The `[relay]` table (#206).
    #[serde(default)]
    pub relay: RelaySection,
    /// The `[replay]` table (#207).
    #[serde(default)]
    pub replay: ReplaySection,
    /// The `[screenshot]` table (#208).
    #[serde(default)]
    pub screenshot: ScreenshotSection,
    /// The `[interface]` table (#243).
    #[serde(default)]
    pub interface: InterfaceSection,
    /// The `[controller]` table (#210).
    #[serde(default)]
    pub controller: ControllerSection,
    /// The `[profiles]` table: settings for each game (#214).
    #[serde(default)]
    pub profiles: ProfilesSection,
}

/// The settings of one game, by its title ID (#214): what a profile holds
/// replaces the normal settings while the game runs. What it leaves out is
/// the default.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Profile {
    pub scaling_filter: Option<ScalingFilterSetting>,
    pub button_maps: ButtonMaps,
    pub virtual_pad: PadMap,
}

/// The profiles, by title ID in upper case.
pub type Profiles = BTreeMap<String, Profile>;

/// The `[profiles]` table of the configuration file (#214).
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(from = "BTreeMap<String, ProfileTable>")]
pub struct ProfilesSection {
    profiles: Profiles,
}

impl ProfilesSection {
    pub(crate) fn profiles(&self) -> Profiles {
        self.profiles.clone()
    }
}

/// One table of `[profiles]` as written.
#[derive(Deserialize)]
struct ProfileTable {
    #[serde(default)]
    scaling_filter: Option<ScalingFilterSetting>,
    #[serde(default)]
    buttons: ButtonsSection,
    #[serde(default)]
    virtual_pad: VirtualPadSection,
}

/// Whether `id` is a title ID as the console sends it: eight hexadecimal
/// digits.
pub(crate) fn is_title_id(id: &str) -> bool {
    id.len() == 8 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl From<BTreeMap<String, ProfileTable>> for ProfilesSection {
    fn from(tables: BTreeMap<String, ProfileTable>) -> Self {
        let known = tables.into_iter().filter(|(id, _)| is_title_id(id));
        let profiles = known
            .map(|(id, table)| {
                let profile = Profile {
                    scaling_filter: table.scaling_filter,
                    button_maps: table.buttons.maps(),
                    virtual_pad: table.virtual_pad.map(),
                };
                (id.to_ascii_uppercase(), profile)
            })
            .collect();
        Self { profiles }
    }
}

/// The `[network]` table of the configuration file (#194).
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct NetworkSection {
    /// The socket's receive buffer, in KiB. Without it, 2 MiB.
    #[serde(default, deserialize_with = "receive_buffer")]
    pub receive_buffer_kib: Option<ReceiveBuffer>,
}

/// `receive_buffer_kib`: a whole number of KiB within
/// [`ReceiveBuffer::LIMITS`].
fn receive_buffer<'de, D>(deserializer: D) -> Result<Option<ReceiveBuffer>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let kib = <i64 as Deserialize>::deserialize(deserializer)?;
    u32::try_from(kib)
        .ok()
        .and_then(ReceiveBuffer::from_kib)
        .map(Some)
        .ok_or_else(|| {
            serde::de::Error::custom(format!(
                "receive_buffer_kib must be a whole number from {} to {}, not {kib}",
                ReceiveBuffer::LIMITS.start(),
                ReceiveBuffer::LIMITS.end()
            ))
        })
}

/// The `[notifications]` table of the configuration file (#258).
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct NotificationsSection {
    /// Whether the desktop is told when an install ends. On by default.
    #[serde(default = "on")]
    pub installs: bool,
    /// Whether it is told when a friend comes online. Off by default: a
    /// notification can show a friend's name on the lock screen.
    #[serde(default)]
    pub friends: bool,
}

/// A file without the table, as the fields' own defaults.
impl Default for NotificationsSection {
    fn default() -> Self {
        Self {
            installs: on(),
            friends: false,
        }
    }
}

/// The `[updates]` table of the configuration file (#218).
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct UpdatesSection {
    /// Whether GitHub is asked at each start for a newer release. None while
    /// the user has not been asked, and then it is not.
    pub check: Option<bool>,
}

/// The `[cloud]` table of the configuration file (#238).
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct CloudSection {
    /// The region of the cloud servers.
    #[serde(default)]
    pub region: CloudRegion,
    /// How "My library" shows the cloud's games (#246).
    #[serde(default)]
    pub library: CloudGames,
}

/// The `[store]` table of the configuration file (#291).
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct StoreSection {
    /// The country whose prices show, by its code; the system's without one,
    /// or with one that the client does not know.
    #[serde(default)]
    pub country: Option<String>,
}

impl StoreSection {
    pub(crate) fn country(&self) -> Option<StoreCountry> {
        self.country.as_deref().and_then(StoreCountry::of_code)
    }
}

/// How "My library" shows the games that the account may play in the cloud
/// (#246).
#[derive(Debug, Default, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CloudGames {
    /// After the installed games, in one list.
    #[default]
    Show,
    /// In a group of their own beneath the installed games, with those that
    /// are installed too.
    Split,
    /// Not at all.
    Hide,
}

impl CloudGames {
    /// Every value, in the order the settings window lists them.
    pub const ALL: [Self; 3] = [Self::Show, Self::Split, Self::Hide];

    /// The value as the file holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Show => "show",
            Self::Split => "split",
            Self::Hide => "hide",
        }
    }
}

/// The region of Xbox Cloud Gaming's servers: Microsoft's choice, which is
/// the default, or one by its name (#238).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CloudRegion(Option<String>);

impl CloudRegion {
    pub(crate) const AUTOMATIC: Self = Self(None);

    /// The region `name`, in capitals as the service writes it, or
    /// Microsoft's choice when it is empty; none when
    /// no region can have the name.
    pub fn new(name: &str) -> Option<Self> {
        match name {
            "" => Some(Self::AUTOMATIC),
            name => is_region_name(name).then(|| Self(Some(name.to_ascii_uppercase()))),
        }
    }

    /// The name; none for Microsoft's choice.
    pub fn name(&self) -> Option<&str> {
        self.0.as_deref()
    }
}

impl<'de> Deserialize<'de> for CloudRegion {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Self::new(&name).ok_or_else(|| D::Error::custom(CLOUD_REGION_RULE))
    }
}

/// What a value for the cloud region has to be.
pub(crate) const CLOUD_REGION_RULE: &str =
    "a region is a name of up to 64 printable ASCII characters, or empty for Microsoft's choice";

/// The `[relay]` table of the configuration file (#206).
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct RelaySection {
    /// Whether each session relays the stream to OBS. Off by default.
    #[serde(default)]
    pub enabled: bool,
    /// The UDP port the relay sends to. Without it, [`RelayPort::DEFAULT`].
    #[serde(default, deserialize_with = "relay_port")]
    pub port: Option<RelayPort>,
}

/// A UDP port on this computer for the relay to OBS, within
/// [`RelayPort::LIMITS`] (#206).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelayPort(u16);

impl RelayPort {
    /// The ports that need no administrator to bind.
    pub const LIMITS: std::ops::RangeInclusive<u16> = 1024..=65535;
    /// Below the systems' ephemeral port ranges, and not in
    /// `/etc/services` on the development machine
    /// ([record](../../../docs/decisions/obs-relay.md#result)).
    pub const DEFAULT: Self = Self(23550);

    /// The port `number`; none outside [`Self::LIMITS`].
    pub fn new(number: u16) -> Option<Self> {
        Self::LIMITS.contains(&number).then_some(Self(number))
    }

    pub fn number(self) -> u16 {
        self.0
    }
}

impl Default for RelayPort {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// `port` of `[relay]`: a whole number within [`RelayPort::LIMITS`].
fn relay_port<'de, D>(deserializer: D) -> Result<Option<RelayPort>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let number = <i64 as Deserialize>::deserialize(deserializer)?;
    u16::try_from(number)
        .ok()
        .and_then(RelayPort::new)
        .map(Some)
        .ok_or_else(|| {
            serde::de::Error::custom(format!(
                "the relay's port must be a whole number from {} to {}, not {number}",
                RelayPort::LIMITS.start(),
                RelayPort::LIMITS.end()
            ))
        })
}

/// The `[replay]` table of the configuration file (#207).
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct ReplaySection {
    /// Whether each session keeps an instant replay. Off by default.
    #[serde(default)]
    pub enabled: bool,
    /// The replay's length. Without it, [`ReplaySeconds::DEFAULT`].
    #[serde(default, deserialize_with = "replay_seconds")]
    pub seconds: Option<ReplaySeconds>,
}

/// The length of the instant replay in seconds, within
/// [`ReplaySeconds::LIMITS`] (#207).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplaySeconds(u16);

impl ReplaySeconds {
    /// The owner's limits: up to 5 minutes, which holds about 750 MB at
    /// 20 Mbit/s.
    pub const LIMITS: std::ops::RangeInclusive<u16> = 10..=300;
    /// The owner's default.
    pub const DEFAULT: Self = Self(30);

    /// The length `seconds`; none outside [`Self::LIMITS`].
    pub fn new(seconds: u16) -> Option<Self> {
        Self::LIMITS.contains(&seconds).then_some(Self(seconds))
    }

    pub fn seconds(self) -> u16 {
        self.0
    }

    pub fn duration(self) -> std::time::Duration {
        std::time::Duration::from_secs(u64::from(self.0))
    }
}

impl Default for ReplaySeconds {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// `seconds` of `[replay]`: a whole number within [`ReplaySeconds::LIMITS`].
fn replay_seconds<'de, D>(deserializer: D) -> Result<Option<ReplaySeconds>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let number = <i64 as Deserialize>::deserialize(deserializer)?;
    u16::try_from(number)
        .ok()
        .and_then(ReplaySeconds::new)
        .map(Some)
        .ok_or_else(|| {
            serde::de::Error::custom(format!(
                "the replay's length must be a whole number of seconds from {} to {}, not {number}",
                ReplaySeconds::LIMITS.start(),
                ReplaySeconds::LIMITS.end()
            ))
        })
}

/// The `[buttons]` table of the configuration file: for each controller
/// name, the controller buttons that do not send their own, and what they
/// send.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(try_from = "BTreeMap<String, BTreeMap<String, String>>")]
pub struct ButtonsSection {
    maps: ButtonMaps,
}

impl ButtonsSection {
    /// The mapping of each controller that has one.
    pub(crate) fn maps(&self) -> ButtonMaps {
        self.maps.clone()
    }
}

/// The value that makes a controller button send nothing.
pub(crate) const SENDS_NOTHING: &str = "none";

/// Why the `[buttons]` table was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ButtonsError {
    #[error(
        "a controller's name in [buttons] is empty or longer than {MAX_INPUT_DEVICE_BYTES} bytes"
    )]
    Name,
    #[error("[buttons] gives a controller button an unknown value: {0}")]
    Value(String),
}

impl TryFrom<BTreeMap<String, BTreeMap<String, String>>> for ButtonsSection {
    type Error = ButtonsError;

    fn try_from(tables: BTreeMap<String, BTreeMap<String, String>>) -> Result<Self, Self::Error> {
        let mut maps = ButtonMaps::new();
        for (name, table) in tables {
            if name.is_empty() || name.len() > MAX_INPUT_DEVICE_BYTES {
                return Err(ButtonsError::Name);
            }
            let mut map = ButtonMap::default();
            for (from, to) in table {
                let Some(from) = Button::named(&from) else {
                    continue;
                };
                let to = match to.as_str() {
                    SENDS_NOTHING => None,
                    other => Some(Button::named(other).ok_or(ButtonsError::Value(to))?),
                };
                map.set(from, to);
            }
            if !map.is_default() {
                maps.insert(name, map);
            }
        }
        Ok(Self { maps })
    }
}

/// The `[virtual_pad]` table of the configuration file (#202): the mouse's
/// stick, its sensitivity, and in `[virtual_pad.keys]` the targets whose
/// inputs differ from the default layout.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(try_from = "VirtualPadTable")]
pub struct VirtualPadSection {
    map: PadMap,
}

impl VirtualPadSection {
    /// The virtual pad's mapping, the default where the table says nothing.
    pub(crate) fn map(&self) -> PadMap {
        self.map.clone()
    }
}

/// The `[virtual_pad]` table as written, before its names are checked.
#[derive(Deserialize)]
struct VirtualPadTable {
    #[serde(default)]
    mouse: Option<String>,
    #[serde(default)]
    sensitivity: Option<f64>,
    #[serde(default)]
    keys: BTreeMap<String, Vec<String>>,
}

/// Why the `[virtual_pad]` table was refused.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum VirtualPadError {
    #[error("[virtual_pad] mouse is not \"left_stick\" or \"right_stick\": {0}")]
    Stick(String),
    #[error(
        "[virtual_pad] sensitivity is outside {min} to {max}: {0}",
        min = PadMap::MIN_SENSITIVITY,
        max = PadMap::MAX_SENSITIVITY
    )]
    Sensitivity(f64),
    #[error("[virtual_pad.keys] names an unknown key or mouse button: {0}")]
    Input(String),
    #[error("[virtual_pad.keys] puts {0} on two parts of the pad")]
    Twice(String),
}

impl TryFrom<VirtualPadTable> for VirtualPadSection {
    type Error = VirtualPadError;

    fn try_from(table: VirtualPadTable) -> Result<Self, Self::Error> {
        let mut map = PadMap::default();
        if let Some(mouse) = table.mouse {
            map.set_mouse(Stick::named(&mouse).ok_or(VirtualPadError::Stick(mouse))?);
        }
        if let Some(sensitivity) = table.sensitivity {
            let limits = f64::from(PadMap::MIN_SENSITIVITY)..=f64::from(PadMap::MAX_SENSITIVITY);
            if !limits.contains(&sensitivity) {
                return Err(VirtualPadError::Sensitivity(sensitivity));
            }
            map.set_sensitivity(sensitivity as f32);
        }
        let mut listed = BTreeSet::new();
        for (target, names) in table.keys {
            let Some(target) = PadTarget::named(&target) else {
                continue;
            };
            let mut inputs = Vec::new();
            for name in names {
                let input = pad_input(&name).ok_or_else(|| VirtualPadError::Input(name.clone()))?;
                if !listed.insert(input.clone()) {
                    return Err(VirtualPadError::Twice(name));
                }
                inputs.push(input);
            }
            map.set_inputs(target, inputs);
        }
        Ok(Self { map })
    }
}

/// The key or mouse button named `name` in `[virtual_pad.keys]`.
pub(crate) fn pad_input(name: &str) -> Option<PadInput> {
    match MouseButton::named(name) {
        Some(button) => Some(PadInput::Mouse(button)),
        None => is_pad_key(name).then(|| PadInput::key(name)),
    }
}

/// The `[keys]` table of the configuration file: the client's own keys.
/// Two actions on the same binding make the file invalid.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(try_from = "KeysTable")]
pub struct KeysSection {
    bindings: KeyBindings,
}

impl KeysSection {
    /// The binding of each action, the default where the table has none.
    pub(crate) fn bindings(&self) -> KeyBindings {
        self.bindings
    }
}

/// The `[keys]` table as written, before its bindings are checked together.
#[derive(Deserialize)]
struct KeysTable {
    #[serde(default)]
    window_mode: Option<Binding>,
    #[serde(default)]
    let_go_pointer: Option<Binding>,
    #[serde(default)]
    show_overlay: Option<Binding>,
    #[serde(default)]
    save_replay: Option<Binding>,
    #[serde(default)]
    save_screenshot: Option<Binding>,
    #[serde(default)]
    mute: Option<Binding>,
}

impl TryFrom<KeysTable> for KeysSection {
    type Error = KeysError;

    fn try_from(table: KeysTable) -> Result<Self, Self::Error> {
        let defaults = KeyBindings::default();
        let mut bindings = KeyBindings {
            window_mode: table.window_mode.unwrap_or(defaults.window_mode),
            let_go_pointer: table.let_go_pointer.unwrap_or(defaults.let_go_pointer),
            show_overlay: table.show_overlay.unwrap_or(defaults.show_overlay),
            save_replay: table.save_replay.unwrap_or(defaults.save_replay),
            save_screenshot: table.save_screenshot.unwrap_or(defaults.save_screenshot),
            // Unbound while the fallbacks before it run, so that the keys
            // they take in existing files do not change (#215).
            mute: table.mute.unwrap_or(Binding::NONE),
        };
        // An action the file names none for takes the first free key of its
        // own list, so that a key the file gives another action is never
        // taken (#207, #208, #215): the replay first, then the screenshot,
        // then the mute.
        if table.save_replay.is_none() {
            bindings.save_replay = bindings.free_binding(ClientAction::SaveReplay);
        }
        if table.save_screenshot.is_none() {
            bindings.save_screenshot = bindings.free_binding(ClientAction::SaveScreenshot);
        }
        if table.mute.is_none() {
            bindings.mute = bindings.free_binding(ClientAction::Mute);
        }
        bindings.check()?;
        Ok(Self { bindings })
    }
}

/// The `[video]` table of the configuration file.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct VideoSection {
    /// The only decoder to try. Without it, the selection decides.
    #[serde(default)]
    pub decoder: Option<BackendName>,
    /// The only renderer to try. Without it, the selection decides.
    #[serde(default)]
    pub renderer: Option<BackendName>,
    /// How finished pictures reach the display. Without it, no tearing.
    #[serde(default)]
    pub present_mode: Option<PresentModeSetting>,
    /// The highest stream resolution. Without it, full, and reduced on a
    /// phone.
    #[serde(default)]
    pub max_resolution: Option<ResolutionSetting>,
    /// How the picture is scaled to the window. Without it, bilinear.
    #[serde(default)]
    pub scaling_filter: Option<ScalingFilterSetting>,
    /// How the picture is placed in the window. Without it, native.
    #[serde(default)]
    pub view_mode: Option<ViewModeSetting>,
}

/// The name of a decoder or a renderer in the file.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(try_from = "String")]
pub struct BackendName(String);

/// Why a decoder or renderer name was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("a decoder or renderer name is empty or longer than {MAX_BACKEND_NAME_BYTES} bytes")]
pub struct BackendNameError;

impl BackendName {
    pub fn new(name: impl Into<String>) -> Result<Self, BackendNameError> {
        let name = name.into();
        if (1..=MAX_BACKEND_NAME_BYTES).contains(&name.len()) {
            Ok(Self(name))
        } else {
            Err(BackendNameError)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for BackendName {
    type Error = BackendNameError;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

/// The present mode as the file names it.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PresentModeSetting {
    NoTearing,
    Vsync,
    Mailbox,
    Immediate,
}

impl PresentModeSetting {
    /// Every value, in the order the settings window lists them.
    pub const ALL: [Self; 4] = [Self::NoTearing, Self::Vsync, Self::Mailbox, Self::Immediate];

    /// The value as the file holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::NoTearing => "no-tearing",
            Self::Vsync => "vsync",
            Self::Mailbox => "mailbox",
            Self::Immediate => "immediate",
        }
    }
}

impl From<PresentModeSetting> for PresentMode {
    fn from(setting: PresentModeSetting) -> Self {
        match setting {
            PresentModeSetting::NoTearing => PresentMode::NoTearing,
            PresentModeSetting::Vsync => PresentMode::Vsync,
            PresentModeSetting::Mailbox => PresentMode::Mailbox,
            PresentModeSetting::Immediate => PresentMode::Immediate,
        }
    }
}

/// The `[audio]` table of the configuration file.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct AudioSection {
    /// How the sound catches up when it is late. Without it, drop.
    #[serde(default)]
    pub catch_up: Option<CatchUpSetting>,
    /// The volume the client plays the sound at (#215). Without it, 100 %.
    #[serde(default, deserialize_with = "volume")]
    pub volume: Option<Volume>,
    /// Whether the sound is muted while the window does not have the focus
    /// (#215). Off by default.
    #[serde(default)]
    pub mute_unfocused: bool,
}

/// The volume the client plays the sound at, in percent, from 0 to 100
/// (#215).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Volume(u8);

impl Volume {
    /// The highest volume, and the default: the sound as it comes.
    pub const FULL: Self = Self(100);

    /// The volume `percent`; none above 100.
    pub fn new(percent: u8) -> Option<Self> {
        (percent <= Self::FULL.0).then_some(Self(percent))
    }

    pub fn percent(self) -> u8 {
        self.0
    }

    /// The amplitude the sound is played at: the square of the fraction,
    /// so that equal steps of the slider sound like roughly equal steps of
    /// loudness.
    pub fn gain(self) -> f32 {
        let fraction = f32::from(self.0) / f32::from(Self::FULL.0);
        fraction * fraction
    }
}

impl Default for Volume {
    fn default() -> Self {
        Self::FULL
    }
}

/// `volume` of `[audio]`: a whole number from 0 to 100.
fn volume<'de, D>(deserializer: D) -> Result<Option<Volume>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let number = <i64 as Deserialize>::deserialize(deserializer)?;
    u8::try_from(number)
        .ok()
        .and_then(Volume::new)
        .map(Some)
        .ok_or_else(|| {
            serde::de::Error::custom(format!(
                "the volume must be a whole number from 0 to 100, not {number}"
            ))
        })
}

/// How the sound catches up when it is late, as the file and the command
/// line name it (T144).
#[derive(Debug, Default, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CatchUpSetting {
    #[default]
    Drop,
    SpeedUp,
}

impl CatchUpSetting {
    /// Every value, in the order the settings window lists them.
    pub const ALL: [Self; 2] = [Self::Drop, Self::SpeedUp];

    /// The value as the file and the command line hold it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Drop => "drop",
            Self::SpeedUp => "speed-up",
        }
    }

    /// The value of `name`, as the file and the command line hold it.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|setting| setting.name() == name)
    }
}

impl From<CatchUpSetting> for CatchUp {
    fn from(setting: CatchUpSetting) -> Self {
        match setting {
            CatchUpSetting::Drop => CatchUp::Drop,
            CatchUpSetting::SpeedUp => CatchUp::SpeedUp,
        }
    }
}

/// The `[interface]` table of the configuration file (#243).
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct InterfaceSection {
    /// The window's language, by its tag. Without it, the system's.
    #[serde(default, deserialize_with = "language")]
    language: Option<Language>,
}

impl InterfaceSection {
    pub(crate) fn language(&self) -> Option<Language> {
        self.language
    }
}

/// The language that a tag names; an error that lists the tags when there
/// is no file for it.
fn language<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Language>, D::Error> {
    let tag = String::deserialize(deserializer)?;
    Language::of_tag(&tag).map(Some).ok_or_else(|| {
        let tags: Vec<&str> = Language::all().map(Language::tag).collect();
        D::Error::custom(format!("the language is one of: {}", tags.join(", ")))
    })
}

/// The `[session]` table of the configuration file.
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct SessionSection {
    /// When the console picker starts a session by itself. Without it,
    /// on the only console.
    #[serde(default)]
    pub start: Option<SessionStart>,
    /// Whether the console is turned off after a session that the user
    /// ended (#211). Off by default.
    #[serde(default)]
    pub turn_off_after: bool,
    /// Whether the poor connection warning shows (#216). On by default.
    #[serde(default = "on")]
    pub connection_warning: bool,
    /// Whether a notice tells of an unlocked achievement (#260). Off by
    /// default, as the console has its own.
    #[serde(default)]
    pub achievement_notice: bool,
}

/// A file without the table: the warning on (#216), as the field's own
/// default.
impl Default for SessionSection {
    fn default() -> Self {
        Self {
            start: None,
            turn_off_after: false,
            connection_warning: on(),
            achievement_notice: false,
        }
    }
}

/// The default of a setting that is on unless the file turns it off.
fn on() -> bool {
    true
}

/// When the console picker starts a session without the user, before the
/// first session of the window.
#[derive(Debug, Default, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SessionStart {
    /// On the account's one console, when it has only one.
    #[default]
    OnlyConsole,
    /// On the console of the last session that showed a picture, when it
    /// is listed.
    LastConsole,
    /// Never: the user chooses.
    Never,
}

impl SessionStart {
    /// Every value, in the order the settings window lists them.
    pub const ALL: [Self; 3] = [Self::OnlyConsole, Self::LastConsole, Self::Never];

    /// The value as the file holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::OnlyConsole => "only-console",
            Self::LastConsole => "last-console",
            Self::Never => "never",
        }
    }
}

/// The highest stream resolution as the file names it
/// (`docs/decisions/m9-stream-resolution.md`).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ResolutionSetting {
    /// The console's own output size.
    Full,
    /// 720p.
    Reduced,
}

impl Default for ResolutionSetting {
    fn default() -> Self {
        Self::default_for(crate::phone::IS_PHONE)
    }
}

impl ResolutionSetting {
    /// The value without a setting. A phone can show 1440p at 60 frames per
    /// second, but 720p saves its battery, and the service offers nothing
    /// between them (#267).
    fn default_for(phone: bool) -> Self {
        if phone { Self::Reduced } else { Self::Full }
    }

    /// Every value, in the order the settings window lists them.
    pub const ALL: [Self; 2] = [Self::Full, Self::Reduced];

    /// The value as the file and the command line hold it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Reduced => "reduced",
        }
    }

    /// The value of `name`, as the file and the command line hold it.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|setting| setting.name() == name)
    }
}

/// The view mode as the file names it (#269).
#[derive(Debug, Default, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ViewModeSetting {
    #[default]
    Native,
    Stretch,
    Crop,
}

impl ViewModeSetting {
    /// Every value, in the order the settings window lists them.
    pub const ALL: [Self; 3] = [Self::Native, Self::Stretch, Self::Crop];

    /// The value as the file holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Stretch => "stretch",
            Self::Crop => "crop",
        }
    }
}

impl From<ViewModeSetting> for ViewMode {
    fn from(setting: ViewModeSetting) -> Self {
        match setting {
            ViewModeSetting::Native => Self::Native,
            ViewModeSetting::Stretch => Self::Stretch,
            ViewModeSetting::Crop => Self::Crop,
        }
    }
}

/// The scaling filter as the file and the command line name it
/// (`docs/decisions/m9-scaling-filter.md`).
#[derive(Debug, Default, Clone, Copy, Deserialize, PartialEq, Eq)]
pub enum ScalingFilterSetting {
    #[default]
    #[serde(rename = "bilinear")]
    Bilinear,
    #[serde(rename = "catmull-rom")]
    CatmullRom,
    #[serde(rename = "fsr1")]
    Fsr1,
    #[serde(rename = "fsr1-sharpened")]
    Fsr1Sharpened,
    #[serde(rename = "lanczos3")]
    Lanczos3,
    #[serde(rename = "nis")]
    Nis,
    #[serde(rename = "nis-sharpened")]
    NisSharpened,
}

impl ScalingFilterSetting {
    /// Every value, in the order the settings window lists them.
    pub const ALL: [Self; 7] = [
        Self::Bilinear,
        Self::CatmullRom,
        Self::Fsr1,
        Self::Fsr1Sharpened,
        Self::Lanczos3,
        Self::Nis,
        Self::NisSharpened,
    ];

    /// The value as the file and the command line hold it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Bilinear => "bilinear",
            Self::CatmullRom => "catmull-rom",
            Self::Fsr1 => "fsr1",
            Self::Fsr1Sharpened => "fsr1-sharpened",
            Self::Lanczos3 => "lanczos3",
            Self::Nis => "nis",
            Self::NisSharpened => "nis-sharpened",
        }
    }

    /// The value of `name`, as the file and the command line hold it.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|setting| setting.name() == name)
    }
}

impl From<ScalingFilterSetting> for ScalingFilter {
    fn from(setting: ScalingFilterSetting) -> Self {
        match setting {
            ScalingFilterSetting::Bilinear => ScalingFilter::Bilinear,
            ScalingFilterSetting::CatmullRom => ScalingFilter::CatmullRom,
            ScalingFilterSetting::Fsr1 => ScalingFilter::Fsr1,
            ScalingFilterSetting::Fsr1Sharpened => ScalingFilter::Fsr1Sharpened,
            ScalingFilterSetting::Lanczos3 => ScalingFilter::Lanczos3,
            ScalingFilterSetting::Nis => ScalingFilter::Nis,
            ScalingFilterSetting::NisSharpened => ScalingFilter::NisSharpened,
        }
    }
}

impl From<ResolutionSetting> for StreamResolution {
    fn from(setting: ResolutionSetting) -> Self {
        match setting {
            ResolutionSetting::Full => StreamResolution::Full,
            ResolutionSetting::Reduced => StreamResolution::Reduced,
        }
    }
}

/// The `[recording]` table of the configuration file.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct RecordingSection {
    /// The folder of a recording's default name. Without it, the Videos
    /// folder.
    #[serde(default)]
    pub folder: Option<RecordingFolder>,
}

/// A folder for recordings: a whole path.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(try_from = "String")]
pub struct RecordingFolder(PathBuf);

/// Why a recordings folder was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("the recordings folder must be a whole path")]
pub struct RecordingFolderError;

impl RecordingFolder {
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, RecordingFolderError> {
        let path = path.into();
        if path.is_absolute() {
            Ok(Self(path))
        } else {
            Err(RecordingFolderError)
        }
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl TryFrom<String> for RecordingFolder {
    type Error = RecordingFolderError;

    fn try_from(path: String) -> Result<Self, Self::Error> {
        Self::new(path)
    }
}

/// The `[controller]` table of the configuration file (#210).
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct ControllerSection {
    /// The combination that, held, opens the stream bar and then ends the
    /// session. Without it, [`EndCombination::default`].
    #[serde(default)]
    pub end_session: Option<EndCombination>,
    /// How long it is held before the session ends. Without it,
    /// [`EndHold::DEFAULT`] (#239).
    #[serde(default, deserialize_with = "end_hold")]
    pub end_session_hold: Option<EndHold>,
}

/// How long the end-session combination is held before the session ends,
/// in seconds within [`EndHold::LIMITS`] (#239).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndHold(u8);

impl EndHold {
    /// From 2, since the stream bar opens at 1.
    pub const LIMITS: std::ops::RangeInclusive<u8> = 2..=10;
    pub const DEFAULT: Self = Self(3);

    /// A hold of `seconds`; none outside [`Self::LIMITS`].
    pub fn new(seconds: u8) -> Option<Self> {
        Self::LIMITS.contains(&seconds).then_some(Self(seconds))
    }

    pub fn seconds(self) -> u8 {
        self.0
    }

    pub fn duration(self) -> std::time::Duration {
        std::time::Duration::from_secs(u64::from(self.0))
    }
}

impl Default for EndHold {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// `end_session_hold` of `[controller]`: a whole number within
/// [`EndHold::LIMITS`].
fn end_hold<'de, D>(deserializer: D) -> Result<Option<EndHold>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let number = <i64 as Deserialize>::deserialize(deserializer)?;
    u8::try_from(number)
        .ok()
        .and_then(EndHold::new)
        .map(Some)
        .ok_or_else(|| {
            serde::de::Error::custom(format!(
                "the end-session hold must be a whole number of seconds from {} to {}, not {number}",
                EndHold::LIMITS.start(),
                EndHold::LIMITS.end()
            ))
        })
}

/// The buttons of the end-session combination (#210): two or more, never
/// the guide button, and not View with Menu, which the client turns into
/// the guide button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct EndCombination(u16);

/// Why an end-session combination was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndCombinationError {
    TooFew,
    ViewAndMenu,
    Guide,
    Unknown,
}

impl EndCombinationError {
    /// The line that the settings screen shows.
    pub(crate) fn shown(self) -> &'static str {
        match self {
            Self::TooFew => text::combination_too_few(),
            Self::ViewAndMenu => text::combination_view_and_menu(),
            Self::Guide => text::combination_guide(),
            Self::Unknown => text::combination_unknown(),
        }
    }

    /// The line that the file's error gives, in English.
    fn line(self) -> &'static str {
        match self {
            Self::TooFew => "Choose at least two buttons for the end-session combination.",
            Self::ViewAndMenu => {
                "View and Menu together are the guide button, so they cannot be the combination."
            }
            Self::Guide => "The guide button cannot be in the end-session combination.",
            Self::Unknown => "The end-session combination names a button that does not exist.",
        }
    }
}

impl std::fmt::Display for EndCombinationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.line())
    }
}

impl std::error::Error for EndCombinationError {}

impl EndCombination {
    /// The combination of `buttons`, if it is allowed.
    pub fn new(buttons: &[Button]) -> Result<Self, EndCombinationError> {
        let bits = buttons
            .iter()
            .fold(0u16, |bits, &button| bits | button as u16);
        if bits & Button::Nexus as u16 != 0 {
            return Err(EndCombinationError::Guide);
        }
        if bits.count_ones() < 2 {
            return Err(EndCombinationError::TooFew);
        }
        let view_menu = Button::View as u16 | Button::Menu as u16;
        if bits & view_menu == view_menu {
            return Err(EndCombinationError::ViewAndMenu);
        }
        Ok(Self(bits))
    }

    /// Its buttons, as bits of [`Button`].
    pub fn bits(self) -> u16 {
        self.0
    }

    /// Its buttons, in the order of [`ALL_BUTTONS`].
    pub fn buttons(self) -> Vec<Button> {
        ALL_BUTTONS
            .into_iter()
            .filter(|&button| self.0 & button as u16 != 0)
            .collect()
    }
}

impl Default for EndCombination {
    /// View, LB and RB, as the owner chose.
    fn default() -> Self {
        Self(Button::View as u16 | Button::LeftShoulder as u16 | Button::RightShoulder as u16)
    }
}

impl TryFrom<Vec<String>> for EndCombination {
    type Error = EndCombinationError;

    fn try_from(names: Vec<String>) -> Result<Self, Self::Error> {
        let buttons = names
            .iter()
            .map(|name| Button::named(name).ok_or(EndCombinationError::Unknown))
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(&buttons)
    }
}

/// The `[screenshot]` table of the configuration file (#208).
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct ScreenshotSection {
    /// The folder screenshots are saved in. Without it, the Pictures
    /// folder.
    #[serde(default)]
    pub folder: Option<ScreenshotFolder>,
}

/// A folder for screenshots: a whole path.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(try_from = "String")]
pub struct ScreenshotFolder(PathBuf);

/// Why a screenshots folder was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("the screenshots folder must be a whole path")]
pub struct ScreenshotFolderError;

impl ScreenshotFolder {
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, ScreenshotFolderError> {
        let path = path.into();
        if path.is_absolute() {
            Ok(Self(path))
        } else {
            Err(ScreenshotFolderError)
        }
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl TryFrom<String> for ScreenshotFolder {
    type Error = ScreenshotFolderError;

    fn try_from(path: String) -> Result<Self, Self::Error> {
        Self::new(path)
    }
}

/// The `[input]` table of the configuration file.
#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
pub struct InputSection {
    /// The controller to follow, by name. Without it, the first controller.
    #[serde(default)]
    pub input_device: Option<InputDeviceName>,
}

/// The name of a controller, as `seriousx controllers` prints it.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(try_from = "String")]
pub struct InputDeviceName(String);

/// Why a controller name was refused.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum InputDeviceNameError {
    #[error("the controller name is empty")]
    Empty,
    #[error("the controller name is longer than {MAX_INPUT_DEVICE_BYTES} bytes")]
    TooLong,
}

impl InputDeviceName {
    pub fn new(name: impl Into<String>) -> Result<Self, InputDeviceNameError> {
        let name = name.into();
        if name.is_empty() {
            Err(InputDeviceNameError::Empty)
        } else if name.len() > MAX_INPUT_DEVICE_BYTES {
            Err(InputDeviceNameError::TooLong)
        } else {
            Ok(Self(name))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl TryFrom<String> for InputDeviceName {
    type Error = InputDeviceNameError;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

/// The `[auth]` table of the configuration file.
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct AuthSection {
    /// The OAuth client ID that sign-in uses.
    #[serde(default = "default_client_id")]
    pub client_id: ClientId,
}

impl Default for AuthSection {
    fn default() -> Self {
        Self {
            client_id: default_client_id(),
        }
    }
}

fn default_client_id() -> ClientId {
    ClientId::new(DEFAULT_CLIENT_ID).expect("a test checks that the built-in client ID is valid")
}

/// The configuration file could not be located or loaded.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The environment names no configuration directory.
    #[error("no configuration directory is known for this user")]
    NoConfigDir,
    /// The file does not exist.
    #[error("the configuration file {} does not exist", .path.display())]
    NotFound {
        /// The path that was tried.
        path: PathBuf,
    },
    /// The file exists but could not be read as UTF-8 text.
    #[error("the configuration file {} cannot be read", .path.display())]
    Read {
        /// The path that was tried.
        path: PathBuf,
        /// The underlying failure.
        #[source]
        source: io::Error,
    },
    /// The file is larger than the limit.
    #[error("the configuration file {} is larger than {} bytes", .path.display(), MAX_FILE_BYTES)]
    TooLarge {
        /// The path that was tried.
        path: PathBuf,
    },
    /// The file is not valid TOML, or a key or value is not accepted.
    #[error("the configuration file {} is not valid", .path.display())]
    Invalid {
        /// The path that was tried.
        path: PathBuf,
        /// The parser's description of the problem.
        #[source]
        source: toml_edit::de::Error,
    },
}

/// Returns the default location of the configuration file.
pub fn default_path() -> Result<PathBuf, ConfigError> {
    user_config_dir(crate::user_dirs::environment)
        .map(|dir| dir.join(APP_DIR).join(FILE_NAME))
        .ok_or(ConfigError::NoConfigDir)
}

/// Loads the configuration file at its default location. Returns the
/// defaults when the file does not exist, or when the environment names
/// no configuration directory.
pub fn load_default() -> Result<Config, ConfigError> {
    match default_path() {
        Ok(path) => load_or_default(&path),
        Err(ConfigError::NoConfigDir) => Ok(Config::default()),
        Err(error) => Err(error),
    }
}

/// A file that exists and is not valid stays an error: the defaults must
/// not hide a mistake in it.
fn load_or_default(path: &Path) -> Result<Config, ConfigError> {
    match load(path) {
        Err(ConfigError::NotFound { .. }) => Ok(Config::default()),
        result => result,
    }
}

/// Loads and validates the configuration file at `path`. The file must exist.
pub fn load(path: &Path) -> Result<Config, ConfigError> {
    let read_error = |source: io::Error| match source.kind() {
        io::ErrorKind::NotFound => ConfigError::NotFound {
            path: path.to_owned(),
        },
        _ => ConfigError::Read {
            path: path.to_owned(),
            source,
        },
    };

    let file = fs::File::open(path).map_err(read_error)?;
    let mut text = String::new();
    // One byte past the limit is enough to tell that the file is too large
    // without reading all of it.
    file.take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(read_error)?;
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(ConfigError::TooLarge {
            path: path.to_owned(),
        });
    }

    toml_edit::de::from_str(&text).map_err(|source| ConfigError::Invalid {
        path: path.to_owned(),
        source,
    })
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

    /// A directory under the system temporary directory, removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(test_name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "seriousx-config-test-{}-{test_name}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file_with(&self, content: &str) -> PathBuf {
            let path = self.0.join(FILE_NAME);
            fs::write(&path, content).unwrap();
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            // A failed clean-up must not hide the test's own result.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn loads_the_client_id() {
        let dir = TempDir::new("loads");
        let path = dir.file_with("[auth]\nclient_id = \"0000-test-client\"\n");

        let config = load(&path).unwrap();

        assert_eq!(config.auth.client_id.as_str(), "0000-test-client");
    }

    #[test]
    fn a_file_without_a_client_id_gives_the_built_in_one() {
        let dir = TempDir::new("no-client-id");
        for content in ["", "# a comment only\n", "[auth]\n"] {
            let path = dir.file_with(content);

            let config = load(&path).unwrap();

            assert_eq!(config, Config::default(), "{content:?}");
            assert_eq!(config.auth.client_id.as_str(), DEFAULT_CLIENT_ID);
        }
    }

    #[test]
    fn loads_the_input_device() {
        let dir = TempDir::new("input-device");
        let path = dir.file_with("[input]\ninput_device = \"Generic X-Box pad\"\n");

        let config = load(&path).unwrap();

        assert_eq!(
            config
                .input
                .input_device
                .as_ref()
                .map(InputDeviceName::as_str),
            Some("Generic X-Box pad")
        );
    }

    #[test]
    fn a_file_without_an_input_table_names_no_input_device() {
        let dir = TempDir::new("no-input");
        for content in ["", "[input]\n"] {
            let path = dir.file_with(content);

            assert_eq!(load(&path).unwrap().input.input_device, None, "{content:?}");
        }
    }

    #[test]
    fn an_empty_or_too_long_input_device_is_refused() {
        let dir = TempDir::new("bad-input-device");
        let too_long = "x".repeat(MAX_INPUT_DEVICE_BYTES + 1);
        for name in ["", too_long.as_str()] {
            let path = dir.file_with(&format!("[input]\ninput_device = \"{name}\"\n"));

            let error = load(&path).unwrap_err();

            assert!(matches!(error, ConfigError::Invalid { .. }), "{error:?}");
        }
    }

    #[test]
    fn an_input_device_of_the_longest_length_is_taken() {
        let longest = "x".repeat(MAX_INPUT_DEVICE_BYTES);

        assert_eq!(
            InputDeviceName::new(longest.clone()).unwrap().as_str(),
            longest
        );
    }

    #[test]
    fn what_the_client_does_not_know_is_ignored_at_every_level() {
        let known = "[input]\ninput_device = \"Pad\"\n";
        let expected: Config = toml_edit::de::from_str(known).unwrap();
        for unknown in [
            "system = \"compatible\"\n",
            "[unknown_table]\nkey = [1, 2]\n",
            "[[unknown_list]]\nkey = 1\n",
            "[auth]\nunknown = 1\n",
            "[video]\nunknown = 1\n",
            "[recording]\nunknown = 1\n",
            "[screenshot]\nunknown = \"png\"\n",
            "[keys]\nunknown = \"F3\"\n",
            "[session]\nunknown = \"x\"\n",
            "[audio]\nunknown = 1\n",
            "[interface]\nunknown = 1\n",
            "[network]\nunknown = 1\n",
            "[notifications]\nunknown = true\n",
            "[updates]\nunknown = true\n",
            "[cloud]\nunknown = 1\n",
            "[relay]\naddress = \"0.0.0.0\"\n",
            "[replay]\nunknown = 30\n",
            "[controller]\nunknown = 1\n",
            "[buttons.\"Pad\"]\nturbo = \"a\"\n",
            "[virtual_pad]\nunknown = 1\n",
            "[virtual_pad.keys]\nturbo = [\"KeyT\"]\n",
            "[profiles.unknown]\n",
        ] {
            let config = toml_edit::de::from_str::<Config>(&format!("{known}{unknown}"));
            assert_eq!(config.as_ref(), Ok(&expected), "{unknown}");
        }
        let profile = "[profiles.12345678]\nunknown = 1\n";
        let config: Config = toml_edit::de::from_str(profile).unwrap();
        assert_eq!(config.profiles.profiles()["12345678"], Profile::default());
    }

    #[test]
    fn a_missing_file_at_the_default_location_gives_the_defaults() {
        let dir = TempDir::new("missing-default");

        let config = load_or_default(&dir.0.join(FILE_NAME)).unwrap();

        assert_eq!(config, Config::default());
    }

    #[test]
    fn an_invalid_file_at_the_default_location_is_still_an_error() {
        let dir = TempDir::new("invalid-default");
        let path = dir.file_with("[auth]\nclient_id = \"has space\"\n");

        let error = load_or_default(&path).unwrap_err();

        assert!(matches!(error, ConfigError::Invalid { .. }), "{error:?}");
    }

    #[test]
    fn the_built_in_client_id_is_valid() {
        assert!(ClientId::new(DEFAULT_CLIENT_ID).is_ok());
    }

    #[test]
    fn a_missing_file_is_reported_with_its_path() {
        let dir = TempDir::new("missing");
        let path = dir.0.join(FILE_NAME);

        let error = load(&path).unwrap_err();

        assert!(matches!(error, ConfigError::NotFound { path: reported } if reported == path));
    }

    #[test]
    fn invalid_content_is_rejected() {
        let dir = TempDir::new("invalid");
        for content in [
            "[auth]\nclient_id = \"\"\n",
            "[auth]\nclient_id = \"has space\"\n",
            "not toml at all =",
        ] {
            let path = dir.file_with(content);

            let error = load(&path).unwrap_err();

            assert!(
                matches!(error, ConfigError::Invalid { .. }),
                "{content:?} gave {error:?}"
            );
        }
    }

    #[test]
    fn a_file_over_the_limit_is_rejected() {
        let dir = TempDir::new("too-large");
        let padding = "#".repeat(MAX_FILE_BYTES as usize);
        let path = dir.file_with(&format!("{padding}\n[auth]\nclient_id = \"0000-test\"\n"));

        let error = load(&path).unwrap_err();

        assert!(matches!(error, ConfigError::TooLarge { .. }));
    }

    #[test]
    fn the_default_path_ends_with_the_app_directory_and_file_name() {
        // The test environment of every supported platform names a
        // configuration directory, so only the tail is asserted.
        if let Ok(path) = default_path() {
            assert!(path.ends_with(Path::new(APP_DIR).join(FILE_NAME)));
        }
    }

    #[test]
    fn loads_the_video_and_recording_tables() {
        let file = TempDir::new("t111-video");
        let path = file.file_with(
            &format!("[video]\ndecoder = \"gpu-video\"\nrenderer = \"wgpu\"\npresent_mode = \"mailbox\"\n\n[recording]\nfolder = \"{CLIPS}\"\n")
        );

        let config = load(&path).unwrap();

        assert_eq!(config.video.decoder.unwrap().as_str(), "gpu-video");
        assert_eq!(config.video.renderer.unwrap().as_str(), "wgpu");
        assert_eq!(config.video.present_mode, Some(PresentModeSetting::Mailbox));
        assert_eq!(config.recording.folder.unwrap().path(), Path::new(CLIPS));
    }

    #[test]
    fn turning_the_console_off_after_a_session_is_off_unless_the_file_says_so() {
        assert!(!Config::default().session.turn_off_after);
        let config: Config = toml_edit::de::from_str("[session]\nturn_off_after = true\n").unwrap();

        assert!(config.session.turn_off_after);
        assert!(
            toml_edit::de::from_str::<Config>("[session]\nturn_off_after = \"yes\"\n").is_err()
        );
    }

    #[test]
    fn loads_the_end_session_hold_within_its_limits() {
        let load = |value: &str| {
            toml_edit::de::from_str::<Config>(&format!(
                "[controller]\nend_session_hold = {value}\n"
            ))
            .map(|config| config.controller.end_session_hold)
        };

        assert_eq!(Config::default().controller.end_session_hold, None);
        assert_eq!(EndHold::default().seconds(), 3);
        for seconds in [2, 5, 10] {
            assert_eq!(load(&seconds.to_string()).unwrap(), EndHold::new(seconds));
        }
        for bad in ["1", "11", "-3", "300"] {
            let error = load(bad).unwrap_err().to_string();
            assert!(error.contains("from 2 to 10"), "{bad}: {error}");
        }
    }

    #[test]
    fn loads_the_end_session_combination_and_refuses_bad_ones() {
        let combination = |text: &str| {
            toml_edit::de::from_str::<Config>(&format!("[controller]\nend_session = {text}\n"))
                .map(|config| config.controller.end_session)
                .map_err(|error| error.to_string())
        };

        assert_eq!(Config::default().controller.end_session, None);
        assert_eq!(
            EndCombination::default().buttons(),
            [Button::LeftShoulder, Button::RightShoulder, Button::View]
        );
        assert_eq!(
            combination("[\"menu\", \"a\"]").unwrap().unwrap().buttons(),
            [Button::A, Button::Menu]
        );
        for (text, reason) in [
            ("[\"a\"]", "at least two buttons"),
            ("[\"view\", \"menu\"]", "View and Menu"),
            ("[\"guide\", \"a\"]", "guide button cannot"),
            ("[\"a\", \"start\"]", "does not exist"),
        ] {
            let error = combination(text).unwrap_err();
            assert!(error.contains(reason), "{text}: {error}");
        }
    }

    #[test]
    fn loads_the_screenshot_table_and_refuses_a_relative_folder() {
        let text = format!("[screenshot]\nfolder = \"{CLIPS}\"\n");
        let config: Config = toml_edit::de::from_str(&text).unwrap();

        assert_eq!(config.screenshot.folder.unwrap().path(), Path::new(CLIPS));
        assert_eq!(Config::default().screenshot, ScreenshotSection::default());
        let error = toml_edit::de::from_str::<Config>("[screenshot]\nfolder = \"shots\"\n")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("the screenshots folder must be a whole path"),
            "{error}"
        );
    }

    #[test]
    fn a_file_without_the_new_tables_gives_no_values() {
        let config = load(&TempDir::new("t111-no-video").file_with("")).unwrap();

        assert_eq!(config.video, VideoSection::default());
        assert_eq!(config.recording, RecordingSection::default());
    }

    #[test]
    fn bad_video_and_recording_values_are_refused() {
        for (name, content) in [
            ("relative", "[recording]\nfolder = \"clips\"\n"),
            ("mode", "[video]\npresent_mode = \"fast\"\n"),
            ("empty", "[video]\ndecoder = \"\"\n"),
            (
                "long",
                &format!("[video]\nrenderer = \"{}\"\n", "r".repeat(65)),
            ),
        ] {
            let file = TempDir::new(&format!("t111-bad-{name}"));

            assert!(
                matches!(
                    load(&file.file_with(content)),
                    Err(ConfigError::Invalid { .. })
                ),
                "{name}"
            );
        }
    }

    #[test]
    fn each_present_mode_has_its_name_in_the_file() {
        for setting in PresentModeSetting::ALL {
            let text = format!("[video]\npresent_mode = \"{}\"\n", setting.name());
            let config: Config = toml_edit::de::from_str(&text).unwrap();

            assert_eq!(config.video.present_mode, Some(setting));
        }
    }

    #[test]
    fn the_cloud_region_is_read_and_an_impossible_name_refused() {
        let read = |region: &str| {
            toml_edit::de::from_str::<Config>(&format!("[cloud]\nregion = \"{region}\"\n"))
                .map(|config| config.cloud.region)
        };

        assert_eq!(Config::default().cloud.region.name(), None);
        assert_eq!(read("").unwrap(), CloudRegion::AUTOMATIC);
        assert_eq!(read("RegionOne").unwrap().name(), Some("REGIONONE"));
        for refused in ["Régión", "a\\nb", &"a".repeat(65)] {
            let error = read(refused).unwrap_err();
            assert!(error.to_string().contains("up to 64"), "{error}");
        }
    }

    #[test]
    fn each_way_to_show_the_clouds_games_has_its_name_in_the_file() {
        let read = |name: &str| {
            toml_edit::de::from_str::<Config>(&format!("[cloud]\nlibrary = \"{name}\"\n"))
                .map(|config| config.cloud.library)
        };

        assert_eq!(Config::default().cloud.library, CloudGames::Show);
        for games in CloudGames::ALL {
            assert_eq!(read(games.name()).unwrap(), games);
        }
        assert!(read("sometimes").is_err());
    }

    #[test]
    fn the_receive_buffer_is_read_within_its_limits() {
        assert_eq!(Config::default().network.receive_buffer_kib, None);
        let read = |text: &str| toml_edit::de::from_str::<Config>(text);

        assert_eq!(
            read("[network]\nreceive_buffer_kib = 4096\n")
                .unwrap()
                .network
                .receive_buffer_kib,
            ReceiveBuffer::from_kib(4096)
        );
        for refused in ["255", "16385", "-1", "\"2048\""] {
            let error = read(&format!("[network]\nreceive_buffer_kib = {refused}\n")).unwrap_err();
            if refused != "\"2048\"" {
                assert!(error.to_string().contains("from 256 to 16384"), "{error}");
            }
        }
    }

    #[test]
    fn the_replay_table_is_read_and_a_length_outside_the_limits_refused() {
        assert_eq!(Config::default().replay, ReplaySection::default());
        assert!(!Config::default().replay.enabled);
        let read = |text: &str| toml_edit::de::from_str::<Config>(text);

        let replay = read("[replay]\nenabled = true\nseconds = 120\n")
            .unwrap()
            .replay;
        assert!(replay.enabled);
        assert_eq!(replay.seconds, ReplaySeconds::new(120));
        assert_eq!(ReplaySeconds::default().seconds(), 30);
        for refused in ["9", "301", "0", "-1"] {
            let error = read(&format!("[replay]\nseconds = {refused}\n")).unwrap_err();
            assert!(error.to_string().contains("from 10 to 300"), "{error}");
        }
        assert!(read("[replay]\nseconds = \"30\"\n").is_err());
    }

    #[test]
    fn the_relay_table_is_read_and_a_port_outside_the_limits_refused() {
        assert_eq!(Config::default().relay, RelaySection::default());
        assert!(!Config::default().relay.enabled);
        let read = |text: &str| toml_edit::de::from_str::<Config>(text);

        let relay = read("[relay]\nenabled = true\nport = 40000\n")
            .unwrap()
            .relay;
        assert!(relay.enabled);
        assert_eq!(relay.port, RelayPort::new(40_000));
        assert_eq!(RelayPort::default().number(), 23_550);
        for refused in ["1023", "65536", "0", "-1"] {
            let error = read(&format!("[relay]\nport = {refused}\n")).unwrap_err();
            assert!(error.to_string().contains("from 1024 to 65535"), "{error}");
        }
        assert!(read("[relay]\nport = \"23550\"\n").is_err());
    }

    #[test]
    fn each_catch_up_has_its_name_in_the_file() {
        assert_eq!(Config::default().audio.catch_up, None);
        for setting in CatchUpSetting::ALL {
            let text = format!("[audio]\ncatch_up = \"{}\"\n", setting.name());
            let config: Config = toml_edit::de::from_str(&text).unwrap();

            assert_eq!(config.audio.catch_up, Some(setting));
            assert_eq!(CatchUpSetting::from_name(setting.name()), Some(setting));
        }
        assert!(toml_edit::de::from_str::<Config>("[audio]\ncatch_up = \"skip\"\n").is_err());
        assert_eq!(CatchUpSetting::from_name("skip"), None);
        assert_eq!(CatchUp::from(CatchUpSetting::SpeedUp), CatchUp::SpeedUp);
    }

    #[test]
    fn each_view_mode_has_its_name_in_the_file() {
        assert_eq!(Config::default().video.view_mode, None);
        for (setting, mode) in ViewModeSetting::ALL.into_iter().zip([
            ViewMode::Native,
            ViewMode::Stretch,
            ViewMode::Crop,
        ]) {
            let text = format!("[video]\nview_mode = \"{}\"\n", setting.name());
            let config: Config = toml_edit::de::from_str(&text).unwrap();
            assert_eq!(config.video.view_mode, Some(setting));
            assert_eq!(ViewMode::from(setting), mode);
        }
        assert!(toml_edit::de::from_str::<Config>("[video]\nview_mode = \"zoom\"\n").is_err());
    }

    #[test]
    fn each_scaling_filter_has_its_name_in_the_file() {
        assert_eq!(Config::default().video.scaling_filter, None);
        for setting in ScalingFilterSetting::ALL {
            let text = format!("[video]\nscaling_filter = \"{}\"\n", setting.name());
            let config: Config = toml_edit::de::from_str(&text).unwrap();

            assert_eq!(config.video.scaling_filter, Some(setting));
            assert_eq!(
                ScalingFilterSetting::from_name(setting.name()),
                Some(setting)
            );
        }
        assert!(
            toml_edit::de::from_str::<Config>("[video]\nscaling_filter = \"nearest\"\n").is_err()
        );
        assert_eq!(ScalingFilterSetting::from_name("nearest"), None);
        assert_eq!(
            ScalingFilter::from(ScalingFilterSetting::Fsr1Sharpened),
            ScalingFilter::Fsr1Sharpened
        );
        assert_eq!(
            ScalingFilter::from(ScalingFilterSetting::Nis),
            ScalingFilter::Nis
        );
        assert_eq!(
            ScalingFilter::from(ScalingFilterSetting::NisSharpened),
            ScalingFilter::NisSharpened
        );
    }

    #[test]
    fn each_resolution_has_its_name_in_the_file() {
        assert_eq!(Config::default().video.max_resolution, None);
        assert_eq!(
            ResolutionSetting::default_for(false),
            ResolutionSetting::Full
        );
        assert_eq!(
            ResolutionSetting::default_for(true),
            ResolutionSetting::Reduced
        );
        for setting in ResolutionSetting::ALL {
            let text = format!("[video]\nmax_resolution = \"{}\"\n", setting.name());
            let config: Config = toml_edit::de::from_str(&text).unwrap();

            assert_eq!(config.video.max_resolution, Some(setting));
            assert_eq!(ResolutionSetting::from_name(setting.name()), Some(setting));
        }
        assert!(toml_edit::de::from_str::<Config>("[video]\nmax_resolution = \"720p\"\n").is_err());
        assert_eq!(ResolutionSetting::from_name("720p"), None);
        assert_eq!(
            StreamResolution::from(ResolutionSetting::Reduced),
            StreamResolution::Reduced
        );
    }

    #[test]
    fn each_session_start_has_its_name_in_the_file() {
        assert_eq!(Config::default().session.start, None);
        assert_eq!(SessionStart::default(), SessionStart::OnlyConsole);
        for start in SessionStart::ALL {
            let text = format!("[session]\nstart = \"{}\"\n", start.name());
            let config: Config = toml_edit::de::from_str(&text).unwrap();

            assert_eq!(config.session.start, Some(start));
        }
        let wrong = "[session]\nstart = \"always\"\n";
        assert!(toml_edit::de::from_str::<Config>(wrong).is_err());
    }

    #[test]
    fn loads_the_keys_table() {
        let file = TempDir::new("t112-keys");
        let path = file.file_with("[keys]\nwindow_mode = \"Ctrl+KeyM\"\nshow_overlay = \"F9\"\n");

        let keys = load(&path).unwrap().keys.bindings();

        assert_eq!(keys.window_mode.to_string(), "Ctrl+KeyM");
        assert_eq!(keys.let_go_pointer.to_string(), "Ctrl+Alt");
        assert_eq!(keys.show_overlay.to_string(), "F9");
        // F9 was the overlay's before the replay had a key (#207).
        assert_eq!(keys.save_replay.to_string(), "F8");
        assert_eq!(keys.save_screenshot.to_string(), "F12");
        // The mute falls back after them, past the replay's F8 (#215).
        assert_eq!(keys.mute.to_string(), "F7");
    }

    #[test]
    fn the_mute_takes_f8_else_the_next_free_key_and_leaves_named_keys() {
        let keys = |text: &str| {
            toml_edit::de::from_str::<Config>(text)
                .unwrap()
                .keys
                .bindings()
        };

        assert_eq!(keys("").mute.to_string(), "F8");
        assert_eq!(
            keys("[keys]\nwindow_mode = \"F8\"\n").mute.to_string(),
            "F7"
        );
        // The replay keeps the key it took in files written before the mute.
        let old = keys("[keys]\nwindow_mode = \"F9\"\n");
        assert_eq!(old.save_replay.to_string(), "F8");
        assert_eq!(old.mute.to_string(), "F7");
        let named = keys("[keys]\nmute = \"Ctrl+KeyM\"\n");
        assert_eq!(named.mute.to_string(), "Ctrl+KeyM");
        assert!(
            toml_edit::de::from_str::<Config>("[keys]\nmute = \"F3\"\n").is_err(),
            "the overlay has F3"
        );
    }

    #[test]
    fn loads_the_volume_and_the_mute_while_not_focused() {
        let audio = |text: &str| toml_edit::de::from_str::<Config>(text).map(|config| config.audio);

        let default = audio("").unwrap();
        assert_eq!(default.volume, None);
        assert!(!default.mute_unfocused);
        let set = audio("[audio]\nvolume = 40\nmute_unfocused = true\n").unwrap();
        assert_eq!(set.volume, Volume::new(40));
        assert!(set.mute_unfocused);
        assert_eq!(
            audio("[audio]\nvolume = 0\n").unwrap().volume,
            Volume::new(0)
        );
        for refused in ["101", "-1", "50.5", "\"loud\""] {
            assert!(
                audio(&format!("[audio]\nvolume = {refused}\n")).is_err(),
                "{refused}"
            );
        }
    }

    #[test]
    fn a_language_is_named_by_its_tag_and_an_unknown_one_is_refused() {
        let language = |text: &str| {
            toml_edit::de::from_str::<Config>(text).map(|config| config.interface.language())
        };
        assert_eq!(language("").unwrap(), None);
        assert_eq!(
            language("[interface]\nlanguage = \"en\"\n").unwrap(),
            Some(Language::ENGLISH)
        );
        let error = language("[interface]\nlanguage = \"xx\"\n").unwrap_err();
        assert!(
            error.to_string().contains("the language is one of: en"),
            "{error}"
        );
    }

    #[test]
    fn a_store_country_that_is_not_known_counts_as_none() {
        let country = |text: &str| {
            let config = toml_edit::de::from_str::<Config>(text).unwrap();
            config.store.country().map(StoreCountry::code)
        };

        assert_eq!(country(""), None);
        assert_eq!(country("[store]\n"), None);
        assert_eq!(country("[store]\ncountry = \"gb\"\n"), Some("GB"));
        assert_eq!(country("[store]\ncountry = \"ZZ\"\n"), None);
    }

    #[test]
    fn unlocked_achievements_are_told_of_only_when_the_file_says_so() {
        let notice = |text: &str| {
            let config = toml_edit::de::from_str::<Config>(text);
            config.map(|config| config.session.achievement_notice)
        };

        assert!(!notice("").unwrap());
        assert!(!notice("[session]\n").unwrap());
        assert!(notice("[session]\nachievement_notice = true\n").unwrap());
    }

    #[test]
    fn the_desktop_is_told_of_installs_and_not_of_friends_by_default() {
        let read = |text: &str| {
            let config = toml_edit::de::from_str::<Config>(text);
            config.map(|config| (config.notifications.installs, config.notifications.friends))
        };

        assert_eq!(read("").unwrap(), (true, false));
        assert_eq!(read("[notifications]\n").unwrap(), (true, false));
        let both = read("[notifications]\ninstalls = false\nfriends = true\n");
        assert_eq!(both.unwrap(), (false, true));
    }

    #[test]
    fn releases_are_not_checked_until_the_file_says_so() {
        let check =
            |text: &str| toml_edit::de::from_str::<Config>(text).map(|config| config.updates.check);

        assert_eq!(check("").unwrap(), None);
        assert_eq!(check("[updates]\n").unwrap(), None);
        assert_eq!(check("[updates]\ncheck = true\n").unwrap(), Some(true));
        assert_eq!(check("[updates]\ncheck = false\n").unwrap(), Some(false));
        assert!(check("[updates]\ncheck = \"yes\"\n").is_err());
    }

    #[test]
    fn the_connection_warning_is_on_unless_the_file_turns_it_off() {
        let session =
            |text: &str| toml_edit::de::from_str::<Config>(text).map(|config| config.session);

        assert!(session("").unwrap().connection_warning);
        assert!(
            session("[session]\nstart = \"never\"\n")
                .unwrap()
                .connection_warning
        );
        assert!(
            !session("[session]\nconnection_warning = false\n")
                .unwrap()
                .connection_warning
        );
        assert!(session("[session]\nconnection_warning = 1\n").is_err());
    }

    #[test]
    fn loads_a_profile_for_each_game() {
        let profiles = toml_edit::de::from_str::<Config>(
            "[profiles.6659117a]\nscaling_filter = \"lanczos3\"\n\
             [profiles.6659117a.buttons.\"Pad A\"]\nx = \"y\"\n\
             [profiles.6659117a.virtual_pad]\nmouse = \"left_stick\"\n\
             [profiles.12345678]\n",
        )
        .unwrap()
        .profiles
        .profiles();

        assert_eq!(profiles.len(), 2);
        let game = &profiles["6659117A"];
        assert_eq!(game.scaling_filter, Some(ScalingFilterSetting::Lanczos3));
        assert_eq!(game.button_maps["Pad A"].sends(Button::X), Some(Button::Y));
        assert_eq!(game.virtual_pad.mouse(), Stick::Left);
        assert_eq!(profiles["12345678"], Profile::default());
    }

    #[test]
    fn refuses_a_profile_with_a_bad_value() {
        let wrong = "[profiles.12345678]\nscaling_filter = \"sharp\"\n";
        assert!(toml_edit::de::from_str::<Config>(wrong).is_err());
    }

    #[test]
    fn the_volume_is_played_at_the_square_of_its_fraction() {
        assert_eq!(Volume::FULL.gain(), 1.0);
        assert_eq!(Volume::new(50).unwrap().gain(), 0.25);
        assert_eq!(Volume::new(0).unwrap().gain(), 0.0);
        assert_eq!(Volume::new(101), None);
    }

    #[test]
    fn the_new_keys_fall_back_in_turn_and_never_take_a_named_key() {
        let keys = |text: &str| {
            toml_edit::de::from_str::<Config>(text)
                .unwrap()
                .keys
                .bindings()
        };

        // F12 was another action's before the screenshot had a key (#208).
        let taken = keys("[keys]\nshow_overlay = \"F12\"\n");
        assert_eq!(taken.save_screenshot.to_string(), "F10");
        assert_eq!(taken.save_replay.to_string(), "F9");
        // The replay leaves a key the file gives the screenshot.
        let named = keys("[keys]\nshow_overlay = \"F9\"\nsave_screenshot = \"F8\"\n");
        assert_eq!(named.save_replay.to_string(), "F7");
        assert_eq!(named.save_screenshot.to_string(), "F8");
        // And the screenshot a key the replay took first.
        let both = keys("[keys]\nshow_overlay = \"F12\"\nwindow_mode = \"F9\"\n");
        assert_eq!(both.save_replay.to_string(), "F8");
        assert_eq!(both.save_screenshot.to_string(), "F11");
        assert!(
            toml_edit::de::from_str::<Config>(
                "[keys]\nsave_screenshot = \"F9\"\nsave_replay = \"F9\"\n"
            )
            .is_err()
        );
    }

    #[test]
    fn refuses_bad_duplicate_and_overlay_bindings() {
        for text in [
            "[keys]\nwindow_mode = \"Ctrl+Ctrl\"\n",
            "[keys]\nwindow_mode = \"Ctrl+Alt\"\n",
            "[keys]\nlet_go_pointer = \"F3\"\n",
            "[keys]\nshow_overlay = \"F11\"\n",
            "[keys]\nsave_replay = \"F3\"\n",
        ] {
            let file = TempDir::new("t112-bad-keys");
            let path = file.file_with(text);

            assert!(
                matches!(load(&path), Err(ConfigError::Invalid { .. })),
                "{text}"
            );
        }
    }

    #[test]
    fn loads_a_mapping_per_controller() {
        let file = TempDir::new("t120-buttons");
        let path = file.file_with(
            "[buttons.\"Generic X-Box pad\"]\nx = \"y\"\ny = \"x\"\nguide = \"none\"\n\n[buttons.\"Other pad\"]\na = \"a\"\n",
        );

        let maps = load(&path).unwrap().buttons.maps();

        let pad = &maps["Generic X-Box pad"];
        assert_eq!(pad.sends(Button::X), Some(Button::Y));
        assert_eq!(pad.sends(Button::Y), Some(Button::X));
        assert_eq!(pad.sends(Button::Nexus), None);
        assert_eq!(pad.sends(Button::A), Some(Button::A));
        assert!(!maps.contains_key("Other pad"));
    }

    #[test]
    fn refuses_unknown_buttons_values_and_names() {
        for text in [
            "[buttons.\"Pad\"]\na = \"A\"\n",
            "[buttons.\"\"]\na = \"b\"\n",
            "[buttons.\"Pad\"]\na = 1\n",
        ] {
            let file = TempDir::new("t120-bad-buttons");
            let path = file.file_with(text);

            assert!(
                matches!(load(&path), Err(ConfigError::Invalid { .. })),
                "{text}"
            );
        }
    }

    #[test]
    fn loads_the_virtual_pad_over_its_default_layout() {
        let file = TempDir::new("202-virtual-pad");
        let path = file.file_with(
            "[virtual_pad]\nmouse = \"left_stick\"\nsensitivity = 2.5\n\n[virtual_pad.keys]\na = [\"KeyR\", \"MouseMiddle\"]\nguide = [\"KeyG\"]\nmenu = []\n",
        );

        let map = load(&path).unwrap().virtual_pad.map();

        assert_eq!(map.mouse(), Stick::Left);
        assert_eq!(map.sensitivity(), 2.5);
        assert_eq!(
            map.inputs_of(PadTarget::Button(Button::A)),
            [PadInput::key("KeyR"), PadInput::Mouse(MouseButton::Middle)]
        );
        assert_eq!(map.inputs_of(PadTarget::Button(Button::X)), []);
        assert_eq!(map.inputs_of(PadTarget::Button(Button::Menu)), []);
        assert_eq!(
            map.inputs_of(PadTarget::Button(Button::Nexus)),
            [PadInput::key("KeyG")]
        );
        assert_eq!(
            map.target_of(&PadInput::key("KeyW")),
            Some(PadTarget::Stick(Stick::Left, seriousx_input::Direction::Up))
        );
    }

    #[test]
    fn without_the_table_the_virtual_pad_has_its_default_layout() {
        assert!(Config::default().virtual_pad.map().is_default());
    }

    #[test]
    fn refuses_unknown_virtual_pad_values() {
        for text in [
            "[virtual_pad]\nmouse = \"middle\"\n",
            "[virtual_pad]\nsensitivity = 0.05\n",
            "[virtual_pad]\nsensitivity = 11.0\n",
            "[virtual_pad.keys]\na = [\"keyt\"]\n",
            "[virtual_pad.keys]\na = [\"SuperLeft\"]\n",
            "[virtual_pad.keys]\na = [\"KeyT\"]\nb = [\"KeyT\"]\n",
        ] {
            let file = TempDir::new("202-bad-virtual-pad");
            let path = file.file_with(text);

            assert!(
                matches!(load(&path), Err(ConfigError::Invalid { .. })),
                "{text}"
            );
        }
    }
}
