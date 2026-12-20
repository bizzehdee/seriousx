//! The virtual pad (#202): the window's keys, mouse buttons and mouse
//! movement as a gamepad. `PadMap` says which input drives which part of
//! the pad; `VirtualPad` turns the inputs into gamepad states.

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    time::{Duration, Instant},
};

use crate::{ALL_BUTTONS, Button, GamepadState};

/// How far back the mouse's movement counts towards its stick's tilt.
pub const MOUSE_WINDOW: Duration = Duration::from_millis(16);
/// How often the tilt is worked out again while the mouse's stick is
/// tilted, so that it falls back once the mouse stops.
pub const MOUSE_TICK: Duration = Duration::from_millis(4);
/// The mouse's speed, in raw counts per millisecond, that tilts its stick
/// fully at sensitivity 1. A first value, to be tuned by the owner (#202).
const FULL_TILT_COUNTS_PER_MS: f64 = 8.0;

/// One of the two sticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stick {
    Left,
    Right,
}

impl Stick {
    /// The stick's name in the configuration file.
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "left_stick",
            Self::Right => "right_stick",
        }
    }

    /// The stick named `name` in the configuration file.
    pub fn named(name: &str) -> Option<Self> {
        [Self::Left, Self::Right]
            .into_iter()
            .find(|stick| stick.name() == name)
    }
}

/// A direction a stick is pushed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

const DIRECTIONS: [Direction; 4] = [
    Direction::Up,
    Direction::Down,
    Direction::Left,
    Direction::Right,
];

impl Direction {
    fn name(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// A part of the pad that an input drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PadTarget {
    Button(Button),
    LeftTrigger,
    RightTrigger,
    Stick(Stick, Direction),
}

/// Every target, in the order the configuration file and the settings
/// list them.
pub const ALL_TARGETS: [PadTarget; 25] = {
    let mut targets = [PadTarget::LeftTrigger; 25];
    let mut i = 0;
    while i < ALL_BUTTONS.len() {
        targets[i] = PadTarget::Button(ALL_BUTTONS[i]);
        i += 1;
    }
    targets[15] = PadTarget::LeftTrigger;
    targets[16] = PadTarget::RightTrigger;
    let mut d = 0;
    while d < DIRECTIONS.len() {
        targets[17 + d] = PadTarget::Stick(Stick::Left, DIRECTIONS[d]);
        targets[21 + d] = PadTarget::Stick(Stick::Right, DIRECTIONS[d]);
        d += 1;
    }
    targets
};

impl PadTarget {
    /// The target's name in the configuration file.
    pub fn name(self) -> String {
        match self {
            Self::Button(button) => button.name().to_owned(),
            Self::LeftTrigger => "left_trigger".to_owned(),
            Self::RightTrigger => "right_trigger".to_owned(),
            Self::Stick(stick, direction) => format!("{}_{}", stick.name(), direction.name()),
        }
    }

    /// The target named `name` in the configuration file.
    pub fn named(name: &str) -> Option<Self> {
        ALL_TARGETS.into_iter().find(|target| target.name() == name)
    }
}

/// A mouse button that can drive the pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

/// Every mouse button, in the order the settings list them.
pub const ALL_MOUSE_BUTTONS: [MouseButton; 5] = [
    MouseButton::Left,
    MouseButton::Right,
    MouseButton::Middle,
    MouseButton::Back,
    MouseButton::Forward,
];

impl MouseButton {
    /// The button's name in the configuration file.
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "MouseLeft",
            Self::Right => "MouseRight",
            Self::Middle => "MouseMiddle",
            Self::Back => "MouseBack",
            Self::Forward => "MouseForward",
        }
    }

    /// The button named `name` in the configuration file.
    pub fn named(name: &str) -> Option<Self> {
        ALL_MOUSE_BUTTONS
            .into_iter()
            .find(|button| button.name() == name)
    }
}

/// A key or mouse button. A key is named by its W3C `code` name, as the
/// `[keys]` table names keys; which names are keys is the window's to say.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PadInput {
    Key(String),
    Mouse(MouseButton),
}

