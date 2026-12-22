//! The Linux backend (T149): the kernel's evdev devices under `/dev/input`,
//! found by scanning and through `inotify`, read with `poll` on a thread of
//! its own, mapped through SDL's controller database with SDL's numbering of
//! a device's buttons, axes and hats, and rumbled through `FF_RUMBLE`, or,
//! for an Xbox controller on Bluetooth whose hidraw node the user can open,
//! through the controller's rumble report, which also has the trigger
//! motors (T150).

use std::{
    collections::{HashMap, HashSet},
    fs::{File, OpenOptions},
    io::{ErrorKind, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::fs::OpenOptionsExt,
    },
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

pub(crate) mod press_watch;

use crate::{
    Battery, Controller, ControllerId, Database, Event, Guid, Mapping, Motors, NativeError,
    RawState, Reading, Rumble, RumbleReach,
    battery::{BATTERY_EVERY, battery_of},
    bluetooth_battery::BluetoothBatteries,
    rumble_is_on,
};

const INPUT_FOLDER: &str = "/dev/input";
/// Where the kernel's device nodes are, hidraw's among them.
const DEVICE_FOLDER: &str = "/dev";

/// The bus, vendor and products of the Xbox controllers on Bluetooth that
/// `hid-microsoft` rumbles with report 3, and that have trigger motors: the
/// Xbox One S (`02FD`, `0B20`), the Series X|S (`0B13`) and the Elite
/// Series 2 (`0B05`, `0B22`). `packaging/linux/70-seriousx-xbox-controllers.rules`
/// opens the same ones to the user.
const BLUETOOTH_BUS: u32 = 0x0005;
const MICROSOFT_VENDOR: u32 = 0x045E;
const TRIGGER_MOTOR_PRODUCTS: [u32; 5] = [0x02FD, 0x0B20, 0x0B13, 0x0B05, 0x0B22];
/// The kernel's name of `hid-microsoft`, as the HID device's `uevent` gives it.
const MICROSOFT_DRIVER: &str = "microsoft";
/// The rumble report of these controllers: its ID, the enable byte for all
/// four motors, and its duration in 10 ms, the longest, 2.55 s.
const RUMBLE_REPORT_ID: u8 = 0x03;
const ALL_MOTORS: u8 = 0x0F;
const REPORT_DURATION: u8 = 0xFF;
/// How often a rumble is sent again while a motor is on, well within the
/// report's duration, so that the motors stop soon after the client does.
const REPORT_REFRESH: Duration = Duration::from_secs(1);

const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const EV_FF: u16 = 0x15;
const SYN_REPORT: u16 = 0;
const SYN_DROPPED: u16 = 3;
const FF_RUMBLE: u16 = 0x50;

const FF_MAX: u16 = 0x7f;
const KEY_MAX: u16 = 0x2ff;
const ABS_MAX: u16 = 0x3f;
const BTN_JOYSTICK: u16 = 0x120;
const ABS_HAT0X: u16 = 0x10;
const ABS_HAT3Y: u16 = 0x17;

const BTN_SOUTH: u16 = 0x130;
const BTN_EAST: u16 = 0x131;
const BTN_NORTH: u16 = 0x133;
const BTN_WEST: u16 = 0x134;
const BTN_TL: u16 = 0x136;
const BTN_TR: u16 = 0x137;
const BTN_TL2: u16 = 0x138;
const BTN_TR2: u16 = 0x139;
const BTN_SELECT: u16 = 0x13a;
const BTN_START: u16 = 0x13b;
const BTN_MODE: u16 = 0x13c;
const BTN_THUMBL: u16 = 0x13d;
const BTN_THUMBR: u16 = 0x13e;
const BTN_DPAD_UP: u16 = 0x220;
const BTN_DPAD_DOWN: u16 = 0x221;
const BTN_DPAD_LEFT: u16 = 0x222;
const BTN_DPAD_RIGHT: u16 = 0x223;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_Z: u16 = 0x02;
const ABS_RX: u16 = 0x03;
const ABS_RY: u16 = 0x04;
const ABS_RZ: u16 = 0x05;

/// The longest the thread waits before it looks at its stop flag.
const WAKE: Duration = Duration::from_millis(100);

/// The input devices in sysfs, by the same names as under `/dev/input`.
const INPUT_CLASS: &str = "/sys/class/input";

/// The power supplies in sysfs, among them controllers' batteries (#217).
const POWER_SUPPLY_CLASS: &str = "/sys/class/power_supply";

/// The battery of the input device `path` (`/dev/input/eventN`) (#217).
fn device_battery(path: &Path) -> Option<Battery> {
    let event = path.file_name()?;
    battery_of(
        &Path::new(INPUT_CLASS).join(event),
        Path::new(POWER_SUPPLY_CLASS),
    )
}

/// The Bluetooth address of the input device `path`, which the kernel gives
/// as its `uniq`. Personal: never logged.
fn bluetooth_address(path: &Path) -> Option<String> {
    let uniq = Path::new(INPUT_CLASS)
        .join(path.file_name()?)
        .join("device/uniq");
    let address = std::fs::read_to_string(uniq).ok()?.trim().to_owned();
    (!address.is_empty()).then_some(address)
}

/// The magnitude that is a motor's full strength on an Xbox One-family
/// controller on `xpad`: the driver divides a magnitude by 512, and the
/// controller drops a rumble stronger than 100 (#192).
const XBOX_ONE_FULL: u16 = 100 * 512;

/// The magnitude that is a motor's full strength on the device whose USB
/// interface is the sysfs folder `interface` (#192).
fn full_strength(interface: &Path) -> u16 {
    let on_xpad = std::fs::read_link(interface.join("driver"))
        .ok()
        .is_some_and(|driver| driver.file_name().is_some_and(|name| name == "xpad"));
    let read = |file: &str| {
        std::fs::read_to_string(interface.join(file))
            .map(|text| text.trim().to_owned())
            .unwrap_or_default()
    };
    // Class, subclass and protocol of the Xbox One family's interface.
    let xbox_one = read("bInterfaceClass") == "ff"
        && read("bInterfaceSubClass") == "47"
        && read("bInterfaceProtocol") == "d0";
    if on_xpad && xbox_one {
        XBOX_ONE_FULL
    } else {
        u16::MAX
    }
}

/// Whether a device with the key codes `keys` is a gamepad: it has the
/// gamepad's first button, `BTN_GAMEPAD` (`BTN_SOUTH`). A keyboard's
/// interface that udev tags as a joystick has none.
fn is_gamepad(keys: &[bool]) -> bool {
    keys.get(usize::from(BTN_SOUTH)).copied().unwrap_or(false)
}

/// A motor's strength from 0 to 1 as a magnitude, `full` at full strength.
fn strength(value: f32, full: u16) -> u16 {
    (value.clamp(0.0, 1.0) * f32::from(full)) as u16
}

/// The name under `/dev` of the hidraw node of the controller whose HID
/// device is the sysfs folder `hid`, when it is one of the Xbox controllers
/// on Bluetooth that have trigger motors and `hid-microsoft` drives it.
fn trigger_motor_node(hid: &Path) -> Option<String> {
    let uevent = std::fs::read_to_string(hid.join("uevent")).ok()?;
    let field = |name: &str| {
        uevent
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
    };
    if field("DRIVER") != Some(MICROSOFT_DRIVER) {
        return None;
    }
    // HID_ID=BBBB:VVVVVVVV:PPPPPPPP, in hexadecimal.
    let mut id = field("HID_ID")?
        .split(':')
        .map(|part| u32::from_str_radix(part, 16).ok());
    let (bus, vendor, product) = (id.next()??, id.next()??, id.next()??);
    if bus != BLUETOOTH_BUS
        || vendor != MICROSOFT_VENDOR
        || !TRIGGER_MOTOR_PRODUCTS.contains(&product)
    {
        return None;
    }
    std::fs::read_dir(hid.join("hidraw"))
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .find(|name| name.starts_with("hidraw"))
}

/// The rumble report of an Xbox controller on Bluetooth for `motors`: each
/// motor from 0 to 100, played once for the report's duration.
fn trigger_report(motors: &Motors) -> [u8; 9] {
    let percent = |value: f32| (value.clamp(0.0, 1.0) * 100.0).round() as u8;
    [
        RUMBLE_REPORT_ID,
        ALL_MOTORS,
        percent(motors.left_trigger),
        percent(motors.right_trigger),
        percent(motors.left),
        percent(motors.right),
        REPORT_DURATION,
        0,
        0,
    ]
}

/// The motors reached by a device with the rumble report's node open, or
/// that takes `FF_RUMBLE`.
fn rumble_reach(report: bool, body: bool) -> RumbleReach {
    match (report, body) {
        (true, _) => RumbleReach::BodyAndTriggers,
        (false, true) => RumbleReach::Body,
        (false, false) => RumbleReach::Nothing,
    }
}

/// The strong and weak magnitudes of `FF_RUMBLE` for `motors`: the body's
/// motors, with the triggers' rumble folded into the weak one, as the
/// reference does for such gamepads, since the kernel's force feedback has
/// no trigger motors.
fn rumble_magnitudes(motors: &Motors, full: u16) -> (u16, u16) {
    let (strong, weak) = motors.dual_motors();
    (strength(strong, full), strength(weak, full))
}

/// An `ioctl` request number, as the kernel's `_IOC` builds it.
const fn ioc(direction: u64, number: u64, size: u64) -> u64 {
    (direction << 30) | (size << 16) | ((b'E' as u64) << 8) | number
}
const IOC_WRITE: u64 = 1;
const IOC_READ: u64 = 2;

fn eviocgid() -> u64 {
    ioc(IOC_READ, 0x02, std::mem::size_of::<libc::input_id>() as u64)
}
fn eviocgkey(length: usize) -> u64 {
    ioc(IOC_READ, 0x18, length as u64)
}
fn eviocgname(length: usize) -> u64 {
    ioc(IOC_READ, 0x06, length as u64)
}
fn eviocgbit(kind: u16, length: usize) -> u64 {
    ioc(IOC_READ, 0x20 + u64::from(kind), length as u64)
}
fn eviocgabs(axis: u16) -> u64 {
    ioc(
        IOC_READ,
        0x40 + u64::from(axis),
        std::mem::size_of::<libc::input_absinfo>() as u64,
    )
}
fn eviocsff() -> u64 {
    ioc(
        IOC_WRITE,
        0x80,
        std::mem::size_of::<libc::ff_effect>() as u64,
    )
}

/// Runs an `ioctl` whose result is written into `out`.
///
/// # Safety
///
/// `request` must be one whose argument is a pointer to a `T`, or to
/// `size_of::<T>()` bytes.
unsafe fn ioctl_into<T>(file: &File, request: u64, out: &mut T) -> bool {
    // SAFETY: the caller pairs the request with `T`; `out` is valid for
    // writes of its size, and the file's descriptor is open.
    unsafe { libc::ioctl(file.as_raw_fd(), request as _, out as *mut T) >= 0 }
}

/// Which codes of one event kind a device has, as bits.
fn bits(file: &File, kind: u16, highest: u16) -> Vec<bool> {
    bitmap(file, highest, |length| eviocgbit(kind, length))
}

/// Which keys the device holds down now, as bits.
fn keys_down(file: &File) -> Vec<bool> {
    bitmap(file, KEY_MAX, eviocgkey)
}

/// A bitmap of codes 0 to `highest` that `request` writes; all clear when it
/// fails.
fn bitmap(file: &File, highest: u16, request: impl Fn(usize) -> u64) -> Vec<bool> {
    let mut bytes = vec![0u8; usize::from(highest) / 8 + 1];
    // SAFETY: the request (EVIOCGBIT or EVIOCGKEY) writes at most the length
    // it is given into the buffer, which is that long.
    let ok = unsafe {
        libc::ioctl(
            file.as_raw_fd(),
            request(bytes.len()) as _,
            bytes.as_mut_ptr(),
        ) >= 0
    };
    if !ok {
        bytes.fill(0);
    }
    (0..=highest)
        .map(|code| bytes[usize::from(code / 8)] & (1 << (code % 8)) != 0)
        .collect()
}

/// What `EVIOCGABS` gives for one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct AxisInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

/// Whether a hat pair's axes are a digital hat, as SDL guesses it
/// (`GuessIfAxesAreDigitalHat`): both ranges -1 to 1, or neither axis with
/// `fuzz`, `flat` or `resolution`. `None` for an axis the device lacks.
fn is_digital_hat(x: Option<&AxisInfo>, y: Option<&AxisInfo>) -> bool {
    if x.is_none() && y.is_none() {
        return false;
    }
    let unit =
        |info: Option<&AxisInfo>| info.is_none_or(|info| info.minimum == -1 && info.maximum == 1);
    let plain = |info: Option<&AxisInfo>| {
        info.is_none_or(|info| info.fuzz == 0 && info.flat == 0 && info.resolution == 0)
    };
    (unit(x) && unit(y)) || (plain(x) && plain(y))
}

/// SDL's numbering of a device's controls (its Linux joystick driver at
/// `d9b6d25f`, see `research/extracts/sdl-linux-joystick-evdev.md`): the
/// buttons from `BTN_JOYSTICK` to below `KEY_MAX`, then from 0 to below
/// `BTN_JOYSTICK`, keyboard codes included; a hat for each pair of
/// `ABS_HAT0X` to `ABS_HAT3Y` whose axes look digital; the axes below
/// `ABS_MAX` in code order without a digital hat's.
#[derive(Debug, Default, Clone, PartialEq)]
struct Layout {
    buttons: HashMap<u16, usize>,
    axes: HashMap<u16, usize>,
    /// Each hat axis's code, and its hat's number and whether it is the y.
    hats: HashMap<u16, (usize, bool)>,
}

impl Layout {
    /// `keys` holds the device's key codes as bits; `axes` the information
    /// of each axis the device has and whose information reads.
    fn of(keys: &[bool], axes: &HashMap<u16, AxisInfo>) -> Self {
        let has = |code: u16| keys.get(usize::from(code)).copied().unwrap_or(false);
        let mut layout = Self::default();
        for code in (BTN_JOYSTICK..KEY_MAX).chain(0..BTN_JOYSTICK) {
            if has(code) {
                let next = layout.buttons.len();
                layout.buttons.insert(code, next);
            }
        }
        let mut hat = 0;
        for x in (ABS_HAT0X..=ABS_HAT3Y).step_by(2) {
            if is_digital_hat(axes.get(&x), axes.get(&(x + 1))) {
                layout.hats.insert(x, (hat, false));
                layout.hats.insert(x + 1, (hat, true));
                hat += 1;
            }
        }
        for code in 0..ABS_MAX {
            if axes.contains_key(&code) && !layout.hats.contains_key(&code) {
                let next = layout.axes.len();
                layout.axes.insert(code, next);
            }
        }
        layout
    }

    fn raw_state(&self) -> RawState {
        RawState {
            buttons: vec![false; self.buttons.len()],
            axes: vec![0.0; self.axes.len()],
            hats: vec![0; self.hats.len() / 2],
        }
    }

    /// A mapping in the database's words for a device the database does not
    /// know, from the kernel's gamepad layout (the buttons by position:
    /// `BTN_NORTH` the top one, Y, and `BTN_WEST` the left one, X).
    fn kernel_mapping(&self, name: &str) -> Option<Mapping> {
        let button = |code: u16| self.buttons.get(&code).map(|index| format!("b{index}"));
        let axis = |code: u16| self.axes.get(&code).map(|index| format!("a{index}"));
        let mut fields = Vec::new();
        for (target, source) in [
            ("a", button(BTN_SOUTH)),
            ("b", button(BTN_EAST)),
            ("x", button(BTN_WEST)),
            ("y", button(BTN_NORTH)),
            ("leftshoulder", button(BTN_TL)),
            ("rightshoulder", button(BTN_TR)),
            ("back", button(BTN_SELECT)),
            ("start", button(BTN_START)),
            ("guide", button(BTN_MODE)),
            ("leftstick", button(BTN_THUMBL)),
            ("rightstick", button(BTN_THUMBR)),
            ("leftx", axis(ABS_X)),
            ("lefty", axis(ABS_Y)),
            ("rightx", axis(ABS_RX)),
            ("righty", axis(ABS_RY)),
            ("lefttrigger", axis(ABS_Z).or_else(|| button(BTN_TL2))),
            ("righttrigger", axis(ABS_RZ).or_else(|| button(BTN_TR2))),
        ] {
            if let Some(source) = source {
                fields.push(format!("{target}:{source}"));
            }
        }
        if self.hats.contains_key(&ABS_HAT0X) {
            fields.extend(
                ["dpup:h0.1", "dpright:h0.2", "dpdown:h0.4", "dpleft:h0.8"].map(str::to_owned),
            );
        } else {
            for (target, code) in [
                ("dpup", BTN_DPAD_UP),
                ("dpdown", BTN_DPAD_DOWN),
                ("dpleft", BTN_DPAD_LEFT),
                ("dpright", BTN_DPAD_RIGHT),
            ] {
                if let Some(source) = button(code) {
                    fields.push(format!("{target}:{source}"));
                }
            }
        }
        let line = format!(
            "03000000010000000100000001000000,{},{},platform:Linux,",
            name.replace(',', " "),
            fields.join(",")
        );
        crate::database::parse_line(&line, "Linux").map(|(_, mapping)| mapping)
    }
}

/// An axis's value from its range to -1 to 1.
fn normalise(value: i32, minimum: i32, maximum: i32) -> f32 {
    if maximum <= minimum {
        return 0.0;
    }
    let span = f64::from(maximum) - f64::from(minimum);
    ((2.0 * (f64::from(value) - f64::from(minimum)) / span - 1.0) as f32).clamp(-1.0, 1.0)
}

/// One input event from its bytes: its type, code and value, which end the
/// kernel's `input_event` after its time.
fn parse_event(bytes: &[u8]) -> Option<(u16, u16, i32)> {
    let size = std::mem::size_of::<libc::input_event>();
    if bytes.len() < size {
        return None;
    }
    let at = size - 8;
    Some((
        u16::from_ne_bytes([bytes[at], bytes[at + 1]]),
        u16::from_ne_bytes([bytes[at + 2], bytes[at + 3]]),
        i32::from_ne_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]]),
    ))
}

