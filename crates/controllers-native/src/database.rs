//! SDL's controller database (T147), read as data: the mapping of a
//! controller's raw buttons, axes and hats to the Xbox controller's layout,
//! found by the GUID that SDL builds from the controller's bus, vendor,
//! product and version (`SDL_CreateJoystickGUID`, in
//! `src/joystick/SDL_joystick.c` of `libsdl-org/SDL` at commit `d9b6d25f`).
//!
//! The file is `data/gamecontrollerdb.txt` from `mdqinc/SDL_GameControllerDB`,
//! under the zlib-style licence beside it (see `NOTICE`).

use std::collections::HashMap;

use crate::{Buttons, Reading};

/// The database as it is built into the client.
const BUNDLED: &str = include_str!("../data/gamecontrollerdb.txt");

/// The platform name of this system in the database's lines.
#[cfg(windows)]
const PLATFORM: &str = "Windows";
#[cfg(target_os = "linux")]
const PLATFORM: &str = "Linux";
#[cfg(not(any(windows, target_os = "linux")))]
const PLATFORM: &str = "";

/// The parts of SDL's GUID that the lookup uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Guid {
    pub bus: u16,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
}

impl Guid {
    /// The GUID of a database line: 32 hex digits, as SDL writes its
    /// 16 bytes, little-endian 16-bit fields. `None` for one that SDL built
    /// from a name and holds no vendor.
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() != 32 || !text.is_ascii() {
            return None;
        }
        let byte = |index: usize| u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok();
        let word = |index: usize| Some(u16::from_le_bytes([byte(index)?, byte(index + 1)?]));
        let guid = Self {
            bus: word(0)?,
            vendor: word(4)?,
            product: word(8)?,
            version: word(12)?,
        };
        (guid.vendor != 0).then_some(guid)
    }
}

/// Where a control's value comes from on the raw device.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Source {
    Button(usize),
    /// An axis: whole, or only its positive or negative half; inverted
    /// when `invert`.
    Axis {
        index: usize,
        half: Half,
        invert: bool,
    },
    /// A hat's direction bit: 1 up, 2 right, 4 down, 8 left.
    Hat {
        index: usize,
        mask: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Half {
    Whole,
    Positive,
    Negative,
}

/// The controls of the Xbox layout that a mapping can name.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Target {
    Button(Buttons),
    /// A stick axis: left x and y, right x and y; `half` when the mapping
    /// names only one direction of it.
    Stick {
        axis: usize,
        half: Half,
    },
    LeftTrigger,
    RightTrigger,
}

impl Target {
    fn parse(name: &str) -> Option<Self> {
        let (half, name) = match name.as_bytes().first() {
            Some(b'+') => (Half::Positive, &name[1..]),
            Some(b'-') => (Half::Negative, &name[1..]),
            _ => (Half::Whole, name),
        };
        let button = |button| Some(Self::Button(button));
        match name {
            "a" => button(Buttons::A),
            "b" => button(Buttons::B),
            "x" => button(Buttons::X),
            "y" => button(Buttons::Y),
            "leftshoulder" => button(Buttons::LEFT_SHOULDER),
            "rightshoulder" => button(Buttons::RIGHT_SHOULDER),
            "back" => button(Buttons::VIEW),
            "start" => button(Buttons::MENU),
            "leftstick" => button(Buttons::LEFT_STICK),
            "rightstick" => button(Buttons::RIGHT_STICK),
            "dpup" => button(Buttons::DPAD_UP),
            "dpdown" => button(Buttons::DPAD_DOWN),
            "dpleft" => button(Buttons::DPAD_LEFT),
            "dpright" => button(Buttons::DPAD_RIGHT),
            "guide" => button(Buttons::GUIDE),
            "leftx" => Some(Self::Stick { axis: 0, half }),
            "lefty" => Some(Self::Stick { axis: 1, half }),
            "rightx" => Some(Self::Stick { axis: 2, half }),
            "righty" => Some(Self::Stick { axis: 3, half }),
            "lefttrigger" => Some(Self::LeftTrigger),
            "righttrigger" => Some(Self::RightTrigger),
            _ => None,
        }
    }
}

