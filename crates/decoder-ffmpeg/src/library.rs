//! FFmpeg's `avcodec` and `avutil` libraries, found and loaded at run time
//! from an FFmpeg the user has installed (T128). The client is built and
//! shipped without them.

use std::{
    ffi::{c_char, c_int, c_uint, c_void},
    sync::{Arc, OnceLock},
};

use libloading::Library;

/// The `avcodec` and `avutil` majors of FFmpeg 9.1 back to 4.4, newest
/// first, from each release's `version.h` (`docs/decisions/m9-ffmpeg-decoder.md`).
pub(crate) const VERSIONS: [(u32, u32); 6] =
    [(63, 61), (62, 60), (61, 59), (60, 58), (59, 57), (58, 56)];

/// The file names of `avcodec` major `avcodec` and `avutil` major `avutil`
/// on this system.
pub(crate) fn file_names(avcodec: u32, avutil: u32) -> (String, String) {
    if cfg!(windows) {
        (
            format!("avcodec-{avcodec}.dll"),
            format!("avutil-{avutil}.dll"),
        )
    } else {
        (
            format!("libavcodec.so.{avcodec}"),
            format!("libavutil.so.{avutil}"),
        )
    }
}

pub(crate) type FindDecoderByName = unsafe extern "C" fn(*const c_char) -> *const c_void;
pub(crate) type AllocContext3 = unsafe extern "C" fn(*const c_void) -> *mut c_void;
pub(crate) type Open2 = unsafe extern "C" fn(*mut c_void, *const c_void, *mut *mut c_void) -> c_int;
pub(crate) type SendPacket = unsafe extern "C" fn(*mut c_void, *const c_void) -> c_int;
pub(crate) type ReceiveFrame = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;
pub(crate) type FreeWith = unsafe extern "C" fn(*mut *mut c_void);
pub(crate) type Version = unsafe extern "C" fn() -> c_uint;
pub(crate) type Alloc = unsafe extern "C" fn() -> *mut c_void;
pub(crate) type PacketFromData = unsafe extern "C" fn(*mut c_void, *mut u8, c_int) -> c_int;
pub(crate) type Unref = unsafe extern "C" fn(*mut c_void);
pub(crate) type Malloc = unsafe extern "C" fn(usize) -> *mut c_void;
pub(crate) type Free = unsafe extern "C" fn(*mut c_void);
pub(crate) type PixFmtName = unsafe extern "C" fn(c_int) -> *const c_char;
pub(crate) type OptSet =
    unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, c_int) -> c_int;

/// The loaded libraries and the functions the decoder calls. Every
/// function has the same signature in FFmpeg 4.4 to 9.1.
pub(crate) struct Ffmpeg {
    pub(crate) avcodec_major: u32,
    pub(crate) avutil_major: u32,
    pub(crate) find_decoder_by_name: FindDecoderByName,
    pub(crate) alloc_context3: AllocContext3,
    pub(crate) open2: Open2,
    pub(crate) send_packet: SendPacket,
    pub(crate) receive_frame: ReceiveFrame,
    pub(crate) free_context: FreeWith,
    pub(crate) packet_alloc: Alloc,
    pub(crate) packet_free: FreeWith,
    pub(crate) packet_from_data: PacketFromData,
    pub(crate) packet_unref: Unref,
    pub(crate) frame_alloc: Alloc,
    pub(crate) frame_free: FreeWith,
    pub(crate) frame_unref: Unref,
    pub(crate) malloc: Malloc,
    pub(crate) free: Free,
    pub(crate) pix_fmt_name: PixFmtName,
    pub(crate) opt_set: OptSet,
    // The functions above point into these: they stay loaded as long as
    // this value lives.
    _avcodec: Library,
    _avutil: Library,
}

/// FFmpeg for the process: loaded once, at the first call; the reason when
/// none was found.
pub(crate) fn shared() -> Result<Arc<Ffmpeg>, String> {
    static LOADED: OnceLock<Result<Arc<Ffmpeg>, String>> = OnceLock::new();
    LOADED
        .get_or_init(|| {
            let loaded = load().map(Arc::new);
            match &loaded {
                Ok(ffmpeg) => tracing::info!(
                    avcodec = ffmpeg.avcodec_major,
                    avutil = ffmpeg.avutil_major,
                    "FFmpeg found"
                ),
                Err(reason) => tracing::info!(%reason, "FFmpeg not used"),
            }
            loaded
        })
        .clone()
}

