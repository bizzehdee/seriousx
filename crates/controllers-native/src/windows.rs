//! The Windows backend (T148): Windows.Gaming.Input polled every 1 ms on a
//! thread of its own, with the guide button from XInput's undocumented
//! `XInputGetStateEx` (T145: it reads the guide button on the owner's
//! controller, at about 14 µs a read of a slot in use).

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use windows::{
    Gaming::Input::{
        GameControllerSwitchPosition, Gamepad, GamepadButtons, GamepadVibration, RawGameController,
    },
    System::Power::BatteryStatus,
    Win32::{
        Foundation::ERROR_SUCCESS,
        System::LibraryLoader::{GetProcAddress, LoadLibraryW},
        UI::Input::XboxController::{XINPUT_CAPABILITIES, XINPUT_STATE},
    },
    core::{PCSTR, w},
};

pub(crate) mod press_watch;

use crate::{
    Battery, Buttons, Controller, ControllerId, Database, Event, Guid, Mapping, Motors,
    NativeError, RawState, Reading, Rumble, RumbleReach,
    battery::{BATTERY_EVERY, percent_of},
    rumble_is_on,
};

/// How often the controllers are read.
const POLL: Duration = Duration::from_millis(1);
/// How often the list of controllers is read again, for connections.
const SCAN: Duration = Duration::from_millis(500);
/// How often the XInput slots in use are found again: an empty slot costs
/// far more to read than a slot in use (T145).
const SLOTS: Duration = Duration::from_secs(1);
/// The USB bus, as SDL's GUID names it.
const BUS_USB: u16 = 0x03;
/// XInput's guide bit, which only `XInputGetStateEx` sets.
const XINPUT_GUIDE: u16 = 0x0400;

type GetStateEx = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;
type GetCapabilitiesEx = unsafe extern "system" fn(u32, u32, u32, *mut CapabilitiesEx) -> u32;

/// `XInputGetCapabilitiesEx`'s result, which no Windows header defines
/// (SDL's `SDL_XINPUT_CAPABILITIES_EX`).
#[repr(C)]
#[derive(Default)]
struct CapabilitiesEx {
    capabilities: XINPUT_CAPABILITIES,
    vendor: u16,
    product: u16,
    version: u16,
    unknown1: u16,
    unknown2: u32,
}

/// XInput's undocumented calls, found by ordinal in `xinput1_4.dll`.
#[derive(Clone, Copy)]
struct XInput {
    get_state_ex: GetStateEx,
    get_capabilities_ex: Option<GetCapabilitiesEx>,
}

impl XInput {
    fn load() -> Option<Self> {
        // SAFETY: `xinput1_4.dll` is part of Windows 8 and later, and loaded
        // by its name from the system folder. Ordinal 100 is
        // `XInputGetStateEx`, with `XInputGetState`'s signature, and 108 is
        // `XInputGetCapabilitiesEx`, as SDL declares them
        // (`SDL_xinput.c`, `SDL_xinput.h`). The library stays loaded for the
        // process, so the pointers stay valid.
        unsafe {
            let library = LoadLibraryW(w!("xinput1_4.dll")).ok()?;
            let state = GetProcAddress(library, PCSTR(100 as *const u8))?;
            let capabilities = GetProcAddress(library, PCSTR(108 as *const u8));
            Some(Self {
                get_state_ex: std::mem::transmute::<unsafe extern "system" fn() -> isize, GetStateEx>(
                    state,
                ),
                get_capabilities_ex: capabilities.map(|address| {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, GetCapabilitiesEx>(
                        address,
                    )
                }),
            })
        }
    }

    /// The buttons of `slot`, guide included; `None` when nothing is there.
    fn buttons(self, slot: u32) -> Option<u16> {
        let mut state = XINPUT_STATE::default();
        // SAFETY: a valid pointer to an `XINPUT_STATE`, which the call fills.
        let result = unsafe { (self.get_state_ex)(slot, &mut state) };
        (result == ERROR_SUCCESS.0).then_some(state.Gamepad.wButtons.0)
    }