impl Source {
    fn parse(text: &str) -> Option<Self> {
        let (text, invert) = match text.strip_suffix('~') {
            Some(text) => (text, true),
            None => (text, false),
        };
        let (half, text) = match text.as_bytes().first() {
            Some(b'+') => (Half::Positive, &text[1..]),
            Some(b'-') => (Half::Negative, &text[1..]),
            _ => (Half::Whole, text),
        };
        if let Some(index) = text.strip_prefix('b') {
            return Some(Self::Button(index.parse().ok()?));
        }
        if let Some(index) = text.strip_prefix('a') {
            return Some(Self::Axis {
                index: index.parse().ok()?,
                half,
                invert,
            });
        }
        let (hat, mask) = text.strip_prefix('h')?.split_once('.')?;
        Some(Self::Hat {
            index: hat.parse().ok()?,
            mask: mask.parse().ok()?,
        })
    }
}

/// A raw device's state: its buttons, its axes from -1 to 1, and its hats
/// as direction bits (1 up, 2 right, 4 down, 8 left).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawState {
    pub buttons: Vec<bool>,
    pub axes: Vec<f32>,
    pub hats: Vec<u8>,
}

impl RawState {
    fn button(&self, index: usize) -> bool {
        self.buttons.get(index).copied().unwrap_or(false)
    }

    fn axis(&self, index: usize) -> f32 {
        self.axes.get(index).copied().unwrap_or(0.0)
    }

    fn hat(&self, index: usize) -> u8 {
        self.hats.get(index).copied().unwrap_or(0)
    }

    /// The source's value: 0 or 1 for a button or a hat's direction; for an
    /// axis, -1 to 1 whole, or 0 to 1 for one half.
    fn value(&self, source: Source) -> f32 {
        match source {
            Source::Button(index) => f32::from(u8::from(self.button(index))),
            Source::Hat { index, mask } => f32::from(u8::from(self.hat(index) & mask != 0)),
            Source::Axis {
                index,
                half,
                invert,
            } => {
                let value = if invert {
                    -self.axis(index)
                } else {
                    self.axis(index)
                };
                match half {
                    Half::Whole => value,
                    Half::Positive => value.max(0.0),
                    Half::Negative => (-value).max(0.0),
                }
            }
        }
    }
}

/// One controller's mapping.
#[derive(Debug, Clone, PartialEq)]
pub struct Mapping {
    pub name: String,
    controls: Vec<(Target, Source)>,
}

impl Mapping {
    /// The Xbox-layout reading of `raw`. A stick's y is up-positive, where
    /// SDL's is down-positive.
    pub fn read(&self, raw: &RawState) -> Reading {
        let mut reading = Reading::default();
        let mut sticks = [0.0f32; 4];
        for &(target, source) in &self.controls {
            let value = raw.value(source);
            match target {
                Target::Button(button) => {
                    let pressed = match source {
                        Source::Axis {
                            half: Half::Whole, ..
                        } => value > 0.5,
                        _ => value >= 0.5,
                    };
                    if pressed {
                        reading.buttons.set(button, true);
                    }
                }
                Target::Stick { axis, half } => {
                    sticks[axis] += match half {
                        Half::Whole => value,
                        Half::Positive => value.abs(),
                        Half::Negative => -value.abs(),
                    };
                }
                Target::LeftTrigger => reading.left_trigger = trigger(source, value),
                Target::RightTrigger => reading.right_trigger = trigger(source, value),
            }
        }
        let clamp = |value: f32| value.clamp(-1.0, 1.0);
        reading.left_stick = (clamp(sticks[0]), clamp(-sticks[1]));
        reading.right_stick = (clamp(sticks[2]), clamp(-sticks[3]));
        reading
    }
}