/// The bytes of an input event with no time, for writing to a device.
fn event_bytes(kind: u16, code: u16, value: i32) -> Vec<u8> {
    let size = std::mem::size_of::<libc::input_event>();
    let mut bytes = vec![0u8; size];
    let at = size - 8;
    bytes[at..at + 2].copy_from_slice(&kind.to_ne_bytes());
    bytes[at + 2..at + 4].copy_from_slice(&code.to_ne_bytes());
    bytes[at + 4..at + 8].copy_from_slice(&value.to_ne_bytes());
    bytes
}

/// A hat's direction bits after one of its axes moved to `value`.
fn hat_after(bits: u8, is_y: bool, value: i32) -> u8 {
    let (negative, positive) = if is_y { (1, 4) } else { (8, 2) };
    let cleared = bits & !(negative | positive);
    cleared
        | match value.signum() {
            -1 => negative,
            1 => positive,
            _ => 0,
        }
}

/// A device's controls and their state, without the device: what its events
/// and its state read in full do to the reading.
struct Controls {
    layout: Layout,
    ranges: HashMap<u16, (i32, i32)>,
    raw: RawState,
    mapping: Mapping,
    last: Reading,
    /// Set by `SYN_DROPPED` until the next `SYN_REPORT`: the events between
    /// are partial and are ignored.
    recovering: bool,
}