    /// The vendor and product of the controller in `slot`.
    fn device(self, slot: u32) -> Option<(u16, u16)> {
        let get = self.get_capabilities_ex?;
        let mut capabilities = CapabilitiesEx::default();
        // SAFETY: the reserved first argument must be 1; a valid pointer to
        // the structure that SDL declares for this call.
        let result = unsafe { get(1, slot, 0, &mut capabilities) };
        (result == ERROR_SUCCESS.0).then_some((capabilities.vendor, capabilities.product))
    }
}

/// An XInput slot in use, and its controller's vendor and product.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slot {
    index: u32,
    device: Option<(u16, u16)>,
}

/// The XInput slot to read `pad`'s guide button from, among the Xbox
/// controllers `pads` (each with its vendor and product) and the slots in
/// use: the only slot when one pad and one slot are in use, and otherwise
/// the only slot of the pad's vendor and product when no other pad shares
/// them. `None` when that is not certain.
fn guide_slot(pad: (u16, u16), pads: &[(u16, u16)], slots: &[Slot]) -> Option<u32> {
    if let ([_], [slot]) = (pads, slots) {
        return Some(slot.index);
    }
    let alike = pads.iter().filter(|other| **other == pad).count();
    let matching: Vec<u32> = slots
        .iter()
        .filter(|slot| slot.device == Some(pad))
        .map(|slot| slot.index)
        .collect();
    match (alike, matching.as_slice()) {
        (1, [index]) => Some(*index),
        _ => None,
    }
}

/// The reading of a Windows.Gaming.Input gamepad. Its sticks are
/// up-positive already.
fn gamepad_reading(reading: &windows::Gaming::Input::GamepadReading, guide: bool) -> Reading {
    let mut buttons = Buttons::default();
    for (bit, button) in [
        (GamepadButtons::A, Buttons::A),
        (GamepadButtons::B, Buttons::B),
        (GamepadButtons::X, Buttons::X),
        (GamepadButtons::Y, Buttons::Y),
        (GamepadButtons::LeftShoulder, Buttons::LEFT_SHOULDER),
        (GamepadButtons::RightShoulder, Buttons::RIGHT_SHOULDER),
        (GamepadButtons::View, Buttons::VIEW),
        (GamepadButtons::Menu, Buttons::MENU),
        (GamepadButtons::LeftThumbstick, Buttons::LEFT_STICK),
        (GamepadButtons::RightThumbstick, Buttons::RIGHT_STICK),
        (GamepadButtons::DPadUp, Buttons::DPAD_UP),
        (GamepadButtons::DPadDown, Buttons::DPAD_DOWN),
        (GamepadButtons::DPadLeft, Buttons::DPAD_LEFT),
        (GamepadButtons::DPadRight, Buttons::DPAD_RIGHT),
    ] {
        buttons.set(button, reading.Buttons.0 & bit.0 != 0);
    }
    buttons.set(Buttons::GUIDE, guide);
    Reading {
        buttons,
        left_stick: (
            reading.LeftThumbstickX as f32,
            reading.LeftThumbstickY as f32,
        ),
        right_stick: (
            reading.RightThumbstickX as f32,
            reading.RightThumbstickY as f32,
        ),
        left_trigger: reading.LeftTrigger as f32,
        right_trigger: reading.RightTrigger as f32,
    }
}

/// A switch's position as the database's hat bits: 1 up, 2 right, 4 down,
/// 8 left.
fn hat_bits(position: GameControllerSwitchPosition) -> u8 {
    match position.0 {
        1 => 1,
        2 => 1 | 2,
        3 => 2,
        4 => 2 | 4,
        5 => 4,
        6 => 4 | 8,
        7 => 8,
        8 => 8 | 1,
        _ => 0,
    }
}

/// How a controller is read.
enum Kind {
    Gamepad(Gamepad),
    Mapped(Mapping),
}

struct Pad {
    id: ControllerId,
    raw: RawGameController,
    kind: Kind,
    device: (u16, u16),
    last: Reading,
    /// The rumble playing, and when it started.
    rumble: Option<(Rumble, Instant)>,
    motors: Motors,
    /// The battery, when Windows reports one, and when it was read (#217).
    battery: Option<Battery>,
    battery_read: Instant,
}