/// A trigger's amount from 0 to 1: a whole axis runs from -1 released to 1
/// pressed.
fn trigger(source: Source, value: f32) -> f32 {
    let amount = match source {
        Source::Axis {
            half: Half::Whole, ..
        } => (value + 1.0) / 2.0,
        _ => value,
    };
    amount.clamp(0.0, 1.0)
}

/// The mappings of one platform, by GUID.
#[derive(Debug, Default)]
pub struct Database {
    mappings: HashMap<Guid, Mapping>,
}

impl Database {
    /// The bundled database's mappings for this system.
    pub fn bundled() -> Self {
        Self::parse(BUNDLED, PLATFORM)
    }

    /// The mappings of `text` for `platform`. A line that cannot be read is
    /// skipped; a later line for the same GUID replaces an earlier one.
    pub fn parse(text: &str, platform: &str) -> Self {
        let mut mappings = HashMap::new();
        for line in text.lines() {
            if let Some((guid, mapping)) = parse_line(line, platform) {
                mappings.insert(guid, mapping);
            }
        }
        Self { mappings }
    }

    pub fn len(&self) -> usize {
        self.mappings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.mappings.is_empty()
    }

    /// The mapping of a controller: its exact GUID first, then its vendor and
    /// product on its bus with any version, the lowest first. A line of
    /// another bus is not taken: on Linux the driver, and so the numbering
    /// of the buttons, can differ between buses for the same device (B25).
    pub fn find(&self, guid: Guid) -> Option<&Mapping> {
        self.mappings.get(&guid).or_else(|| self.best(guid, true))
    }

    /// As `find`, then on any bus: for a system that does not tell the
    /// controller's bus, as Windows.Gaming.Input does not, so that `guid`
    /// names a bus only as a guess.
    pub fn find_on_any_bus(&self, guid: Guid) -> Option<&Mapping> {
        self.find(guid).or_else(|| self.best(guid, false))
    }

    /// The line of `guid`'s vendor and product with the lowest bus and
    /// version, on `guid`'s bus when `same_bus`.
    fn best(&self, guid: Guid, same_bus: bool) -> Option<&Mapping> {
        self.mappings
            .keys()
            .filter(|other| other.vendor == guid.vendor && other.product == guid.product)
            .filter(|other| !same_bus || other.bus == guid.bus)
            .min_by_key(|other| (other.bus, other.version))
            .and_then(|key| self.mappings.get(key))
    }
}