impl PadInput {
    pub fn key(name: &str) -> Self {
        Self::Key(name.to_owned())
    }

    /// The input's name in the configuration file.
    pub fn name(&self) -> &str {
        match self {
            Self::Key(name) => name,
            Self::Mouse(button) => button.name(),
        }
    }
}

/// What the window sends the session for the virtual pad.
#[derive(Debug, Clone, PartialEq)]
pub enum PadEvent {
    Input(PadInput, bool),
    /// Raw mouse movement, right and down positive.
    Motion(f64, f64),
    /// Every input is let go, as when the pointer is let go.
    ReleaseAll,
}

/// What the window sends the session: keyboard and mouse frames, or the
/// virtual pad's inputs, as the input device setting chooses.
#[derive(Debug, Clone, PartialEq)]
pub enum WindowInput {
    KeyboardMouse(crate::KeyboardMouseInput),
    Pad(PadEvent),
}

/// Which input drives which target, the stick the mouse moves, and how
/// fast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadMap {
    targets: BTreeMap<PadInput, PadTarget>,
    mouse: Stick,
    /// The sensitivity in tenths, so that it steps by 0.1.
    sensitivity_tenths: u8,
}

impl PadMap {
    pub const MIN_SENSITIVITY: f32 = 0.1;
    pub const MAX_SENSITIVITY: f32 = 10.0;
    pub const DEFAULT_SENSITIVITY: f32 = 1.0;
    const DEFAULT_TENTHS: u8 = 10;

    /// The target `input` drives.
    pub fn target_of(&self, input: &PadInput) -> Option<PadTarget> {
        self.targets.get(input).copied()
    }

    /// The inputs that drive `target`, in name order.
    pub fn inputs_of(&self, target: PadTarget) -> Vec<PadInput> {
        self.targets
            .iter()
            .filter(|(_, to)| **to == target)
            .map(|(input, _)| input.clone())
            .collect()
    }

    /// Makes `input` drive `target`, and no other target.
    pub fn set(&mut self, input: PadInput, target: PadTarget) {
        self.targets.insert(input, target);
    }

    /// Makes `target` driven by `inputs` alone, taking them off any other
    /// target.
    pub fn set_inputs(&mut self, target: PadTarget, inputs: Vec<PadInput>) {
        self.targets.retain(|_, to| *to != target);
        for input in inputs {
            self.targets.insert(input, target);
        }
    }

    /// Puts every input back on its target of the default layout, keeping
    /// the mouse's stick and sensitivity.
    pub fn reset_layout(&mut self) {
        self.targets = Self::default().targets;
    }

    pub fn mouse(&self) -> Stick {
        self.mouse
    }

    pub fn set_mouse(&mut self, stick: Stick) {
        self.mouse = stick;
    }

    pub fn sensitivity(&self) -> f32 {
        f32::from(self.sensitivity_tenths) / 10.0
    }

    /// Sets the sensitivity, kept within its limits, to the nearest 0.1.
    pub fn set_sensitivity(&mut self, sensitivity: f32) {
        let tenths =
            (sensitivity.clamp(Self::MIN_SENSITIVITY, Self::MAX_SENSITIVITY) * 10.0).round();
        // Within 1 to 100 once clamped.
        self.sensitivity_tenths = tenths as u8;
    }