/// What one event did.
#[derive(Debug, PartialEq)]
enum Applied {
    Nothing,
    /// A report ended that changed the reading.
    Changed(Reading),
    /// Events were dropped: the device's whole state must be read again.
    ReadAgain,
}

impl Controls {
    fn new(layout: Layout, axes: &HashMap<u16, AxisInfo>, mapping: Mapping) -> Self {
        let ranges = layout
            .axes
            .keys()
            .filter_map(|code| Some((*code, axes.get(code)?)))
            .map(|(code, info)| (code, (info.minimum, info.maximum)))
            .collect();
        Self {
            raw: layout.raw_state(),
            layout,
            ranges,
            mapping,
            last: Reading::default(),
            recovering: false,
        }
    }

    /// Sets the whole state: `keys` the keys held down, as bits, and
    /// `values` each axis's value. The reading, when it changed.
    fn set_state(&mut self, keys: &[bool], values: &HashMap<u16, i32>) -> Option<Reading> {
        for (&code, &index) in &self.layout.buttons {
            self.raw.buttons[index] = keys.get(usize::from(code)).copied().unwrap_or(false);
        }
        self.raw.hats.fill(0);
        for (&code, &(hat, is_y)) in &self.layout.hats {
            if let Some(&value) = values.get(&code) {
                self.raw.hats[hat] = hat_after(self.raw.hats[hat], is_y, value);
            }
        }
        for (&code, &index) in &self.layout.axes {
            if let (Some(&value), Some(&(minimum, maximum))) =
                (values.get(&code), self.ranges.get(&code))
            {
                self.raw.axes[index] = normalise(value, minimum, maximum);
            }
        }
        self.changed()
    }

