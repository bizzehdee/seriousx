//! What the client asks of the Android app around it (#267). On a computer
//! each of these does nothing or is not offered, so that the rest of the
//! client needs no conditions.

/// Whether this is the Android app.
pub(crate) const IS_PHONE: bool = cfg!(target_os = "android");

/// The least height of the window in points. A phone is less high by its own
/// scale, and the screens would not fit.
const LEAST_HEIGHT: f64 = 540.0;

/// How much smaller than by the window's own `scale` the UI is drawn, for a
/// window of `size` in pixels. It changes with the window: a phone that is
/// turned can go from a strip to its whole screen (#271).
pub(crate) fn zoom(size: (u32, u32), scale: f64) -> f32 {
    if IS_PHONE { zoom_for(size, scale) } else { 1.0 }
}

fn zoom_for((width, height): (u32, u32), scale: f64) -> f32 {
    let points = f64::from(width.min(height)) / scale;
    if points <= 0.0 || points >= LEAST_HEIGHT {
        1.0
    } else {
        (points / LEAST_HEIGHT) as f32
    }
}

/// Opens the phone's keyboard, for the text field that has the focus.
pub(crate) fn ask_text() {
    #[cfg(target_os = "android")]
    seriousx_android_host::ask_text();
}

/// The events that put `text` in the text field with the focus, in place of
/// what it has.
pub(crate) fn typed(text: String) -> Vec<egui::Event> {
    let key = |key, modifiers, pressed| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    let all = egui::Modifiers::COMMAND;
    let none = egui::Modifiers::NONE;
    vec![
        key(egui::Key::A, all, true),
        key(egui::Key::A, all, false),
        key(egui::Key::Delete, none, true),
        key(egui::Key::Delete, none, false),
        egui::Event::Text(text),
    ]
}

#[cfg(target_os = "android")]
mod app {
    use std::sync::{Mutex, PoisonError};

    use winit::platform::android::activity::AndroidApp;

    static APP: Mutex<Option<AndroidApp>> = Mutex::new(None);

    /// Runs the client in `app`, until the user closes it.
    pub fn run(app: AndroidApp) {
        *APP.lock().unwrap_or_else(PoisonError::into_inner) = Some(app);
        crate::cli::run_on_phone();
    }

    /// The app that [`run`] was given.
    pub(crate) fn take() -> Option<AndroidApp> {
        APP.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}
#[cfg(target_os = "android")]
pub use app::run;
#[cfg(target_os = "android")]
pub(crate) use app::take;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_is_less_high_is_drawn_smaller() {
        assert_eq!(zoom_for((1920, 1080), 1.0), 1.0);
        // 1080 pixels at 2.5 for each point are 432 points.
        assert_eq!(zoom_for((2400, 1080), 2.5), 0.8);
        // A strip across an upright phone.
        assert_eq!(zoom_for((1080, 540), 2.5), 0.4);
        assert_eq!(zoom_for((0, 0), 2.5), 1.0);
    }

    #[test]
    fn a_typed_text_takes_the_place_of_the_old_one() {
        let context = egui::Context::default();
        let id = egui::Id::unique("field");
        let mut text = "old".to_owned();
        let mut frame = |events| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = context.run_ui(input, |ui| {
                ui.add(egui::TextEdit::singleline(&mut text).id(id))
                    .request_focus();
            });
            // Nothing is drawn, so its pictures are not needed.
            output.textures_delta.clear();
        };
        frame(Vec::new());
        frame(typed("new".to_owned()));
        frame(typed(String::new()));
        frame(typed("newer".to_owned()));
        assert_eq!(text, "newer");
    }
}