/// The battery of `raw` from Windows.Gaming.Input's battery report; none
/// when the report says no battery is present or lacks a capacity (#217).
fn battery_of(raw: &RawGameController) -> Option<Battery> {
    let report = raw.TryGetBatteryReport().ok()?;
    if report.Status().ok()? == BatteryStatus::NotPresent {
        return None;
    }
    let capacity = |reference: windows::core::Result<windows::Foundation::IReference<i32>>| {
        reference.ok().and_then(|value| value.Value().ok())
    };
    percent_of(
        capacity(report.RemainingCapacityInMilliwattHours()),
        capacity(report.FullChargeCapacityInMilliwattHours()),
    )
}

impl Pad {
    fn read(&self, guide: bool) -> Option<Reading> {
        match &self.kind {
            Kind::Gamepad(gamepad) => gamepad
                .GetCurrentReading()
                .ok()
                .map(|reading| gamepad_reading(&reading, guide)),
            Kind::Mapped(mapping) => {
                let count = |value: windows::core::Result<i32>| value.unwrap_or(0).max(0) as usize;
                let mut raw = RawState {
                    buttons: vec![false; count(self.raw.ButtonCount())],
                    axes: vec![0.0; count(self.raw.AxisCount())],
                    hats: Vec::new(),
                };
                let mut switches =
                    vec![GameControllerSwitchPosition::default(); count(self.raw.SwitchCount())];
                let mut axes = vec![0.0f64; raw.axes.len()];
                self.raw
                    .GetCurrentReading(&mut raw.buttons, &mut switches, &mut axes)
                    .ok()?;
                // Windows.Gaming.Input's raw axes run from 0 to 1.
                raw.axes = axes
                    .iter()
                    .map(|value| (*value * 2.0 - 1.0) as f32)
                    .collect();
                raw.hats = switches.into_iter().map(hat_bits).collect();
                Some(mapping.read(&raw))
            }
        }
    }

    /// The motors that a rumble reaches (#230). Windows does not say
    /// whether a gamepad has trigger motors.
    fn reach(&self) -> RumbleReach {
        match self.kind {
            Kind::Gamepad(_) => RumbleReach::BodyAndTriggers,
            Kind::Mapped(_) => RumbleReach::Nothing,
        }
    }

    /// Sets the motors that the rumble wants now, when they change.
    fn play(&mut self, now: Instant) {
        let wanted = match self.rumble {
            Some((rumble, start)) if rumble_is_on(&rumble, now - start) => rumble.motors,
            Some((rumble, start))
                if now - start < (rumble.on + rumble.off) * u32::from(rumble.times) =>
            {
                Motors::default()
            }
            _ => {
                self.rumble = None;
                Motors::default()
            }
        };
        if wanted == self.motors {
            return;
        }
        if let Kind::Gamepad(gamepad) = &self.kind {
            let vibration = GamepadVibration {
                LeftMotor: f64::from(wanted.left.clamp(0.0, 1.0)),
                RightMotor: f64::from(wanted.right.clamp(0.0, 1.0)),
                LeftTrigger: f64::from(wanted.left_trigger.clamp(0.0, 1.0)),
                RightTrigger: f64::from(wanted.right_trigger.clamp(0.0, 1.0)),
            };
            if let Err(error) = gamepad.SetVibration(vibration) {
                tracing::debug!(%error, "the controller did not rumble");
            }
        }
        self.motors = wanted;
    }
}

/// The thread that reads the controllers.
struct Reader {
    database: Database,
    xinput: Option<XInput>,
    pads: Vec<Pad>,
    /// Each controller's `NonRoamableId`, and the ID given to it.
    ids: HashMap<String, ControllerId>,
    next_id: u64,
    slots: Vec<Slot>,
    events: Sender<Event>,
    rumbles: Receiver<(ControllerId, Rumble)>,
    controllers: Arc<Mutex<Vec<Controller>>>,
}

