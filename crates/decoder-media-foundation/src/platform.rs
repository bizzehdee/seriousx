//! Media Foundation itself, which is loaded when it is first asked for. The
//! editions "N" of Windows come without it, and a program that names its
//! library in its header does not start there.

use std::{ffi::c_void, sync::OnceLock};

use libloading::os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library};
use windows::{
    Win32::{
        Media::MediaFoundation::{
            IMFDXGIDeviceManager, IMFMediaBuffer, IMFMediaType, IMFSample, MF_VERSION,
            MFSTARTUP_LITE,
        },
        System::Com::CoIncrementMTAUsage,
    },
    core::{HRESULT, Interface, Result},
};

type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Create = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
type CreateBuffer = unsafe extern "system" fn(u32, *mut *mut c_void) -> HRESULT;
type CreateManager = unsafe extern "system" fn(*mut u32, *mut *mut c_void) -> HRESULT;

/// The functions of `mfplat.dll` that the decoder needs.
pub(crate) struct Platform {
    media_type: Create,
    sample: Create,
    buffer: CreateBuffer,
    device_manager: CreateManager,
    /// Keeps the functions in memory.
    _library: Library,
}

/// Media Foundation, started for the life of the process, or why there is
/// none.
pub(crate) fn shared() -> std::result::Result<&'static Platform, String> {
    static SHARED: OnceLock<std::result::Result<Platform, String>> = OnceLock::new();
    SHARED
        .get_or_init(Platform::start)
        .as_ref()
        .map_err(Clone::clone)
}

impl Platform {
    fn start() -> std::result::Result<Self, String> {
        let missing = |_| "this Windows has no Media Foundation".to_owned();
        // SAFETY: the library is Windows' own, taken from its system folder
        // alone, and starting it has no conditions. Each function has the
        // type that `mfapi.h` declares, and `_library` outlives them all.
        unsafe {
            let library = Library::load_with_flags("mfplat.dll", LOAD_LIBRARY_SEARCH_SYSTEM32)
                .map_err(missing)?;
            let startup: Startup = *library.get(b"MFStartup\0").map_err(missing)?;
            let platform = Self {
                media_type: *library.get(b"MFCreateMediaType\0").map_err(missing)?,
                sample: *library.get(b"MFCreateSample\0").map_err(missing)?,
                buffer: *library.get(b"MFCreateMemoryBuffer\0").map_err(missing)?,
                device_manager: *library
                    .get(b"MFCreateDXGIDeviceManager\0")
                    .map_err(missing)?,
                _library: library,
            };
            // Threads that chose no apartment are in the multithreaded one
            // from here on, for the life of the process.
            CoIncrementMTAUsage().map_err(|error| format!("COM did not start: {error}"))?;
            startup(MF_VERSION, MFSTARTUP_LITE)
                .ok()
                .map_err(|error| format!("Media Foundation did not start: {error}"))?;
            Ok(platform)
        }
    }

    pub(crate) fn media_type(&self) -> Result<IMFMediaType> {
        // SAFETY: the function writes one new media type.
        unsafe { made(|to| (self.media_type)(to)) }
    }

    pub(crate) fn sample(&self) -> Result<IMFSample> {
        // SAFETY: the function writes one new sample.
        unsafe { made(|to| (self.sample)(to)) }
    }

    /// Memory of `length` bytes, with nothing in it yet.
    pub(crate) fn buffer(&self, length: u32) -> Result<IMFMediaBuffer> {
        // SAFETY: the function writes one new buffer.
        unsafe { made(|to| (self.buffer)(length, to)) }
    }

    /// What hands a Direct3D device to the decoder, and the number that sets
    /// the device.
    pub(crate) fn device_manager(&self) -> Result<(IMFDXGIDeviceManager, u32)> {
        let mut token = 0;
        // SAFETY: the function writes one new manager, and its number.
        let manager = unsafe { made(|to| (self.device_manager)(&mut token, to)) }?;
        Ok((manager, token))
    }
}

/// The object that `make` writes.
///
/// # Safety
///
/// When `make` succeeds it must have written a new object of the type `T`,
/// or null.
unsafe fn made<T: Interface>(make: impl FnOnce(*mut *mut c_void) -> HRESULT) -> Result<T> {
    let mut object = std::ptr::null_mut();
    make(&mut object).ok()?;
    if object.is_null() {
        return Err(windows::Win32::Foundation::E_POINTER.into());
    }
    // SAFETY: the caller says that this is a new object of the type, whose
    // one reference passes to the value here.
    Ok(unsafe { T::from_raw(object) })
}
