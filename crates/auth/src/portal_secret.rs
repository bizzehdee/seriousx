//! The app's own secret from the desktop's Secret portal (#297,
//! [record](../../../docs/decisions/snap.md)). The desktop makes one for
//! each sandboxed app and keeps it in the user's keyring, so the app can
//! encrypt its files without access to the other secrets there.

use std::{
    collections::HashMap,
    fmt,
    io::Read,
    os::{fd::OwnedFd, unix::net::UnixStream},
    sync::mpsc,
    thread,
    time::Duration,
};

use zbus::{
    MatchRule,
    blocking::{Connection, MessageIterator, connection},
    message::Type,
    zvariant::{Fd, OwnedObjectPath, OwnedValue, Value},
};
use zeroize::Zeroizing;

use crate::credential_store::StoreError;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_SECRET: &str = "org.freedesktop.portal.Secret";
const PORTAL_REQUEST: &str = "org.freedesktop.portal.Request";
/// The longest wait for the bus itself, and for the bytes once they are said
/// to be there.
const METHOD_TIMEOUT: Duration = Duration::from_secs(5);
/// The longest wait for the answer: the user may have to unlock the keyring.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(120);
/// The lengths taken: at least that of the key made from it.
const LENGTHS: std::ops::RangeInclusive<usize> = 32..=4096;

/// The app's own secret. It is wiped from memory when it is dropped.
pub struct PortalSecret(Zeroizing<Vec<u8>>);

impl PortalSecret {
    /// Asks the desktop. [`StoreError::Unavailable`] when it has no such
    /// portal; any other error when it has one that gave nothing, for
    /// example as the user did not unlock the keyring.
    pub fn from_portal() -> Result<Self, StoreError> {
        let connection = connection::Builder::session()
            .and_then(|builder| builder.method_timeout(METHOD_TIMEOUT).build())
            .map_err(unavailable)?;
        ask(connection, ANSWER_TIMEOUT)
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// A secret that did not come from the desktop, for tests.
    #[doc(hidden)]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self(Zeroizing::new(bytes.to_vec()))
    }
}

impl fmt::Debug for PortalSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PortalSecret([REDACTED])")
    }
}

/// Asks on `connection`, for no longer than `timeout`.
fn ask(connection: Connection, timeout: Duration) -> Result<PortalSecret, StoreError> {
    let (sender, answer) = mpsc::channel();
    // The bus is read on a thread of its own, as the wait for a signal has
    // no end of its own.
    thread::spawn(move || {
        let _ = sender.send(retrieve(&connection));
    });
    answer
        .recv_timeout(timeout)
        .unwrap_or(Err(unexpected("the secret portal did not answer")))
}