    /// Takes one event. After `SYN_DROPPED` the events up to the next
    /// `SYN_REPORT` are ignored, and that report asks for the whole state
    /// to be read again, as SDL does
    /// (`research/extracts/sdl-linux-joystick-evdev.md`).
    fn apply(&mut self, (kind, code, value): (u16, u16, i32)) -> Applied {
        if kind == EV_SYN && code == SYN_DROPPED {
            self.recovering = true;
            return Applied::Nothing;
        }
        if self.recovering {
            if kind == EV_SYN && code == SYN_REPORT {
                self.recovering = false;
                return Applied::ReadAgain;
            }
            return Applied::Nothing;
        }
        match kind {
            EV_KEY => {
                if let Some(&index) = self.layout.buttons.get(&code) {
                    self.raw.buttons[index] = value != 0;
                }
            }
            EV_ABS => {
                if let Some(&(hat, is_y)) = self.layout.hats.get(&code) {
                    self.raw.hats[hat] = hat_after(self.raw.hats[hat], is_y, value);
                } else if let (Some(&index), Some(&(minimum, maximum))) =
                    (self.layout.axes.get(&code), self.ranges.get(&code))
                {
                    self.raw.axes[index] = normalise(value, minimum, maximum);
                }
            }
            EV_SYN if code == SYN_REPORT => {
                return self.changed().map_or(Applied::Nothing, Applied::Changed);
            }
            _ => {}
        }
        Applied::Nothing
    }

    fn changed(&mut self) -> Option<Reading> {
        let reading = self.mapping.read(&self.raw);
        (reading != self.last).then(|| {
            self.last = reading;
            reading
        })
    }
}

struct Device {
    id: ControllerId,
    /// The kernel's name of the device, as `Event::Connected` gives it.
    name: String,
    path: PathBuf,
    file: File,
    controls: Controls,
    can_rumble: bool,
    /// Whether the kernel says that it takes `FF_RUMBLE`.
    has_rumble: bool,
    effect: Option<i16>,
    rumble: Option<(Rumble, Instant)>,
    motors: Motors,
    /// The magnitude of a motor's full strength (#192).
    full: u16,
    /// The hidraw node of an Xbox controller on Bluetooth, through which
    /// all four motors are rumbled in place of `FF_RUMBLE` (T150).
    report_node: Option<File>,
    /// When the last rumble report was written to `report_node`.
    reported: Option<Instant>,
    /// The battery, when the kernel or BlueZ reports one, and when it was
    /// last read (#217); none before the first read.
    battery: Option<Battery>,
    battery_read: Option<Instant>,
    /// The address of a controller on Bluetooth, by which BlueZ knows it
    /// (#244).
    bluetooth_address: Option<String>,
}

impl Device {
    /// Opens `path` when it is a gamepad, with its mapping.
    fn open(path: &Path, id: ControllerId, database: &Database) -> Option<(Self, String)> {
        let (file, can_rumble) = match OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(path)
        {
            Ok(file) => (file, true),
            Err(_) => (
                OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
                    .open(path)
                    .ok()?,
                false,
            ),
        };
        let keys = bits(&file, EV_KEY, KEY_MAX);
        if !is_gamepad(&keys) {
            return None;
        }
        let has_rumble = bits(&file, EV_FF, FF_MAX)[usize::from(FF_RUMBLE)];
        let axis_bits = bits(&file, EV_ABS, ABS_MAX);
        let mut axes = HashMap::new();
        for code in (0..ABS_MAX).filter(|code| axis_bits[usize::from(*code)]) {
            let mut info = libc::input_absinfo {
                value: 0,
                minimum: 0,
                maximum: 0,
                fuzz: 0,
                flat: 0,
                resolution: 0,
            };
            // SAFETY: EVIOCGABS's argument is an `input_absinfo`.
            if unsafe { ioctl_into(&file, eviocgabs(code), &mut info) } {
                axes.insert(
                    code,
                    AxisInfo {
                        value: info.value,
                        minimum: info.minimum,
                        maximum: info.maximum,
                        fuzz: info.fuzz,
                        flat: info.flat,
                        resolution: info.resolution,
                    },
                );
            }
        }
        let mut name_bytes = [0u8; 256];
        // SAFETY: EVIOCGNAME writes at most the length it is given.
        let named = unsafe { ioctl_into(&file, eviocgname(name_bytes.len()), &mut name_bytes) };
        let name = if named {
            let end = name_bytes
                .iter()
                .position(|byte| *byte == 0)
                .unwrap_or(name_bytes.len());
            String::from_utf8_lossy(&name_bytes[..end]).into_owned()
        } else {
            "Controller".to_owned()
        };
        let mut device_id = libc::input_id {
            bustype: 0,
            vendor: 0,
            product: 0,
            version: 0,
        };
        // SAFETY: EVIOCGID's argument is an `input_id`.
        unsafe { ioctl_into(&file, eviocgid(), &mut device_id) };
        let layout = Layout::of(&keys, &axes);
        let guid = Guid {
            bus: device_id.bustype,
            vendor: device_id.vendor,
            product: device_id.product,
            version: device_id.version,
        };
        let mapping = match database.find(guid) {
            Some(mapping) => mapping.clone(),
            None => layout.kernel_mapping(&name)?,
        };
        let mut controls = Controls::new(layout, &axes, mapping);
        let full = path.file_name().map_or(u16::MAX, |event| {
            full_strength(&Path::new(INPUT_CLASS).join(event).join("device/device"))
        });
        let report_node = path.file_name().and_then(|event| {
            let node = trigger_motor_node(&Path::new(INPUT_CLASS).join(event).join("device/device"))?;
            let opened = OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
                .open(Path::new(DEVICE_FOLDER).join(node));
            if opened.is_err() {
                tracing::debug!(
                    "the controller's trigger motors cannot be reached; its rumble goes to the body motors"
                );
            }
            opened.ok()
        });
        // The state at this moment, buttons and d-pad included (B24).
        let values = axes
            .iter()
            .map(|(code, info)| (*code, info.value))
            .collect();
        controls.set_state(&keys_down(&file), &values);
        let device = Self {
            id,
            name: name.clone(),
            path: path.to_owned(),
            file,
            controls,
            can_rumble,
            has_rumble,
            effect: None,
            rumble: None,
            motors: Motors::default(),
            full,
            report_node,
            reported: None,
            battery: None,
            battery_read: None,
            bluetooth_address: (u32::from(device_id.bustype) == BLUETOOTH_BUS)
                .then(|| bluetooth_address(path))
                .flatten(),
        };
        Some((device, name))
    }

    /// The motors that a rumble reaches (#230).
    fn reach(&self) -> RumbleReach {
        rumble_reach(
            self.report_node.is_some(),
            self.can_rumble && self.has_rumble,
        )
    }

