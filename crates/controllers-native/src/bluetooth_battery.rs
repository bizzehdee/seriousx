//! A Bluetooth controller's battery from BlueZ (#244), for a controller that
//! the kernel lists no power supply for: BlueZ keeps the GATT battery
//! service to itself and gives its level on the system bus.

use std::{
    collections::HashMap,
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};

use zbus::{
    blocking::{Connection, connection},
    zvariant::{OwnedObjectPath, OwnedValue},
};

use crate::{Battery, ControllerId};

/// The longest a question waits for BlueZ.
const METHOD_TIMEOUT: Duration = Duration::from_secs(2);

const BLUEZ: &str = "org.bluez";
const BLUEZ_ROOT: &str = "/";
const OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";

/// Each interface of an object, with its properties.
type Interfaces = HashMap<String, HashMap<String, OwnedValue>>;
type Objects = HashMap<OwnedObjectPath, Interfaces>;

struct Question {
    id: ControllerId,
    address: String,
}

/// The thread's two ends: the questions to it, and its answers.
type Asking = (Sender<Question>, Receiver<(ControllerId, Option<Battery>)>);

/// Asks BlueZ on a thread of its own, so that a slow answer never delays the
/// controllers' input. The thread starts with the first question, and ends
/// by itself once this is dropped.
#[derive(Default)]
pub(crate) struct BluetoothBatteries {
    thread: Option<Asking>,
}

impl BluetoothBatteries {
    /// Asks for the battery of the controller `id`, whose Bluetooth address
    /// is `address`.
    pub(crate) fn ask(&mut self, id: ControllerId, address: &str) {
        if self.thread.is_none() {
            self.thread = start(system_bus);
        }
        if let Some((questions, _)) = &self.thread {
            let _ = questions.send(Question {
                id,
                address: address.to_owned(),
            });
        }
    }

    /// An answer that has come in, if there is one. Never waits.
    pub(crate) fn answer(&self) -> Option<(ControllerId, Option<Battery>)> {
        self.thread.as_ref()?.1.try_recv().ok()
    }
}

fn system_bus() -> zbus::Result<Connection> {
    connection::Builder::system()?
        .method_timeout(METHOD_TIMEOUT)
        .build()
}

fn start(connect: impl Fn() -> zbus::Result<Connection> + Send + 'static) -> Option<Asking> {
    let (questions, asked) = mpsc::channel::<Question>();
    let (answers, answered) = mpsc::channel();
    let started = std::thread::Builder::new()
        .name("bluetooth battery".to_owned())
        .spawn(move || {
            let mut bus = None;
            for Question { id, address } in asked {
                let battery = match battery_from(&mut bus, &connect, &address) {
                    Ok(battery) => battery,
                    Err(error) => {
                        tracing::debug!(%error, "BlueZ did not give a controller's battery");
                        // Connected again for the next question.
                        bus = None;
                        None
                    }
                };
                if answers.send((id, battery)).is_err() {
                    return;
                }
            }
        });
    if let Err(error) = started {
        tracing::debug!(%error, "Bluetooth controllers' batteries are not read");
        return None;
    }
    Some((questions, answered))
}

fn battery_from(
    bus: &mut Option<Connection>,
    connect: impl Fn() -> zbus::Result<Connection>,
    address: &str,
) -> zbus::Result<Option<Battery>> {
    let bus = match bus {
        Some(bus) => bus,
        None => bus.insert(connect()?),
    };
    let objects: Objects = bus
        .call_method(
            Some(BLUEZ),
            BLUEZ_ROOT,
            Some(OBJECT_MANAGER),
            "GetManagedObjects",
            &(),
        )?
        .body()
        .deserialize()?;
    Ok(battery_in(&objects, address))
}

/// The battery of the device with the address `address`. The kernel and
/// BlueZ write an address in different cases. A device can be listed once
/// for each Bluetooth adapter, and only the connected one has a battery.
fn battery_in(objects: &Objects, address: &str) -> Option<Battery> {
    objects.values().find_map(|interfaces| {
        let listed: &str = interfaces
            .get(DEVICE)?
            .get("Address")?
            .downcast_ref()
            .ok()?;
        if !listed.eq_ignore_ascii_case(address) {
            return None;
        }
        let percent: u8 = interfaces
            .get(BATTERY)?
            .get("Percentage")?
            .downcast_ref()
            .ok()?;
        Some(Battery::Percent(percent.min(100)))
    })
}

#[cfg(test)]
mod tests {
    use std::{os::unix::net::UnixStream, sync::Mutex};

