use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The surface of the window, which a phone takes away while the app is not
/// on the screen, and gives anew when it comes back (#267). On a computer it
/// stays the same.
///
/// The window's thread changes it, and a renderer holds it while it draws,
/// so that no surface goes while it is drawn on.
#[derive(Debug, Clone)]
pub struct WindowSurface(Arc<Mutex<HeldSurface>>);

/// The surface at this moment.
#[derive(Debug)]
pub struct HeldSurface {
    /// None while the window has none.
    pub surface: Option<wgpu::Surface<'static>>,
    /// Another number after each change. A new surface has to be configured
    /// before it is drawn on.
    pub change: u64,
}

impl WindowSurface {
    pub fn new(surface: wgpu::Surface<'static>) -> Self {
        Self(Arc::new(Mutex::new(HeldSurface {
            surface: Some(surface),
            change: 0,
        })))
    }

    /// Holds the surface: a change waits until the guard goes.
    pub fn hold(&self) -> MutexGuard<'_, HeldSurface> {
        // The value is whole whatever a thread that panicked was doing.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Lets go of the surface, once nothing draws on it, and takes `surface`
    /// in its place.
    pub fn replace(&self, surface: Option<wgpu::Surface<'static>>) {
        let mut held = self.hold();
        held.surface = surface;
        held.change += 1;
    }
}
