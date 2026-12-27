//! The app's window keeps the screen on.

use seriousx_android_host::keep_screen_on;

#[derive(Debug)]
pub(crate) struct Hold;

impl Hold {
    pub(crate) fn new() -> Self {
        keep_screen_on(true);
        Self
    }

    pub(crate) fn method(&self) -> &'static str {
        "the app's window"
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        keep_screen_on(false);
    }
}