    use zbus::{Guid, interface, zvariant::Value};

    use super::*;

    const PAD: &str = "02:00:00:00:00:01";
    const HEADSET: &str = "02:00:00:00:00:02";
    const NO_LEVEL: &str = "02:00:00:00:00:0A";

    struct FakeBluez;

    #[interface(name = "org.freedesktop.DBus.ObjectManager")]
    impl FakeBluez {
        fn get_managed_objects(&self) -> Objects {
            HashMap::from([
                device("/org/bluez/hci0", None, None),
                // The pad, known to a second adapter it is not connected to.
                device("/org/bluez/hci1/pad", Some(PAD), None),
                device("/org/bluez/hci0/pad", Some(PAD), Some(99)),
                device("/org/bluez/hci0/headset", Some(HEADSET), Some(40)),
                device("/org/bluez/hci0/other", Some(NO_LEVEL), None),
            ])
        }
    }

    /// An object with no methods of its own.
    struct Root;

    #[interface(name = "com.bizzeh.seriousx.Test")]
    impl Root {}

    fn device(
        path: &str,
        address: Option<&str>,
        percent: Option<u8>,
    ) -> (OwnedObjectPath, Interfaces) {
        let mut interfaces = Interfaces::new();
        let mut add = |interface: &str, property: &str, value: Value<'_>| {
            interfaces.insert(
                interface.to_owned(),
                HashMap::from([(property.to_owned(), value.try_to_owned().unwrap())]),
            );
        };
        if let Some(address) = address {
            add(DEVICE, "Address", Value::from(address));
        }
        if let Some(percent) = percent {
            add(BATTERY, "Percentage", Value::from(percent));
        }
        (OwnedObjectPath::try_from(path).unwrap(), interfaces)
    }

    /// A private connection to a bus with BlueZ on it, or without: the
    /// client's end, and the other end, which must stay open.
    fn fake_bus(bluez: bool) -> (Connection, Connection) {
        let (client_end, service_end) = UnixStream::pair().unwrap();
        let service = std::thread::spawn(move || {
            let builder = connection::Builder::async_io_unix_stream(service_end)
                .server(Guid::generate())?
                .p2p();
            if bluez {
                builder.serve_at(BLUEZ_ROOT, FakeBluez)?.build()
            } else {
                builder.serve_at(BLUEZ_ROOT, Root)?.build()
            }
        });
        let client = connection::Builder::async_io_unix_stream(client_end)
            .p2p()
            .method_timeout(METHOD_TIMEOUT)
            .build()
            .unwrap();
        (client, service.join().unwrap().unwrap())
    }

    fn answer_on(bluez: bool, address: &str) -> zbus::Result<Option<Battery>> {
        let (client, _service) = fake_bus(bluez);
        battery_from(&mut Some(client), || unreachable!(), address)
    }

    #[test]
    fn the_level_is_that_of_the_device_with_the_controllers_address() {
        assert_eq!(answer_on(true, PAD).unwrap(), Some(Battery::Percent(99)));
        assert_eq!(
            answer_on(true, HEADSET).unwrap(),
            Some(Battery::Percent(40))
        );
    }

    #[test]
    fn an_address_matches_in_either_case() {
        let objects = HashMap::from([device("/pad", Some("02:00:00:00:00:AB"), Some(7))]);

        assert_eq!(
            battery_in(&objects, "02:00:00:00:00:ab"),
            Some(Battery::Percent(7))
        );
    }

    #[test]
    fn a_device_without_a_level_and_one_not_listed_have_no_battery() {
        assert_eq!(answer_on(true, NO_LEVEL).unwrap(), None);
        assert_eq!(answer_on(true, "02:00:00:00:00:FF").unwrap(), None);
    }

    #[test]
    fn without_bluez_the_answer_is_no_battery_and_the_next_question_connects_again() {
        let (without, _without_service) = fake_bus(false);
        let (with, _with_service) = fake_bus(true);
        let buses = Mutex::new(vec![with, without]);
        let (questions, answers) = start(move || Ok(buses.lock().unwrap().pop().unwrap())).unwrap();
        let ask = |id| {
            questions
                .send(Question {
                    id: ControllerId(id),
                    address: PAD.to_owned(),
                })
                .unwrap();
            answers.recv_timeout(Duration::from_secs(10)).unwrap()
        };

        assert_eq!(ask(1), (ControllerId(1), None));
        assert_eq!(ask(2), (ControllerId(2), Some(Battery::Percent(99))));
    }
}
