//! The library that the Android app loads (#267): Android calls
//! `android_main`, which runs the client. It is empty on other systems.

#[cfg(target_os = "android")]
use winit::platform::android::activity::AndroidApp;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    // The activity tells the client its folders before Android gets here.
    if seriousx_android_host::is_ready() {
        seriousx_app::phone::run(app);
    }
    // A process can have only one event loop of `winit`'s, so opening the
    // app again has to start another process.
    seriousx_android_host::close();
}
