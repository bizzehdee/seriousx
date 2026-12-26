//! Notifications through `org.freedesktop.Notifications`, version 1.2 of the
//! Desktop Notifications Specification.

use std::{collections::HashMap, sync::mpsc::Receiver, time::Duration};

use zbus::{
    blocking::{Connection, connection},
    zvariant::Value,
};

use crate::NotifyError;

const SERVICE: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const APPLICATION: &str = "SeriousX";
/// The client's desktop file, which gives its icon and its settings.
const DESKTOP_ENTRY: &str = "com.bizzeh.seriousx";
/// The longest wait for the service's answer.
const METHOD_TIMEOUT: Duration = Duration::from_secs(5);
/// The service chooses how long a notification shows.
const EXPIRES: i32 = -1;

/// The service, once it was used: GNOME takes a client's notifications away
/// when its connection closes, so it is kept.
#[derive(Debug)]
pub(crate) struct Service {
    connection: Option<Connection>,
}

impl Service {
    pub(crate) fn new() -> Self {
        Self { connection: None }
    }

    pub(crate) fn show(&mut self, line: &str, _more: &Receiver<String>) -> Result<(), NotifyError> {
        let connection = match self.connection.take() {
            Some(connection) => connection,
            None => connection::Builder::session()?
                .method_timeout(METHOD_TIMEOUT)
                .build()?,
        };
        // One that failed is not used again.
        notify(&connection, line)?;
        self.connection = Some(connection);
        Ok(())
    }
}

/// Shows `line` as the summary, which is plain text; a body can have markup.
fn notify(connection: &Connection, line: &str) -> Result<(), NotifyError> {
    let hints = HashMap::from([("desktop-entry", Value::from(DESKTOP_ENTRY))]);
    let actions: [&str; 0] = [];
    connection.call_method(
        Some(SERVICE),
        PATH,
        Some(SERVICE),
        "Notify",
        &(
            APPLICATION,
            0_u32,
            DESKTOP_ENTRY,
            line,
            "",
            &actions[..],
            hints,
            EXPIRES,
        ),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        os::unix::net::UnixStream,
        sync::{Arc, Mutex},
    };

    use zbus::{Guid, interface, zvariant::OwnedValue};

    use super::*;

    /// What the fake service was asked to show: summary, body, actions, and
    /// the desktop file.
    type Shown = Arc<Mutex<Vec<(String, String, usize, String)>>>;

    struct FakeService(Shown);

    #[interface(name = "org.freedesktop.Notifications")]
    impl FakeService {
        #[allow(clippy::too_many_arguments)]
        fn notify(
            &self,
            _application: String,
            _replaces: u32,
            _icon: String,
            summary: String,
            body: String,
            actions: Vec<String>,
            hints: HashMap<String, OwnedValue>,
            _expires: i32,
        ) -> u32 {
            let entry = hints["desktop-entry"].clone();
            let entry = String::try_from(entry).unwrap();
            let shown = (summary, body, actions.len(), entry);
            self.0.lock().unwrap().push(shown);
            1
        }
    }

    #[test]
    fn a_line_is_shown_as_plain_text() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let shown = Shown::default();
        let service = FakeService(Arc::clone(&shown));
        let server = std::thread::spawn(move || {
            connection::Builder::async_io_unix_stream(theirs)
                .server(Guid::generate())
                .unwrap()
                .p2p()
                .serve_at(PATH, service)
                .unwrap()
                .build()
                .unwrap()
        });
        let client = connection::Builder::async_io_unix_stream(ours)
            .p2p()
            .build()
            .unwrap();
        let _server = server.join().unwrap();

        notify(&client, "<b>One</b> & two").unwrap();

        let wanted = (
            "<b>One</b> & two".to_owned(),
            String::new(),
            0,
            DESKTOP_ENTRY.to_owned(),
        );
        assert_eq!(*shown.lock().unwrap(), [wanted]);
    }

    #[test]
    fn a_service_that_never_answers_is_given_up() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let server = std::thread::spawn(move || {
            connection::Builder::async_io_unix_stream(theirs)
                .server(Guid::generate())
                .unwrap()
                .p2p()
                .build()
                .unwrap()
        });
        let client = connection::Builder::async_io_unix_stream(ours)
            .p2p()
            .method_timeout(Duration::from_millis(100))
            .build()
            .unwrap();
        let _server = server.join().unwrap();

        assert!(notify(&client, "One").is_err());
    }
}