    /// Reads every waiting event; the reading after each report that
    /// changed it. `Err` when the device is gone.
    fn read(&mut self) -> Result<Vec<Reading>, ()> {
        let size = std::mem::size_of::<libc::input_event>();
        let mut buffer = vec![0u8; size * 64];
        let mut changes = Vec::new();
        loop {
            match self.file.read(&mut buffer) {
                Ok(0) => return Err(()),
                Ok(length) => {
                    for chunk in buffer[..length].chunks_exact(size) {
                        let Some(event) = parse_event(chunk) else {
                            continue;
                        };
                        let reading = match self.controls.apply(event) {
                            Applied::Nothing => None,
                            Applied::Changed(reading) => Some(reading),
                            Applied::ReadAgain => {
                                tracing::debug!(
                                    "controller events were dropped; its state is read again"
                                );
                                self.read_state()
                            }
                        };
                        changes.extend(reading);
                    }
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => return Ok(changes),
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => return Err(()),
            }
        }
    }

    /// Reads the device's whole state again; the reading, when it changed.
    fn read_state(&mut self) -> Option<Reading> {
        let layout = &self.controls.layout;
        let mut values = HashMap::new();
        for &code in layout.axes.keys().chain(layout.hats.keys()) {
            let mut info = libc::input_absinfo {
                value: 0,
                minimum: 0,
                maximum: 0,
                fuzz: 0,
                flat: 0,
                resolution: 0,
            };
            // SAFETY: EVIOCGABS's argument is an `input_absinfo`.
            if unsafe { ioctl_into(&self.file, eviocgabs(code), &mut info) } {
                values.insert(code, info.value);
            }
        }
        let keys = keys_down(&self.file);
        self.controls.set_state(&keys, &values)
    }

    /// Sets the motors that the rumble wants now, when they change; the next
    /// time it must look again.
    fn play(&mut self, now: Instant) -> Option<Instant> {
        let (wanted, next) = match self.rumble {
            Some((rumble, start)) => {
                let elapsed = now - start;
                let period = rumble.on + rumble.off;
                let whole = period * u32::from(rumble.times);
                if elapsed >= whole || period.is_zero() {
                    self.rumble = None;
                    (Motors::default(), None)
                } else {
                    let into =
                        Duration::from_nanos((elapsed.as_nanos() % period.as_nanos()) as u64);
                    let on = rumble_is_on(&rumble, elapsed);
                    let wait = if on { rumble.on - into } else { period - into };
                    (
                        if on { rumble.motors } else { Motors::default() },
                        Some(now + wait),
                    )
                }
            }
            None => (Motors::default(), None),
        };
        if wanted != self.motors || self.refresh_at(wanted).is_some_and(|at| now >= at) {
            self.set_motors(wanted, now);
        }
        self.motors = wanted;
        match (next, self.refresh_at(wanted)) {
            (Some(next), Some(refresh)) => Some(next.min(refresh)),
            (next, refresh) => next.or(refresh),
        }
    }

    /// When the rumble report of `wanted` must be written again: while a
    /// motor is on, a second after the last one.
    fn refresh_at(&self, wanted: Motors) -> Option<Instant> {
        self.reported
            .filter(|_| self.report_node.is_some() && wanted != Motors::default())
            .map(|reported| reported + REPORT_REFRESH)
    }

    /// Sets the motors through the rumble report when the controller has
    /// one, and through `FF_RUMBLE` otherwise or when the report fails.
    fn set_motors(&mut self, motors: Motors, now: Instant) {
        if let Some(node) = &mut self.report_node {
            if node.write_all(&trigger_report(&motors)).is_ok() {
                self.reported = Some(now);
                // An effect left by a report that failed earlier.
                if let Some(id) = self.effect {
                    let _ = self.file.write_all(&event_bytes(EV_FF, id as u16, 0));
                }
                return;
            }
            tracing::debug!("the controller did not take the rumble report");
        }
        if self.can_rumble {
            self.set_body_motors(motors);
        }
    }

    fn set_body_motors(&mut self, motors: Motors) {
        let still = motors == Motors::default();
        if still {
            if let Some(id) = self.effect {
                let _ = self.file.write_all(&event_bytes(EV_FF, id as u16, 0));
            }
            return;
        }
        let mut effect = libc::ff_effect {
            type_: FF_RUMBLE,
            id: self.effect.unwrap_or(-1),
            direction: 0,
            trigger: libc::ff_trigger {
                button: 0,
                interval: 0,
            },
            replay: libc::ff_replay {
                length: u16::MAX,
                delay: 0,
            },
            u: Default::default(),
        };
        // The union's rumble member: strong, then weak magnitude.
        let mut union = [0u8; std::mem::size_of::<libc::ff_rumble_effect>()];
        let (strong, weak) = rumble_magnitudes(&motors, self.full);
        union[..2].copy_from_slice(&strong.to_ne_bytes());
        union[2..4].copy_from_slice(&weak.to_ne_bytes());
        // SAFETY: `u` is the kernel's union, at least as large as an
        // `ff_rumble_effect`, whose bytes are copied to its start.
        unsafe {
            std::ptr::copy_nonoverlapping(
                union.as_ptr(),
                effect.u.as_mut_ptr().cast::<u8>(),
                union.len(),
            );
        }
        // SAFETY: EVIOCSFF's argument is an `ff_effect`; the kernel writes
        // the effect's ID into it.
        if !unsafe { ioctl_into(&self.file, eviocsff(), &mut effect) } {
            tracing::debug!("the controller did not take the rumble");
            return;
        }
        self.effect = Some(effect.id);
        if self
            .file
            .write_all(&event_bytes(EV_FF, effect.id as u16, 1))
            .is_err()
        {
            tracing::debug!("the controller did not rumble");
        }
    }
}

impl Drop for Device {
    /// Stops the motors of the rumble report, which would otherwise run on
    /// for the rest of the report's duration.
    fn drop(&mut self) {
        if let Some(node) = &mut self.report_node {
            let _ = node.write_all(&trigger_report(&Motors::default()));
        }
    }
}

/// `inotify` on `/dev/input`, for devices that appear or become readable.
struct Watch {
    file: File,
}

impl Watch {
    fn new() -> Option<Self> {
        // SAFETY: plain system calls; the descriptor is checked before it is
        // owned, and the path is a NUL-terminated constant.
        unsafe {
            let fd = libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC);
            if fd < 0 {
                return None;
            }
            let file = File::from(OwnedFd::from_raw_fd(fd));
            let watched = libc::inotify_add_watch(
                fd,
                c"/dev/input".as_ptr(),
                libc::IN_CREATE | libc::IN_ATTRIB,
            );
            (watched >= 0).then_some(Self { file })
        }
    }

    /// Whether anything changed, after taking every waiting notice.
    fn drain(&mut self) -> bool {
        let mut buffer = [0u8; 4096];
        let mut any = false;
        while let Ok(length) = self.file.read(&mut buffer) {
            if length == 0 {
                break;
            }
            any = true;
        }
        any
    }
}

/// The thread that reads the controllers.
struct Reader {
    database: Database,
    devices: Vec<Device>,
    /// Paths tried that are not gamepads or could not be opened, until
    /// `inotify` reports a change.
    passed: HashSet<PathBuf>,
    next_id: u64,
    watch: Option<Watch>,
    events: Sender<Event>,
    rumbles: Receiver<(ControllerId, Rumble)>,
    controllers: Arc<Mutex<Vec<Controller>>>,
    bluetooth: BluetoothBatteries,
}

impl Reader {
    fn run(mut self, stop: &AtomicBool) {
        self.scan();
        self.read_batteries(Instant::now());
        let mut deadline: Option<Instant> = None;
        while !stop.load(Ordering::Relaxed) {
            let now = Instant::now();
            let wait = deadline
                .map(|at| at.saturating_duration_since(now))
                .unwrap_or(WAKE)
                .min(WAKE);
            let mut fds: Vec<libc::pollfd> = self
                .watch
                .iter()
                .map(|watch| watch.file.as_raw_fd())
                .chain(self.devices.iter().map(|device| device.file.as_raw_fd()))
                .map(|fd| libc::pollfd {
                    fd,
                    events: libc::POLLIN,
                    revents: 0,
                })
                .collect();
            // SAFETY: a valid array of `pollfd`s of the length given.
            let ready = unsafe {
                libc::poll(
                    fds.as_mut_ptr(),
                    fds.len() as libc::nfds_t,
                    wait.as_millis().min(i32::MAX as u128) as i32,
                )
            };
            if ready > 0 {
                let offset = usize::from(self.watch.is_some());
                if offset == 1
                    && fds[0].revents != 0
                    && self.watch.as_mut().is_some_and(Watch::drain)
                {
                    self.passed.clear();
                    self.scan();
                }
                let woken: Vec<usize> = fds[offset..]
                    .iter()
                    .enumerate()
                    .filter(|(_, fd)| fd.revents != 0)
                    .map(|(index, _)| index)
                    .collect();
                self.read_devices(&woken);
            }
            let now = Instant::now();
            while let Ok((id, rumble)) = self.rumbles.try_recv() {
                if let Some(device) = self.devices.iter_mut().find(|device| device.id == id) {
                    device.rumble = Some((rumble, now));
                }
            }
            deadline = self
                .devices
                .iter_mut()
                .filter_map(|device| device.play(now))
                .min();
            self.read_batteries(now);
        }
        for device in &mut self.devices {
            device.rumble = None;
            device.play(Instant::now());
        }
    }

