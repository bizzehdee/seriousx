//! The calls into the activity, and the functions that it calls.

use std::{
    path::PathBuf,
    sync::{
        Mutex, MutexGuard, OnceLock, PoisonError,
        atomic::{AtomicU32, Ordering},
    },
};

use jni::{
    Env, EnvUnowned, JValue, JavaVM,
    errors::LogErrorAndDefault,
    jni_sig, jni_str,
    objects::{JClass, JObject, JString},
    refs::Global,
    signature::MethodSignature,
    strings::JNIStr,
    sys::{jboolean, jfloat, jint},
};

use crate::controllers::{self, AXES};

/// Where the app is: its folders, and the languages of the phone.
#[derive(Debug, Clone, Default)]
pub struct Place {
    /// The user's languages, such as `en-GB`, the one they like most first.
    pub languages: Vec<String>,
    /// Of the app alone: other apps cannot read it.
    pub files: PathBuf,
    /// The app's folders for videos and pictures, which the user can open.
    pub videos: Option<PathBuf>,
    pub pictures: Option<PathBuf>,
}

type Taker = Box<dyn Fn(String) + Send>;

static ACTIVITY: Mutex<Option<Global<JObject<'static>>>> = Mutex::new(None);
static PLACE: OnceLock<Place> = OnceLock::new();
static TEXT_TAKER: Mutex<Option<Taker>> = Mutex::new(None);

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the activity has started, which it does before the client.
pub fn is_ready() -> bool {
    PLACE.get().is_some()
}

/// Where the app is; empty before the activity has started.
pub fn place() -> Place {
    PLACE.get().cloned().unwrap_or_default()
}

/// Calls the activity's method `name`, which gives nothing back. The call
/// is dropped when there is no activity.
fn call(
    name: &JNIStr,
    signature: MethodSignature<'_, '_>,
    text: Option<&str>,
    values: &[JValue<'_>],
) {
    let activity = lock(&ACTIVITY);
    let Some(activity) = activity.as_ref() else {
        return;
    };
    let Ok(vm) = JavaVM::singleton() else {
        return;
    };
    // An exception of Java's is cleared as the thread lets go.
    let _ = vm.attach_current_thread(|env: &mut Env<'_>| -> jni::errors::Result<()> {
        match text {
            Some(text) => {
                let text = JString::from_str(env, text)?;
                env.call_method(activity, name, signature, &[JValue::Object(&text)])?;
            }
            None => {
                env.call_method(activity, name, signature, values)?;
            }
        }
        Ok(())
    });
}

/// Puts `text` on the clipboard.
pub fn copy_text(text: &str) {
    let signature = jni_sig!("(Ljava/lang/String;)V");
    call(jni_str!("copyText"), signature, Some(text), &[]);
}

/// Opens `address`, which the activity takes only when it is `https`, in
/// the user's browser.
pub fn open_link(address: &str) {
    let signature = jni_sig!("(Ljava/lang/String;)V");
    call(jni_str!("openLink"), signature, Some(address), &[]);
}

/// Opens the file at `path`, of the app's shared media, in the user's app
/// for its kind.
pub fn open_file(path: &str) {
    let signature = jni_sig!("(Ljava/lang/String;)V");
    call(jni_str!("openFile"), signature, Some(path), &[]);
}

/// Shows `text` in a dialog, and closes the app once the user has read it.
pub fn show_error(text: &str) {
    let signature = jni_sig!("(Ljava/lang/String;)V");
    call(jni_str!("showError"), signature, Some(text), &[]);
}

/// Closes the app, or lets the dialog of [`show_error`] do it.
pub fn close() {
    call(jni_str!("closeApp"), jni_sig!("()V"), None, &[]);
}

/// Keeps the screen on, or lets it turn off again.
pub fn keep_screen_on(on: bool) {
    let values = [JValue::Bool(on)];
    call(jni_str!("keepScreenOn"), jni_sig!("(Z)V"), None, &values);
}

/// Opens Android's keyboard to type a text, which goes to the function of
/// [`take_text_with`].
pub fn ask_text() {
    call(jni_str!("askText"), jni_sig!("()V"), None, &[]);
}

/// Gives each text that the user types to `take`.
pub fn take_text_with(take: impl Fn(String) + Send + 'static) {
    *lock(&TEXT_TAKER) = Some(Box::new(take));
}

