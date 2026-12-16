//! The hold on Linux: the desktop portal's inhibit request for idleness,
//! or the freedesktop screen saver service where there is no portal
//! (research/extracts/keep-awake.md).

use std::{collections::HashMap, time::Duration};

use zbus::{
    blocking::{Connection, connection},
    zvariant::{OwnedObjectPath, Value},
};

use crate::HoldError;

/// The longest the client waits for an answer from the bus, so that a
/// service that never answers cannot stall the start of a session.
const METHOD_TIMEOUT: Duration = Duration::from_secs(2);

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_INHIBIT: &str = "org.freedesktop.portal.Inhibit";
const PORTAL_REQUEST: &str = "org.freedesktop.portal.Request";
/// The portal's flag for idleness: the screen's blanking and the sleep that
/// follow it. Suspend (4) would also block a sleep the user asks for.
const IDLE: u32 = 8;

const SCREEN_SAVER: &str = "org.freedesktop.ScreenSaver";
const SCREEN_SAVER_PATH: &str = "/org/freedesktop/ScreenSaver";
/// The name the screen saver service shows for the client.
const APPLICATION: &str = "SeriousX";

pub(crate) fn hold(reason: &str) -> Result<Hold, HoldError> {
    let connection = connection::Builder::session()
        .and_then(|builder| builder.method_timeout(METHOD_TIMEOUT).build())
        .map_err(|error| HoldError::Bus(Box::new(error)))?;
    hold_on(connection, reason)
}

/// Asks on `connection`: the portal first, then the screen saver service.
fn hold_on(connection: Connection, reason: &str) -> Result<Hold, HoldError> {
    let portal = match inhibit_through_portal(&connection, reason) {
        Ok(request) => {
            return Ok(Hold {
                connection,
                by: By::Portal(request),
            });
        }
        Err(error) => error,
    };
    match inhibit_through_screen_saver(&connection, reason) {
        Ok(cookie) => Ok(Hold {
            connection,
            by: By::ScreenSaver(cookie),
        }),
        Err(screen_saver) => Err(HoldError::Refused {
            portal: Box::new(portal),
            screen_saver: Box::new(screen_saver),
        }),
    }
}

fn inhibit_through_portal(connection: &Connection, reason: &str) -> zbus::Result<OwnedObjectPath> {
    let options = HashMap::from([("reason", Value::from(reason))]);
    // An empty window identifier is allowed: the request is the client's.
    connection
        .call_method(
            Some(PORTAL),
            PORTAL_PATH,
            Some(PORTAL_INHIBIT),
            "Inhibit",
            &("", IDLE, options),
        )?
        .body()
        .deserialize()
}

fn inhibit_through_screen_saver(connection: &Connection, reason: &str) -> zbus::Result<u32> {
    connection
        .call_method(
            Some(SCREEN_SAVER),
            SCREEN_SAVER_PATH,
            Some(SCREEN_SAVER),
            "Inhibit",
            &(APPLICATION, reason),
        )?
        .body()
        .deserialize()
}

#[derive(Debug)]
enum By {
    /// The portal's request, which lasts until it is closed.
    Portal(OwnedObjectPath),
    /// The screen saver service's cookie for the inhibition.
    ScreenSaver(u32),
}

#[derive(Debug)]
pub(crate) struct Hold {
    /// Kept open: both services also let go when the client leaves the bus.
    connection: Connection,
    by: By,
}

impl Hold {
    pub(crate) fn method(&self) -> &'static str {
        match self.by {
            By::Portal(_) => "desktop portal",
            By::ScreenSaver(_) => "screen saver service",
        }
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let released = match &self.by {
            By::Portal(request) => self.connection.call_method(
                Some(PORTAL),
                request.as_ref(),
                Some(PORTAL_REQUEST),
                "Close",
                &(),
            ),
            By::ScreenSaver(cookie) => self.connection.call_method(
                Some(SCREEN_SAVER),
                SCREEN_SAVER_PATH,
                Some(SCREEN_SAVER),
                "UnInhibit",
                &(cookie,),
            ),
        };
        // The connection closes next, which lets go of the hold anyway.
        if let Err(error) = released {
            tracing::debug!(%error, method = self.method(), "the screen hold was not released");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        os::unix::net::UnixStream,
        sync::{Arc, Mutex},
    };

    use zbus::{Guid, interface, zvariant::OwnedValue};

    use super::*;

    const REQUEST_PATH: &str = "/org/freedesktop/portal/desktop/request/1_1/seriousx";
    const COOKIE: u32 = 7;

    #[derive(Debug, PartialEq)]
    enum Call {
        PortalInhibit {
            window: String,
            flags: u32,
            reason: Option<String>,
        },
        RequestClose,
        ScreenSaverInhibit {
            application: String,
            reason: String,
        },
        ScreenSaverUnInhibit(u32),
    }

    type Calls = Arc<Mutex<Vec<Call>>>;

    struct FakePortal(Calls);

    #[interface(name = "org.freedesktop.portal.Inhibit")]
    impl FakePortal {
        fn inhibit(
            &self,
            window: String,
            flags: u32,
            options: HashMap<String, OwnedValue>,
        ) -> OwnedObjectPath {
            let reason = options
                .get("reason")
                .and_then(|value| String::try_from(value.clone()).ok());
            self.0.lock().unwrap().push(Call::PortalInhibit {
                window,
                flags,
                reason,
            });
            OwnedObjectPath::try_from(REQUEST_PATH).unwrap()
        }
    }

    struct FakeRequest(Calls);

