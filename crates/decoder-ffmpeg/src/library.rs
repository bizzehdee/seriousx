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

/// The newest FFmpeg of [`VERSIONS`] that loads.
fn load() -> Result<Ffmpeg, String> {
    for (avcodec, avutil) in VERSIONS {
        let Some((codec_library, util_library)) = open(avcodec, avutil) else {
            continue;
        };
        match functions(avcodec, avutil, codec_library, util_library) {
            Ok(ffmpeg) => return Ok(ffmpeg),
            Err(reason) => {
                tracing::info!(avcodec, %reason, "an FFmpeg was found but cannot be used");
            }
        }
    }
    Err("no FFmpeg 4.4 to 9.1 libraries were found".to_owned())
}

/// `avcodec` and `avutil` of the given majors, from the folders of `PATH`:
/// each absolute folder, in order, by full path. Their own dependencies are
/// looked for only in their folder and in System32, so that no library is
/// taken from the current folder or any other place a bare name would
/// search.
#[cfg(windows)]
fn open(avcodec: u32, avutil: u32) -> Option<(Library, Library)> {
    use libloading::os::windows::{
        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, Library as WindowsLibrary,
    };

    let (codec_name, util_name) = file_names(avcodec, avutil);
    let path = std::env::var_os("PATH")?;
    let folder = std::env::split_paths(&path)
        .filter(|folder| folder.is_absolute())
        .find(|folder| folder.join(&codec_name).is_file() && folder.join(&util_name).is_file())?;
    let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
    // SAFETY: loading a library runs its initialisation code. These are
    // FFmpeg's libraries, found by their full path in a folder of `PATH`
    // that the user installed them in; their dependencies come only from
    // that folder and System32.
    let load = |name: &str| unsafe { WindowsLibrary::load_with_flags(folder.join(name), flags) };
    let util = load(&util_name).ok()?;
    let codec = load(&codec_name).ok()?;
    Some((codec.into(), util.into()))
}

/// `avcodec` and `avutil` of the given majors, through the system's library
/// search, where an installed FFmpeg's libraries are.
#[cfg(not(windows))]
fn open(avcodec: u32, avutil: u32) -> Option<(Library, Library)> {
    let (codec_name, util_name) = file_names(avcodec, avutil);
    // SAFETY: loading a library runs its initialisation code. These are
    // the system's FFmpeg libraries, by their versioned names.
    let load = |name: &str| unsafe { Library::new(name) };
    let util = load(&util_name).ok()?;
    let codec = load(&codec_name).ok()?;
    Some((codec, util))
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
}