impl Reader {
    fn run(mut self, stop: &AtomicBool) {
        let mut scanned: Option<Instant> = None;
        let mut slotted: Option<Instant> = None;
        while !stop.load(Ordering::Relaxed) {
            let now = Instant::now();
            if scanned.is_none_or(|at| now - at >= SCAN) {
                self.scan();
                scanned = Some(now);
            }
            if slotted.is_none_or(|at| now - at >= SLOTS) {
                self.find_slots();
                slotted = Some(now);
            }
            while let Ok((id, rumble)) = self.rumbles.try_recv() {
                if let Some(pad) = self.pads.iter_mut().find(|pad| pad.id == id) {
                    pad.rumble = Some((rumble, now));
                }
            }
            self.read_all(now);
            std::thread::sleep(POLL);
        }
        for pad in &mut self.pads {
            pad.rumble = None;
            pad.play(Instant::now());
        }
    }

    /// Finds the controllers connected and disconnected since the last scan.
    fn scan(&mut self) {
        let Ok(list) = RawGameController::RawGameControllers() else {
            return;
        };
        let present: Vec<RawGameController> = (0..list.Size().unwrap_or(0))
            .filter_map(|index| list.GetAt(index).ok())
            .collect();
        let keys: Vec<String> = present
            .iter()
            .map(|raw| {
                raw.NonRoamableId()
                    .map(|id| id.to_string())
                    .unwrap_or_default()
            })
            .collect();
        let gone: Vec<ControllerId> = self
            .ids
            .iter()
            .filter(|(key, _)| !keys.contains(key))
            .map(|(_, id)| *id)
            .collect();
        for id in gone {
            self.ids.retain(|_, other| *other != id);
            self.pads.retain(|pad| pad.id != id);
            tracing::info!("a native controller was disconnected");
            let _ = self.events.send(Event::Disconnected(id));
        }
        for (raw, key) in present.into_iter().zip(keys) {
            if self.ids.contains_key(&key) {
                continue;
            }
            let device = (
                raw.HardwareVendorId().unwrap_or(0),
                raw.HardwareProductId().unwrap_or(0),
            );
            let kind = match Gamepad::FromGameController(&raw) {
                Ok(gamepad) => Kind::Gamepad(gamepad),
                Err(_) => {
                    let guid = Guid {
                        bus: BUS_USB,
                        vendor: device.0,
                        product: device.1,
                        version: 0,
                    };
                    match self.database.find_on_any_bus(guid) {
                        Some(mapping) => Kind::Mapped(mapping.clone()),
                        None => {
                            tracing::info!(
                                vendor = device.0,
                                product = device.1,
                                "a controller with no mapping is not offered"
                            );
                            continue;
                        }
                    }
                }
            };
            let id = ControllerId(self.next_id);
            self.next_id += 1;
            let name = raw
                .DisplayName()
                .map(|name| name.to_string())
                .unwrap_or_else(|_| "Controller".to_owned());
            tracing::info!(%name, "a native controller was connected");
            let battery = battery_of(&raw);
            tracing::info!(?battery, "a native controller's battery was read");
            self.ids.insert(key, id);
            let pad = Pad {
                id,
                raw,
                kind,
                device,
                last: Reading::default(),
                rumble: None,
                motors: Motors::default(),
                battery,
                battery_read: Instant::now(),
            };
            let _ = self.events.send(Event::Connected(Controller {
                id,
                name,
                battery: None,
                reach: pad.reach(),
            }));
            self.pads.push(pad);
        }
        let now = Instant::now();
        for pad in &mut self.pads {
            if now.saturating_duration_since(pad.battery_read) >= BATTERY_EVERY {
                pad.battery = battery_of(&pad.raw);
                pad.battery_read = now;
            }
        }
        *self
            .controllers
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = self
            .pads
            .iter()
            .map(|pad| Controller {
                id: pad.id,
                name: pad
                    .raw
                    .DisplayName()
                    .map(|name| name.to_string())
                    .unwrap_or_default(),
                battery: pad.battery,
                reach: pad.reach(),
            })
            .collect();
    }

    fn find_slots(&mut self) {
        let Some(xinput) = self.xinput else {
            return;
        };
        self.slots = (0..4u32)
            .filter(|&slot| xinput.buttons(slot).is_some())
            .map(|index| Slot {
                index,
                device: xinput.device(index),
            })
            .collect();
    }

