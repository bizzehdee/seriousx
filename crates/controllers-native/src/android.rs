//! The controllers on Android, which the app's activity reads (#267).

use std::{
    collections::{BTreeMap, VecDeque},
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::Duration,
};

use seriousx_android_host::{self as host, Device, DeviceEvent};

use crate::{
    Battery, Controller, ControllerId, Event, Reading, Rumble, RumbleReach, android_reading,
};

pub(crate) struct Backend {
    devices: BTreeMap<i32, Device>,
    events: Receiver<DeviceEvent>,
    /// What is still to be told.
    waiting: VecDeque<Event>,
}

fn id_of(id: i32) -> ControllerId {
    ControllerId(u64::from(id.unsigned_abs()))
}

fn controller(id: i32, device: &Device) -> Controller {
    Controller {
        id: id_of(id),
        name: device.name.clone(),
        battery: device.battery.map(Battery::Percent),
        // Android names no motor of a trigger.
        reach: if device.rumbles {
            RumbleReach::Body
        } else {
            RumbleReach::Nothing
        },
    }
}

fn read(device: &Device) -> Reading {
    android_reading::reading(|key| device.keys.contains(&key), device.axes)
}

impl Backend {
    pub(crate) fn new() -> Self {
        let (devices, events) = host::follow();
        let mut waiting = VecDeque::new();
        for (id, device) in &devices {
            waiting.push_back(Event::Connected(controller(*id, device)));
            waiting.push_back(Event::Changed(id_of(*id), read(device)));
        }
        Self {
            devices,
            events,
            waiting,
        }
    }

    /// What `event` tells, if anything.
    fn take(&mut self, event: DeviceEvent) -> Option<Event> {
        match event {
            DeviceEvent::Known(id, device) => {
                let connected = Event::Connected(controller(id, &device));
                let known = self.devices.insert(id, device).is_some();
                // The battery is read from the list.
                (!known).then_some(connected)
            }
            DeviceEvent::Changed(id, device) => {
                let reading = read(&device);
                self.devices.insert(id, device);
                Some(Event::Changed(id_of(id), reading))
            }
            DeviceEvent::Gone(id) => {
                self.devices.remove(&id);
                Some(Event::Disconnected(id_of(id)))
            }
        }
    }

    pub(crate) fn next_event(&mut self, timeout: Option<Duration>) -> Option<Event> {
        if let Some(event) = self.waiting.pop_front() {
            return Some(event);
        }
        loop {
            let event = match timeout {
                Some(timeout) => self.events.recv_timeout(timeout),
                None => self.events.recv().map_err(RecvTimeoutError::from),
            };
            if let Some(event) = self.take(event.ok()?) {
                return Some(event);
            }
        }
    }

    pub(crate) fn controllers(&self) -> Vec<Controller> {
        let devices = self.devices.iter();
        devices
            .map(|(id, device)| controller(*id, device))
            .collect()
    }

    pub(crate) fn rumble(&mut self, id: ControllerId, rumble: Rumble) {
        let Some(id) = self.devices.keys().find(|known| id_of(**known) == id) else {
            return;
        };
        let ms = |time: Duration| u32::try_from(time.as_millis()).unwrap_or(u32::MAX);
        let motors = rumble.motors.dual_motors();
        host::rumble(*id, motors, ms(rumble.on), ms(rumble.off), rumble.times);
    }
}