/// Rumbles the controller `id` with its strong and weak motor, from 0 to 1:
/// on for `on` milliseconds and off for `off`, `times` times.
pub fn rumble(id: i32, (strong, weak): (f32, f32), on: u32, off: u32, times: u16) {
    let number = |value: u32| JValue::Int(i32::try_from(value).unwrap_or(i32::MAX));
    let values = [
        JValue::Int(id),
        JValue::Float(strong),
        JValue::Float(weak),
        number(on),
        number(off),
        JValue::Int(i32::from(times)),
    ];
    call(jni_str!("rumble"), jni_sig!("(IFFIII)V"), None, &values);
}

fn folder(text: &str) -> Option<PathBuf> {
    (!text.is_empty()).then(|| PathBuf::from(text))
}

/// The activity started. `languages` has commas between them.
#[unsafe(no_mangle)]
extern "system" fn Java_com_bizzeh_seriousx_MainActivity_nativeStarted<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    activity: JObject<'caller>,
    languages: JString<'caller>,
    files: JString<'caller>,
    videos: JString<'caller>,
    pictures: JString<'caller>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let text = |text: &JString<'_>, env: &Env<'_>| text.try_to_string(env);
        let languages = text(&languages, env)?;
        let place = Place {
            languages: languages.split(',').map(str::to_owned).collect(),
            files: PathBuf::from(text(&files, env)?),
            videos: folder(&text(&videos, env)?),
            pictures: folder(&text(&pictures, env)?),
        };
        *lock(&ACTIVITY) = Some(env.new_global_ref(&activity)?);
        // For TLS: Android checks the servers' certificates.
        rustls_platform_verifier::android::init_with_env(env, activity)?;
        // The folders of a process stay.
        let _ = PLACE.set(place);
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_bizzeh_seriousx_MainActivity_nativeDestroyed<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    *lock(&ACTIVITY) = None;
}

/// The pixels at each side, at the top and at the bottom that the menus keep
/// clear of, as the camera is there.
static KEPT_CLEAR: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];

/// The pixels at each side, at the top and at the bottom of the window that
/// the camera's strip takes. Both sides have the wider one's.
pub fn kept_clear() -> [u32; 3] {
    [0, 1, 2].map(|index| KEPT_CLEAR[index].load(Ordering::Relaxed))
}

/// The camera's strip changed, as when the phone is turned over.
#[unsafe(no_mangle)]
extern "system" fn Java_com_bizzeh_seriousx_MainActivity_nativeKeepClear<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    sides: jint,
    top: jint,
    bottom: jint,
) {
    for (kept, pixels) in KEPT_CLEAR.iter().zip([sides, top, bottom]) {
        kept.store(u32::try_from(pixels).unwrap_or(0), Ordering::Relaxed);
    }
}

/// The app left the screen.
#[unsafe(no_mangle)]
extern "system" fn Java_com_bizzeh_seriousx_MainActivity_nativeLetGo<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    controllers::let_go();
}

/// The user typed `text`.
#[unsafe(no_mangle)]
extern "system" fn Java_com_bizzeh_seriousx_MainActivity_nativeTyped<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    text: JString<'caller>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let text = text.try_to_string(env)?;
        if let Some(take) = lock(&TEXT_TAKER).as_ref() {
            take(text);
        }
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

/// A controller is connected. `battery` is below 0 when it is not known.
#[unsafe(no_mangle)]
extern "system" fn Java_com_bizzeh_seriousx_Controllers_nativeController<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    id: jint,
    name: JString<'caller>,
    rumbles: jboolean,
    battery: jint,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let name = name.try_to_string(env)?;
        let battery = u8::try_from(battery).ok().map(|percent| percent.min(100));
        controllers::known(id, name, rumbles, battery);
        Ok(())
    })
    .resolve::<LogErrorAndDefault>();
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_bizzeh_seriousx_Controllers_nativeControllerGone<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    id: jint,
) {
    controllers::gone(id);
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_bizzeh_seriousx_Controllers_nativeButton<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    id: jint,
    key: jint,
    down: jboolean,
) {
    controllers::change(id, |device| {
        if down {
            device.keys.insert(key)
        } else {
            device.keys.remove(&key)
        }
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_bizzeh_seriousx_Controllers_nativeAxes<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    id: jint,
    x: jfloat,
    y: jfloat,
    z: jfloat,
    rz: jfloat,
    hat_x: jfloat,
    hat_y: jfloat,
    left_trigger: jfloat,
    right_trigger: jfloat,
) {
    let axes: [f32; AXES] = [x, y, z, rz, hat_x, hat_y, left_trigger, right_trigger];
    controllers::change(id, |device| {
        let changed = device.axes != axes;
        device.axes = axes;
        changed
    });
}