fn retrieve(connection: &Connection) -> Result<PortalSecret, StoreError> {
    let responses = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(PORTAL_REQUEST)
        .and_then(|rule| rule.member("Response"))
        .map_err(failed)?
        .build();
    // Before the request, so that its answer is not missed.
    let responses = MessageIterator::for_match_rule(responses, connection, None).map_err(failed)?;

    let (mut ours, theirs) = UnixStream::pair().map_err(|error| failed(error.into()))?;
    let theirs = OwnedFd::from(theirs);
    let request = connection
        .call_method(
            Some(PORTAL),
            PORTAL_PATH,
            Some(PORTAL_SECRET),
            "RetrieveSecret",
            &(Fd::from(&theirs), HashMap::<&str, Value<'_>>::new()),
        )
        .map_err(refused)?;
    // The bytes end when nobody can write any more.
    drop(theirs);
    let request: OwnedObjectPath = request.body().deserialize().map_err(failed)?;

    for response in responses {
        let response = response.map_err(failed)?;
        if response.header().path().map(|path| path.as_str()) != Some(request.as_str()) {
            continue;
        }
        let (code, _): (u32, HashMap<String, OwnedValue>) =
            response.body().deserialize().map_err(failed)?;
        if code != 0 {
            return Err(unexpected("the secret portal gave no secret"));
        }
        return read(&mut ours);
    }
    Err(unexpected(
        "the bus closed before the secret portal answered",
    ))
}

fn read(from: &mut UnixStream) -> Result<PortalSecret, StoreError> {
    from.set_read_timeout(Some(METHOD_TIMEOUT))
        .map_err(|error| failed(error.into()))?;
    // All of its room at once: a vector that grows leaves copies behind.
    let mut bytes = Zeroizing::new(Vec::with_capacity(LENGTHS.end() + 1));
    from.take(*LENGTHS.end() as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| failed(error.into()))?;
    if LENGTHS.contains(&bytes.len()) {
        Ok(PortalSecret(bytes))
    } else {
        Err(unexpected("the secret portal's secret has a wrong length"))
    }
}

/// The error of the call itself: no such portal, or one that failed.
fn refused(error: zbus::Error) -> StoreError {
    let missing = match &error {
        zbus::Error::MethodError(name, ..) => matches!(
            name.as_str(),
            "org.freedesktop.DBus.Error.ServiceUnknown"
                | "org.freedesktop.DBus.Error.NameHasNoOwner"
                | "org.freedesktop.DBus.Error.UnknownObject"
                | "org.freedesktop.DBus.Error.UnknownInterface"
                | "org.freedesktop.DBus.Error.UnknownMethod"
                | "org.freedesktop.DBus.Error.AccessDenied"
        ),
        _ => false,
    };
    if missing {
        unavailable(error)
    } else {
        failed(error)
    }
}

fn unavailable(error: zbus::Error) -> StoreError {
    StoreError::Unavailable {
        source: Some(Box::new(error)),
    }
}

fn failed(error: zbus::Error) -> StoreError {
    StoreError::Failed {
        source: Box::new(error),
    }
}

fn unexpected(condition: &'static str) -> StoreError {
    StoreError::Unexpected { condition }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zbus::{Guid, interface, object_server::SignalEmitter, zvariant::OwnedFd as BusFd};

    use super::*;

    const REQUEST_PATH: &str = "/org/freedesktop/portal/desktop/request/1_1/seriousx";

    /// What a fake portal does with a request.
    #[derive(Clone)]
    enum Portal {
        Missing,
        Gives(Vec<u8>),
        Refuses,
        Silent,
    }

    struct FakePortal(Portal);

    #[interface(name = "org.freedesktop.portal.Secret")]
    impl FakePortal {
        async fn retrieve_secret(
            &self,
            fd: BusFd,
            _options: HashMap<String, OwnedValue>,
            #[zbus(connection)] connection: &zbus::Connection,
        ) -> OwnedObjectPath {
            let code: Option<u32> = match &self.0 {
                Portal::Gives(bytes) => {
                    let mut stream = UnixStream::from(OwnedFd::from(fd));
                    stream.write_all(bytes).unwrap();
                    Some(0)
                }
                Portal::Refuses => Some(1),
                Portal::Silent | Portal::Missing => None,
            };
            for (path, code) in [
                // The answer to a request of somebody else comes first.
                ("/org/freedesktop/portal/desktop/request/1_1/other", Some(2)),
                (REQUEST_PATH, code),
            ] {
                if let Some(code) = code {
                    let emitter = SignalEmitter::new(connection, path).unwrap();
                    let results = HashMap::<String, OwnedValue>::new();
                    emitter
                        .emit(PORTAL_REQUEST, "Response", &(code, results))
                        .await
                        .unwrap();
                }
            }
            OwnedObjectPath::try_from(REQUEST_PATH).unwrap()
        }
    }

    struct Root;

    #[interface(name = "com.bizzeh.seriousx.Test")]
    impl Root {}

    /// What `ask` gives with a fake `portal`.
    fn asked(portal: Portal) -> Result<PortalSecret, StoreError> {
        let (client_end, service_end) = UnixStream::pair().unwrap();
        let services = thread::spawn(move || {
            let mut builder = connection::Builder::async_io_unix_stream(service_end)
                .server(Guid::generate())?
                .p2p()
                .serve_at("/", Root)?;
            if !matches!(portal, Portal::Missing) {
                builder = builder.serve_at(PORTAL_PATH, FakePortal(portal))?;
            }
            builder.build()
        });
        let client = connection::Builder::async_io_unix_stream(client_end)
            .p2p()
            .method_timeout(METHOD_TIMEOUT)
            .build()
            .unwrap();
        let _services = services.join().unwrap().unwrap();
        ask(client, Duration::from_secs(1))
    }

    #[test]
    fn the_portals_secret_is_read_whole() {
        let bytes: Vec<u8> = (0..64).collect();
        let secret = asked(Portal::Gives(bytes.clone())).unwrap();
        assert_eq!(secret.bytes(), bytes);
        assert_eq!(format!("{secret:?}"), "PortalSecret([REDACTED])");
    }

    #[test]
    fn a_desktop_without_the_portal_is_told_from_one_that_gives_nothing() {
        let missing = asked(Portal::Missing).unwrap_err();
        assert!(
            matches!(missing, StoreError::Unavailable { .. }),
            "{missing:?}"
        );
        for portal in [
            Portal::Refuses,
            Portal::Silent,
            Portal::Gives(vec![7; 31]),
            Portal::Gives(vec![7; 4097]),
        ] {
            let error = asked(portal).unwrap_err();
            assert!(matches!(error, StoreError::Unexpected { .. }), "{error:?}");
        }
    }
}