    /// The targets whose inputs differ from the default layout's, with
    /// their inputs, in the order of `ALL_TARGETS`.
    pub fn changes(&self) -> Vec<(PadTarget, Vec<PadInput>)> {
        let default = Self::default();
        ALL_TARGETS
            .into_iter()
            .filter(|&target| self.inputs_of(target) != default.inputs_of(target))
            .map(|target| (target, self.inputs_of(target)))
            .collect()
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl Default for PadMap {
    /// The owner's layout of 2026-12-14 (#202).
    fn default() -> Self {
        use Direction::{Down, Left, Right, Up};
        let keys = [
            ("KeyW", PadTarget::Stick(Stick::Left, Up)),
            ("KeyA", PadTarget::Stick(Stick::Left, Left)),
            ("KeyS", PadTarget::Stick(Stick::Left, Down)),
            ("KeyD", PadTarget::Stick(Stick::Left, Right)),
            ("Space", PadTarget::Button(Button::A)),
            ("KeyC", PadTarget::Button(Button::B)),
            ("KeyR", PadTarget::Button(Button::X)),
            ("KeyF", PadTarget::Button(Button::Y)),
            ("KeyQ", PadTarget::Button(Button::LeftShoulder)),
            ("KeyE", PadTarget::Button(Button::RightShoulder)),
            ("ShiftLeft", PadTarget::Button(Button::LeftThumb)),
            ("KeyV", PadTarget::Button(Button::RightThumb)),
            ("ArrowUp", PadTarget::Button(Button::DPadUp)),
            ("ArrowDown", PadTarget::Button(Button::DPadDown)),
            ("ArrowLeft", PadTarget::Button(Button::DPadLeft)),
            ("ArrowRight", PadTarget::Button(Button::DPadRight)),
            ("Tab", PadTarget::Button(Button::View)),
            ("Escape", PadTarget::Button(Button::Menu)),
        ];
        let mut targets: BTreeMap<_, _> = keys
            .into_iter()
            .map(|(name, target)| (PadInput::key(name), target))
            .collect();
        targets.insert(PadInput::Mouse(MouseButton::Left), PadTarget::RightTrigger);
        targets.insert(PadInput::Mouse(MouseButton::Right), PadTarget::LeftTrigger);
        Self {
            targets,
            mouse: Stick::Right,
            sensitivity_tenths: Self::DEFAULT_TENTHS,
        }
    }
}

/// The pad's state, worked out from the held inputs and the mouse's recent
/// movement.
pub struct VirtualPad {
    map: PadMap,
    held: BTreeSet<PadTarget>,
    /// The inputs held, so that one let go releases its target only when
    /// no other input holds it.
    held_inputs: BTreeMap<PadInput, PadTarget>,
    moves: VecDeque<(Instant, f64, f64)>,
    last_tick: Option<Instant>,
    state: GamepadState,
}

impl VirtualPad {
    pub fn new(map: PadMap) -> Self {
        Self {
            map,
            held: BTreeSet::new(),
            held_inputs: BTreeMap::new(),
            moves: VecDeque::new(),
            last_tick: None,
            state: GamepadState::default(),
        }
    }

    /// The pad's state now.
    pub fn state(&self) -> GamepadState {
        self.state
    }

    /// Follows `map` from now on, as a game's profile asks (#214). What
    /// was held under the old mapping is let go: the rest state when it
    /// changed.
    pub fn set_map(&mut self, map: PadMap) -> Option<GamepadState> {
        self.map = map;
        self.release_all()
    }

    /// Takes `event` at `now`; the new state when it changed.
    pub fn event(&mut self, event: PadEvent, now: Instant) -> Option<GamepadState> {
        match event {
            PadEvent::Input(input, pressed) => self.input(input, pressed, now),
            PadEvent::Motion(dx, dy) => self.motion(dx, dy, now),
            PadEvent::ReleaseAll => self.release_all(),
        }
    }

    /// Takes `input` pressed or released at `now`; the new state when it
    /// changed.
    pub fn input(&mut self, input: PadInput, pressed: bool, now: Instant) -> Option<GamepadState> {
        let target = self.map.target_of(&input)?;
        if pressed {
            self.held_inputs.insert(input, target);
        } else {
            self.held_inputs.remove(&input);
        }
        self.held = self.held_inputs.values().copied().collect();
        self.update(now)
    }

    /// Takes raw mouse movement at `now`, right and down positive; the new
    /// state when it changed.
    pub fn motion(&mut self, dx: f64, dy: f64, now: Instant) -> Option<GamepadState> {
        self.moves.push_back((now, dx, dy));
        self.last_tick = Some(now);
        self.update(now)
    }

    /// Works the mouse's tilt out again at `now`; the new state when it
    /// changed.
    pub fn tick(&mut self, now: Instant) -> Option<GamepadState> {
        self.last_tick = Some(now);
        self.update(now)
    }

    /// When `tick` is next due: only while the mouse moved within
    /// `MOUSE_WINDOW`, so a still pad needs no ticks.
    pub fn next_deadline(&self) -> Option<Instant> {
        if self.moves.is_empty() {
            return None;
        }
        self.last_tick.map(|tick| tick + MOUSE_TICK)
    }

    /// Lets every input go and forgets the mouse's movement; the rest
    /// state when it changed.
    pub fn release_all(&mut self) -> Option<GamepadState> {
        self.held_inputs.clear();
        self.held.clear();
        self.moves.clear();
        self.last_tick = None;
        self.replace(GamepadState::default())
    }

    fn update(&mut self, now: Instant) -> Option<GamepadState> {
        while self
            .moves
            .front()
            .is_some_and(|(at, ..)| now.saturating_duration_since(*at) >= MOUSE_WINDOW)
        {
            self.moves.pop_front();
        }
        let mut state = GamepadState::default();
        for target in &self.held {
            match target {
                PadTarget::Button(button) => state.press(*button, true),
                PadTarget::LeftTrigger => state.left_trigger = 1.0,
                PadTarget::RightTrigger => state.right_trigger = 1.0,
                PadTarget::Stick(..) => {}
            }
        }
        let mouse = self.mouse_tilt();
        for stick in [Stick::Left, Stick::Right] {
            let keys = self.key_tilt(stick);
            let (x, y) = if stick == self.map.mouse {
                (keys.0 + mouse.0, keys.1 + mouse.1)
            } else {
                keys
            };
            let tilt = onto_circle(x, y);
            match stick {
                Stick::Left => state.left_stick = tilt,
                Stick::Right => state.right_stick = tilt,
            }
        }
        self.replace(state)
    }

    fn replace(&mut self, state: GamepadState) -> Option<GamepadState> {
        (state != self.state).then(|| {
            self.state = state;
            state
        })
    }

    /// The keys' tilt of `stick`: full in each held direction, opposite
    /// directions cancelling, diagonals onto the circle.
    fn key_tilt(&self, stick: Stick) -> (f32, f32) {
        let held = |direction| self.held.contains(&PadTarget::Stick(stick, direction));
        let axis = |plus, minus| f32::from(u8::from(held(plus))) - f32::from(u8::from(held(minus)));
        let (x, y) = (
            axis(Direction::Right, Direction::Left),
            axis(Direction::Up, Direction::Down),
        );
        onto_circle(x, y)
    }

    /// The mouse's tilt: its movement over `MOUSE_WINDOW`, as a speed,
    /// times the sensitivity over the full-tilt speed. Down on the screen
    /// is down on the stick.
    fn mouse_tilt(&self) -> (f32, f32) {
        let (dx, dy) = self
            .moves
            .iter()
            .fold((0.0, 0.0), |(x, y), (_, dx, dy)| (x + dx, y + dy));
        let window_ms = MOUSE_WINDOW.as_secs_f64() * 1000.0;
        let scale = f64::from(self.map.sensitivity()) / (window_ms * FULL_TILT_COUNTS_PER_MS);
        ((dx * scale) as f32, (-dy * scale) as f32)
    }
}

/// `(x, y)` scaled back onto the unit circle when it lies outside.
fn onto_circle(x: f32, y: f32) -> (f32, f32) {
    let length = x.hypot(y);
    if length > 1.0 {
        (x / length, y / length)
    } else {
        (x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str) -> PadInput {
        PadInput::key(name)
    }

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4
    }

    #[test]
    fn the_default_layout_is_the_owners() {
        let map = PadMap::default();

        assert_eq!(
            map.target_of(&key("Space")),
            Some(PadTarget::Button(Button::A))
        );
        assert_eq!(
            map.target_of(&key("Escape")),
            Some(PadTarget::Button(Button::Menu))
        );
        assert_eq!(
            map.target_of(&key("KeyW")),
            Some(PadTarget::Stick(Stick::Left, Direction::Up))
        );
        assert_eq!(
            map.target_of(&PadInput::Mouse(MouseButton::Left)),
            Some(PadTarget::RightTrigger)
        );
        assert_eq!(map.inputs_of(PadTarget::Button(Button::Nexus)), []);
        assert_eq!(map.target_of(&key("ControlLeft")), None);
        assert_eq!(map.mouse(), Stick::Right);
        assert_eq!(map.sensitivity(), 1.0);
        assert_eq!(map.changes(), []);
    }

    #[test]
    fn a_new_mapping_lets_go_of_what_the_old_one_held() {
        let now = Instant::now();
        let mut pad = VirtualPad::new(PadMap::default());
        pad.input(key("Space"), true, now);
        let mut swapped = PadMap::default();
        swapped.set(key("Space"), PadTarget::Button(Button::B));

        let released = pad.set_map(swapped);

        assert_eq!(released, Some(GamepadState::default()));
        let state = pad.input(key("Space"), true, now).unwrap();
        assert!(state.is_pressed(Button::B) && !state.is_pressed(Button::A));
    }

    #[test]
    fn every_target_has_its_own_name() {
        for target in ALL_TARGETS {
            assert_eq!(PadTarget::named(&target.name()), Some(target));
        }
        assert_eq!(
            PadTarget::named("left_stick_up"),
            Some(PadTarget::Stick(Stick::Left, Direction::Up))
        );
        assert_eq!(
            PadTarget::named("right_trigger"),
            Some(PadTarget::RightTrigger)
        );
        assert_eq!(PadTarget::named("trigger"), None);
        for button in ALL_MOUSE_BUTTONS {
            assert_eq!(MouseButton::named(button.name()), Some(button));
        }
        assert_eq!(MouseButton::named("mouseleft"), None);
    }

    #[test]
    fn keys_press_buttons_triggers_and_sticks_until_released() {
        let now = Instant::now();
        let mut pad = VirtualPad::new(PadMap::default());

        let state = pad.input(key("Space"), true, now).unwrap();
        assert!(state.is_pressed(Button::A));
        let state = pad
            .input(PadInput::Mouse(MouseButton::Right), true, now)
            .unwrap();
        assert_eq!(state.left_trigger, 1.0);
        let state = pad.input(key("KeyD"), true, now).unwrap();
        assert_eq!(state.left_stick, (1.0, 0.0));

        assert_eq!(pad.input(key("Space"), true, now), None);
        let state = pad.input(key("Space"), false, now).unwrap();
        assert!(!state.is_pressed(Button::A));
        assert_eq!(pad.input(key("KeyZ"), true, now), None);
    }

    #[test]
    fn opposite_keys_cancel_and_diagonals_sit_on_the_circle() {
        let now = Instant::now();
        let mut pad = VirtualPad::new(PadMap::default());

        pad.input(key("KeyA"), true, now);
        let state = pad.input(key("KeyD"), true, now).unwrap();
        assert_eq!(state.left_stick, (0.0, 0.0));

        pad.input(key("KeyA"), false, now);
        let state = pad.input(key("KeyW"), true, now).unwrap();
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert!(
            close(state.left_stick, (half, half)),
            "{:?}",
            state.left_stick
        );
    }

    #[test]
    fn two_keys_on_one_target_hold_it_until_both_are_released() {
        let now = Instant::now();
        let mut map = PadMap::default();
        map.set(key("Enter"), PadTarget::Button(Button::A));
        let mut pad = VirtualPad::new(map);

        pad.input(key("Space"), true, now);
        pad.input(key("Enter"), true, now);
        assert_eq!(pad.input(key("Space"), false, now), None);
        let state = pad.input(key("Enter"), false, now).unwrap();
        assert!(!state.is_pressed(Button::A));
    }

    #[test]
    fn the_mouse_tilts_its_stick_by_its_speed_and_falls_back_when_it_stops() {
        let start = Instant::now();
        let mut pad = VirtualPad::new(PadMap::default());

        // 32 counts right in 16 ms is 2 counts per ms: a quarter of full
        // tilt at sensitivity 1.
        let state = pad.motion(32.0, 0.0, start).unwrap();
        assert!(
            close(state.right_stick, (0.25, 0.0)),
            "{:?}",
            state.right_stick
        );
        let state = pad
            .motion(0.0, 64.0, start + Duration::from_millis(4))
            .unwrap();
        assert!(
            close(state.right_stick, (0.25, -0.5)),
            "{:?}",
            state.right_stick
        );
        assert_eq!(pad.next_deadline(), Some(start + Duration::from_millis(8)));

        let state = pad.tick(start + Duration::from_millis(16)).unwrap();
        assert!(
            close(state.right_stick, (0.0, -0.5)),
            "{:?}",
            state.right_stick
        );
        let state = pad.tick(start + Duration::from_millis(20)).unwrap();
        assert_eq!(state.right_stick, (0.0, 0.0));
        assert_eq!(pad.next_deadline(), None);
    }

    #[test]
    fn the_sensitivity_scales_the_tilt_and_stays_within_its_limits() {
        let now = Instant::now();
        let mut map = PadMap::default();
        map.set_sensitivity(2.0);
        map.set_mouse(Stick::Left);
        let mut pad = VirtualPad::new(map.clone());

        let state = pad.motion(-32.0, 0.0, now).unwrap();
        assert!(
            close(state.left_stick, (-0.5, 0.0)),
            "{:?}",
            state.left_stick
        );
        assert_eq!(state.right_stick, (0.0, 0.0));

        map.set_sensitivity(1.25);
        assert_eq!(map.sensitivity(), 1.3);
        map.set_sensitivity(100.0);
        assert_eq!(map.sensitivity(), PadMap::MAX_SENSITIVITY);
        map.set_sensitivity(0.0);
        assert_eq!(map.sensitivity(), PadMap::MIN_SENSITIVITY);
    }

    #[test]
    fn keys_and_the_mouse_on_one_stick_add_within_the_circle() {
        let now = Instant::now();
        let mut map = PadMap::default();
        map.set_mouse(Stick::Left);
        let mut pad = VirtualPad::new(map);

        pad.input(key("KeyD"), true, now);
        // 128 counts up in 16 ms is full tilt up; with D's full tilt right,
        // the sum is scaled back onto the circle.
        let state = pad.motion(0.0, -128.0, now).unwrap();
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert!(
            close(state.left_stick, (half, half)),
            "{:?}",
            state.left_stick
        );
    }

    #[test]
    fn letting_everything_go_gives_the_rest_state() {
        let now = Instant::now();
        let mut pad = VirtualPad::new(PadMap::default());
        pad.input(key("Space"), true, now);
        pad.motion(10.0, 10.0, now);

        assert_eq!(pad.release_all(), Some(GamepadState::default()));
        assert_eq!(pad.next_deadline(), None);
        assert_eq!(pad.release_all(), None);
        assert_eq!(pad.input(key("Space"), false, now), None);
    }

    #[test]
    fn an_input_drives_one_target_and_the_changes_name_both() {
        let mut map = PadMap::default();

        map.set(key("KeyR"), PadTarget::Button(Button::A));

        assert_eq!(
            map.target_of(&key("KeyR")),
            Some(PadTarget::Button(Button::A))
        );
        assert_eq!(
            map.inputs_of(PadTarget::Button(Button::A)),
            [key("KeyR"), key("Space")]
        );
        assert_eq!(
            map.changes(),
            [
                (
                    PadTarget::Button(Button::A),
                    vec![key("KeyR"), key("Space")]
                ),
                (PadTarget::Button(Button::X), vec![]),
            ]
        );

        map.set_inputs(PadTarget::Button(Button::A), vec![]);
        assert_eq!(map.target_of(&key("Space")), None);
        assert!(!map.is_default());

        map.set_sensitivity(3.0);
        map.reset_layout();
        assert_eq!(map.changes(), []);
        assert_eq!(map.sensitivity(), 3.0);
    }
}