/// The newest FFmpeg of [`VERSIONS`] that loads. When none does, the reason
/// of the newest one that was found but could not be used, if any.
fn load() -> Result<Ffmpeg, String> {
    let mut found_reason = None;
    for (avcodec, avutil) in VERSIONS {
        let reason = match open(avcodec, avutil) {
            Opened::None => continue,
            Opened::Unloadable(reason) => reason,
            Opened::Loaded(codec_library, util_library) => {
                match functions(avcodec, avutil, codec_library, util_library) {
                    Ok(ffmpeg) => return Ok(ffmpeg),
                    Err(reason) => reason,
                }
            }
        };
        let reason = format!("FFmpeg avcodec {avcodec} was found but cannot be used: {reason}");
        tracing::warn!(%reason, "an FFmpeg was found but cannot be used");
        found_reason.get_or_insert(reason);
    }
    Err(found_reason.unwrap_or_else(|| "no FFmpeg 4.4 to 9.1 libraries were found".to_owned()))
}

/// What [`open`] found for one version.
enum Opened {
    /// The files are not there.
    None,
    /// The files are there but none loads; why, without a path.
    #[cfg_attr(not(windows), allow(dead_code))]
    Unloadable(String),
    Loaded(Library, Library),
}

/// A loader error and its causes, one after another. On Windows this holds
/// no path: `libloading` names only the call, and the cause is the system's
/// message for the error code.
#[cfg_attr(not(windows), allow(dead_code))]
fn describe(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(next) = cause {
        text.push_str(": ");
        text.push_str(next.to_string().trim_end());
        cause = next.source();
    }
    text
}

/// `avcodec` and `avutil` of the given majors, from the folders of `PATH`:
/// each absolute folder, in order, by full path. Their own dependencies are
/// looked for only in their folder and in System32, so that no library is
/// taken from the current folder or any other place a bare name would
/// search.
#[cfg(windows)]
fn open(avcodec: u32, avutil: u32) -> Opened {
    let Some(path) = std::env::var_os("PATH") else {
        return Opened::None;
    };
    open_from(std::env::split_paths(&path), avcodec, avutil)
}

/// The first of `folders` whose `avcodec` and `avutil` of the given majors
/// load; the error of the first that holds both but does not load, when
/// none does.
#[cfg(windows)]
fn open_from(
    folders: impl Iterator<Item = std::path::PathBuf>,
    avcodec: u32,
    avutil: u32,
) -> Opened {
    use libloading::os::windows::{
        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, Library as WindowsLibrary,
    };

    let (codec_name, util_name) = file_names(avcodec, avutil);
    let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
    let mut first_error = None;
    for folder in folders.filter(|folder| folder.is_absolute()) {
        if !(folder.join(&codec_name).is_file() && folder.join(&util_name).is_file()) {
            continue;
        }
        if let Some(refusal) = [&codec_name, &util_name]
            .into_iter()
            .find_map(|name| wrong_architecture(&folder.join(name)))
        {
            first_error.get_or_insert(refusal);
            continue;
        }
        // SAFETY: loading a library runs its initialisation code. These are
        // FFmpeg's libraries, found by their full path in a folder of `PATH`
        // that the user installed them in; their dependencies come only from
        // that folder and System32.
        let load =
            |name: &str| unsafe { WindowsLibrary::load_with_flags(folder.join(name), flags) };
        match load(&util_name).and_then(|util| Ok((load(&codec_name)?, util))) {
            Ok((codec, util)) => return Opened::Loaded(codec.into(), util.into()),
            Err(error) => {
                first_error.get_or_insert_with(|| describe(&error));
            }
        }
    }
    first_error.map_or(Opened::None, Opened::Unloadable)
}

/// `avcodec` and `avutil` of the given majors, through the system's library
/// search, where an installed FFmpeg's libraries are.
/// The machine field of a Windows library's header (`IMAGE_FILE_HEADER`):
/// the `MZ` header gives the offset of `PE\0\0` at 0x3C, and the machine
/// follows it. `None` when the file is not a library of that form.
#[cfg(windows)]
fn pe_machine(file: &std::path::Path) -> Option<u16> {
    use std::io::{Read, Seek, SeekFrom};

    let mut file = std::fs::File::open(file).ok()?;
    let mut dos = [0_u8; 0x40];
    file.read_exact(&mut dos).ok()?;
    if &dos[..2] != b"MZ" {
        return None;
    }
    let offset = u32::from_le_bytes(dos[0x3C..0x40].try_into().ok()?);
    file.seek(SeekFrom::Start(u64::from(offset))).ok()?;
    let mut head = [0_u8; 6];
    file.read_exact(&mut head).ok()?;
    if &head[..4] != b"PE\0\0" {
        return None;
    }
    Some(u16::from_le_bytes([head[4], head[5]]))
}