    fn read_all(&mut self, now: Instant) {
        let guides: HashMap<u32, bool> = match self.xinput {
            Some(xinput) => self
                .slots
                .iter()
                .filter_map(|slot| {
                    xinput
                        .buttons(slot.index)
                        .map(|buttons| (slot.index, buttons & XINPUT_GUIDE != 0))
                })
                .collect(),
            None => HashMap::new(),
        };
        let gamepads: Vec<(u16, u16)> = self
            .pads
            .iter()
            .filter(|pad| matches!(pad.kind, Kind::Gamepad(_)))
            .map(|pad| pad.device)
            .collect();
        let slots = self.slots.clone();
        for pad in &mut self.pads {
            let guide = matches!(pad.kind, Kind::Gamepad(_))
                .then(|| guide_slot(pad.device, &gamepads, &slots))
                .flatten()
                .and_then(|slot| guides.get(&slot).copied())
                .unwrap_or(false);
            if let Some(reading) = pad.read(guide)
                && reading != pad.last
            {
                pad.last = reading;
                let _ = self.events.send(Event::Changed(pad.id, reading));
            }
            pad.play(now);
        }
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
        let xinput = XInput::load();
        if xinput.is_none() {
            tracing::info!("XInput's guide button is not available");
        }
        let reader = Reader {
            database: Database::bundled(),
            xinput,
            pads: Vec::new(),
            ids: HashMap::new(),
            next_id: 0,
            slots: Vec::new(),
            events: events_in,
            rumbles: rumbles_out,
            controllers: Arc::clone(&controllers),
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

    const PDP: (u16, u16) = (0x0e6f, 0x02ed);
    const MICROSOFT: (u16, u16) = (0x045e, 0x0b12);

    fn slot(index: u32, device: (u16, u16)) -> Slot {
        Slot {
            index,
            device: Some(device),
        }
    }

    #[test]
    fn one_pad_and_one_slot_go_together() {
        assert_eq!(
            guide_slot(
                PDP,
                &[PDP],
                &[Slot {
                    index: 2,
                    device: None
                }]
            ),
            Some(2)
        );
    }

    #[test]
    fn with_several_the_slot_of_the_same_device_is_taken() {
        let slots = [slot(0, MICROSOFT), slot(1, PDP)];

        assert_eq!(guide_slot(PDP, &[PDP, MICROSOFT], &slots), Some(1));
        assert_eq!(guide_slot(MICROSOFT, &[PDP, MICROSOFT], &slots), Some(0));
    }

    #[test]
    fn two_pads_of_one_kind_give_no_guide_button() {
        let slots = [slot(0, PDP), slot(1, PDP)];

        assert_eq!(guide_slot(PDP, &[PDP, PDP], &slots), None);
        assert_eq!(guide_slot(PDP, &[PDP, MICROSOFT], &[]), None);
    }

    #[test]
    fn a_switch_gives_its_hat_bits() {
        let position = GameControllerSwitchPosition;
        assert_eq!(hat_bits(position(0)), 0);
        assert_eq!(hat_bits(position(1)), 1);
        assert_eq!(hat_bits(position(4)), 2 | 4);
        assert_eq!(hat_bits(position(8)), 8 | 1);
    }

    #[test]
    fn a_gamepad_reading_keeps_its_axes_and_adds_the_guide_button() {
        let reading = windows::Gaming::Input::GamepadReading {
            Buttons: GamepadButtons(GamepadButtons::A.0 | GamepadButtons::DPadLeft.0),
            LeftThumbstickX: 0.5,
            LeftThumbstickY: 1.0,
            RightThumbstickX: -1.0,
            RightThumbstickY: 0.0,
            LeftTrigger: 0.25,
            RightTrigger: 1.0,
            ..Default::default()
        };

        let converted = gamepad_reading(&reading, true);

        assert!(converted.buttons.contains(Buttons::A));
        assert!(converted.buttons.contains(Buttons::DPAD_LEFT));
        assert!(converted.buttons.contains(Buttons::GUIDE));
        assert!(!converted.buttons.contains(Buttons::B));
        assert_eq!(converted.left_stick, (0.5, 1.0));
        assert_eq!(converted.right_stick, (-1.0, 0.0));
        assert_eq!(
            (converted.left_trigger, converted.right_trigger),
            (0.25, 1.0)
        );
    }
}
