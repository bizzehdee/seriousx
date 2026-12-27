//! The controllers, as the activity reports them. Java sends the plain key
//! codes and axes; what they mean is `seriousx-controllers-native`'s.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Mutex, MutexGuard, PoisonError,
        mpsc::{self, Receiver, Sender},
    },
};

/// How many axes a report has, in this order: X, Y, Z, RZ, the hat's X and
/// Y, the left trigger and the right.
pub const AXES: usize = 8;

/// A connected controller.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Device {
    pub name: String,
    /// Whether Android can make it rumble.
    pub rumbles: bool,
    /// Its battery, in percent.
    pub battery: Option<u8>,
    /// The key codes that are held.
    pub keys: BTreeSet<i32>,
    pub axes: [f32; AXES],
}

/// What happened to the controller of an ID.
#[derive(Debug, Clone, PartialEq)]
pub enum DeviceEvent {
    /// It connected, or its battery changed.
    Known(i32, Device),
    Changed(i32, Device),
    Gone(i32),
}

struct Hub {
    devices: BTreeMap<i32, Device>,
    followers: Vec<Sender<DeviceEvent>>,
}

static HUB: Mutex<Hub> = Mutex::new(Hub {
    devices: BTreeMap::new(),
    followers: Vec::new(),
});

fn hub() -> MutexGuard<'static, Hub> {
    HUB.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Hub {
    fn tell(&mut self, event: DeviceEvent) {
        self.followers
            .retain(|follower| follower.send(event.clone()).is_ok());
    }
}

/// The controllers now, and what happens to them from now on.
pub fn follow() -> (BTreeMap<i32, Device>, Receiver<DeviceEvent>) {
    let (sender, receiver) = mpsc::channel();
    let mut hub = hub();
    hub.followers.push(sender);
    (hub.devices.clone(), receiver)
}

pub(crate) fn known(id: i32, name: String, rumbles: bool, battery: Option<u8>) {
    let mut hub = hub();
    let device = hub.devices.entry(id).or_default();
    if device.name == name && device.battery == battery && device.rumbles == rumbles {
        return;
    }
    device.name = name;
    device.rumbles = rumbles;
    device.battery = battery;
    let device = device.clone();
    hub.tell(DeviceEvent::Known(id, device));
}

pub(crate) fn gone(id: i32) {
    let mut hub = hub();
    if hub.devices.remove(&id).is_some() {
        hub.tell(DeviceEvent::Gone(id));
    }
}

/// Changes what the controller `id` holds.
pub(crate) fn change(id: i32, change: impl FnOnce(&mut Device) -> bool) {
    let mut hub = hub();
    let Some(device) = hub.devices.get_mut(&id) else {
        return;
    };
    if change(device) {
        let device = device.clone();
        hub.tell(DeviceEvent::Changed(id, device));
    }
}

/// Nothing is held any more, as the app left the screen.
pub(crate) fn let_go() {
    let ids: Vec<i32> = hub().devices.keys().copied().collect();
    for id in ids {
        change(id, |device| {
            let held = !device.keys.is_empty() || device.axes != [0.0; AXES];
            device.keys.clear();
            device.axes = [0.0; AXES];
            held
        });
    }
}