/// The machine the client is built for, as [`pe_machine`] gives it.
#[cfg(windows)]
const CLIENT_MACHINE: u16 = if cfg!(target_arch = "x86_64") {
    0x8664
} else if cfg!(target_arch = "aarch64") {
    0xAA64
} else {
    0x014C
};

/// What a machine field names, in words for the user.
#[cfg(windows)]
fn machine_name(machine: u16) -> &'static str {
    match machine {
        0x014C => "32-bit x86",
        0x8664 => "64-bit x86",
        0xAA64 => "64-bit Arm",
        0x01C4 => "32-bit Arm",
        _ => "another kind of processor",
    }
}

/// The refusal of a library built for another processor than the client,
/// which Windows would not load; `None` when it matches, or when its header
/// cannot be read and the loader is left to tell.
#[cfg(windows)]
fn wrong_architecture(file: &std::path::Path) -> Option<String> {
    let machine = pe_machine(file)?;
    (machine != CLIENT_MACHINE).then(|| refusal(machine))
}

#[cfg(windows)]
fn refusal(machine: u16) -> String {
    let wanted = machine_name(CLIENT_MACHINE);
    if machine == 0x014C && CLIENT_MACHINE == 0x8664 {
        format!(
            "it is a 32-bit build, and SeriousX is {wanted}: install a 64-bit FFmpeg shared \
             build (\"win64\" and \"shared\" in its name) and put its bin folder on PATH"
        )
    } else {
        format!(
            "it is built for {}, and SeriousX for {wanted}: install an FFmpeg shared build \
             for {wanted} and put its bin folder on PATH",
            machine_name(machine)
        )
    }
}

/// A failed load is taken as "not installed": it is the usual sign of that
/// here, and the system's message can name a library's folder.
#[cfg(not(windows))]
fn open(avcodec: u32, avutil: u32) -> Opened {
    let (codec_name, util_name) = file_names(avcodec, avutil);
    // SAFETY: loading a library runs its initialisation code. These are
    // the system's FFmpeg libraries, by their versioned names.
    let load = |name: &str| unsafe { Library::new(name) };
    match load(&util_name).and_then(|util| Ok((load(&codec_name)?, util))) {
        Ok((codec, util)) => Opened::Loaded(codec, util),
        Err(_) => Opened::None,
    }
}