    /// Reads each battery not read yet, or read 10 s or more ago, and
    /// publishes the list when one changed (#217). The kernel's power supply
    /// comes first; for a controller on Bluetooth without one, BlueZ is
    /// asked, and its answer is taken on a later turn (#244).
    fn read_batteries(&mut self, now: Instant) {
        let mut read = Vec::new();
        for device in &mut self.devices {
            if device
                .battery_read
                .is_some_and(|at| now.saturating_duration_since(at) < BATTERY_EVERY)
            {
                continue;
            }
            device.battery_read = Some(now);
            match (device_battery(&device.path), &device.bluetooth_address) {
                (None, Some(address)) => self.bluetooth.ask(device.id, address),
                (battery, _) => read.push((device.id, battery)),
            }
        }
        read.extend(std::iter::from_fn(|| self.bluetooth.answer()));
        let mut changed = false;
        for (id, battery) in read {
            // A controller can be gone by the time BlueZ answers.
            let Some(device) = self.devices.iter_mut().find(|device| device.id == id) else {
                continue;
            };
            if device.battery.is_none() && battery.is_some() {
                tracing::info!(?battery, "a native controller's battery was read");
            }
            changed |= battery != device.battery;
            device.battery = battery;
        }
        if changed {
            self.publish();
        }
    }

    fn read_devices(&mut self, woken: &[usize]) {
        let mut gone = Vec::new();
        for &index in woken {
            let Some(device) = self.devices.get_mut(index) else {
                continue;
            };
            match device.read() {
                Ok(changes) => {
                    for reading in changes {
                        let _ = self.events.send(Event::Changed(device.id, reading));
                    }
                }
                Err(()) => gone.push(device.id),
            }
        }
        if gone.is_empty() {
            return;
        }
        self.devices.retain(|device| !gone.contains(&device.id));
        for id in gone {
            tracing::info!("a native controller was disconnected");
            let _ = self.events.send(Event::Disconnected(id));
        }
        self.publish();
    }

    /// Opens every gamepad under `/dev/input` not open yet.
    fn scan(&mut self) {
        let Ok(entries) = std::fs::read_dir(INPUT_FOLDER) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("event"))
            })
            .collect();
        paths.sort();
        for path in paths {
            if self.passed.contains(&path) || self.devices.iter().any(|device| device.path == path)
            {
                continue;
            }
            let id = ControllerId(self.next_id);
            match Device::open(&path, id, &self.database) {
                Some((device, name)) => {
                    self.next_id += 1;
                    tracing::info!(%name, "a native controller was connected");
                    let _ = self.events.send(Event::Connected(Controller {
                        id,
                        name,
                        battery: None,
                        reach: device.reach(),
                    }));
                    let _ = self.events.send(Event::Changed(id, device.controls.last));
                    self.devices.push(device);
                }
                None => {
                    self.passed.insert(path);
                }
            }
        }
        self.publish();
    }

    fn publish(&self) {
        *self
            .controllers
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = self
            .devices
            .iter()
            .map(|device| Controller {
                id: device.id,
                name: device.name.clone(),
                battery: device.battery,
                reach: device.reach(),
            })
            .collect();
    }
}

