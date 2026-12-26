//! The actions on Linux and other Unix systems: the desktop's services where
//! they are, and its command line programs where not.

use std::{
    ffi::OsStr,
    path::Path,
    process::{Command, Stdio},
};
#[cfg(target_os = "linux")]
use std::{fs, os::unix::ffi::OsStrExt, time::Duration};

#[cfg(target_os = "linux")]
use zbus::{
    blocking::{Connection, connection},
    zvariant::Fd,
};

use crate::ActionError;

/// The longest wait for a service's answer.
#[cfg(target_os = "linux")]
const METHOD_TIMEOUT: Duration = Duration::from_secs(10);

pub(crate) fn open(path: &Path) -> Result<(), ActionError> {
    run("xdg-open", &[path.as_os_str()])
}

pub(crate) fn show_in_folder(path: &Path) -> Result<(), ActionError> {
    #[cfg(target_os = "linux")]
    if session().and_then(|bus| show_item(&bus, path)).is_ok() {
        return Ok(());
    }
    // Without the file marked in it.
    open(path.parent().ok_or(ActionError::Path)?)
}

pub(crate) fn move_to_bin(path: &Path) -> Result<(), ActionError> {
    #[cfg(target_os = "linux")]
    if session().and_then(|bus| trash(&bus, path)).unwrap_or(false) {
        return Ok(());
    }
    run("gio", &[OsStr::new("trash"), path.as_os_str()])
}

/// Runs `program` to its end, without a terminal.
fn run(program: &str, arguments: &[&OsStr]) -> Result<(), ActionError> {
    let status = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    status.success().then_some(()).ok_or(ActionError::Failed)
}

#[cfg(target_os = "linux")]
fn session() -> zbus::Result<Connection> {
    connection::Builder::session()?
        .method_timeout(METHOD_TIMEOUT)
        .build()
}

/// Asks the file manager to show the file at `path`.
#[cfg(target_os = "linux")]
fn show_item(bus: &Connection, path: &Path) -> zbus::Result<()> {
    bus.call_method(
        Some("org.freedesktop.FileManager1"),
        "/org/freedesktop/FileManager1",
        Some("org.freedesktop.FileManager1"),
        "ShowItems",
        &(&[file_url(path)][..], ""),
    )
    .map(drop)
}

/// Asks the desktop portal to move the file at `path` to the bin. True when
/// it did.
#[cfg(target_os = "linux")]
fn trash(bus: &Connection, path: &Path) -> zbus::Result<bool> {
    let file = fs::OpenOptions::new().read(true).write(true).open(path)?;
    let answer = bus.call_method(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.Trash"),
        "TrashFile",
        &(Fd::from(&file),),
    )?;
    Ok(answer.body().deserialize::<u32>()? == 1)
}

/// The `file` URL of `path`, with every byte that is not plain escaped.
#[cfg(target_os = "linux")]
fn file_url(path: &Path) -> String {
    let mut url = String::from("file://");
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(byte) {
            url.push(char::from(*byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::{
        fs::File,
        io::Read,
        os::unix::net::UnixStream,
        sync::{Arc, Mutex},
    };

    use zbus::{Guid, interface, zvariant::OwnedFd};

    use super::*;

    #[test]
    fn a_path_is_a_url_with_what_is_not_plain_escaped() {
        assert_eq!(
            file_url(Path::new("/a b/é#?.png")),
            "file:///a%20b/%C3%A9%23%3F.png"
        );
    }

    #[test]
    fn a_program_that_is_not_there_or_fails_is_an_error() {
        let none: &[&OsStr] = &[];
        let missing = run("seriousx-no-such-program", none);
        assert!(matches!(missing, Err(ActionError::Start(_))));
        assert!(matches!(run("false", none), Err(ActionError::Failed)));
        assert!(run("true", none).is_ok());
        let relative = crate::open(Path::new("--help"));
        assert!(matches!(relative, Err(ActionError::Path)));
    }

    type Asked = Arc<Mutex<Vec<String>>>;

    struct FakePortal(Asked);

    #[interface(name = "org.freedesktop.portal.Trash")]
    impl FakePortal {
        fn trash_file(&self, file: OwnedFd) -> u32 {
            let mut text = String::new();
            let mut file = File::from(std::os::fd::OwnedFd::from(file));
            file.read_to_string(&mut text).unwrap();
            let done = u32::from(text == "mine");
            self.0.lock().unwrap().push(text);
            done
        }
    }

    struct FakeManager(Asked);

    #[interface(name = "org.freedesktop.FileManager1")]
    impl FakeManager {
        fn show_items(&self, urls: Vec<String>, _startup: String) {
            self.0.lock().unwrap().extend(urls);
        }
    }

    #[test]
    fn the_services_are_given_the_file() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let asked = Asked::default();
        let services = (
            FakePortal(Arc::clone(&asked)),
            FakeManager(Arc::clone(&asked)),
        );
        let server = std::thread::spawn(move || {
            connection::Builder::async_io_unix_stream(theirs)
                .server(Guid::generate())
                .unwrap()
                .p2p()
                .serve_at("/org/freedesktop/portal/desktop", services.0)
                .unwrap()
                .serve_at("/org/freedesktop/FileManager1", services.1)
                .unwrap()
                .build()
                .unwrap()
        });
        let bus = connection::Builder::async_io_unix_stream(ours)
            .p2p()
            .method_timeout(METHOD_TIMEOUT)
            .build()
            .unwrap();
        let _server = server.join().unwrap();

        let name = format!("seriousx-file-actions-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        for (text, done) in [("mine", true), ("refused", false)] {
            fs::write(&path, text).unwrap();
            assert_eq!(trash(&bus, &path).unwrap(), done);
        }
        show_item(&bus, &path).unwrap();
        fs::remove_file(&path).unwrap();
        assert!(trash(&bus, &path).is_err(), "there is no such file");
        let url = file_url(&path);
        assert_eq!(*asked.lock().unwrap(), ["mine", "refused", &url]);
    }
}
