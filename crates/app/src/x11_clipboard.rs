//! Copied text on the X11 clipboard, which a Wayland desktop shares with its
//! own programs (#299).
//!
//! On X11 the program that copied a text keeps it, and gives it to each
//! program that asks. `arboard` offers formats there that it then refuses, so
//! that a paste can give nothing.

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread::{self, JoinHandle},
};

use x11rb::{
    CURRENT_TIME, NONE,
    connection::Connection,
    errors::{ConnectError, ConnectionError, ReplyError, ReplyOrIdError},
    protocol::{
        Event,
        xproto::{
            Atom, AtomEnum, ClientMessageEvent, ConnectionExt as _, CreateWindowAux, EventMask,
            PropMode, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent, Window,
            WindowClass,
        },
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

/// The longest text taken. X11 gives a longer one in parts, which the client
/// has no use for.
const MOST_BYTES: usize = 64 * 1024;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        CLIPBOARD,
        TARGETS,
        UTF8_STRING,
        UTF8_LOWER: b"text/plain;charset=utf-8",
        UTF8_UPPER: b"text/plain;charset=UTF-8",
        PLAIN: b"text/plain",
        SERIOUSX_CLOSE,
    }
}

impl Atoms {
    /// The formats in which the text is offered, and given.
    fn texts(&self) -> [Atom; 4] {
        [
            self.UTF8_STRING,
            self.UTF8_LOWER,
            self.UTF8_UPPER,
            self.PLAIN,
        ]
    }
}