pub(crate) struct Backend {
    events: Receiver<Event>,
    rumbles: Sender<(ControllerId, Rumble)>,
    controllers: Arc<Mutex<Vec<Controller>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Backend {
    pub(crate) fn new() -> Result<Self, NativeError> {
        let (events_in, events) = mpsc::channel();
        let (rumbles, rumbles_out) = mpsc::channel();
        let controllers = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let watch = Watch::new();
        if watch.is_none() {
            tracing::info!(
                "controllers connected later are not seen: /dev/input cannot be watched"
            );
        }
        let reader = Reader {
            database: Database::bundled(),
            devices: Vec::new(),
            passed: HashSet::new(),
            next_id: 0,
            watch,
            events: events_in,
            rumbles: rumbles_out,
            controllers: Arc::clone(&controllers),
            bluetooth: BluetoothBatteries::default(),
        };
        let thread_stop = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("native controllers".to_owned())
            .spawn(move || reader.run(&thread_stop))
            .map_err(|error| NativeError::System(error.to_string()))?;
        Ok(Self {
            events,
            rumbles,
            controllers,
            stop,
            thread: Some(thread),
        })
    }

    pub(crate) fn next_event(&mut self, timeout: Option<Duration>) -> Option<Event> {
        match timeout {
            Some(timeout) => self.events.recv_timeout(timeout).ok(),
            None => self.events.recv().ok(),
        }
    }

    pub(crate) fn controllers(&self) -> Vec<Controller> {
        self.controllers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn rumble(&mut self, id: ControllerId, rumble: Rumble) {
        let _ = self.rumbles.send((id, rumble));
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Buttons;

    const ABS_HAT0Y: u16 = 0x11;

    /// A sysfs folder of one USB interface, made under the system's
    /// temporary folder: its driver's name and its class, subclass and
    /// protocol, each left out when `None`.
    fn interface(name: &str, driver: Option<&str>, class: Option<[&str; 3]>) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("seriousx-sysfs-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("interface");
        std::fs::create_dir_all(&folder).unwrap();
        if let Some(driver) = driver {
            let target = root.join("drivers").join(driver);
            std::fs::create_dir_all(&target).unwrap();
            std::os::unix::fs::symlink(&target, folder.join("driver")).unwrap();
        }
        if let Some([class, subclass, protocol]) = class {
            for (file, value) in [
                ("bInterfaceClass", class),
                ("bInterfaceSubClass", subclass),
                ("bInterfaceProtocol", protocol),
            ] {
                std::fs::write(folder.join(file), format!("{value}\n")).unwrap();
            }
        }
        folder
    }

    fn remove(folder: &Path) {
        let _ = std::fs::remove_dir_all(folder.parent().unwrap());
    }

    #[test]
    fn an_xbox_one_pad_on_xpad_is_never_sent_more_than_it_takes() {
        // xpad sends magnitude / 512; the pad drops anything above 100.
        let folder = interface("xbox-one", Some("xpad"), Some(["ff", "47", "d0"]));
        let full = full_strength(&folder);
        remove(&folder);
        assert_eq!(full, XBOX_ONE_FULL);
        assert_eq!(strength(1.0, full) / 512, 100);
        assert_eq!(strength(0.5, full) / 512, 50);
    }

    #[test]
    fn other_devices_keep_the_whole_range() {
        let cases = [
            ("xbox-360", Some("xpad"), Some(["ff", "5d", "01"])),
            ("other-driver", Some("xone"), Some(["ff", "47", "d0"])),
            ("no-driver", None, Some(["ff", "47", "d0"])),
            ("no-class", Some("xpad"), None),
        ];
        for (name, driver, class) in cases {
            let folder = interface(name, driver, class);
            let full = full_strength(&folder);
            remove(&folder);
            assert_eq!(full, u16::MAX, "{name}");
        }
        assert_eq!(strength(1.0, u16::MAX), u16::MAX);
        assert_eq!(strength(0.5, u16::MAX), u16::MAX / 2);
    }

    #[test]
    fn only_a_device_with_the_gamepad_button_is_a_gamepad() {
        let mut pad = vec![false; usize::from(KEY_MAX) + 1];
        for code in [BTN_SOUTH, BTN_EAST, BTN_MODE] {
            pad[usize::from(code)] = true;
        }
        // A keyboard's "System Control" interface: KEY_POWER, KEY_SLEEP,
        // KEY_WAKEUP.
        let mut system_control = vec![false; usize::from(KEY_MAX) + 1];
        for code in [116usize, 142, 143] {
            system_control[code] = true;
        }

        assert!(is_gamepad(&pad));
        assert!(!is_gamepad(&system_control));
        assert!(!is_gamepad(&[]));
    }

    #[test]
    fn the_request_numbers_are_the_kernels() {
        // From linux/input.h on a 64-bit system.
        assert_eq!(eviocgid(), 0x8008_4502);
        assert_eq!(eviocgkey(96), 0x8060_4518);
        assert_eq!(eviocgname(256), 0x8100_4506);
        assert_eq!(eviocgbit(EV_KEY, 96), 0x8060_4521);
        assert_eq!(eviocgabs(ABS_Z), 0x8018_4542);
        assert_eq!(eviocsff(), 0x4030_4580);
    }

    /// The codes of an `xpad` controller.
    fn xpad() -> Layout {
        let mut keys = vec![false; usize::from(KEY_MAX) + 1];
        for code in [
            BTN_SOUTH, BTN_EAST, BTN_NORTH, BTN_WEST, BTN_TL, BTN_TR, BTN_SELECT, BTN_START,
            BTN_MODE, BTN_THUMBL, BTN_THUMBR,
        ] {
            keys[usize::from(code)] = true;
        }
        Layout::of(&keys, &xpad_axes())
    }

    /// An axis's information with `range` and no fuzz, flat or resolution.
    fn info(minimum: i32, maximum: i32) -> AxisInfo {
        AxisInfo {
            minimum,
            maximum,
            ..AxisInfo::default()
        }
    }

    /// The axes of an `xpad` controller, as its driver sets them up.
    fn xpad_axes() -> HashMap<u16, AxisInfo> {
        let stick = AxisInfo {
            fuzz: 16,
            flat: 128,
            ..info(-32768, 32767)
        };
        HashMap::from([
            (ABS_X, stick),
            (ABS_Y, stick),
            (ABS_RX, stick),
            (ABS_RY, stick),
            (ABS_Z, info(0, 255)),
            (ABS_RZ, info(0, 255)),
            (ABS_HAT0X, info(-1, 1)),
            (ABS_HAT0Y, info(-1, 1)),
        ])
    }

    #[test]
    fn the_numbering_is_sdls() {
        let layout = xpad();

        // xpad's BTN_X is BTN_NORTH (0x133), so the database's "x:b2" for
        // its controllers names it.
        assert_eq!(layout.buttons[&BTN_SOUTH], 0);
        assert_eq!(layout.buttons[&BTN_EAST], 1);
        assert_eq!(layout.buttons[&BTN_NORTH], 2);
        assert_eq!(layout.buttons[&BTN_WEST], 3);
        assert_eq!(layout.buttons[&BTN_MODE], 8);
        assert_eq!(layout.axes[&ABS_Z], 2);
        assert_eq!(layout.axes[&ABS_RZ], 5);
        assert_eq!(layout.hats[&ABS_HAT0X], (0, false));
        assert_eq!(layout.hats[&ABS_HAT0Y], (0, true));
        assert_eq!(layout.hats.len(), 2);
    }

    #[test]
    fn a_device_the_database_lacks_is_read_by_the_kernels_layout() {
        let layout = xpad();
        let mapping = layout.kernel_mapping("Some pad").expect("a mapping");
        let mut raw = layout.raw_state();
        raw.buttons[layout.buttons[&BTN_WEST]] = true;
        raw.buttons[layout.buttons[&BTN_MODE]] = true;
        raw.axes[layout.axes[&ABS_Y]] = -1.0;
        raw.axes[layout.axes[&ABS_RZ]] = 1.0;
        raw.axes[layout.axes[&ABS_Z]] = -1.0;
        raw.hats[0] = hat_after(0, true, -1);

        let reading = mapping.read(&raw);

        assert!(reading.buttons.contains(Buttons::X));
        assert!(reading.buttons.contains(Buttons::GUIDE));
        assert!(reading.buttons.contains(Buttons::DPAD_UP));
        assert_eq!(reading.left_stick, (0.0, 1.0));
        assert_eq!((reading.left_trigger, reading.right_trigger), (0.0, 1.0));
    }

    #[test]
    fn axes_are_normalised_from_their_range() {
        assert_eq!(normalise(0, 0, 255), -1.0);
        assert_eq!(normalise(255, 0, 255), 1.0);
        assert_eq!(normalise(0, -32768, 32767), (1.0f64 / 65535.0) as f32);
        assert_eq!(normalise(5, 5, 5), 0.0);
    }

    #[test]
    fn a_hat_axis_sets_and_clears_its_direction() {
        let up = hat_after(0, true, -1);
        let up_right = hat_after(up, false, 1);

        assert_eq!(up, 1);
        assert_eq!(up_right, 1 | 2);
        assert_eq!(hat_after(up_right, true, 0), 2);
    }

    #[test]
    fn an_event_round_trips_through_its_bytes() {
        let bytes = event_bytes(EV_ABS, ABS_RZ, -7);

        assert_eq!(parse_event(&bytes), Some((EV_ABS, ABS_RZ, -7)));
        assert_eq!(parse_event(&bytes[1..]), None);
    }

    #[test]
    fn key_codes_below_the_joystick_buttons_are_numbered_after_them() {
        const KEY_RECORD: u16 = 167;
        let mut keys = vec![false; usize::from(KEY_MAX) + 1];
        for code in [BTN_SOUTH, BTN_EAST, KEY_RECORD, KEY_MAX] {
            keys[usize::from(code)] = true;
        }

        let layout = Layout::of(&keys, &HashMap::new());

        assert_eq!(layout.buttons[&BTN_SOUTH], 0);
        assert_eq!(layout.buttons[&BTN_EAST], 1);
        assert_eq!(layout.buttons[&KEY_RECORD], 2);
        assert!(!layout.buttons.contains_key(&KEY_MAX));
    }

    #[test]
    fn an_analog_hat_pair_is_numbered_as_axes() {
        let analog = AxisInfo {
            fuzz: 4,
            ..info(-128, 127)
        };
        let axes = HashMap::from([
            (ABS_X, info(-128, 127)),
            (ABS_HAT0X, analog),
            (ABS_HAT0Y, analog),
        ]);

        let layout = Layout::of(&[], &axes);

        assert!(layout.hats.is_empty());
        assert_eq!(layout.axes[&ABS_X], 0);
        assert_eq!(layout.axes[&ABS_HAT0X], 1);
        assert_eq!(layout.axes[&ABS_HAT0Y], 2);
    }

    #[test]
    fn a_hat_is_digital_when_its_range_is_one_or_it_has_no_fuzz() {
        let fuzzy = AxisInfo {
            fuzz: 1,
            ..info(-100, 100)
        };
        assert!(is_digital_hat(Some(&info(-1, 1)), None));
        assert!(is_digital_hat(
            Some(&info(-100, 100)),
            Some(&info(-100, 100))
        ));
        assert!(!is_digital_hat(Some(&fuzzy), Some(&info(-1, 1))));
        assert!(!is_digital_hat(None, None));
    }

    #[test]
    fn the_state_read_in_full_sets_buttons_hats_and_axes() {
        let layout = xpad();
        let mapping = layout.kernel_mapping("Some pad").expect("a mapping");
        let mut controls = Controls::new(layout, &xpad_axes(), mapping);
        let mut keys = vec![false; usize::from(KEY_MAX) + 1];
        keys[usize::from(BTN_SOUTH)] = true;
        let values = HashMap::from([(ABS_HAT0X, 1), (ABS_RZ, 255), (ABS_X, -32768)]);

        let reading = controls.set_state(&keys, &values).expect("a change");

        assert!(reading.buttons.contains(Buttons::A));
        assert!(reading.buttons.contains(Buttons::DPAD_RIGHT));
        assert_eq!(reading.right_trigger, 1.0);
        assert_eq!(reading.left_stick.0, -1.0);
        assert_eq!(controls.set_state(&keys, &values), None);

        let released = controls.set_state(&[], &values).expect("a change");
        assert!(!released.buttons.contains(Buttons::A));
    }

    #[test]
    fn events_after_a_drop_are_ignored_until_the_state_is_read_again() {
        let layout = xpad();
        let mapping = layout.kernel_mapping("Some pad").expect("a mapping");
        let mut controls = Controls::new(layout, &xpad_axes(), mapping);

        assert_eq!(controls.apply((EV_KEY, BTN_SOUTH, 1)), Applied::Nothing);
        assert!(matches!(
            controls.apply((EV_SYN, SYN_REPORT, 0)),
            Applied::Changed(reading) if reading.buttons.contains(Buttons::A)
        ));

        assert_eq!(controls.apply((EV_SYN, SYN_DROPPED, 0)), Applied::Nothing);
        assert_eq!(controls.apply((EV_KEY, BTN_EAST, 1)), Applied::Nothing);
        assert_eq!(controls.apply((EV_SYN, SYN_REPORT, 0)), Applied::ReadAgain);
        // The partial event was not applied.
        assert!(!controls.raw.buttons[controls.layout.buttons[&BTN_EAST]]);

        assert_eq!(controls.apply((EV_KEY, BTN_SOUTH, 0)), Applied::Nothing);
        assert!(matches!(
            controls.apply((EV_SYN, SYN_REPORT, 0)),
            Applied::Changed(reading) if !reading.buttons.contains(Buttons::A)
        ));
    }

    #[test]
    fn the_triggers_are_reached_only_through_the_rumble_report() {
        assert_eq!(rumble_reach(true, true), RumbleReach::BodyAndTriggers);
        assert_eq!(rumble_reach(true, false), RumbleReach::BodyAndTriggers);
        assert_eq!(rumble_reach(false, true), RumbleReach::Body);
        assert_eq!(rumble_reach(false, false), RumbleReach::Nothing);
    }

    #[test]
    fn the_triggers_rumble_is_folded_into_the_weak_motor() {
        let triggers = Motors {
            left_trigger: 1.0,
            right_trigger: 1.0,
            ..Motors::default()
        };
        let body = Motors {
            left: 1.0,
            right: 0.5,
            ..Motors::default()
        };

        let (strong, weak) = rumble_magnitudes(&triggers, u16::MAX);

        assert_eq!(strong, 0);
        assert!(weak > 0);
        assert_eq!(
            rumble_magnitudes(&body, u16::MAX),
            (u16::MAX, strength(0.5, u16::MAX))
        );
        assert_eq!(rumble_magnitudes(&Motors::default(), u16::MAX), (0, 0));
    }

    /// A sysfs folder of one HID device, made under the system's temporary
    /// folder, with its `uevent` and, when `node` is given, a hidraw child.
    fn hid_device(name: &str, uevent: &str, node: Option<&str>) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("seriousx-sysfs-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("hid");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("uevent"), uevent).unwrap();
        if let Some(node) = node {
            std::fs::create_dir_all(folder.join("hidraw").join(node)).unwrap();
        }
        folder
    }

    const SERIES_PAD: &str =
        "DRIVER=microsoft\nHID_ID=0005:0000045E:00000B13\nHID_NAME=Xbox Wireless Controller\n";

    #[test]
    fn an_xbox_pad_on_bluetooth_has_its_hidraw_node_found() {
        let folder = hid_device("trigger-series", SERIES_PAD, Some("hidraw9"));

        assert_eq!(trigger_motor_node(&folder).as_deref(), Some("hidraw9"));
        remove(&folder);
    }

    #[test]
    fn any_other_device_has_no_trigger_motor_node() {
        for (name, uevent, node) in [
            (
                "trigger-usb",
                "DRIVER=microsoft\nHID_ID=0003:0000045E:00000B13\n",
                Some("hidraw1"),
            ),
            (
                "trigger-8bitdo",
                "DRIVER=microsoft\nHID_ID=0005:0000045E:000002E0\n",
                Some("hidraw2"),
            ),
            (
                "trigger-generic",
                "DRIVER=hid-generic\nHID_ID=0005:0000045E:00000B13\n",
                Some("hidraw3"),
            ),
            ("trigger-no-node", SERIES_PAD, None),
        ] {
            let folder = hid_device(name, uevent, node);

            assert_eq!(trigger_motor_node(&folder), None, "{name}");
            remove(&folder);
        }
        assert_eq!(trigger_motor_node(Path::new("/no/such/folder")), None);
    }

    #[test]
    fn the_rumble_report_carries_all_four_motors_from_0_to_100() {
        let full = Motors {
            left: 1.0,
            right: 1.0,
            left_trigger: 1.0,
            right_trigger: 1.0,
        };
        let half = Motors {
            left: 0.5,
            right: 0.25,
            left_trigger: 0.504,
            right_trigger: 2.0,
        };

        assert_eq!(
            trigger_report(&full),
            [0x03, 0x0F, 100, 100, 100, 100, 0xFF, 0, 0]
        );
        assert_eq!(
            trigger_report(&half),
            [0x03, 0x0F, 50, 100, 50, 25, 0xFF, 0, 0]
        );
        assert_eq!(
            trigger_report(&Motors::default()),
            [0x03, 0x0F, 0, 0, 0, 0, 0xFF, 0, 0]
        );
    }

    /// Run by hand with a wireless controller connected:
    /// `cargo test -p seriousx-controllers-native -- --ignored battery`.
    #[test]
    #[ignore = "needs a wireless controller"]
    fn a_connected_wireless_controller_has_a_battery() {
        let backend = Backend::new().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !backend
            .controllers()
            .iter()
            .any(|controller| controller.battery.is_some())
        {
            assert!(Instant::now() < deadline, "no controller has a battery");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