    #[interface(name = "org.freedesktop.portal.Request")]
    impl FakeRequest {
        fn close(&self) {
            self.0.lock().unwrap().push(Call::RequestClose);
        }
    }

    struct FakeScreenSaver(Calls);

    #[interface(name = "org.freedesktop.ScreenSaver")]
    impl FakeScreenSaver {
        fn inhibit(&self, application: String, reason: String) -> u32 {
            self.0.lock().unwrap().push(Call::ScreenSaverInhibit {
                application,
                reason,
            });
            COOKIE
        }

        fn un_inhibit(&self, cookie: u32) {
            self.0
                .lock()
                .unwrap()
                .push(Call::ScreenSaverUnInhibit(cookie));
        }
    }

    /// An object with no methods of its own.
    struct Root;

    #[interface(name = "com.bizzeh.seriousx.Test")]
    impl Root {}

    /// The services a fake bus offers.
    struct Offers {
        portal: bool,
        screen_saver: bool,
    }

    /// A private connection to fake services: the client's end, and the
    /// services' end, which must stay open while the client calls.
    fn fake_bus(offers: Offers) -> (Connection, Connection, Calls) {
        let calls = Calls::default();
        let (client_end, service_end) = UnixStream::pair().unwrap();
        let served = Arc::clone(&calls);
        let services = std::thread::spawn(move || {
            // An object at the root starts the object server, so a call to a
            // service that is not offered fails at once, as on a real bus,
            // and does not wait for the timeout.
            let mut builder = connection::Builder::async_io_unix_stream(service_end)
                .server(Guid::generate())?
                .p2p()
                .serve_at("/", Root)?;
            if offers.portal {
                builder = builder
                    .serve_at(PORTAL_PATH, FakePortal(Arc::clone(&served)))?
                    .serve_at(REQUEST_PATH, FakeRequest(Arc::clone(&served)))?;
            }
            if offers.screen_saver {
                builder = builder.serve_at(SCREEN_SAVER_PATH, FakeScreenSaver(served))?;
            }
            builder.build()
        });
        let client = connection::Builder::async_io_unix_stream(client_end)
            .p2p()
            .method_timeout(METHOD_TIMEOUT)
            .build()
            .unwrap();
        (client, services.join().unwrap().unwrap(), calls)
    }

    fn taken(calls: &Calls) -> Vec<Call> {
        std::mem::take(&mut *calls.lock().unwrap())
    }

    #[test]
    fn the_portal_is_asked_to_hold_off_idleness_and_its_request_closes_on_drop() {
        let (client, _services, calls) = fake_bus(Offers {
            portal: true,
            screen_saver: true,
        });

        let hold = hold_on(client, "Playing").unwrap();

        assert_eq!(hold.method(), "desktop portal");
        assert_eq!(
            taken(&calls),
            [Call::PortalInhibit {
                window: String::new(),
                flags: 8,
                reason: Some("Playing".to_owned()),
            }]
        );
        drop(hold);
        assert_eq!(taken(&calls), [Call::RequestClose]);
    }

    #[test]
    fn without_a_portal_the_screen_saver_service_holds_and_lets_go_of_its_cookie() {
        let (client, _services, calls) = fake_bus(Offers {
            portal: false,
            screen_saver: true,
        });

        let hold = hold_on(client, "Playing").unwrap();

        assert_eq!(hold.method(), "screen saver service");
        assert_eq!(
            taken(&calls),
            [Call::ScreenSaverInhibit {
                application: "SeriousX".to_owned(),
                reason: "Playing".to_owned(),
            }]
        );
        drop(hold);
        assert_eq!(taken(&calls), [Call::ScreenSaverUnInhibit(COOKIE)]);
    }

    #[test]
    fn with_neither_service_the_hold_is_refused() {
        let (client, _services, calls) = fake_bus(Offers {
            portal: false,
            screen_saver: false,
        });

        let refused = hold_on(client, "Playing");

        assert!(
            matches!(refused, Err(HoldError::Refused { .. })),
            "{refused:?}"
        );
        assert_eq!(taken(&calls), []);
    }

    /// Whether the desktop's session manager holds off idleness now.
    fn gnome_idle_inhibited(bus: &Connection) -> bool {
        bus.call_method(
            Some("org.gnome.SessionManager"),
            "/org/gnome/SessionManager",
            Some("org.gnome.SessionManager"),
            "IsInhibited",
            &(IDLE,),
        )
        .unwrap()
        .body()
        .deserialize()
        .unwrap()
    }

    /// Whether the session manager comes to report `inhibited` within two
    /// seconds. The portal answers before it has passed a request on, so the
    /// session manager can lag its answer by a millisecond or so
    /// (.learnings/portal-inhibit-answers-before-the-desktop-holds.md).
    fn gnome_comes_to(bus: &Connection, inhibited: bool) -> bool {
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            if gnome_idle_inhibited(bus) == inhibited {
                return true;
            }
            if std::time::Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Run by hand in a GNOME session with no other idle inhibitor, such as
    /// a playing video: `cargo test -p seriousx-keep-awake -- --ignored`.
    #[test]
    #[ignore = "needs a GNOME session bus"]
    fn gnome_holds_off_idleness_while_held_and_not_after() {
        let bus = Connection::session().unwrap();
        assert!(!gnome_idle_inhibited(&bus), "another program holds it");

        let hold = hold("SeriousX keep-awake test").unwrap();
        assert!(gnome_comes_to(&bus, true), "held by the {}", hold.method());

        drop(hold);
        assert!(gnome_comes_to(&bus, false));
    }
}