/// The functions, from libraries that `avcodec_version` confirms are of
/// major `avcodec`.
fn functions(avcodec: u32, avutil: u32, codec: Library, util: Library) -> Result<Ffmpeg, String> {
    // SAFETY: each symbol is looked up by its C name and given the type of
    // its declaration in FFmpeg's headers, which is the same in 4.4 to 9.1
    // (the T128 record). The pointers are kept with the libraries, so they
    // never outlive them.
    unsafe {
        macro_rules! symbol {
            ($library:expr, $name:literal) => {
                *$library
                    .get(concat!($name, "\0").as_bytes())
                    .map_err(|_| format!("{} is missing", $name))?
            };
        }
        let version: Version = symbol!(codec, "avcodec_version");
        let found = version() >> 16;
        if found != avcodec {
            return Err(format!("avcodec says it is major {found}, not {avcodec}"));
        }
        Ok(Ffmpeg {
            avcodec_major: avcodec,
            avutil_major: avutil,
            find_decoder_by_name: symbol!(codec, "avcodec_find_decoder_by_name"),
            alloc_context3: symbol!(codec, "avcodec_alloc_context3"),
            open2: symbol!(codec, "avcodec_open2"),
            send_packet: symbol!(codec, "avcodec_send_packet"),
            receive_frame: symbol!(codec, "avcodec_receive_frame"),
            free_context: symbol!(codec, "avcodec_free_context"),
            packet_alloc: symbol!(codec, "av_packet_alloc"),
            packet_free: symbol!(codec, "av_packet_free"),
            packet_from_data: symbol!(codec, "av_packet_from_data"),
            packet_unref: symbol!(codec, "av_packet_unref"),
            frame_alloc: symbol!(util, "av_frame_alloc"),
            frame_free: symbol!(util, "av_frame_free"),
            frame_unref: symbol!(util, "av_frame_unref"),
            malloc: symbol!(util, "av_malloc"),
            free: symbol!(util, "av_free"),
            pix_fmt_name: symbol!(util, "av_get_pix_fmt_name"),
            opt_set: symbol!(util, "av_opt_set"),
            _avcodec: codec,
            _avutil: util,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_avutil_is_two_majors_below_its_avcodec() {
        for (avcodec, avutil) in VERSIONS {
            assert_eq!(avcodec - avutil, 2, "{avcodec}");
        }
        assert_eq!(VERSIONS.first(), Some(&(63, 61)));
        assert_eq!(VERSIONS.last(), Some(&(58, 56)));
    }

    #[test]
    fn the_file_names_are_those_of_the_system() {
        let (codec, util) = file_names(61, 59);
        if cfg!(windows) {
            assert_eq!(
                (codec.as_str(), util.as_str()),
                ("avcodec-61.dll", "avutil-59.dll")
            );
        } else {
            assert_eq!(
                (codec.as_str(), util.as_str()),
                ("libavcodec.so.61", "libavutil.so.59")
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn files_that_do_not_load_give_the_reason_without_the_folder() {
        let folder = std::env::temp_dir().join(format!("seriousx-b20-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (codec, util) = file_names(63, 61);
        std::fs::write(folder.join(&codec), b"not a library").unwrap();
        std::fs::write(folder.join(&util), b"not a library").unwrap();

        let opened = open_from(
            [std::path::PathBuf::from("relative"), folder.clone()].into_iter(),
            63,
            61,
        );
        std::fs::remove_dir_all(&folder).unwrap();

        let Opened::Unloadable(reason) = opened else {
            panic!("expected the files to be found and not loaded");
        };
        assert!(reason.contains("LoadLibraryExW"), "{reason}");
        assert!(reason.contains("os error"), "{reason}");
        assert!(!reason.contains(&*folder.to_string_lossy()), "{reason}");
        assert!(!reason.contains("seriousx-b20"), "{reason}");
    }

    /// The start of a Windows library built for `machine`: enough for
    /// [`pe_machine`], not for the loader.
    #[cfg(windows)]
    fn library_head(machine: u16) -> Vec<u8> {
        let mut bytes = vec![0_u8; 0x80];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[0x3C..0x40].copy_from_slice(&0x40_u32.to_le_bytes());
        bytes[0x40..0x44].copy_from_slice(b"PE\0\0");
        bytes[0x44..0x46].copy_from_slice(&machine.to_le_bytes());
        bytes
    }

    #[cfg(windows)]
    #[test]
    fn a_32_bit_ffmpeg_is_refused_with_what_to_install() {
        let folder = std::env::temp_dir().join(format!("seriousx-b20-x86-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (codec, util) = file_names(63, 61);
        std::fs::write(folder.join(&codec), library_head(0x014C)).unwrap();
        std::fs::write(folder.join(&util), library_head(0x014C)).unwrap();

        let opened = open_from([folder.clone()].into_iter(), 63, 61);
        std::fs::remove_dir_all(&folder).unwrap();

        let Opened::Unloadable(reason) = opened else {
            panic!("expected a 32-bit FFmpeg to be refused");
        };
        if cfg!(target_arch = "x86_64") {
            assert!(reason.contains("32-bit build"), "{reason}");
            assert!(reason.contains("install a 64-bit FFmpeg"), "{reason}");
        }
        assert!(!reason.contains("seriousx-b20"), "{reason}");
    }

    #[cfg(windows)]
    #[test]
    fn the_client_is_built_for_the_machine_it_checks_for() {
        let own = std::env::current_exe().unwrap();
        assert_eq!(pe_machine(&own), Some(CLIENT_MACHINE));
        assert_eq!(wrong_architecture(&own), None);
    }

    #[cfg(windows)]
    #[test]
    fn folders_without_the_files_give_nothing() {
        let opened = open_from([std::env::temp_dir()].into_iter(), 63, 61);
        assert!(matches!(opened, Opened::None));
    }
}