pub(crate) fn parse_line(line: &str, platform: &str) -> Option<(Guid, Mapping)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let mut fields = line.split(',');
    let guid = Guid::parse(fields.next()?)?;
    let name = fields.next()?.to_owned();
    let mut controls = Vec::new();
    let mut on_platform = false;
    for field in fields {
        let Some((key, value)) = field.split_once(':') else {
            continue;
        };
        if key == "platform" {
            on_platform = value == platform;
            continue;
        }
        if let (Some(target), Some(source)) = (Target::parse(key), Source::parse(value)) {
            controls.push((target, source));
        }
    }
    (on_platform && !controls.is_empty()).then_some((guid, Mapping { name, controls }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up USB pad. Its GUID's 32 hex digits: bus 0003, crc 0000,
    /// vendor 1234, 0000, product 5678, 0000, version 0110, signature and
    /// data 0000.
    const PAD: &str = "03000000341200007856000010010000,Test Pad,a:b0,b:b1,x:b2,y:b3,back:b6,start:b7,guide:b8,leftshoulder:b4,rightshoulder:b5,leftstick:b9,rightstick:b10,dpup:h0.1,dpright:h0.2,dpdown:h0.4,dpleft:h0.8,leftx:a0,lefty:a1,rightx:a3,righty:a4~,lefttrigger:a2,righttrigger:+a5,platform:Linux,";

    fn pad_line() -> String {
        PAD.to_owned()
    }

    #[test]
    fn a_guid_gives_its_bus_vendor_product_and_version() {
        assert_eq!(
            Guid::parse("03000000341200007856000010010000"),
            Some(Guid {
                bus: 3,
                vendor: 0x1234,
                product: 0x5678,
                version: 0x0110,
            })
        );
        assert_eq!(Guid::parse("xinput"), None);
        // Built from a name: no vendor.
        assert_eq!(Guid::parse("00000000416e7920706164000000000"), None);
        assert_eq!(Guid::parse("05000000000000000000000000000000"), None);
    }

    #[test]
    fn a_line_maps_buttons_hats_and_axes_to_the_xbox_layout() {
        let database = Database::parse(&pad_line(), "Linux");
        let mapping = database
            .find(Guid {
                bus: 3,
                vendor: 0x1234,
                product: 0x5678,
                version: 0x0110,
            })
            .expect("the pad's line");
        assert_eq!(mapping.name, "Test Pad");

        let mut buttons = vec![false; 11];
        buttons[0] = true; // a
        buttons[8] = true; // guide
        let raw = RawState {
            buttons,
            // left x right, left y up (SDL's y is down-positive), left
            // trigger half, right x, right y inverted, right trigger half.
            axes: vec![1.0, -1.0, 0.0, -0.5, 0.25, 0.5],
            hats: vec![4 | 8],
        };
        let reading = mapping.read(&raw);

        assert!(reading.buttons.contains(Buttons::A));
        assert!(reading.buttons.contains(Buttons::GUIDE));
        assert!(!reading.buttons.contains(Buttons::B));
        assert!(reading.buttons.contains(Buttons::DPAD_DOWN));
        assert!(reading.buttons.contains(Buttons::DPAD_LEFT));
        assert!(!reading.buttons.contains(Buttons::DPAD_UP));
        assert_eq!(reading.left_stick, (1.0, 1.0));
        assert_eq!(reading.right_stick, (-0.5, 0.25));
        assert_eq!(reading.left_trigger, 0.5);
        assert_eq!(reading.right_trigger, 0.5);
    }

    #[test]
    fn a_line_of_another_platform_or_unreadable_is_skipped() {
        assert!(Database::parse(&pad_line(), "Windows").is_empty());
        assert!(Database::parse("# a comment\n\nnot,a,line\n", "Linux").is_empty());
        assert_eq!(
            Database::parse(&format!("{}\n{}", pad_line(), pad_line()), "Linux").len(),
            1
        );
    }

    #[test]
    fn the_lookup_falls_back_to_any_version_and_only_on_request_to_any_bus() {
        let database = Database::parse(&pad_line(), "Linux");
        let other_version = Guid {
            bus: 3,
            vendor: 0x1234,
            product: 0x5678,
            version: 0x0200,
        };
        let bluetooth = Guid {
            bus: 5,
            ..other_version
        };
        let other_product = Guid {
            product: 0x9999,
            ..other_version
        };

        assert!(database.find(other_version).is_some());
        assert!(database.find(bluetooth).is_none());
        assert!(database.find_on_any_bus(bluetooth).is_some());
        assert!(database.find(other_product).is_none());
        assert!(database.find_on_any_bus(other_product).is_none());
    }

    #[test]
    fn a_button_mapped_to_a_trigger_reads_as_fully_pressed() {
        let line = "03000000341200007856000010010000,Digital,lefttrigger:b6,righttrigger:b7,platform:Linux,";
        let database = Database::parse(line, "Linux");
        let mapping = database.mappings.values().next().unwrap();
        let mut buttons = vec![false; 8];
        buttons[6] = true;

        let reading = mapping.read(&RawState {
            buttons,
            ..RawState::default()
        });

        assert_eq!((reading.left_trigger, reading.right_trigger), (1.0, 0.0));
    }

    #[test]
    fn the_bundled_database_has_mappings_for_each_system() {
        let windows = Database::parse(BUNDLED, "Windows");
        let linux = Database::parse(BUNDLED, "Linux");

        assert!(windows.len() > 700, "{}", windows.len());
        assert!(linux.len() > 600, "{}", linux.len());
    }
}