/// Why a text is not on the clipboard.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ClipboardError {
    #[error("there is no X11 display")]
    Connect(#[from] ConnectError),
    #[error("the connection to the X11 display failed")]
    Connection(#[from] ConnectionError),
    #[error("the X11 display refused a request")]
    Reply(#[from] ReplyError),
    #[error("the X11 display gave no window")]
    Window(#[from] ReplyOrIdError),
    #[error("the thread of the clipboard did not start")]
    Thread(#[from] std::io::Error),
    #[error("the text is too long to copy")]
    TooLong,
    #[error("another program kept the clipboard")]
    NotOwner,
}

/// The copied text; none when there is none, or another program copied
/// something since.
type Held = Arc<Mutex<Option<String>>>;

/// The clipboard, and the thread that gives the text to other programs.
pub(crate) struct X11Clipboard {
    connection: Arc<RustConnection>,
    window: Window,
    atoms: Atoms,
    held: Held,
    server: Option<JoinHandle<()>>,
}

impl X11Clipboard {
    pub(crate) fn new() -> Result<Self, ClipboardError> {
        Self::on(None)
    }

    /// On the X11 display `name`; none is that of the user.
    fn on(name: Option<&str>) -> Result<Self, ClipboardError> {
        let (connection, screen) = RustConnection::connect(name)?;
        let atoms = Atoms::new(&connection)?.reply()?;
        let window = connection.generate_id()?;
        // Never shown: a selection has to belong to a window.
        connection
            .create_window(
                0,
                window,
                connection.setup().roots[screen].root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_ONLY,
                0,
                &CreateWindowAux::new(),
            )?
            .check()?;
        let connection = Arc::new(connection);
        let held = Held::default();
        let server = thread::Builder::new().name("clipboard".to_owned()).spawn({
            let (connection, held) = (Arc::clone(&connection), Arc::clone(&held));
            move || {
                if let Err(error) = serve(&connection, &atoms, &held) {
                    tracing::warn!(%error, "the clipboard ended");
                }
            }
        })?;
        Ok(Self {
            connection,
            window,
            atoms,
            held,
            server: Some(server),
        })
    }

    /// Puts `text` on the clipboard, in place of what is there.
    pub(crate) fn set_text(&mut self, text: String) -> Result<(), ClipboardError> {
        if text.len() > MOST_BYTES {
            return Err(ClipboardError::TooLong);
        }
        // Before the clipboard is taken: other programs ask at once.
        *lock(&self.held) = Some(text);
        self.connection
            .set_selection_owner(self.window, self.atoms.CLIPBOARD, CURRENT_TIME)?
            .check()?;
        let owner = self
            .connection
            .get_selection_owner(self.atoms.CLIPBOARD)?
            .reply()?
            .owner;
        if owner == self.window {
            Ok(())
        } else {
            Err(ClipboardError::NotOwner)
        }
    }
}

impl Drop for X11Clipboard {
    fn drop(&mut self) {
        // The thread waits for events, so one tells it to end.
        let close = ClientMessageEvent::new(32, self.window, self.atoms.SERIOUSX_CLOSE, [0; 5]);
        let told = self
            .connection
            .send_event(false, self.window, EventMask::NO_EVENT, close)
            .is_ok()
            && self.connection.flush().is_ok();
        if let Some(server) = self.server.take()
            && told
        {
            let _ = server.join();
        }
    }
}

fn lock(held: &Held) -> MutexGuard<'_, Option<String>> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Gives the held text to each program that asks, until the clipboard is
/// dropped.
fn serve(connection: &RustConnection, atoms: &Atoms, held: &Held) -> Result<(), ConnectionError> {
    loop {
        match connection.wait_for_event()? {
            Event::SelectionRequest(request) => {
                let answer = answer(atoms, request.target, lock(held).as_deref());
                give(connection, &request, answer)?;
            }
            Event::SelectionClear(_) => *lock(held) = None,
            Event::ClientMessage(message) if message.type_ == atoms.SERIOUSX_CLOSE => {
                return Ok(());
            }
            _ => {}
        }
    }
}

/// What a program gets that asks for `target`.
#[derive(Debug, PartialEq)]
enum Answer {
    Formats(Vec<Atom>),
    Text(Vec<u8>),
    Refused,
}

fn answer(atoms: &Atoms, target: Atom, text: Option<&str>) -> Answer {
    match text {
        Some(_) if target == atoms.TARGETS => {
            Answer::Formats([&[atoms.TARGETS][..], &atoms.texts()].concat())
        }
        Some(text) if atoms.texts().contains(&target) => Answer::Text(text.as_bytes().to_vec()),
        _ => Answer::Refused,
    }
}

/// Writes `answer` where `request` wants it, and says so.
fn give(
    connection: &RustConnection,
    request: &SelectionRequestEvent,
    answer: Answer,
) -> Result<(), ConnectionError> {
    // An old program names no property, and means the one of the format.
    let property = if request.property == NONE {
        request.target
    } else {
        request.property
    };
    let (mode, to) = (PropMode::REPLACE, request.requestor);
    let property = match answer {
        Answer::Formats(formats) => {
            connection.change_property32(mode, to, property, AtomEnum::ATOM, &formats)?;
            property
        }
        Answer::Text(text) => {
            connection.change_property8(mode, to, property, request.target, &text)?;
            property
        }
        Answer::Refused => NONE,
    };
    let notice = SelectionNotifyEvent {
        response_type: SELECTION_NOTIFY_EVENT,
        sequence: 0,
        time: request.time,
        requestor: request.requestor,
        selection: request.selection,
        target: request.target,
        property,
    };
    connection.send_event(false, request.requestor, EventMask::NO_EVENT, notice)?;
    connection.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "ABCD é 1234";

    const ATOMS: Atoms = Atoms {
        CLIPBOARD: 1,
        TARGETS: 2,
        UTF8_STRING: 3,
        UTF8_LOWER: 4,
        UTF8_UPPER: 5,
        PLAIN: 6,
        SERIOUSX_CLOSE: 7,
    };

    #[test]
    fn the_text_is_given_in_every_format_that_is_offered() {
        let Answer::Formats(formats) = answer(&ATOMS, ATOMS.TARGETS, Some(TEXT)) else {
            panic!("no formats");
        };
        assert_eq!(formats, [2, 3, 4, 5, 6]);
        for format in formats.into_iter().filter(|format| *format != 2) {
            let given = answer(&ATOMS, format, Some(TEXT));
            assert_eq!(given, Answer::Text(TEXT.into()), "{format}");
        }
    }

    #[test]
    fn another_format_or_no_text_is_refused() {
        assert_eq!(answer(&ATOMS, 99, Some(TEXT)), Answer::Refused);
        for target in [ATOMS.TARGETS, ATOMS.UTF8_STRING] {
            assert_eq!(answer(&ATOMS, target, None), Answer::Refused);
        }
    }

    /// What a program on the display `name` gets for the format `target`.
    fn pasted(name: &str, target: &str) -> Option<Vec<u8>> {
        let (connection, screen) = RustConnection::connect(Some(name)).unwrap();
        let atom = |name: &str| {
            let asked = connection.intern_atom(false, name.as_bytes()).unwrap();
            asked.reply().unwrap().atom
        };
        let window = connection.generate_id().unwrap();
        let root = connection.setup().roots[screen].root;
        connection
            .create_window(
                0,
                window,
                root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_ONLY,
                0,
                &CreateWindowAux::new(),
            )
            .unwrap();
        let (clipboard, target, property) = (atom("CLIPBOARD"), atom(target), atom("PASTED"));
        connection
            .convert_selection(window, clipboard, target, property, CURRENT_TIME)
            .unwrap();
        connection.flush().unwrap();
        loop {
            if let Event::SelectionNotify(notice) = connection.wait_for_event().unwrap() {
                if notice.property == NONE {
                    return None;
                }
                let read = connection
                    .get_property(true, window, property, AtomEnum::ANY, 0, 1024)
                    .unwrap();
                return Some(read.reply().unwrap().value);
            }
        }
    }

    /// On a display of its own, as it takes the clipboard: start `Xvfb :99`
    /// and set `SERIOUSX_TEST_DISPLAY` to `:99`.
    #[test]
    #[ignore = "needs an X11 display of its own"]
    fn another_program_pastes_the_text_from_a_real_display() {
        let name = std::env::var("SERIOUSX_TEST_DISPLAY").unwrap();
        let mut clipboard = X11Clipboard::on(Some(&name)).unwrap();
        for text in ["the first", TEXT] {
            clipboard.set_text(text.to_owned()).unwrap();
            for format in [
                "UTF8_STRING",
                "text/plain;charset=utf-8",
                "text/plain;charset=UTF-8",
                "text/plain",
            ] {
                assert_eq!(pasted(&name, format).as_deref(), Some(text.as_bytes()));
            }
            assert_eq!(pasted(&name, "image/png"), None);
        }
        let long = "x".repeat(MOST_BYTES);
        clipboard.set_text(long.clone()).unwrap();
        assert!(clipboard.set_text(long + "x").is_err());

        // Another program copies, and then the first one closes.
        let mut other = X11Clipboard::on(Some(&name)).unwrap();
        other.set_text("the other".to_owned()).unwrap();
        drop(clipboard);
        let given = pasted(&name, "UTF8_STRING");
        assert_eq!(given.as_deref(), Some("the other".as_bytes()));
    }
}
