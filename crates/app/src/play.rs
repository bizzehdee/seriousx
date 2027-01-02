//! The window: for the `play` subcommand, the video of a console or the
//! test pattern; for the UI, its screens.
//!
//! The window thread handles only window events, and turns them into `egui`
//! input. A draw thread, started when the window opens, holds the GPU
//! set-up, the decoder, the renderer, the UI and the network, so that each
//! frame goes from the transport to the decoder to the renderer with no
//! queue between them (docs/decisions/m7-ui-structure.md).

use std::{
    borrow::Cow,
    collections::VecDeque,
    error::Error,
    future::Future,
    io::{self, Write},
    path::{Path, PathBuf},
    pin::Pin,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime},
};

use seriousx_audio::{AudioDecoder, AudioOutput, CatchUp};
use seriousx_auth::{AuthError, AuthState, DeviceCode, Offering, TokenManager};
use seriousx_core::{
    ConnectionFigures, EncodedAudioPacket, EncodedVideoFrame, GraphicsContext, PresentMode,
    RenderError, Renderer, SLOW_PRESENT_STEP, ScalingFilter, TransportError, ViewMode,
    WindowSurface,
};
use seriousx_desktop_notifications::Notifier;
use seriousx_input::{
    ButtonMaps, DeviceChoice, GamepadChange, Gamepads, MouseButton as PadMouseButton, PadInput,
    PadMap, Rumble, WindowInput,
};
use seriousx_pipeline::{
    DataRate, Decoded, DelayMeter, GraphicsError, RecoveringDecoder, RecoveryError, SelectionError,
};
use seriousx_signalling::{KEEPALIVE_INTERVAL, Queue, SignallingClient, SignallingError};
use seriousx_transport::{KEYFRAME_INTERVAL, ReceiveBuffer, WebRtcTransport};
use tokio::{
    runtime::Runtime,
    sync::{mpsc, oneshot, watch},
};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    error::{EventLoopError, OsError},
    event::{DeviceEvent, DeviceId, ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    keyboard::PhysicalKey,
    window::{Window, WindowAttributes, WindowId},
};

use crate::{
    account_menu::{AccountAction, AccountMenu},
    accounts::{AccountId, Accounts},
    battery::{self, BatteryCell, BatteryFollow, LowNotice},
    button_reader::{self, ButtonReader, next_told, read_buttons},
    capture_work::CaptureWork,
    cloud_art::{ArtFetch, CloudArtStore},
    cloud_error,
    cloud_library::{self, CloudGame, CloudLibrary, CloudLibraryError},
    combo_watch::{self, ComboEvent, ComboWatch, ControllerMode},
    config::{
        self, EndCombination, EndHold, Profiles, RelayPort, ReplaySeconds, SessionStart, Volume,
    },
    config_edit::{self, SaveError, Settings},
    connection_watch::ConnectionWatch,
    console_capture_work::{self, ConsoleCaptureWork},
    console_command::{CommandError, ConsoleCommands},
    console_drives::Drive,
    console_install::Download,
    console_library::Game,
    console_power::{self, Power, PowerRequests},
    console_uninstall::UninstallError,
    controller_access,
    controller_hold::ControllerHold,
    controller_list::ControllerList,
    decode_thread::{DecodeThread, Outcome},
    delay_overlay,
    folder_chooser::{FolderPick, next_pick, pick_folder},
    friends::{self, Friend},
    friends_view::FriendsView,
    game_art::{GameArt, Picture},
    game_progress::{self, GameProgress},
    game_shortcut::GameShortcuts,
    input_delay::InputDelayMeter,
    key_bindings::{
        Binding, Capture, CaptureStep, ClientAction, KeyBindings, KeyUse, KeyWatch, pad_key_name,
    },
    keyboard_mouse_window::{Form, WindowKeyboardMouse},
    last_console,
    library::{self, Library, LibraryError},
    library_store::LibraryStore,
    library_view::{LibraryView, Overlay, Tab},
    live_session::{
        self, Ending, FIGURES_INTERVAL, FrameSink, GamepadChannel, LiveError, LiveOptions,
        Received, Stage, Wants,
    },
    loading,
    mode_notice::ModeNotice,
    notices::{self, FriendsOnline},
    overlay_log::{Figures, OverlayLog},
    owned_library::{OwnedGame, OwnedLibrary},
    performance::{FrameFigures, PerformanceMeter, SoundReport},
    phone,
    platform_output::{self, SystemClipboard},
    play_history,
    profile::{self, GameSettings},
    question::Question,
    reconnect::{self, Reconnect},
    recording::{self, Recorder},
    recording_badge,
    relay::Relay,
    release_check,
    remote_pictures::{PictureFetch, PictureName},
    replay::Replay,
    save_notice::{self, SaveNotice},
    screens::{self, Action, ConsoleEntry, Ended, Job, Notes, PickerStage, SignInStage, UiScreen},
    screenshot::{self, Screenshots},
    session::{self, AskConsole, SessionError},
    session_achievements::SessionAchievements,
    session_end,
    session_progress::{Progress, QueueWait},
    session_settings::{Closed, SessionSettings},
    setting_effect,
    settings_screen::{InputPick, Offered, SettingsAction, SettingsDraft},
    sound_level::SoundLevel,
    stall_watch::StallWatch,
    store_country::StoreCountry,
    store_work::{self, StoreWork},
    stored_sign_in::{self, StoredSignInError},
    stream_bar::{self, BarAction, BarState, StreamBar},
    text::{self, Language},
    theme,
    title_hub::TitleHub,
    title_info::TitleInfo,
    ui_draw::UiDraw,
    ui_pad::{self, Nav, NavRepeat, UiPad},
    window_mode::{ModeSwitch, WindowMode},
    window_title,
    xbox_api::{ApiError, XboxApi},
};

/// The decoder that ignores its input, and so needs no console.
const TEST_PATTERN: &str = "test-pattern";

/// The application ID on Wayland and the class on X11.
#[cfg(target_os = "linux")]
const APPLICATION_ID: &str = "com.bizzeh.seriousx";

/// The size of the window's icon on X11.
#[cfg(target_os = "linux")]
const LINUX_ICON_SIZE: u32 = 64;

/// The instance name on X11: the program's name.
#[cfg(target_os = "linux")]
const PROGRAM_NAME: &str = "seriousx";
const WINDOW_SIZE: LogicalSize<f64> = LogicalSize::new(1280.0, 720.0);
/// The rate at which the test pattern is fed: 60 frames per second.
const TEST_FRAME_INTERVAL: Duration = Duration::from_nanos(16_666_667);
/// Why the screen is kept awake, as the system may show it to the user.
const KEEP_AWAKE_REASON: &str = "Playing on an Xbox console";
/// How long the notice of a game that did not start shows (#212).
const LAUNCH_NOTICE_FOR: Duration = Duration::from_secs(5);
/// How long the notice of an unlocked achievement shows (#260).
const ACHIEVEMENT_NOTICE_FOR: Duration = Duration::from_secs(8);

/// Where a session runs.
#[derive(Clone, Copy)]
enum Target<'a> {
    /// On the console of this name or server ID, or else on the account's
    /// only one or as asked.
    Console(Option<&'a str>, Option<AskConsole<'a>>),
    /// In the cloud, with this game.
    Cloud(&'a CloudGame),
}

/// What `play` shows and how.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayOptions {
    /// The only decoder to try. Without it, the selection decides.
    pub decoder: Option<String>,
    /// The only renderer to try. Without it, the selection decides.
    pub renderer: Option<String>,
    pub present_mode: PresentMode,
    /// How the picture is scaled to the window.
    pub scaling_filter: ScalingFilter,
    /// How the picture is placed in the window (#269).
    pub view_mode: ViewMode,
    /// How the sound catches up when it is late.
    pub audio_catch_up: CatchUp,
    /// The socket's receive buffer that the transport asks for (#194).
    pub receive_buffer: ReceiveBuffer,
    /// The port of the relay to OBS, when each session relays the stream
    /// (#206).
    pub relay: Option<RelayPort>,
    /// The length of the instant replay, when each session keeps one
    /// (#207).
    pub replay: Option<ReplaySeconds>,
    /// Measures the delay from each press of A to its input packet, and
    /// reports it when each session ends (T151).
    pub measure_input_delay: bool,
    /// Measures the performance figures of the optimisation pass, and
    /// reports them when each session ends (T153).
    pub measure: bool,
    /// For the recovery test: the decoder fails this often (T97).
    pub force_decoder_error: Option<Duration>,
    /// The name or the server ID of the console. Without it the account
    /// must have one console.
    pub console: Option<String>,
    /// The name or the product ID of the game to launch once connected
    /// (#212).
    pub game: Option<String>,
    /// The cloud game to play, by its name or product ID, in place of a
    /// session on a console (#236).
    pub cloud_game: Option<String>,
    /// How long to wait for the session, and for each answer of the console
    /// while connecting.
    pub timeout: Duration,
    /// Which controller to follow.
    pub input: DeviceChoice,
    /// The folder of a recording's default name. Without it, the Videos
    /// folder.
    pub recordings_folder: Option<PathBuf>,
    /// The folder screenshots go to. Without it, the Pictures folder
    /// (#208).
    pub screenshots_folder: Option<PathBuf>,
    /// The controller combination that opens the stream bar for the
    /// controller and then ends a session started from the UI (#210).
    pub end_combination: EndCombination,
    /// How long the combination is held before the session ends (#239).
    pub end_hold: EndHold,
    /// Whether a console is turned off after a session that the user ended
    /// (#211).
    pub turn_off_after: bool,
    /// The volume the sound is played at (#215).
    pub volume: Volume,
    /// Whether the sound is muted while the window is not focused (#215).
    pub mute_unfocused: bool,
    /// Whether the poor connection warning is turned off (#216).
    pub connection_warning_off: bool,
    /// Whether a notice tells of an unlocked achievement (#260).
    pub achievement_notice: bool,
    /// The window's language; none for the system's (#243).
    pub(crate) language: Option<Language>,
    /// The client's own keys.
    pub keys: KeyBindings,
    /// The controllers' button mappings, by controller name.
    pub button_maps: ButtonMaps,
    /// The virtual pad's mapping, used when it is the input device (#202).
    pub virtual_pad: PadMap,
    /// The settings of each game, by title ID (#214).
    pub profiles: Profiles,
    /// When the console picker starts a session by itself.
    pub session_start: SessionStart,
}

/// What the sign-in of one account gives: the token manager and the clients
/// of the streaming service.
pub struct SignedIn {
    pub manager: Arc<TokenManager>,
    pub client: SignallingClient,
    /// The client of Xbox Cloud Gaming (#234).
    pub cloud: SignallingClient,
    /// The folder of what is kept of the account, if there is one.
    pub folder: Option<PathBuf>,
}

/// Makes the clients of an account, for a start or a switch (#286).
pub type Connect =
    Box<dyn Fn(&Accounts, &AccountId) -> Result<SignedIn, Box<dyn Error + Send + Sync>> + Send>;

/// The accounts, the way to use one, and the runtime that drives them.
pub struct Start {
    pub accounts: Accounts,
    pub connect: Connect,
    pub runtime: Runtime,
}

/// Prepares the sign-in on the stream thread. It is not called for the
/// test pattern, which needs no console.
pub type SignIn = Box<dyn FnOnce() -> Result<Start, Box<dyn Error + Send + Sync>> + Send>;

/// Why a frame could not be shown.
#[derive(Debug, thiserror::Error)]
pub enum StreamFault {
    #[error(transparent)]
    Recovery(#[from] RecoveryError),
    #[error("a frame could not be shown")]
    Render(#[from] RenderError),
    /// The decode thread ended without saying why: it panicked.
    #[error("the decode thread stopped")]
    DecodeThread,
}

/// Why `play` ended with an error.
#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    #[error("the window system could not be reached")]
    EventLoop(#[source] EventLoopError),
    #[error("the window could not be opened")]
    Window(#[source] OsError),
    #[error("the window gives no surface to draw on")]
    Surface(#[source] wgpu::CreateSurfaceError),
    #[error("the stream could not start")]
    Runtime(#[source] io::Error),
    #[error("the client could not start")]
    Setup(#[source] Box<dyn Error + Send + Sync>),
    #[error(transparent)]
    StoredSignIn(#[from] StoredSignInError),
    #[error("the connection could not start")]
    Transport(#[source] TransportError),
    #[error(transparent)]
    Graphics(#[from] GraphicsError),
    #[error(transparent)]
    Selection(#[from] SelectionError),
    #[error(transparent)]
    Stream(#[from] StreamFault),
    #[error(transparent)]
    Live(#[from] LiveError<StreamFault>),
    /// A session in the cloud failed (#235).
    #[error("the cloud session failed")]
    Cloud(#[source] Box<PlayError>),
    #[error("the video thread ended without a result")]
    StreamThreadLost,
    #[error(transparent)]
    Library(#[from] LibraryError),
    #[error(transparent)]
    CloudLibrary(#[from] CloudLibraryError),
}

/// Opens the window and shows the video until the window is closed.
pub fn play(options: PlayOptions, sign_in: SignIn) -> Result<(), PlayError> {
    run_window(options, sign_in, Mode::Play)
}

/// Opens the UI: the window checks the stored sign-in and shows the
/// screen that follows from it.
pub fn open_ui(options: PlayOptions, sign_in: SignIn) -> Result<(), PlayError> {
    run_window(options, sign_in, Mode::Screens)
}

/// What the window is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// The `play` subcommand: straight to a session, or the test pattern.
    Play,
    /// The UI's screens.
    Screens,
}

fn run_window(options: PlayOptions, sign_in: SignIn, mode: Mode) -> Result<(), PlayError> {
    let mut event_loop = EventLoop::<ToWindow>::with_user_event();
    #[cfg(target_os = "android")]
    if let Some(app) = phone::take() {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        event_loop.with_android_app(app);
    }
    let event_loop = event_loop.build().map_err(PlayError::EventLoop)?;
    text::show_in(Language::wanted(options.language));
    let keys = options.keys;
    let mut app = PlayWindow {
        start: Some((options, sign_in, mode)),
        proxy: event_loop.create_proxy(),
        window: None,
        drawn_on: None,
        touched: false,
        state: Arc::new(WindowState::default()),
        stop: None,
        worker: None,
        error: None,
        keyboard_mouse: None,
        egui: None,
        clipboard: Default::default(),
        modes: None,
        keys,
        watch: KeyWatch::default(),
        capture: None,
    };
    event_loop.run_app(&mut app).map_err(PlayError::EventLoop)?;
    if let Some(worker) = app.worker.take() {
        // The stream thread has sent its result, or panicked; either way it
        // is finished or about to be.
        let _ = worker.join();
    }
    app.error.map_or(Ok(()), Err)
}

/// What the draw thread sends to the window thread.
enum ToWindow {
    /// The draw thread's result: the window closes.
    Ended(Result<(), PlayError>),
    /// What the UI asks of the window: copies, links and the pointer's
    /// shape.
    Output(Box<egui::PlatformOutput>),
    /// The running title's name or ID for the window's title; none when no
    /// title is known.
    Title(Option<String>),
    /// The window mode that the settings saved.
    SetMode(WindowMode),
    /// Where the window's keyboard and mouse go, and in what form, after
    /// the settings changed the input device; none when they no longer go
    /// to the console.
    KeyboardMouse(Option<(mpsc::UnboundedSender<WindowInput>, Form)>),
    /// The client's own keys that the settings saved.
    SetKeys(KeyBindings),
    /// A text that the user typed on the phone's keyboard.
    #[cfg_attr(not(target_os = "android"), expect(dead_code))]
    Typed(String),
    /// The first frame is presented: the window, hidden until then on
    /// Windows, shows (B17).
    Show,
}

struct PlayWindow {
    start: Option<(PlayOptions, SignIn, Mode)>,
    proxy: EventLoopProxy<ToWindow>,
    window: Option<Arc<Window>>,
    /// The window's surface, and what gives another.
    drawn_on: Option<(wgpu::Instance, WindowSurface)>,
    /// Whether the last press was a finger's.
    touched: bool,
    state: Arc<WindowState>,
    stop: Option<oneshot::Sender<()>>,
    worker: Option<JoinHandle<()>>,
    error: Option<PlayError>,
    /// The keyboard and mouse, when the input device setting chooses them.
    keyboard_mouse: Option<WindowKeyboardMouse>,
    /// The window's input for the UI, and the way to the draw thread.
    egui: Option<EguiInput>,
    /// Where the UI's copies go.
    clipboard: SystemClipboard,
    /// The window's mode, which a key changes; set when the window opens.
    modes: Option<ModeSwitch>,
    /// The client's own keys, and the key events that make them act.
    keys: KeyBindings,
    watch: KeyWatch,
    /// A binding being set by pressing it, for the settings screen.
    capture: Option<Capture>,
}

/// Turns the window's events into `egui` input for the draw thread.
struct EguiInput {
    state: egui_winit::State,
    to_draw: mpsc::UnboundedSender<egui::RawInput>,
}

impl PlayWindow {
    /// Takes the window's `size` and `scale`, and draws the UI of `context`
    /// to fit them.
    fn fit_ui(&self, context: &egui::Context, size: PhysicalSize<u32>, scale: f64) {
        let zoom = phone::zoom((size.width, size.height), scale);
        self.state.set_size(size.width, size.height);
        self.state.set_scale(scale * f64::from(zoom));
        if phone::IS_PHONE {
            context.set_zoom_factor(zoom);
        }
    }

    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<(), PlayError> {
        let Some((options, sign_in, mode)) = self.start.take() else {
            return Ok(());
        };
        let window = Arc::new(
            event_loop
                .create_window(window_attributes())
                .map_err(PlayError::Window)?,
        );
        let modes = ModeSwitch::new(event_loop, WINDOW_SIZE);
        modes.apply(&window);
        self.state.set_mode(modes.mode(), modes.exclusive_offered());
        self.modes = Some(modes);
        let context = theme::new_context();
        self.fit_ui(&context, window.inner_size(), window.scale_factor());
        // The overlay starts hidden; its key shows it (T143).
        // Made here: on Windows, `winit` gives the window's handle only on
        // the window's own thread.
        let instance = seriousx_pipeline::create_instance();
        let surface = instance
            .create_surface(Arc::clone(&window))
            .map_err(PlayError::Surface)?;
        let surface = WindowSurface::new(surface);
        self.drawn_on = Some((instance.clone(), surface.clone()));
        #[cfg(target_os = "android")]
        {
            let proxy = self.proxy.clone();
            seriousx_android_host::take_text_with(move |text| {
                let _ = proxy.send_event(ToWindow::Typed(text));
            });
        }
        let (to_draw, inputs) = mpsc::unbounded_channel();
        self.egui = Some(EguiInput {
            state: egui_winit::State::new(
                context.clone(),
                egui::ViewportId::ROOT,
                window.as_ref(),
                Some(window.scale_factor() as f32),
                None,
                None,
            ),
            to_draw,
        });
        let (stop, stopped) = oneshot::channel();
        let keyboard_mouse = window_form(&options.input).map(|form| {
            let (sender, receiver) = mpsc::unbounded_channel();
            self.keyboard_mouse = Some(WindowKeyboardMouse::new(sender, form));
            receiver
        });
        let worker = Stream {
            window: Arc::clone(&window),
            instance,
            surface,
            state: Arc::clone(&self.state),
            options,
            sign_in,
            stopped,
            keyboard_mouse,
            mode,
            context,
            inputs,
            proxy: self.proxy.clone(),
        };
        let guard = EndGuard {
            proxy: Some(self.proxy.clone()),
        };
        self.worker = Some(
            std::thread::Builder::new()
                .name("seriousx draw".to_owned())
                .spawn(move || guard.send(worker.run()))
                .map_err(PlayError::Runtime)?,
        );
        self.window = Some(window);
        self.stop = Some(stop);
        Ok(())
    }
}

impl ApplicationHandler<ToWindow> for PlayWindow {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            self.came_back();
            return;
        }
        if let Err(error) = self.open(event_loop) {
            self.error = Some(error);
            event_loop.exit();
        }
    }

    /// The phone takes the window away, and what is drawn on it with it.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        tracing::info!("the app left the screen");
        self.state.away.send_replace(true);
        if let Some((_, surface)) = &self.drawn_on {
            surface.replace(None);
        }
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match &event {
            WindowEvent::Touch(_) => self.touched = true,
            WindowEvent::MouseInput { .. } | WindowEvent::KeyboardInput { .. } => {
                self.touched = false;
            }
            _ => {}
        }
        // While a binding is being set, its keys are neither the UI's, nor
        // the client's actions, nor the console's.
        if self.capture_key(&event) {
            return;
        }
        let response = match (&mut self.egui, &self.window) {
            (Some(egui), Some(window)) => egui.state.on_window_event(window, &event),
            _ => egui_winit::EventResponse::default(),
        };
        let repaint = response.repaint;
        let typing = self
            .egui
            .as_ref()
            .is_some_and(|egui| egui.state.egui_ctx().text_edit_focused());
        let settings_open = self.state.settings_open.load(Ordering::Relaxed);
        let route = match &event {
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } => route_press(Press::Click, response.consumed, typing, settings_open),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                route_press(Press::Key, response.consumed, typing, settings_open)
            }
            _ => Route::ClientAndConsole,
        };
        if route != Route::Ui {
            self.handle(event, route == Route::ClientAndConsole);
        }
        if let Some(input) = &self.keyboard_mouse {
            self.state
                .pointer_held
                .store(input.is_held(), Ordering::Relaxed);
        }
        // After `handle`, so that the draw thread sees the window's new size
        // and scale with the input.
        if repaint && let (Some(egui), Some(window)) = (&mut self.egui, &self.window) {
            // The draw thread has gone when the window is closing.
            let _ = egui.to_draw.send(egui.state.take_egui_input(window));
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let (DeviceEvent::MouseMotion { delta }, Some(input)) = (event, &mut self.keyboard_mouse)
        {
            input.motion(delta);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, message: ToWindow) {
        match message {
            ToWindow::Ended(result) => {
                if let Err(error) = result {
                    self.error = Some(error);
                }
                event_loop.exit();
            }
            ToWindow::Output(mut output) => {
                let clipboard = &mut self.clipboard;
                output.commands =
                    platform_output::take_commands(std::mem::take(&mut output.commands), |text| {
                        clipboard.copy(text)
                    });
                // A finger chose a text field.
                if output.ime.is_some() && std::mem::take(&mut self.touched) {
                    phone::ask_text();
                }
                if let (Some(egui), Some(window)) = (&mut self.egui, &self.window) {
                    egui.state.handle_platform_output(window, *output);
                }
            }
            ToWindow::Typed(text) => {
                if let (Some(egui), Some(window)) = (&mut self.egui, &self.window) {
                    let input = egui.state.egui_input_mut();
                    input.events.extend(phone::typed(text));
                    let _ = egui.to_draw.send(egui.state.take_egui_input(window));
                }
            }
            ToWindow::SetMode(mode) => {
                if let (Some(modes), Some(window)) = (&mut self.modes, &self.window) {
                    modes.set(mode, window);
                    self.state.set_mode(modes.mode(), modes.exclusive_offered());
                }
            }
            ToWindow::KeyboardMouse(to) => {
                // The old form's keys and pointer are let go first.
                if let (Some(mut input), Some(window)) = (self.keyboard_mouse.take(), &self.window)
                {
                    input.release_all(window.as_ref());
                }
                self.state.pointer_held.store(false, Ordering::Relaxed);
                if let Some((sender, form)) = to {
                    self.keyboard_mouse = Some(WindowKeyboardMouse::new(sender, form));
                }
            }
            ToWindow::SetKeys(keys) => {
                self.keys = keys;
                self.watch.clear();
            }
            ToWindow::Show => {
                if let Some(window) = &self.window {
                    window.set_visible(true);
                }
            }
            ToWindow::Title(title) => {
                if let Some(window) = &self.window {
                    window.set_title(&window_title::text(title.as_deref()));
                }
            }
        }
    }
}

impl PlayWindow {
    /// The phone gives the window back, with another surface.
    fn came_back(&mut self) {
        tracing::info!("the app is on the screen again");
        if let (Some((instance, surface)), Some(window)) = (&self.drawn_on, &self.window) {
            match instance.create_surface(Arc::clone(window)) {
                Ok(new) => surface.replace(Some(new)),
                Err(error) => tracing::error!(%error, "the window gives no surface"),
            }
            let size = window.inner_size();
            self.state.set_size(size.width, size.height);
        }
        self.state.away.send_replace(false);
        if let (Some(egui), Some(window)) = (&mut self.egui, &self.window) {
            // An input wakes the draw thread.
            let _ = egui.to_draw.send(egui.state.take_egui_input(window));
        }
    }

    /// Does the client's `action`, which its key made act.
    fn act(&mut self, action: ClientAction) {
        let Some(window) = &self.window else {
            return;
        };
        match action {
            ClientAction::NextWindowMode => {
                if let Some(modes) = &mut self.modes {
                    modes.switch(window);
                    self.state.set_mode(modes.mode(), modes.exclusive_offered());
                }
            }
            ClientAction::LetGoPointer => {
                if let Some(input) = &mut self.keyboard_mouse {
                    input.release_all(window.as_ref());
                }
            }
            ClientAction::ShowOverlay => {
                self.state.overlay_shown.fetch_xor(true, Ordering::Relaxed);
            }
            ClientAction::SaveReplay => {
                self.state.save_replay.store(true, Ordering::Relaxed);
            }
            ClientAction::SaveScreenshot => {
                self.state.save_screenshot.store(true, Ordering::Relaxed);
            }
            ClientAction::Mute => {
                tracing::info!("the mute's key was pressed");
                self.state.muted.fetch_xor(true, Ordering::Relaxed);
            }
        }
    }

    /// Gives `event` to the setting of a binding, while the settings screen
    /// sets one. True when the event was taken. The end, a binding or a
    /// cancel, goes to the draw thread with an input that wakes it.
    fn capture_key(&mut self, event: &WindowEvent) -> bool {
        if self.state.capturing_pad.load(Ordering::Relaxed) {
            return self.capture_pad_input(event);
        }
        if !self.state.capturing.load(Ordering::Relaxed) {
            self.capture = None;
            return false;
        }
        let step = match event {
            WindowEvent::KeyboardInput { event, .. } => match event.physical_key {
                PhysicalKey::Code(key) => self.capture.get_or_insert_default().key(
                    key,
                    event.state == ElementState::Pressed,
                    event.repeat,
                ),
                PhysicalKey::Unidentified(_) => CaptureStep::Waiting,
            },
            WindowEvent::Focused(false) => CaptureStep::Cancelled,
            _ => return false,
        };
        let binding = match step {
            CaptureStep::Waiting => return true,
            CaptureStep::Done(binding) => Some(binding),
            CaptureStep::Cancelled => None,
        };
        self.capture = None;
        self.state.end_capture(binding);
        if let (Some(egui), Some(window)) = (&mut self.egui, &self.window) {
            // The draw thread has gone when the window is closing.
            let _ = egui.to_draw.send(egui.state.take_egui_input(window));
        }
        // Losing focus is still the window's.
        !matches!(event, WindowEvent::Focused(false))
    }

    /// Gives `event` to the wait for a key or mouse button for the virtual
    /// pad (#202). True when the event was taken. Any key the pad takes
    /// ends it, Escape among them, and so does a right, middle, back or
    /// forward click; a left click stays the screen's, for its buttons.
    fn capture_pad_input(&mut self, event: &WindowEvent) -> bool {
        let input = match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed || event.repeat {
                    return true;
                }
                match event.physical_key {
                    PhysicalKey::Code(key) => match pad_key_name(key) {
                        Some(name) => Some(PadInput::key(name)),
                        None => return true,
                    },
                    PhysicalKey::Unidentified(_) => return true,
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => match button {
                winit::event::MouseButton::Right => Some(PadInput::Mouse(PadMouseButton::Right)),
                winit::event::MouseButton::Middle => Some(PadInput::Mouse(PadMouseButton::Middle)),
                winit::event::MouseButton::Back => Some(PadInput::Mouse(PadMouseButton::Back)),
                winit::event::MouseButton::Forward => {
                    Some(PadInput::Mouse(PadMouseButton::Forward))
                }
                _ => return false,
            },
            WindowEvent::Focused(false) => None,
            _ => return false,
        };
        self.state.end_pad_capture(input);
        if let (Some(egui), Some(window)) = (&mut self.egui, &self.window) {
            // The draw thread has gone when the window is closing.
            let _ = egui.to_draw.send(egui.state.take_egui_input(window));
        }
        // Losing focus is still the window's.
        !matches!(event, WindowEvent::Focused(false))
    }

    /// Handles `event`: the client's keys act, and it goes on to the
    /// console unless `to_console` is false.
    fn handle(&mut self, event: WindowEvent, to_console: bool) {
        match event {
            WindowEvent::CloseRequested => {
                // The stream thread stops the session and then reports its
                // end, which closes the event loop.
                if let Some(stop) = self.stop.take() {
                    let _ = stop.send(());
                }
                if let Some(window) = &self.window {
                    window.set_visible(false);
                }
            }
            WindowEvent::Resized(size) => {
                if let (Some(window), Some(egui)) = (&self.window, &self.egui) {
                    self.fit_ui(egui.state.egui_ctx(), size, window.scale_factor());
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let (Some(window), Some(egui)) = (&self.window, &self.egui) {
                    self.fit_ui(egui.state.egui_ctx(), window.inner_size(), scale_factor);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let key_use = match event.physical_key {
                    PhysicalKey::Code(key) => self.watch.key(
                        &self.keys,
                        key,
                        event.state == ElementState::Pressed,
                        event.repeat,
                    ),
                    PhysicalKey::Unidentified(_) => KeyUse::Pass,
                };
                match key_use {
                    KeyUse::Act(action) => self.act(action),
                    KeyUse::Held => {}
                    KeyUse::Pass => {
                        if let (true, Some(input)) = (to_console, &mut self.keyboard_mouse) {
                            input.key(event.physical_key, event.state);
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if let (true, Some(input), Some(window)) =
                    (to_console, &mut self.keyboard_mouse, &self.window)
                {
                    input.button(window.as_ref(), button, state);
                }
            }
            WindowEvent::Focused(focused) => {
                // For the mute while the window is not focused (#215).
                self.state.unfocused.store(!focused, Ordering::Relaxed);
                if !focused {
                    self.watch.clear();
                    if let (Some(input), Some(window)) = (&mut self.keyboard_mouse, &self.window) {
                        input.release_all(window.as_ref());
                    }
                }
            }
            _ => {}
        }
    }
}

/// A press of the window: a mouse button's or a key's.
#[derive(Debug, Clone, Copy)]
enum Press {
    Click,
    Key,
}

/// Where a press of the window goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
    /// To the UI alone.
    Ui,
    /// The client's own keys act on it; the console does not get it.
    ClientOnly,
    /// The client's own keys act on it, and the console gets it.
    ClientAndConsole,
}

/// Where `press` goes: a click that the UI took, such as on the stream bar,
/// is the UI's alone, as is a key typed into a field, such as a
/// recording's name; while the settings window is open over the video,
/// clicks are its own and key presses do not reach the console, though the
/// client's keys still act (#163). Releases are not presses: they always
/// go, so that nothing stays down.
fn route_press(press: Press, ui_took: bool, typing: bool, settings_open: bool) -> Route {
    match press {
        Press::Click if ui_took || settings_open => Route::Ui,
        Press::Key if typing => Route::Ui,
        Press::Key if settings_open => Route::ClientOnly,
        _ => Route::ClientAndConsole,
    }
}

/// Sends the stream thread's result to the window thread, also when the
/// thread panics, so that the window does not stay open with nothing
/// behind it.
struct EndGuard {
    proxy: Option<EventLoopProxy<ToWindow>>,
}

impl EndGuard {
    fn send(mut self, result: Result<(), PlayError>) {
        if let Some(proxy) = self.proxy.take() {
            // The event loop has gone when the window thread failed first.
            let _ = proxy.send_event(ToWindow::Ended(result));
        }
    }
}

impl Drop for EndGuard {
    fn drop(&mut self) {
        if let Some(proxy) = self.proxy.take() {
            let _ = proxy.send_event(ToWindow::Ended(Err(PlayError::StreamThreadLost)));
        }
    }
}

/// What the stream thread starts with.
struct Stream {
    window: Arc<Window>,
    instance: wgpu::Instance,
    surface: WindowSurface,
    state: Arc<WindowState>,
    options: PlayOptions,
    sign_in: SignIn,
    stopped: oneshot::Receiver<()>,
    /// The window's keyboard and mouse changes, when they are chosen.
    keyboard_mouse: Option<mpsc::UnboundedReceiver<WindowInput>>,
    mode: Mode,
    /// The UI's context, shared with the window thread's `egui` input.
    context: egui::Context,
    /// The window's input for the UI.
    inputs: mpsc::UnboundedReceiver<egui::RawInput>,
    /// The way back to the window thread, for the UI's output.
    proxy: EventLoopProxy<ToWindow>,
}

impl Stream {
    fn run(self) -> Result<(), PlayError> {
        let Stream {
            window,
            instance,
            surface,
            state,
            options,
            sign_in,
            stopped,
            keyboard_mouse,
            mode,
            context,
            inputs,
            proxy,
        } = self;
        let test_pattern = options.decoder.as_deref() == Some(TEST_PATTERN);
        let mut start = if mode == Mode::Play && test_pattern {
            None
        } else {
            Some(sign_in().map_err(PlayError::Setup)?)
        };
        let runtime = match &start {
            Some(_) => None,
            None => Some(
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(PlayError::Runtime)?,
            ),
        };
        let (mut accounts, runtime_of_start) = match &mut start {
            Some(start) => (
                Some((&mut start.accounts, &start.connect)),
                Some(&start.runtime),
            ),
            None => (None, None),
        };
        let runtime = runtime_of_start
            .or(runtime.as_ref())
            .ok_or(PlayError::StreamThreadLost)?;

        let gfx = runtime.block_on(seriousx_pipeline::create_graphics(
            instance,
            Some(surface),
            seriousx_pipeline::is_software_renderer(options.renderer.as_deref()),
        ))?;
        let mut screen = Screen::new(gfx, &options, window, state, (context, inputs, proxy))?;

        match (mode, &mut accounts) {
            (Mode::Screens, Some((accounts, connect))) => {
                runtime.block_on(run_accounts(
                    accounts,
                    connect,
                    &options,
                    &mut screen,
                    stopped,
                    keyboard_mouse,
                ))?;
            }
            (_, None) => runtime.block_on(feed_test_pattern(&mut screen, stopped))?,
            (Mode::Play, Some((accounts, connect))) => {
                let used = accounts.current().clone();
                let signed_in = connect(accounts, &used).map_err(PlayError::Setup)?;
                show_console(
                    &signed_in,
                    runtime,
                    &options,
                    &mut screen,
                    stopped,
                    keyboard_mouse,
                )?;
            }
        }
        Ok(())
    }
}

/// The decoder and the renderer, in front of the window.
/// Where the frames are decoded (T155).
enum Decoding {
    /// On the draw thread, between reads of the socket.
    Here(RecoveringDecoder),
    /// On a thread of its own, so that the socket is read meanwhile.
    Apart(DecodeThread),
}

struct Screen {
    window: Arc<Window>,
    decoding: Decoding,
    renderer: Box<dyn Renderer>,
    /// The filter the renderer scales with (#195).
    scaling_filter: ScalingFilter,
    state: Arc<WindowState>,
    shown_size: u64,
    awaiting_keyframe: bool,
    meter: DelayMeter,
    /// The encoded video that arrived, for the overlay's bitrate.
    data_rate: DataRate,
    /// The overlay's figures, gathered for the log.
    overlay_log: OverlayLog,
    delay_lines: Vec<String>,
    /// The UI, drawn over each frame through the renderer's paint hook.
    ui: UiDraw,
    /// The window's input for the UI.
    inputs: mpsc::UnboundedReceiver<egui::RawInput>,
    /// The way back to the window thread, for the UI's output.
    proxy: EventLoopProxy<ToWindow>,
    /// The pointer's shape that the window was last told of.
    cursor: egui::CursorIcon,
    /// The console's sound, once `open_sound` has run and the device opened.
    sound: Option<Sound>,
    /// The bar over the video, in a session started from the UI.
    bar: Option<SessionBar>,
    /// The relay to OBS, in a session with it on (#206).
    relay: Option<Relay>,
    /// The instant replay, in a session with it on (#207).
    replay: Option<Replay>,
    /// The recordings folder of `seriousx play`, which has no session bar,
    /// for the replay; none for the Videos folder.
    replay_folder: Option<PathBuf>,
    /// What became of the last request to save the replay or a
    /// screenshot.
    save_notice: SaveNotice,
    /// The screenshots of the window's sessions (#208).
    screenshots: Screenshots,
    /// The folder screenshots go to; none for the Pictures folder.
    screenshots_folder: Option<PathBuf>,
    /// The level the session's sound plays at (#215).
    sound_level: SoundLevel,
    /// The session's connection, judged for the poor connection warning
    /// (#216).
    connection: ConnectionWatch,
    /// Whether the poor connection warning is drawn.
    connection_warning: bool,
    /// The battery of the controller that drives the screens, and of the
    /// session's controller (#217).
    picker_battery: Arc<BatteryCell>,
    session_battery: Arc<BatteryCell>,
    /// Whether the session's low battery notice has shown.
    low_battery: LowNotice,
    /// The settings of each game (#214), the title running, the session's
    /// normal settings, and the settings applied.
    profiles: Profiles,
    title: Option<String>,
    normal: GameSettings,
    applied: GameSettings,
    /// Where new button mappings and virtual pad mappings go in a session.
    button_maps_to_pad: Option<std::sync::mpsc::Sender<ButtonMaps>>,
    pad_maps: Option<mpsc::UnboundedSender<PadMap>>,
    /// The controller mode of a session started from the UI, which its
    /// combination starts (#210).
    controller_mode: Arc<ControllerMode>,
    /// The controller's steps in the controller mode, from the session's
    /// controller thread.
    controller_steps: Option<std::sync::mpsc::Receiver<Nav>>,
    /// The controllers that the settings list (#241).
    controllers: ControllerList,
    /// The line beneath "Loading" while a session starts.
    loading_detail: Option<String>,
    /// Whether the session has shown a picture, which ends the loading
    /// screen.
    picture_shown: bool,
    /// When the session showed its first picture.
    picture_at: Option<Instant>,
    /// The stages that the session's start has reached.
    progress: Progress,
    /// Whether the session is one in the cloud, whose start can be left
    /// (#235).
    cloud: bool,
    /// The wait of a cloud session for a free server, while it lasts.
    queue: Option<QueueWait>,
    /// Ends a session that has no bar, when its start is left.
    leave: Option<oneshot::Sender<()>>,
    /// Where the console's titles go to be named, during a session.
    titles: Option<mpsc::UnboundedSender<TitleInfo>>,
    /// The server ID of the session's console, once it is chosen (#212).
    console_id: Option<String>,
    /// The product ID of the game to launch once the session is connected
    /// (#212).
    pending_launch: Option<String>,
    /// Where launches go during a session, and what came of them (#212).
    launcher: Option<Launcher>,
    /// The achievements of the game that runs (#260).
    achievements: Option<SessionAchievements>,
    /// Whether a frame has been presented, which shows the window.
    presented: bool,
    /// The notice that names the window mode after a switch.
    mode_notice: ModeNotice,
    /// Warns when the system does not run the client for a while (B21).
    _stall_watch: Option<StallWatch>,
    /// With `--measure`, during a session: its performance figures (T153).
    performance: Option<PerformanceMeter>,
    /// Set while the settings window waits for a controller button, which
    /// holds the session's controller back from the console (#163).
    controller_held: Arc<AtomicBool>,
    // Dropped last: the decoder and the renderer use its device and
    // surface.
    _gfx: GraphicsContext,
}

impl Screen {
    fn new(
        gfx: GraphicsContext,
        options: &PlayOptions,
        window: Arc<Window>,
        state: Arc<WindowState>,
        (context, inputs, proxy): (
            egui::Context,
            mpsc::UnboundedReceiver<egui::RawInput>,
            EventLoopProxy<ToWindow>,
        ),
    ) -> Result<Self, PlayError> {
        let mut decoder = RecoveringDecoder::select(&gfx, options.decoder.as_deref())?;
        if let Some(every) = options.force_decoder_error {
            decoder = decoder.forcing_failures(every);
        }
        let (renderer_name, renderer) = seriousx_pipeline::select_renderer(
            &gfx,
            options.renderer.as_deref(),
            options.present_mode,
            options.scaling_filter,
        )?;
        tracing::info!(
            decoder = decoder.name(),
            renderer = renderer_name,
            present_mode = ?options.present_mode,
            scaling_filter = ?options.scaling_filter,
            "decoder and renderer selected"
        );
        let ui = UiDraw::new(context, &gfx.device, renderer.target_format());
        let decoding = if seriousx_pipeline::decodes_on_processor(decoder.name()) {
            tracing::info!(
                decoder = decoder.name(),
                "the decoder runs on a thread of its own"
            );
            Decoding::Apart(DecodeThread::start(decoder).map_err(PlayError::Runtime)?)
        } else {
            Decoding::Here(decoder)
        };
        Ok(Self {
            window,
            decoding,
            renderer,
            scaling_filter: options.scaling_filter,
            state,
            shown_size: 0,
            awaiting_keyframe: false,
            meter: DelayMeter::new(),
            data_rate: DataRate::new(),
            overlay_log: OverlayLog::default(),
            delay_lines: Vec::new(),
            ui,
            inputs,
            proxy,
            cursor: egui::CursorIcon::Default,
            sound: None,
            bar: None,
            relay: None,
            replay: None,
            replay_folder: None,
            save_notice: SaveNotice::default(),
            screenshots: Screenshots::default(),
            screenshots_folder: None,
            sound_level: SoundLevel::default(),
            connection: ConnectionWatch::default(),
            connection_warning: true,
            picker_battery: Arc::default(),
            session_battery: Arc::default(),
            low_battery: LowNotice::default(),
            profiles: Profiles::new(),
            title: None,
            normal: GameSettings::default(),
            applied: GameSettings::default(),
            button_maps_to_pad: None,
            pad_maps: None,
            controller_mode: Arc::default(),
            controller_steps: None,
            controllers: ControllerList::new(),
            loading_detail: None,
            picture_shown: false,
            picture_at: None,
            progress: Progress::default(),
            cloud: false,
            queue: None,
            leave: None,
            titles: None,
            console_id: None,
            pending_launch: None,
            launcher: None,
            achievements: None,
            presented: false,
            mode_notice: ModeNotice::default(),
            _stall_watch: StallWatch::start(),
            performance: None,
            controller_held: Arc::default(),
            _gfx: gfx,
        })
    }

    /// Decodes one frame and shows the picture it gives; or, with the
    /// decoder on its own thread, hands the frame to it.
    fn show(&mut self, frame: EncodedVideoFrame) -> Result<Wants, StreamFault> {
        self.data_rate.add(frame.data.len(), frame.received_at);
        match &mut self.decoding {
            Decoding::Apart(thread) => {
                thread.submit(frame);
                Ok(Wants::Nothing)
            }
            Decoding::Here(decoder) => {
                let started = Instant::now();
                let decoded = decoder.submit(&frame);
                note_slow_stream_step("decode the frame", started);
                let name = decoder.name();
                self.display(decoded?, name)
            }
        }
    }

    /// Waits for what the decode thread made of its next frame, and shows
    /// it. Never ends when the frames decode on this thread.
    async fn next_decoded(&mut self) -> Result<Wants, StreamFault> {
        let Decoding::Apart(thread) = &mut self.decoding else {
            return std::future::pending().await;
        };
        let Outcome { decoded, decoder } = thread.next().await.ok_or(StreamFault::DecodeThread)?;
        self.display(decoded?, decoder)
    }

    /// Shows what `decoder` made of a frame.
    fn display(&mut self, decoded: Decoded, decoder: &'static str) -> Result<Wants, StreamFault> {
        let size = self.follow_size();
        match decoded {
            Decoded::Picture(picture) => {
                self.awaiting_keyframe = false;
                self.picture_shown = true;
                self.picture_at.get_or_insert_with(Instant::now);
                let (received_at, decoded_at) = (picture.received_at, picture.decoded_at);
                note_slow_step("hand over the decoder's picture", decoded_at);
                let picture_size = picture.size();
                let held = self.state.pointer_held.load(Ordering::Relaxed);
                let battery = self.session_battery.get();
                if self.low_battery.due(battery) {
                    self.save_notice
                        .set(text::battery_is_low().to_owned(), Instant::now());
                }
                let mut bar = self.bar.take();
                if let Some(bar) = &mut bar {
                    bar.battery = battery.map(battery::text);
                    bar.title.clone_from(&self.title);
                    bar.replay_on = self.replay.is_some();
                    bar.volume = self.sound_level.volume;
                    bar.muted = self.state.muted.load(Ordering::Relaxed);
                    self.follow_controller_mode(bar);
                }
                let (state, window, controller_held) = (
                    Arc::clone(&self.state),
                    Arc::clone(&self.window),
                    Arc::clone(&self.controller_held),
                );
                let controllers = self.controllers.clone();
                let links = BarLinks {
                    state: &state,
                    window: &window,
                    controller_held: &controller_held,
                    controllers: &controllers,
                };
                let mut saved = None;
                let started = Instant::now();
                let warning = self
                    .connection_warning
                    .then(|| self.connection.warning())
                    .flatten();
                let mut achievements = self.achievements.take();
                self.run_ui(size, |ui, lines| {
                    delay_overlay::show(ui, lines);
                    // The overlay has the figures (#216).
                    if let (Some(text), true) = (&warning, lines.is_empty()) {
                        // Beneath the badge that shares the corner.
                        let badge = bar.as_ref().is_some_and(|bar| bar.recorder.is_recording());
                        let top =
                            stream_bar::free_from(ui.ctx()) + if badge { BADGE_SPACE } else { 0.0 };
                        save_notice::panel(
                            ui,
                            "connection warning",
                            (egui::Align2::RIGHT_TOP, egui::vec2(-8.0, top)),
                            text,
                        );
                    }
                    if let Some(bar) = &mut bar {
                        saved = bar.show(ui, Instant::now(), held, achievements.as_mut(), &links);
                    }
                });
                let ui = started.elapsed();
                note_slow_step("run the UI", started);
                self.bar = bar;
                self.achievements = achievements;
                if let Some((settings, mode)) = saved {
                    self.apply_at_once(&settings, mode);
                }
                self.follow_replay();
                self.follow_screenshot();
                self.follow_sound_level();
                self.follow_bar_library();
                self.follow_launches();
                self.follow_achievements();
                let started = Instant::now();
                self.window.pre_present_notify();
                let notify = started.elapsed();
                note_slow_step("notify the window", started);
                let started = Instant::now();
                self.renderer.present(picture, self.ui.painter())?;
                note_slow_step("render and present", started);
                self.first_present();
                let now = Instant::now();
                if let Some(performance) = &mut self.performance {
                    let figures = FrameFigures {
                        instants: (received_at, decoded_at, now),
                        ui,
                        notify,
                        renderer: self.renderer.take_measures(),
                    };
                    let renderer = &self.renderer;
                    if let Some(sample) = performance.frame(figures, || renderer.gpu_memory()) {
                        sample.log();
                    }
                }
                if let Some(summary) = self.meter.record(received_at, decoded_at, now) {
                    self.connection.period(summary.frames_per_second(), now);
                    self.delay_lines = delay_overlay::lines(&summary);
                    let bits = self.data_rate.take(now);
                    if let Some(bits) = bits {
                        self.delay_lines.push(seriousx_pipeline::bitrate_line(bits));
                    }
                    self.delay_lines
                        .push(seriousx_pipeline::resolution_line(picture_size));
                    let audio = self.sound.as_ref().map(|sound| sound.output.stats());
                    if let Some(audio) = &audio {
                        self.delay_lines.push(audio.line());
                    }
                    if let Some(figures) = self.overlay_log.add(&summary, bits, picture_size, now) {
                        log_figures(&figures, audio.as_ref(), self.connection.latest());
                    }
                }
                Ok(Wants::Nothing)
            }
            Decoded::Nothing => Ok(Wants::Nothing),
            Decoded::KeyframeWanted => {
                if !self.awaiting_keyframe {
                    tracing::warn!(decoder, "frames are dropped until a keyframe arrives");
                    self.awaiting_keyframe = true;
                }
                Ok(Wants::Keyframe)
            }
        }
    }
}

impl Screen {
    /// Applies the settings saved in a session that take effect at once
    /// (#163): the language, the window mode, the client's keys, the scaling filter,
    /// the sound's catch-up, the screenshots folder, the volume and the
    /// mute while the window is not focused. The session bar
    /// keeps the recordings folder.
    fn apply_at_once(&mut self, settings: &Settings, mode: WindowMode) {
        self.screenshots_folder = settings.screenshots_folder.clone();
        self.sound_level.volume = settings.volume.unwrap_or_default();
        self.sound_level.mute_unfocused = settings.mute_unfocused;
        self.connection_warning = !settings.connection_warning_off;
        if let Some(achievements) = &self.achievements {
            achievements.watch(settings.achievement_notice);
        }
        text::show_in(Language::wanted(settings.language));
        // The window thread has gone when the window is closing.
        let _ = self.proxy.send_event(ToWindow::SetMode(mode));
        let _ = self.proxy.send_event(ToWindow::SetKeys(settings.keys));
        // The normal filter, which a game's profile may replace (#214); the
        // normal mappings wait for the next session.
        self.normal.scaling_filter = settings.scaling_filter.unwrap_or_default().into();
        self.renderer
            .set_view_mode(settings.view_mode.unwrap_or_default().into());
        self.profiles = settings.profiles.clone();
        self.follow_profile();
        if let Some(sound) = &self.sound {
            sound
                .output
                .set_catch_up(settings.audio_catch_up.unwrap_or_default().into());
        }
    }

    /// Tells the renderer of a new size of the window. Gives the size.
    fn follow_size(&mut self) -> (u32, u32) {
        let size = self.state.size.load(Ordering::Relaxed);
        if size != self.shown_size {
            self.shown_size = size;
            self.renderer.resize(unpack(size));
        }
        unpack(size)
    }

    /// Saves the instant replay when its key or the stream bar asked for
    /// it, and shows what became of a save (#207).
    /// Asks the session's console to start the game `product_id` (#212).
    /// Nothing is sent before the console is chosen.
    fn launch(&mut self, product_id: String) {
        let (Some(launcher), Some(server_id)) = (&self.launcher, &self.console_id) else {
            return;
        };
        // The task has gone only when the session ends.
        let _ = launcher.requests.send(LibraryRequest::Launch(Launch {
            server_id: server_id.clone(),
            product_id,
        }));
    }

    /// Opens the library over the video when the bar asked for it, and
    /// launches the game chosen there (#212).
    fn follow_bar_library(&mut self) {
        let Some(bar) = &mut self.bar else {
            return;
        };
        let chosen = bar.library_choice.take();
        if std::mem::take(&mut bar.library_wanted)
            && let (Some(server_id), Some(launcher)) = (&self.console_id, &self.launcher)
        {
            tracing::info!("the library opened in a session");
            let mut view = LibraryView::new(bar.account.clone().map(LibraryStore::in_folder), None);
            view.tab = Tab::Library;
            view.open(server_id);
            bar.library = Some(view);
            // The task has gone only when the session ends.
            let _ = launcher
                .requests
                .send(LibraryRequest::Refresh(server_id.clone()));
        }
        if let Some(product_id) = chosen {
            self.launch(product_id);
        }
    }

    /// Shows a notice for each launch that the console did not take, and
    /// gives the library over the video what Xbox Live gave (#212).
    fn follow_launches(&mut self) {
        let Some(launcher) = &self.launcher else {
            return;
        };
        let mut view = self.bar.as_mut().and_then(|bar| bar.library.as_mut());
        while let Ok(outcome) = launcher.outcomes.try_recv() {
            match outcome {
                LibraryOutcome::Refused(error) => self.save_notice.set_for(
                    error.launch_line().to_owned(),
                    Instant::now(),
                    LAUNCH_NOTICE_FOR,
                ),
                LibraryOutcome::Listed(server_id, listed) => {
                    if let Some(view) = view.as_deref_mut() {
                        view.listed(&server_id, listed);
                    }
                }
                LibraryOutcome::ArtFetched => {
                    if let Some(view) = view.as_deref_mut() {
                        view.art_updated();
                    }
                }
            }
        }
    }

    /// Opens the achievements over the video when the bar asked for them, and
    /// shows a notice of those just unlocked (#260).
    fn follow_achievements(&mut self) {
        let Some(achievements) = &mut self.achievements else {
            return;
        };
        if let Some(bar) = &mut self.bar
            && std::mem::take(&mut bar.achievements_wanted)
        {
            tracing::info!("the achievements opened in a session");
            achievements.open();
        }
        if let Some(line) = achievements.follow(self.ui.context()) {
            self.save_notice
                .set_for(line, Instant::now(), ACHIEVEMENT_NOTICE_FOR);
        }
    }

    fn follow_replay(&mut self) {
        let now = Instant::now();
        let by_bar = self
            .bar
            .as_mut()
            .is_some_and(|bar| std::mem::take(&mut bar.save_requested));
        if self.state.save_replay.swap(false, Ordering::Relaxed) || by_bar {
            match &self.replay {
                Some(replay) => {
                    let folder = match &self.bar {
                        Some(bar) => bar.folder.clone(),
                        None => self.replay_folder.clone(),
                    };
                    replay.save(folder);
                }
                None => self
                    .save_notice
                    .set(text::notice_replay_off().to_owned(), now),
            }
        }
        if let Some(outcome) = self.replay.as_ref().and_then(Replay::outcome) {
            self.save_notice
                .set(save_notice::replay_text(&outcome), now);
        }
    }

    /// Follows the controller mode of the session (#210): ends the session
    /// when the combination was held to its end, keeps the bar shown in
    /// the mode, gives the controller's steps to the UI, and leaves the
    /// mode on B while the settings window is closed.
    fn follow_controller_mode(&mut self, bar: &mut SessionBar) {
        if self.controller_mode.take_end() {
            tracing::info!("the controller combination ended the session");
            bar.end_session();
        }
        let steps: Vec<Nav> = self
            .controller_steps
            .as_ref()
            .map(|steps| steps.try_iter().collect())
            .unwrap_or_default();
        if self.controller_mode.is_on() {
            let achievements = self.achievements.as_ref();
            let window_open = bar.settings.is_some()
                || bar.library.is_some()
                || achievements.is_some_and(SessionAchievements::is_open);
            let (to_ui, leave) = combo_watch::route(steps, window_open);
            for step in to_ui {
                let focused = self.ui.focused();
                self.ui.add_events(ui_pad::events(step, focused));
            }
            if leave {
                tracing::info!("the controller mode ended");
                self.controller_mode.set_on(false);
            }
        }
        bar.controller_mode = self.controller_mode.is_on();
    }

    /// Applies the running game's profile, or the session's normal settings
    /// when it has none, where they differ from those applied (#214): the
    /// scaling filter, the button mapping and the virtual pad's mapping.
    fn follow_profile(&mut self) {
        let (wanted, own) = profile::wanted(&self.profiles, self.title.as_deref(), &self.normal);
        if wanted == self.applied {
            return;
        }
        // Never the title: it tells what the user plays.
        tracing::info!(own, "a game's own settings or the normal settings apply");
        follow_scaling_filter(
            self.renderer.as_mut(),
            &mut self.scaling_filter,
            wanted.scaling_filter,
        );
        if wanted.button_maps != self.applied.button_maps
            && let Some(maps) = &self.button_maps_to_pad
        {
            // The controller thread has gone when the session is ending.
            let _ = maps.send(wanted.button_maps.clone());
        }
        if wanted.virtual_pad != self.applied.virtual_pad
            && let Some(maps) = &self.pad_maps
        {
            let _ = maps.send(wanted.virtual_pad.clone());
        }
        self.applied = wanted;
    }

    /// Takes a volume set on the stream bar, storing it when the bar says
    /// so, and gives the output the gain that the volume, the mute and the
    /// window's focus make, with a notice when the mute changed (#215).
    fn follow_sound_level(&mut self) {
        if let Some(bar) = &mut self.bar
            && let Some((volume, store)) = bar.volume_set.take()
        {
            self.sound_level.volume = volume;
            if store {
                bar.store_volume(volume);
            }
        }
        let change = self.sound_level.follow(
            self.state.muted.load(Ordering::Relaxed),
            self.state.unfocused.load(Ordering::Relaxed),
        );
        if let (Some(gain), Some(sound)) = (change.gain, &self.sound) {
            sound.output.set_gain(gain);
        }
        if let Some(notice) = change.notice {
            self.save_notice.set(notice.to_owned(), Instant::now());
        }
    }

    /// Asks the renderer for a snapshot when the screenshot's key or the
    /// stream bar asked for one, hands a snapshot that has come to be
    /// saved, and shows what became of a screenshot (#208). The snapshot
    /// is of the next picture presented, and comes a frame or more later.
    fn follow_screenshot(&mut self) {
        let now = Instant::now();
        let by_bar = self
            .bar
            .as_mut()
            .is_some_and(|bar| std::mem::take(&mut bar.screenshot_requested));
        if self.state.save_screenshot.swap(false, Ordering::Relaxed) || by_bar {
            match self.screenshots.ask() {
                Ok(()) if !self.renderer.snapshot_next() => self.screenshots.cannot_take(),
                Ok(()) => {}
                Err(outcome) => self
                    .save_notice
                    .set(save_notice::screenshot_text(&outcome), now),
            }
        }
        if self.screenshots.waiting()
            && let Some(snapshot) = self.renderer.take_snapshot()
        {
            self.screenshots
                .take(snapshot, self.screenshots_folder.clone());
        }
        if let Some(outcome) = self.screenshots.outcome() {
            self.save_notice
                .set(save_notice::screenshot_text(&outcome), now);
        }
    }

    /// Runs the UI with the input that has arrived, for a frame of `size`.
    /// `draw` gets the delay lines, or none while the overlay is hidden.
    fn run_ui(&mut self, size: (u32, u32), mut draw: impl FnMut(&mut egui::Ui, &[String])) {
        while let Ok(input) = self.inputs.try_recv() {
            self.ui.add_input(input);
        }
        let lines: &[String] = if self.state.overlay_shown.load(Ordering::Relaxed) {
            &self.delay_lines
        } else {
            &[]
        };
        let now = Instant::now();
        self.mode_notice.update(self.state.mode(), now);
        let notice = &self.mode_notice;
        let save_notice = &self.save_notice;
        let ending = self.controller_mode.left();
        let output = self.ui.run(size, self.state.scale(), |ui| {
            draw(ui, lines);
            notice.show(ui, now);
            save_notice.show(ui, now);
            if let Some(left) = ending {
                save_notice::panel(
                    ui,
                    "ending notice",
                    (egui::Align2::CENTER_CENTER, egui::Vec2::ZERO),
                    &combo_watch::countdown(left),
                );
                // The countdown moves on a still screen too.
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
        });
        // Most frames ask nothing of the window; only a command or a new
        // pointer shape is sent.
        let typing = phone::IS_PHONE && output.ime.is_some();
        if !output.commands.is_empty() || output.cursor_icon != self.cursor || typing {
            self.cursor = output.cursor_icon;
            // The window thread has gone when the window is closing.
            let _ = self.proxy.send_event(ToWindow::Output(Box::new(output)));
        }
    }

    /// Draws `shown` in a window with no video, with the sign-in state
    /// `auth`. Gives what the user did on it, if anything.
    fn draw_screen(
        &mut self,
        shown: &mut UiScreen,
        auth: &AuthState,
        library: &mut LibraryView,
        notes: &mut Notes,
        accounts: &mut AccountMenu,
    ) -> Result<Option<Action>, RenderError> {
        let size = self.follow_size();
        let mut action = None;
        let battery = self.picker_battery.get().map(battery::text);
        self.run_ui(size, |ui, _| {
            action = screens::show(
                ui,
                shown,
                auth,
                battery.as_deref(),
                library,
                notes,
                accounts,
            );
        });
        self.window.pre_present_notify();
        self.renderer.redraw(self.ui.painter())?;
        self.first_present();
        Ok(action)
    }

    /// Draws the loading screen, with the line of `loading_detail`.
    fn draw_loading(&mut self) -> Result<(), RenderError> {
        let size = self.follow_size();
        let detail = self.loading_detail.clone();
        let now = Instant::now();
        let progress = match &self.queue {
            Some(queue) => queue.lines(now),
            None => self.progress.lines(now),
        };
        let cloud = self.cloud;
        if cloud {
            self.follow_controller_while_waiting();
        }
        let mut left = false;
        self.run_ui(size, |ui, _| {
            theme::fill_window(ui.ctx());
            egui::CentralPanel::default().show(ui, |ui| {
                if cloud {
                    left = loading::show_with_cancel(ui, detail.as_deref(), &progress);
                } else {
                    loading::show(ui, detail.as_deref(), &progress);
                }
            });
        });
        if left {
            self.leave_start();
        }
        self.window.pre_present_notify();
        self.renderer.redraw(self.ui.painter())?;
        self.first_present();
        Ok(())
    }

    /// Gives the controller's steps to the UI while a cloud session starts,
    /// and leaves the start when its combination was held to its end.
    fn follow_controller_while_waiting(&mut self) {
        if self.controller_mode.take_end() {
            self.leave_start();
        }
        let steps: Vec<Nav> = self
            .controller_steps
            .as_ref()
            .map(|steps| steps.try_iter().collect())
            .unwrap_or_default();
        for step in steps {
            let focused = self.ui.focused();
            self.ui.add_events(ui_pad::events(step, focused));
        }
    }

    /// Ends the session whose start the user leaves.
    fn leave_start(&mut self) {
        tracing::info!("the start of the cloud session was left");
        if let Some(bar) = &mut self.bar {
            bar.end_session();
        }
        if let Some(leave) = self.leave.take() {
            // The session has ended when its end is gone.
            let _ = leave.send(());
        }
    }

    /// After a present: the first shows the window, which Windows paints
    /// white until then.
    fn first_present(&mut self) {
        if !self.presented {
            self.presented = true;
            // The window thread has gone when the window is closing.
            let _ = self.proxy.send_event(ToWindow::Show);
        }
    }

    /// Waits for the window's next input for the UI, and keeps it. Never
    /// ends once the window thread has gone.
    async fn next_input(&mut self) {
        match self.inputs.recv().await {
            Some(input) => self.ui.add_input(input),
            None => std::future::pending().await,
        }
    }
}

impl FrameSink for Screen {
    type Error = StreamFault;

    fn take(&mut self, frame: EncodedVideoFrame) -> Result<Wants, StreamFault> {
        // Before the decoder, which can drop frames until a keyframe.
        if let Some(relay) = &mut self.relay {
            relay.video(&frame);
        }
        if let Some(replay) = &mut self.replay {
            replay.video(&frame);
        }
        let recording_waits = self
            .bar
            .as_mut()
            .is_some_and(|bar| bar.recorder.take(&frame.data, Instant::now()));
        let wants = self.show(frame)?;
        Ok(if recording_waits {
            Wants::Keyframe
        } else {
            wants
        })
    }

    fn decoded(&mut self) -> impl Future<Output = Result<Wants, StreamFault>> {
        self.next_decoded()
    }

    fn take_audio(&mut self, packet: EncodedAudioPacket) -> Result<(), StreamFault> {
        if let Some(relay) = &mut self.relay {
            relay.audio(&packet);
        }
        if let Some(replay) = &mut self.replay {
            replay.audio(&packet);
        }
        if let Some(sound) = &mut self.sound {
            let started = Instant::now();
            let decoding = sound.play(&packet);
            note_slow_stream_step("hand over the sound", started);
            if let Some(performance) = &mut self.performance {
                performance.sound_decoded(decoding);
            }
        }
        Ok(())
    }

    fn console(&mut self, server_id: &str) {
        self.console_id = Some(server_id.to_owned());
    }

    fn stage(&mut self, stage: Stage) {
        self.progress.begin(stage, Instant::now());
        // Connected, the console is awake and the stream shows the game
        // start (#212).
        if stage == Stage::Connected
            && let Some(product_id) = self.pending_launch.take()
        {
            self.launch(product_id);
        }
    }

    fn queue(&mut self, queue: Queue) {
        let now = Instant::now();
        self.queue = match queue {
            Queue::Waiting(estimate) => Some(QueueWait {
                since: now,
                estimate,
            }),
            Queue::Over => {
                // The time in the queue is not the server's.
                self.progress = Progress::of_cloud();
                self.progress.begin(Stage::Starting, now);
                None
            }
        };
    }

    fn connection(&mut self, figures: ConnectionFigures) {
        self.connection.figures(figures);
    }

    fn title(&mut self, title: TitleInfo) {
        self.title = Some(title.id.clone());
        self.follow_profile();
        if let Some(achievements) = &mut self.achievements {
            achievements.runs(&title);
        }
        if let Some(titles) = &self.titles {
            // The task has gone only when the session ends.
            let _ = titles.send(title);
        }
    }

    fn waiting(&mut self) -> Result<bool, StreamFault> {
        if self.picture_shown {
            if self.cloud {
                // From here the controller is the game's.
                self.controller_mode.set_on(false);
            }
            return Ok(false);
        }
        self.draw_loading()?;
        Ok(true)
    }
}

/// A game to launch on a console (#212).
struct Launch {
    server_id: String,
    product_id: String,
}

/// What the library's task of a session is asked to do (#212).
enum LibraryRequest {
    /// Launch a game.
    Launch(Launch),
    /// Ask Xbox Live for the games of the console of this server ID, and
    /// fetch the art they lack.
    Refresh(String),
}

/// What came of a request to the library's task (#212).
enum LibraryOutcome {
    /// The console did not take a launch, for this reason.
    Refused(CommandError),
    /// Xbox Live gave this for the console of this server ID.
    Listed(String, Result<Vec<Game>, CommandError>),
    /// The art that the games lacked was fetched.
    ArtFetched,
}

/// The way to the task that launches games and refreshes the library
/// during a session (#212).
struct Launcher {
    requests: mpsc::UnboundedSender<LibraryRequest>,
    outcomes: std::sync::mpsc::Receiver<LibraryOutcome>,
}

/// Starts the task that launches games for one session (#212), with the
/// web token.
fn start_launcher(
    signed_in: &SignedIn,
    screen: &mut Screen,
) -> Option<tokio::task::JoinHandle<()>> {
    let library = match Library::new(signed_in.folder.as_deref()) {
        Ok(library) => library,
        Err(error) => {
            tracing::warn!(%error, "games will not be launched");
            return None;
        }
    };
    let (requests, mut received) = mpsc::unbounded_channel::<LibraryRequest>();
    let (outcome, outcomes) = std::sync::mpsc::channel();
    screen.launcher = Some(Launcher { requests, outcomes });
    let manager = Arc::clone(&signed_in.manager);
    // The screen has gone only when the session ends, so a failed send
    // is ignored.
    Some(tokio::spawn(async move {
        while let Some(request) = received.recv().await {
            let token = library::token(&manager).await;
            match request {
                LibraryRequest::Launch(launch) => {
                    let launched = match &token {
                        Ok(token) => {
                            library
                                .launch(token, &launch.server_id, &launch.product_id)
                                .await
                        }
                        Err(error) => Err(*error),
                    };
                    if let Err(error) = launched {
                        let _ = outcome.send(LibraryOutcome::Refused(error));
                    }
                }
                LibraryRequest::Refresh(server_id) => {
                    let listed = match &token {
                        Ok(token) => library.refresh(token, &server_id).await,
                        Err(error) => Err(*error),
                    };
                    let games = listed.as_ref().ok().cloned();
                    let _ = outcome.send(LibraryOutcome::Listed(server_id, listed));
                    if let (Some(games), Ok(token)) = (games, &token) {
                        library.update_art(token, &games).await;
                        let _ = outcome.send(LibraryOutcome::ArtFetched);
                    }
                }
            }
        }
    }))
}

/// The cloud's games of the account, kept in its folder.
fn cloud_library_of(signed_in: &SignedIn) -> Result<CloudLibrary, AuthError> {
    let library = CloudLibrary::new()?;
    Ok(match &signed_in.folder {
        Some(folder) => library.in_folder(folder),
        None => library,
    })
}

/// The cloud game that `--cloud` names (#236), from the account's fresh
/// list.
async fn choose_cloud_game(signed_in: &SignedIn, wanted: &str) -> Result<CloudGame, PlayError> {
    let library = cloud_library_of(signed_in).map_err(|error| PlayError::Setup(Box::new(error)))?;
    let games = library.refresh(&signed_in.cloud).await?;
    Ok(cloud_library::find_game(&games, wanted)?.clone())
}

/// The console and the game that `--game` names (#212): the console as
/// `--console` or the terminal chooses it, and the game from its fresh
/// list. Gives their server ID and product ID.
async fn choose_game(
    signed_in: &SignedIn,
    options: &PlayOptions,
    wanted: &str,
) -> Result<(String, String), PlayError> {
    let session_error = |error| PlayError::Live(LiveError::Session(error));
    let list = signed_in
        .client
        .consoles()
        .await
        .map_err(|error| session_error(SessionError::Consoles(error)))?;
    let console = session::choose_or_ask(
        &list.consoles,
        options.console.as_deref(),
        Some(&crate::console_prompt::ask_in_terminal),
    )
    .map_err(session_error)?;
    let library = Library::new(signed_in.folder.as_deref())
        .map_err(|error| PlayError::Setup(Box::new(error)))?;
    let token = library::token(&signed_in.manager)
        .await
        .map_err(LibraryError::List)?;
    let games = library
        .refresh(&token, console.server_id())
        .await
        .map_err(LibraryError::List)?;
    let game = library::find_game(&games, wanted)?;
    Ok((console.server_id().to_owned(), game.product_id.clone()))
}

/// Runs `work` while `screen` shows the loading screen.
async fn with_loading<O>(
    screen: &mut Screen,
    work: impl Future<Output = O>,
) -> Result<O, PlayError> {
    tokio::pin!(work);
    let mut redraw = tokio::time::interval(loading::REDRAW);
    loop {
        tokio::select! {
            output = &mut work => return Ok(output),
            _ = redraw.tick() => screen.draw_loading().map_err(StreamFault::from)?,
        }
    }
}

/// The stream bar of a session started from the UI, the way to end the
/// session, the recording of its video, and the settings window over it.
struct SessionBar {
    bar: StreamBar,
    end: Option<oneshot::Sender<()>>,
    recorder: Recorder,
    /// The recordings folder of the settings; none for the Videos folder.
    folder: Option<PathBuf>,
    /// The settings the client runs with in this session, against which
    /// the settings window marks those that wait (#163).
    running: Settings,
    /// Knows the regions that the settings offer (#238).
    manager: Arc<TokenManager>,
    /// The folder of what is kept of the session's account.
    account: Option<PathBuf>,
    /// The settings window, while it is open.
    settings: Option<SessionSettings>,
    /// The settings last saved in this session, which apply in full after
    /// it.
    saved: Option<Settings>,
    /// Whether the session keeps an instant replay, which shows the bar's
    /// button for it (#207).
    replay_on: bool,
    /// Whether the bar's button asked for the replay to be saved.
    save_requested: bool,
    /// Whether the bar's button asked for a screenshot (#208).
    screenshot_requested: bool,
    /// Whether the controller drives the bar, which then stays (#210).
    controller_mode: bool,
    /// The volume, and whether the sound is muted, that the bar shows
    /// (#215).
    volume: Volume,
    muted: bool,
    /// A volume set on the bar since the draw thread last looked, and
    /// whether to store it.
    volume_set: Option<(Volume, bool)>,
    /// The session's controller's battery, as the bar shows it (#217).
    battery: Option<String>,
    /// The title the console runs, for the settings window's switch of a
    /// game's own settings (#214).
    title: Option<String>,
    /// The library over the video, while it is open (#212).
    library: Option<LibraryView>,
    /// Whether the session is in the cloud, where the bar has no library
    /// (#237).
    cloud: bool,
    /// Whether the bar's button asked for the library.
    library_wanted: bool,
    /// The product ID of the game chosen in the library, to launch.
    library_choice: Option<String>,
    /// Whether the bar's button asked for the achievements (#260).
    achievements_wanted: bool,
}

/// What the session bar reads and sets beside the UI.
struct BarLinks<'a> {
    state: &'a WindowState,
    window: &'a Window,
    /// Holds the session's controller back from the console.
    controller_held: &'a AtomicBool,
    controllers: &'a ControllerList,
}

impl SessionBar {
    /// Ends the session, as "End session" does.
    fn end_session(&mut self) {
        if let Some(end) = self.end.take() {
            // The session has ended when its end is gone.
            let _ = end.send(());
        }
    }

    fn new(
        end: oneshot::Sender<()>,
        folder: Option<PathBuf>,
        running: Settings,
        signed_in: &SignedIn,
    ) -> Self {
        Self {
            folder,
            bar: StreamBar::default(),
            end: Some(end),
            recorder: Recorder::default(),
            running,
            manager: Arc::clone(&signed_in.manager),
            account: signed_in.folder.clone(),
            settings: None,
            saved: None,
            replay_on: false,
            save_requested: false,
            screenshot_requested: false,
            controller_mode: false,
            volume: Volume::default(),
            muted: false,
            volume_set: None,
            battery: None,
            title: None,
            library: None,
            cloud: false,
            library_wanted: false,
            library_choice: None,
            achievements_wanted: false,
        }
    }

    /// Stores `volume`, set on the bar, in the configuration file, and in
    /// the settings saved in the session, so that the next session plays
    /// at it too (#215). A failure is logged: the volume still applies to
    /// this session.
    fn store_volume(&mut self, volume: Volume) {
        let stored = (volume != Volume::default()).then_some(volume);
        match config::default_path() {
            Ok(path) => match config_edit::save_volume(&path, volume) {
                Ok(()) => tracing::info!("the volume set on the stream bar was stored"),
                Err(error) => {
                    tracing::warn!(?error, "the volume set on the stream bar was not stored");
                }
            },
            Err(error) => {
                tracing::warn!(%error, "the volume set on the stream bar was not stored");
            }
        }
        self.running.volume = stored;
        let mut saved = self.saved.take().unwrap_or_else(|| self.running.clone());
        saved.volume = stored;
        self.saved = Some(saved);
    }

    /// Draws the bar, the recording's badge and the settings window at
    /// `now`, with the pointer `held` for the console or not, and does what
    /// the user asked. Gives the settings and the window mode saved, which
    /// the caller applies at once where they take effect at once.
    fn show(
        &mut self,
        ui: &egui::Ui,
        now: Instant,
        held: bool,
        mut achievements: Option<&mut SessionAchievements>,
        links: &BarLinks<'_>,
    ) -> Option<(Settings, WindowMode)> {
        let shows_achievements = achievements.as_ref().is_some_and(|one| one.is_open());
        if let Some(badge) = self.recorder.badge(now) {
            recording_badge::show(ui, &badge);
        }
        let folder = self.folder.clone().or_else(recording::folder);
        let default_name = || recording::default_name(folder.as_deref(), SystemTime::now());
        let state = BarState {
            held,
            recording: self.recorder.is_recording(),
            settings_open: self.settings.is_some() || self.library.is_some() || shows_achievements,
            game: achievements.as_ref().is_some_and(|one| one.has_game()),
            cloud: self.cloud,
            replay: self.replay_on,
            controller: self.controller_mode,
            volume: self.volume.percent(),
            muted: self.muted,
            battery: self.battery.as_deref(),
        };
        match self.bar.show(ui, now, state, default_name) {
            Some(BarAction::EndSession) => self.end_session(),
            Some(BarAction::Record(name)) => match self.recorder.start(&name, folder.as_deref()) {
                Ok(()) => self.bar.started(),
                Err(failure) => self.bar.refused(failure),
            },
            Some(BarAction::StopRecording) => self.recorder.stop(),
            Some(BarAction::SaveReplay) => self.save_requested = true,
            Some(BarAction::SaveScreenshot) => self.screenshot_requested = true,
            Some(BarAction::ToggleMute) => {
                tracing::info!("the stream bar's mute was pressed");
                links.state.muted.fetch_xor(true, Ordering::Relaxed);
            }
            Some(BarAction::Volume { percent, store }) => {
                if let Some(volume) = Volume::new(percent) {
                    self.volume = volume;
                    self.volume_set = Some((volume, store));
                }
            }
            Some(BarAction::OpenSettings) => {
                tracing::info!("the settings opened in a session");
                let mut draft = settings_draft(links.state, links.controllers, &self.manager);
                draft.session = Some(self.running.clone());
                if let Some(title) = &self.title {
                    draft.in_game(title);
                }
                self.settings = Some(
                    SessionSettings::new(draft, config::default_path().ok())
                        .of_account(self.account.clone()),
                );
            }
            Some(BarAction::OpenLibrary) => self.library_wanted = true,
            Some(BarAction::OpenAchievements) => self.achievements_wanted = true,
            None => {}
        }
        if let Some(view) = &mut self.library {
            match view.show_overlay(ui) {
                Overlay::Open => {}
                Overlay::Closed => self.library = None,
                Overlay::Chosen(product_id) => {
                    self.library = None;
                    self.library_choice = Some(product_id);
                }
            }
        }
        if let Some(achievements) = &mut achievements {
            achievements.show(ui);
        }
        let saved = self.show_settings(ui, now, links);
        let open = self.settings.as_ref();
        links
            .state
            .set_capturing(open.is_some_and(SessionSettings::capturing));
        links
            .state
            .set_capturing_pad(open.is_some_and(SessionSettings::capturing_pad));
        // The library over the video holds the keys and clicks as the
        // settings window does (#212).
        links.state.settings_open.store(
            open.is_some()
                || self.library.is_some()
                || achievements.is_some_and(|one| one.is_open()),
            Ordering::Relaxed,
        );
        links.controller_held.store(
            open.is_some_and(SessionSettings::waits_for_press),
            Ordering::Relaxed,
        );
        saved
    }

    /// Draws the settings window, while it is open, and does what the user
    /// asked of it. Gives the settings and the window mode saved.
    fn show_settings(
        &mut self,
        ui: &egui::Ui,
        now: Instant,
        links: &BarLinks<'_>,
    ) -> Option<(Settings, WindowMode)> {
        let settings = self.settings.as_mut()?;
        // Before the window says whether it sets a binding, so that an end
        // already given is not started again.
        settings.take_controllers(links.controllers.names());
        settings.take_arrivals(links.state.take_capture(), now);
        settings.take_pad_arrival(links.state.take_pad_capture());
        let closed = settings
            .show(ui)
            .and_then(|action| settings.act(action, |folder| pick_folder(links.window, folder)))?;
        self.settings = None;
        match closed {
            Closed::Cancelled => None,
            Closed::Saved(saved, mode) => {
                self.folder = saved.recordings_folder.clone();
                self.saved = Some((*saved).clone());
                Some((*saved, mode))
            }
        }
    }
}

/// The decoder and the output of the console's sound.
struct Sound {
    decoder: AudioDecoder,
    output: AudioOutput,
    /// Packets decoded into sound for the output.
    decoded: u64,
    /// Packets skipped as undecodable.
    skipped: u64,
}

impl Sound {
    /// The default output device and a decoder, or nothing, with a warning,
    /// when either cannot start: the session goes on without sound. With
    /// `measure`, the output keeps the sound path's figures (T156).
    fn open(catch_up: CatchUp, measure: bool) -> Option<Self> {
        let opened = AudioDecoder::new()
            .map_err(|error| error.to_string())
            .and_then(|decoder| {
                AudioOutput::open_default(catch_up, measure)
                    .map(|output| Self {
                        decoder,
                        output,
                        decoded: 0,
                        skipped: 0,
                    })
                    .map_err(|error| error.to_string())
            });
        match opened {
            Ok(sound) => Some(sound),
            Err(error) => {
                tracing::warn!(%error, "the session goes on without sound");
                None
            }
        }
    }

    /// Decodes `packet` and queues its sound. Gives how long decoding took.
    fn play(&mut self, packet: &EncodedAudioPacket) -> Duration {
        let started = Instant::now();
        let decoded = self.decoder.decode(packet);
        let took = started.elapsed();
        match decoded {
            Ok(blocks) => {
                self.decoded += 1;
                for block in &blocks {
                    self.output.push(block);
                }
            }
            Err(error) => {
                self.skipped += 1;
                tracing::debug!(%error, "audio packet skipped");
            }
        }
        took
    }

    /// The output's figures and its playout's counts, when it measures.
    fn report(&self) -> Option<SoundReport> {
        self.output.measures().map(|figures| SoundReport {
            figures,
            stats: self.output.stats(),
        })
    }
}

/// Feeds the test pattern one empty frame at each tick until the window
/// closes. A tick that was missed is not made up.
/// How often a screen is drawn again while it waits, so that the minutes
/// left of a sign-in code stay right.
const SCREEN_REDRAW: Duration = Duration::from_secs(10);

/// What the recording badge takes of the corner it shares with the warning
/// of a poor connection, in points.
const BADGE_SPACE: f32 = 60.0;

/// How often the picker asks for the consoles again while it shows them
/// (#227).
const RELIST_EVERY: Duration = Duration::from_secs(10);

/// The end of one job of the screens.
enum Step {
    Checked(Result<(), StoredSignInError>),
    Requested(Result<DeviceCode, AuthError>),
    Waited(Result<(), AuthError>),
    Listed(Result<Vec<ConsoleEntry>, SignallingError>),
    SignedOut(Result<(), AuthError>),
    /// A console was asked to turn off (#211).
    TurnedOff(Result<(), CommandError>),
    /// Xbox Live was asked for the games of the console of this server ID
    /// (#212), and for its drives (#255).
    GamesListed(String, Result<Vec<Game>, CommandError>, Vec<Drive>),
    /// The art that games lacked was fetched (#212).
    ArtFetched,
}

/// A running job of the screens.
type Work<'a> = Pin<Box<dyn Future<Output = Step> + 'a>>;

/// Where a session started from the screens runs.
enum Place {
    Console(ConsoleEntry),
    /// In the cloud, with this game (#237).
    Cloud(CloudGame),
}

impl Place {
    fn target(&self) -> Target<'_> {
        match self {
            Self::Console(console) => Target::Console(Some(&console.server_id), None),
            Self::Cloud(game) => Target::Cloud(game),
        }
    }

    /// What the loading screen says while the session starts.
    fn starting(&self) -> String {
        match self {
            Self::Console(console) => loading::connecting_to(&console.name),
            Self::Cloud(game) => loading::starting_in_cloud(&game.name),
        }
    }
}

/// The cloud's games being asked for (#237).
type CloudList<'a> = Pin<Box<dyn Future<Output = Result<Vec<CloudGame>, CloudLibraryError>> + 'a>>;

/// Shows the kept cloud games in `view`, and asks Xbox Cloud Gaming for
/// them; not while the user hides them (#246).
fn open_cloud<'a>(
    cloud: &'a SignallingClient,
    library: &'a CloudLibrary,
    view: &mut LibraryView,
) -> Option<CloudList<'a>> {
    if !view.has_cloud() {
        return None;
    }
    view.open_cloud(library.kept());
    Some(Box::pin(library.refresh(cloud)))
}

/// The progress in a game being asked for (#249): its title ID, and what
/// Xbox Live gave.
type ProgressAsk<'a> = Pin<Box<dyn Future<Output = (u32, Result<GameProgress, ApiError>)> + 'a>>;

/// Asks Xbox Live what the user did in the game `title_id`, in the window's
/// language.
fn ask_progress<'a>(manager: &'a TokenManager, api: &'a XboxApi, title_id: u32) -> ProgressAsk<'a> {
    let language = text::language().tag();
    Box::pin(async move {
        let token = library::token(manager).await;
        let result = match &token {
            Ok(token) => game_progress::ask(api, token, language, title_id).await,
            Err(_) => Err(ApiError::NoToken),
        };
        (title_id, result)
    })
}

/// The owned games being asked for (#252).
type OwnedList<'a> = Pin<Box<dyn Future<Output = Result<Vec<OwnedGame>, ApiError>> + 'a>>;

/// Shows the kept owned games in `view`, and asks for them.
fn open_owned<'a>(
    manager: &'a TokenManager,
    library: &'a OwnedLibrary,
    view: &mut LibraryView,
) -> OwnedList<'a> {
    view.open_owned(library.kept());
    Box::pin(async move {
        match &manager.licensing_token().await {
            Ok(token) => library.refresh(token).await,
            Err(error) => {
                tracing::info!(%error, "no token for the owned games");
                Err(ApiError::NoToken)
            }
        }
    })
}

/// A console being asked to turn on (#263): its server ID, and what came of
/// it.
type TurnOnAsk<'a> = Pin<Box<dyn Future<Output = (String, Result<(), CommandError>)> + 'a>>;

/// An install being asked for (#252): the server ID, the product ID, and
/// whether the console took it.
type InstallAsk<'a> =
    Pin<Box<dyn Future<Output = (String, String, Result<(), CommandError>)> + 'a>>;

fn ask_install<'a>(
    manager: &'a TokenManager,
    library: Option<&'a Library>,
    server_id: String,
    product_id: String,
) -> InstallAsk<'a> {
    Box::pin(async move {
        let result = match (library, library::token(manager).await) {
            (Some(library), Ok(token)) => library.install(&token, &server_id, &product_id).await,
            (None, _) => Err(CommandError::Unreachable),
            (_, Err(error)) => Err(error),
        };
        (server_id, product_id, result)
    })
}

/// An uninstall that runs (#253): the server ID, the product ID, and what
/// came of it.
type UninstallAsk<'a> =
    Pin<Box<dyn Future<Output = (String, String, Result<(), UninstallError>)> + 'a>>;

fn ask_uninstall<'a>(
    manager: &'a TokenManager,
    library: Option<&'a Library>,
    server_id: String,
    product_id: String,
) -> UninstallAsk<'a> {
    Box::pin(async move {
        let result = match (library, library::token(manager).await) {
            (Some(library), Ok(token)) => library.uninstall(&token, &server_id, &product_id).await,
            (None, _) => Err(CommandError::Unreachable.into()),
            (_, Err(error)) => Err(error.into()),
        };
        (server_id, product_id, result)
    })
}

/// The downloads of a console being asked for (#252), with its server ID.
type DownloadsAsk<'a> =
    Pin<Box<dyn Future<Output = (String, Result<Vec<Download>, CommandError>)> + 'a>>;

fn ask_downloads<'a>(
    manager: &'a TokenManager,
    library: Option<&'a Library>,
    server_id: String,
) -> DownloadsAsk<'a> {
    Box::pin(async move {
        let result = match (library, library::token(manager).await) {
            (Some(library), Ok(token)) => library.downloads(&token, &server_id).await,
            (None, _) => Err(CommandError::Unreachable),
            (_, Err(error)) => Err(error),
        };
        (server_id, result)
    })
}

/// The friends being asked for (#250).
type FriendsAsk<'a> = Pin<Box<dyn Future<Output = Result<Vec<Friend>, ApiError>> + 'a>>;

/// A running request for when the library's games were played (#259).
type HistoryAsk<'a> = Pin<Box<dyn Future<Output = Result<play_history::Answer, ApiError>> + 'a>>;

/// Asks for what the library's order needs.
fn ask_history<'a>(
    manager: &'a TokenManager,
    api: &'a XboxApi,
    wanted: play_history::Wanted,
) -> HistoryAsk<'a> {
    let language = text::language().tag();
    Box::pin(async move {
        match &library::token(manager).await {
            Ok(token) => play_history::ask(api, token, language, wanted).await,
            Err(_) => Err(ApiError::NoToken),
        }
    })
}

/// Asks Xbox Live for the user's friends, in the window's language.
fn ask_friends<'a>(manager: &'a TokenManager, api: &'a XboxApi) -> FriendsAsk<'a> {
    let language = text::language().tag();
    Box::pin(async move {
        match &library::token(manager).await {
            Ok(token) => friends::ask(api, token, language).await,
            Err(_) => Err(ApiError::NoToken),
        }
    })
}

/// The next picture that was fetched, or never without a client.
async fn next_picture(fetch: &mut Option<PictureFetch>) -> (PictureName, Option<Picture>) {
    match fetch {
        Some(fetch) => fetch.next().await,
        None => std::future::pending().await,
    }
}

/// The end of the request for the cloud's games, or never when none runs.
async fn next_cloud_list(
    list: &mut Option<CloudList<'_>>,
) -> Result<Vec<CloudGame>, CloudLibraryError> {
    match list {
        Some(list) => list.await,
        None => std::future::pending().await,
    }
}

/// The next cloud game whose art was fetched, or never without art.
async fn next_art(fetch: &mut Option<ArtFetch>) -> String {
    match fetch {
        Some(fetch) => fetch.next().await,
        None => std::future::pending().await,
    }
}

/// Why the screens of one account ended.
enum Exit {
    /// The window closed.
    Closed,
    /// The window goes on with this account, whose picker then shows the
    /// line if there is one (#286).
    To(AccountId, Option<&'static str>),
}

/// The window's own input and options, which outlast an account's screens.
struct WindowLinks<'a> {
    options: PlayOptions,
    stopped: Pin<&'a mut oneshot::Receiver<()>>,
    keyboard_mouse: Option<mpsc::UnboundedReceiver<WindowInput>>,
}

/// Shows the screens of the account in use, and of each that the user
/// switches to, until the window closes (#286).
///
/// Everything that belongs to an account lives in one call of
/// [`run_screens`], so that no answer that was asked for with one account
/// can reach the screens or the files of another.
async fn run_accounts(
    accounts: &mut Accounts,
    connect: &Connect,
    options: &PlayOptions,
    screen: &mut Screen,
    stopped: oneshot::Receiver<()>,
    keyboard_mouse: Option<mpsc::UnboundedReceiver<WindowInput>>,
) -> Result<(), PlayError> {
    tokio::pin!(stopped);
    let mut links = WindowLinks {
        options: options.clone(),
        stopped,
        keyboard_mouse,
    };
    let mut used = accounts.current().clone();
    let mut signed_in = connect(accounts, &used).map_err(PlayError::Setup)?;
    let mut arrival = None;
    loop {
        match run_screens(&signed_in, accounts, &used, arrival, screen, &mut links).await? {
            Exit::Closed => return Ok(()),
            Exit::To(next, line) => {
                // What still holds it, such as a task that ends late, can
                // then neither ask nor store anything.
                signed_in.manager.leave().await;
                arrival = Some(line);
                signed_in = match connect(accounts, &next) {
                    Ok(signed_in) => {
                        used = next;
                        signed_in
                    }
                    Err(error) => {
                        tracing::warn!(%error, "the account could not be switched to");
                        arrival = Some(Some(text::accounts_not_changed()));
                        accounts.stop_adding();
                        used = accounts.current().clone();
                        connect(accounts, &used).map_err(PlayError::Setup)?
                    }
                };
                // One that is being added is in the list once signed in.
                let listed = accounts.all().iter().any(|account| account.id == used);
                if listed && let Err(error) = accounts.choose(&used) {
                    tracing::warn!(%error, "the account in use could not be kept");
                }
            }
        }
    }
}

/// Notes in `accounts` that the user signed in to the account `used` with
/// its code. Gives where the window goes, when that is not on with `used`.
async fn after_sign_in(
    manager: &TokenManager,
    accounts: &mut Accounts,
    used: &AccountId,
) -> Option<Exit> {
    let identity = manager.identity();
    if let Some(identity) = &identity
        && accounts.belongs_elsewhere(used, identity)
    {
        manager.leave().await;
    }
    match accounts.settle(used, identity) {
        Ok(place) if place == *used => None,
        Ok(place) => Some(Exit::To(place, Some(text::accounts_renewed()))),
        Err(error) => {
            tracing::warn!(%error, "the sign-in could not be added to the accounts");
            accounts.stop_adding();
            Some(Exit::To(
                accounts.current().clone(),
                Some(text::accounts_not_changed()),
            ))
        }
    }
}

/// Checks the stored sign-in of the account `used` and shows the screens
/// that follow, and the sessions started from them, until the window closes
/// or goes to another account. One job runs at a time, beside the window's
/// input; a session holds the window until it ends. `arrival` is set after a
/// switch, with the line to show.
async fn run_screens(
    signed_in: &SignedIn,
    accounts: &mut Accounts,
    used: &AccountId,
    mut arrival: Option<Option<&'static str>>,
    screen: &mut Screen,
    links: &mut WindowLinks<'_>,
) -> Result<Exit, PlayError> {
    let WindowLinks {
        options,
        stopped,
        keyboard_mouse,
    } = links;
    let manager = signed_in.manager.as_ref();
    let folder = signed_in.folder.as_deref();
    let mut folder_pick: Option<FolderPick> = None;
    let mut button_reader: Option<ButtonReader> = None;
    let controllers = screen.controllers.clone();
    controllers.refresh();
    // The controller drives the screens, but not a session (#209).
    let mut ui_pad = Some(UiPad::start(Arc::clone(&screen.picker_battery)));
    let mut shown = UiScreen::Checking;
    // Before the work, which borrows it (#212).
    let library = Library::new(folder)
        .inspect_err(|error| tracing::warn!(%error, "the library cannot be asked"))
        .ok();
    let cloud_library = cloud_library_of(signed_in)
        .inspect_err(|error| tracing::warn!(%error, "the cloud's games cannot be asked for"))
        .ok();
    let mut cloud_list: Option<CloudList<'_>> = None;
    let owned_library = OwnedLibrary::new(folder)
        .inspect_err(|error| tracing::warn!(%error, "the owned games cannot be asked for"))
        .ok();
    let mut owned_list: Option<OwnedList<'_>> = None;
    // One at a time: the page of a game hides the button of another only
    // while it is asked, so later ones wait here.
    let mut installs_to_ask: VecDeque<(String, String)> = VecDeque::new();
    let mut asking_install: Option<InstallAsk<'_>> = None;
    let mut uninstalls_to_ask: VecDeque<(String, String)> = VecDeque::new();
    let mut uninstalling: Option<UninstallAsk<'_>> = None;
    let mut asking_downloads: Option<DownloadsAsk<'_>> = None;
    let mut art_fetch = GameArt::new()
        .ok()
        .zip(folder.map(CloudArtStore::of_account))
        .map(|(art, store)| ArtFetch::new(art, store));
    let mut picture_fetch = PictureFetch::new().ok();
    let mut capture_work = CaptureWork::new();
    let mut console_capture_work = ConsoleCaptureWork::new(Arc::clone(&signed_in.manager));
    let mut store_work = (!phone::IS_PHONE).then(StoreWork::new).flatten();
    let xbox_api = XboxApi::new()
        .inspect_err(|error| tracing::warn!(%error, "Xbox Live cannot be asked"))
        .ok();
    let mut asking_progress: Option<ProgressAsk<'_>> = None;
    let mut asking_friends: Option<FriendsAsk<'_>> = None;
    let mut asking_history: Option<HistoryAsk<'_>> = None;
    let mut work: Option<Work<'_>> = Some(Box::pin(async {
        Step::Checked(stored_sign_in::use_stored_sign_in(manager).await)
    }));
    let mut next_job: Option<Job> = None;
    // The settings window can change it; the next listing uses the new one.
    let mut session_start = options.session_start;
    // The settings the client runs with, as the configuration file held
    // them at the start and as saves have applied since (#163).
    let stored = config::load_default().map(|config| Settings::of(&config));
    // Whether to look for a newer release is asked once, and not when the
    // answer could not be kept (#218).
    let mut notes = Notes::default();
    if release_check::OFFERED
        && let Ok(Settings {
            check_releases: None,
            ..
        }) = &stored
    {
        notes.releases.question = Some(Question::new());
    }
    let mut asking_release = None;
    let mut asking_access = Some(Box::pin(controller_access::is_blocked()));
    let mut release_asked = false;
    let mut running = stored.unwrap_or_default();
    // The clients of another account do not know what was saved since the
    // window opened.
    signed_in.cloud.set_region(running.cloud_region.name());
    for client in [&signed_in.client, &signed_in.cloud] {
        client.set_resolution(running.max_resolution.unwrap_or_default().into());
    }
    let mut account_menu = AccountMenu::default();
    account_menu.follow(accounts, used);
    // What was noted of the account, so that a failure is not tried again.
    let mut noted = None;
    let mut code: Option<DeviceCode> = None;
    // The "My library" tab, kept across sessions (#212).
    let mut library_view = LibraryView::new(
        signed_in.folder.clone().map(LibraryStore::in_folder),
        folder.map(CloudArtStore::of_account),
    );
    library_view.show_cloud_games(running.cloud_games);
    library_view.restore_order();
    library_view.shortcuts = GameShortcuts::of_user();
    // What the desktop is told of while the window is not in front (#258).
    let notifier = Notifier::new()
        .inspect_err(|error| tracing::info!(%error, "there are no notifications"))
        .ok();
    let mut friends_online = FriendsOnline::default();
    let mut redraw = tokio::time::interval(SCREEN_REDRAW);
    let mut spinner = tokio::time::interval(loading::REDRAW);
    // The consoles that were asked to turn on or off (#228).
    let mut power_requests = PowerRequests::default();
    // The consoles still to be asked to turn on, and the one being asked
    // (#263).
    let mut to_turn_on: VecDeque<String> = VecDeque::new();
    let mut turning_on: Option<TurnOnAsk<'_>> = None;
    // The consoles being asked for again, for their states (#227).
    let mut relisting = None;
    // The cloud token being asked for, for the regions that come with it,
    // and whether it was since the settings showed them (#238).
    let mut asking_regions = None;
    let mut regions_asked = false;
    let mut relist = tokio::time::interval(RELIST_EVERY);
    relist.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut away = screen.state.away.subscribe();
    loop {
        // Nobody sees the answers, so nothing is asked for but what the user
        // began, such as the sign-in, which goes on in a browser (#267).
        if work.is_none() && next_job.is_none() {
            tokio::select! {
                _ = stopped.as_mut() => return Ok(Exit::Closed),
                _ = away.wait_for(|away| !away) => {}
            }
        }
        if let Some(job) = next_job.take() {
            // Dropped before anything else is asked: left waiting during a
            // session, it could hold the lock on the tokens.
            relisting = None;
            asking_regions = None;
            if asking_release.take().is_some() {
                release_asked = false;
            }
            asking_friends = None;
            library_view.friends.given_up();
            friends_online.forget();
            relist.reset();
            let session = match job {
                Job::StartSession(console) => Some((Place::Console(console), None)),
                Job::StartGame(console, game) => Some((Place::Console(console), Some(game))),
                Job::StartCloudGame(game) => Some((Place::Cloud(game), None)),
                job => {
                    if job == Job::SignOut {
                        // The games are the account's.
                        cloud_list = None;
                        owned_list = None;
                        asking_progress = None;
                        if let Some(work) = &mut console_capture_work {
                            work.stop();
                        }
                        if let Some(work) = &mut store_work {
                            work.stop();
                        }
                        library_view.captures.xbox_live.stopped();
                        to_turn_on.clear();
                        turning_on = None;
                        installs_to_ask.clear();
                        asking_install = None;
                        uninstalls_to_ask.clear();
                        uninstalling = None;
                        asking_history = None;
                        asking_downloads = None;
                        if let Some(fetch) = &mut art_fetch {
                            fetch.forget();
                        }
                        if let Some(fetch) = &mut picture_fetch {
                            fetch.forget();
                        }
                    }
                    work = Some(start_job(signed_in, job, code.take(), library.as_ref()));
                    None
                }
            };
            if let Some((place, mut game)) = session {
                {
                    // As `relisting`, above.
                    cloud_list = None;
                    owned_list = None;
                    asking_progress = None;
                    library_view.cloud_updating = false;
                    library_view.owned_given_up();
                    if let Some(work) = &mut console_capture_work {
                        work.stop();
                    }
                    if let Some(work) = &mut store_work {
                        work.stop();
                    }
                    library_view.store_view.given_up();
                    library_view.captures.xbox_live.stopped();
                    to_turn_on.clear();
                    turning_on = None;
                    installs_to_ask.clear();
                    asking_install = None;
                    uninstalls_to_ask.clear();
                    uninstalling = None;
                    library_view.uninstalls_given_up();
                    asking_history = None;
                    library_view.history_given_up();
                    asking_downloads = None;
                    library_view.installs.given_up(Instant::now());
                    if let Place::Console(console) = &place {
                        power_requests.forget(&console.server_id);
                    }
                    screen
                        .draw_screen(
                            &mut shown,
                            &manager.state(),
                            &mut library_view,
                            &mut notes,
                            &mut account_menu,
                        )
                        .map_err(StreamFault::from)?;
                    // The session reads the controller for the console.
                    drop(ui_pad.take());
                    let mut reconnect = Reconnect::default();
                    let mut attempt = None;
                    // Whether the user ended the session (#211). A session
                    // the user ends is never tried again.
                    let mut ended_by_user = false;
                    let ended = loop {
                        if let (Some(number), Place::Console(console)) = (attempt, &place) {
                            tracing::info!(number, of = reconnect::TRIES, "reconnecting");
                            // Beneath "Loading" while it waits and tries.
                            screen.loading_detail = Some(text::loading_reconnecting(
                                &console.name,
                                number,
                                reconnect::TRIES,
                            ));
                            screen.progress = Progress::default();
                            if !wait_to_reconnect(
                                screen,
                                reconnect::gap(number),
                                stopped,
                                &mut spinner,
                            )
                            .await?
                            {
                                return Ok(Exit::Closed);
                            }
                        } else {
                            // Beneath "Loading" until the first picture.
                            screen.loading_detail = Some(place.starting());
                        }
                        let (end, ended_by_bar) = oneshot::channel();
                        screen.bar = Some(SessionBar::new(
                            end,
                            options.recordings_folder.clone(),
                            running.clone(),
                            signed_in,
                        ));
                        let mut closed = false;
                        // Whether the phone showed another app (#267).
                        let mut left = false;
                        let mut away = screen.state.away.subscribe();
                        // The game starts once, on the first try (#212).
                        screen.pending_launch = game.take();
                        let streamed = stream_console(
                            signed_in,
                            options,
                            place.target(),
                            screen,
                            async {
                                tokio::select! {
                                    // A closed window, or a window thread that has gone.
                                    _ = stopped.as_mut() => closed = true,
                                    // "End session", or the controller combination.
                                    _ = ended_by_bar => ended_by_user = true,
                                    Ok(_) = away.wait_for(|away| *away) => left = true,
                                }
                            },
                            keyboard_mouse,
                        )
                        .await;
                        if let Some(mut bar) = screen.bar.take() {
                            bar.recorder.stop();
                            if let Some(saved) = bar.saved.take() {
                                session_start = adopt_saved(
                                    &saved,
                                    options,
                                    &mut running,
                                    keyboard_mouse,
                                    &screen.proxy,
                                    [&signed_in.client, &signed_in.cloud],
                                );
                                library_view.show_cloud_games(running.cloud_games);
                            }
                        }
                        // The settings window closes with the session.
                        screen.state.settings_open.store(false, Ordering::Relaxed);
                        screen.state.set_capturing(false);
                        screen.state.set_capturing_pad(false);
                        screen.controller_held.store(false, Ordering::Relaxed);
                        if let (true, Place::Console(console), Some(folder)) =
                            (screen.picture_shown, &place, folder)
                        {
                            last_console::remember(folder, &console.server_id);
                        }
                        if closed {
                            return Ok(Exit::Closed);
                        }
                        // The stage that a start had reached when it
                        // failed, before the first picture.
                        let stage = (!screen.picture_shown)
                            .then(|| screen.progress.current(Instant::now()))
                            .flatten();
                        let outcome = reconnect::Outcome {
                            connection_lost: matches!(
                                &streamed,
                                Ok(received) if received.ending == Ending::ConnectionLost
                            ),
                            failed: streamed.is_err(),
                            shown_for: screen.picture_at.map(|at| at.elapsed()),
                        };
                        let ended = match streamed {
                            Ok(received) => {
                                tracing::info!(
                                    frames = received.frames,
                                    after_gap = received.after_gap,
                                    audio_packets = received.audio_packets,
                                    ending = ?received.ending,
                                    "the session ended"
                                );
                                let reason = match &place {
                                    Place::Console(_) => session_end::after_stream(received.ending),
                                    Place::Cloud(_) => {
                                        session_end::after_cloud_stream(received.ending)
                                    }
                                };
                                match reason {
                                    _ if left => Ended::Told(text::end_left_app()),
                                    Some(reason) => Ended::WithReason {
                                        reason: reason.into(),
                                        stage: None,
                                    },
                                    None => Ended::ByUser,
                                }
                            }
                            Err(error) => {
                                tracing::warn!(%error, "the session failed");
                                if let Some((code, message)) = session_end::service_reason(&error) {
                                    tracing::warn!(
                                        code = code.unwrap_or("none"),
                                        message = message.unwrap_or("none"),
                                        "the streaming service gave its reason"
                                    );
                                }
                                Ended::WithReason {
                                    reason: session_end::line(&error),
                                    stage: stage.clone(),
                                }
                            }
                        };
                        // A new cloud session could wait for a server again
                        // and use more playtime, so the user decides.
                        let next = match &place {
                            Place::Console(_) => reconnect.after(outcome),
                            Place::Cloud(_) => reconnect::Next::End,
                        };
                        match next {
                            reconnect::Next::Try(number) => attempt = Some(number),
                            reconnect::Next::GiveUp => {
                                tracing::warn!("the tries to reconnect failed");
                                break Ended::WithReason {
                                    reason: text::end_reconnect_failed().into(),
                                    stage,
                                };
                            }
                            reconnect::Next::End => break ended,
                        }
                    };
                    (shown, next_job) = match &place {
                        Place::Console(console) => screens::after_session_on(
                            console,
                            ended,
                            ended_by_user,
                            options.turn_off_after,
                        ),
                        // No console ran, so none is asked to turn off.
                        Place::Cloud(_) => screens::after_session(ended),
                    };
                    ui_pad = Some(UiPad::start(Arc::clone(&screen.picker_battery)));
                    continue;
                }
            }
        }
        // Before the screen says whether it sets a binding, so that an end
        // already given is not started again.
        if let Some(binding) = screen.state.take_capture() {
            shown = screens::after_capture(&shown, binding);
        }
        if let Some(input) = screen.state.take_pad_capture() {
            shown = screens::after_pad_capture(&shown, input);
        }
        if let UiScreen::Settings { draft, .. } = &mut shown {
            draft.take_controllers(controllers.names());
            draft.cloud_regions = manager.cloud_regions();
            draft.newer_release = notes.releases.newer;
        }
        // A web token says whose account it is: the first time for a sign-in
        // of an earlier version, and with a new gamertag later (#286).
        let identity = manager.identity();
        if let Some(identity) = &identity
            && noted.as_ref() != Some(identity)
            && accounts.all().iter().any(|account| account.id == *used)
            && accounts.is_news(used, identity)
            && !accounts.belongs_elsewhere(used, identity)
        {
            if let Err(error) = accounts.settle(used, Some(identity.clone())) {
                tracing::warn!(%error, "the account's name could not be kept");
            }
            account_menu.follow(accounts, used);
        }
        noted = identity.or(noted);
        let mut action = screen
            .draw_screen(
                &mut shown,
                &manager.state(),
                &mut library_view,
                &mut notes,
                &mut account_menu,
            )
            .map_err(StreamFault::from)?;
        while let Some(done) = action {
            (shown, next_job) = match done {
                Action::ShowTab(Tab::Settings) => (
                    screens::open_settings(
                        &shown,
                        settings_draft(&screen.state, &controllers, manager),
                    ),
                    None,
                ),
                Action::ShowTab(tab) => match screens::leave_settings(&shown) {
                    Ok(beneath) => {
                        library_view.tab = tab;
                        if tab == Tab::Friends {
                            library_view.fill_from(
                                || {
                                    owned_library
                                        .as_ref()
                                        .map_or(Vec::new(), OwnedLibrary::kept)
                                },
                                || {
                                    cloud_library
                                        .as_ref()
                                        .map_or(Vec::new(), CloudLibrary::kept)
                                },
                            );
                        }
                        if let (Tab::Library, true, None, Some(cloud_library)) = (
                            tab,
                            screens::offers_library(&beneath),
                            &cloud_list,
                            &cloud_library,
                        ) {
                            cloud_list =
                                open_cloud(&signed_in.cloud, cloud_library, &mut library_view);
                        }
                        let job = (tab == Tab::Library)
                            .then(|| open_library(&beneath, &mut library_view, folder, None))
                            .flatten();
                        (beneath, job)
                    }
                    Err(settings) => (*settings, None),
                },
                Action::LibraryConsole(server_id) => (
                    shown.clone(),
                    open_library(&shown, &mut library_view, folder, Some(server_id)),
                ),
                Action::Install {
                    server_id,
                    product_id,
                } => {
                    tracing::info!("asking a console to install a game");
                    installs_to_ask.push_back((server_id, product_id));
                    (shown.clone(), None)
                }
                Action::TurnOn(server_id) => {
                    tracing::info!("asking a console to turn on");
                    let now = Instant::now();
                    power_requests.asked(&server_id, Power::On, now);
                    let mut after = screens::told(&shown, None);
                    power_requests.mark(screens::shown_consoles(&mut after), now);
                    to_turn_on.push_back(server_id);
                    (after, None)
                }
                Action::Uninstall {
                    server_id,
                    product_id,
                } => {
                    tracing::info!("asking a console to uninstall a game");
                    uninstalls_to_ask.push_back((server_id, product_id));
                    (shown.clone(), None)
                }
                Action::Account(AccountAction::Open) => match screens::leave_settings(&shown) {
                    Ok(beneath) => {
                        account_menu.open();
                        (beneath, None)
                    }
                    Err(settings) => (*settings, None),
                },
                Action::Account(AccountAction::Switch(id)) => {
                    tracing::info!("switching to another account");
                    return Ok(Exit::To(id, None));
                }
                Action::Account(AccountAction::Add) => match accounts.add() {
                    Ok(id) => {
                        tracing::info!("adding an account");
                        return Ok(Exit::To(id, None));
                    }
                    Err(error) => {
                        tracing::warn!(%error, "no account can be added");
                        account_menu.failed(text::accounts_not_changed());
                        (shown.clone(), None)
                    }
                },
                Action::Account(AccountAction::StopAdding) => {
                    tracing::info!("the account was not added");
                    accounts.stop_adding();
                    return Ok(Exit::To(accounts.current().clone(), None));
                }
                Action::Account(AccountAction::SignOut(id)) if id == *used => {
                    account_menu.close();
                    (UiScreen::SigningOut, Some(Job::SignOut))
                }
                Action::Account(AccountAction::SignOut(id)) => {
                    match accounts.sign_out(&id) {
                        Ok(_) => tracing::info!("another account was signed out"),
                        Err(error) => {
                            tracing::warn!(%error, "another account was not signed out");
                            account_menu.failed(text::accounts_not_changed());
                        }
                    }
                    account_menu.follow(accounts, used);
                    (shown.clone(), None)
                }
                Action::CheckReleases(check) => {
                    tracing::info!(check, "whether to look for a newer release was answered");
                    // Kept for this run also when it cannot be stored.
                    running.check_releases = Some(check);
                    if let Err(error) = save_release_check(check) {
                        tracing::warn!(error, "the answer was not saved");
                    }
                    (shown.clone(), None)
                }
                Action::Settings(SettingsAction::TestMotor(motor)) => {
                    if let Some(reader) = &button_reader {
                        reader.test(motor);
                    }
                    (shown.clone(), None)
                }
                Action::Settings(SettingsAction::ClearLibrary) => {
                    if let Some(fetch) = &mut art_fetch {
                        fetch.forget();
                    }
                    if let Some(folder) = folder {
                        library::clear_kept(folder);
                    }
                    library_view.cleared();
                    (shown.clone(), None)
                }
                Action::Settings(SettingsAction::PickFolder) => {
                    // A second press while the chooser is open is ignored.
                    if let (None, UiScreen::Settings { draft, .. }) = (&folder_pick, &shown) {
                        tracing::info!("the folder chooser opened");
                        folder_pick = Some(pick_folder(&screen.window, draft.folder_to_open()));
                    }
                    (shown.clone(), None)
                }
                Action::Settings(SettingsAction::Save(settings, mode)) => {
                    let result = save_settings(&settings);
                    if result.is_ok() {
                        session_start = adopt_saved(
                            &settings,
                            options,
                            &mut running,
                            keyboard_mouse,
                            &screen.proxy,
                            [&signed_in.client, &signed_in.cloud],
                        );
                        let again = library_view.show_cloud_games(running.cloud_games);
                        if !library_view.has_cloud() {
                            cloud_list = None;
                        } else if let (true, Tab::Library, Some(cloud_library)) =
                            (again, library_view.tab, &cloud_library)
                        {
                            cloud_list =
                                open_cloud(&signed_in.cloud, cloud_library, &mut library_view);
                        }
                        // The window thread has gone when the window is closing.
                        let _ = screen.proxy.send_event(ToWindow::SetMode(mode));
                        let _ = screen.proxy.send_event(ToWindow::SetKeys(settings.keys));
                    }
                    (screens::after_save(&shown, result.map_err(Cow::from)), None)
                }
                done => screens::after_action(&shown, done),
            };
            if next_job.is_some() {
                break;
            }
            action = screen
                .draw_screen(
                    &mut shown,
                    &manager.state(),
                    &mut library_view,
                    &mut notes,
                    &mut account_menu,
                )
                .map_err(StreamFault::from)?;
        }
        screen.state.set_capturing(screens::is_capturing(&shown));
        screen
            .state
            .set_capturing_pad(screens::is_capturing_pad(&shown));
        let wanted = screens::read_controller(&shown);
        if button_reader.as_ref().map(|reader| &reader.controller) != wanted.as_ref() {
            button_reader = wanted.map(read_buttons);
        }
        // After a download ended, and never in place of other work.
        if next_job.is_none()
            && work.is_none()
            && let Some(server_id) = library_view.console.clone()
            && library_view.take_relist()
        {
            next_job = Some(Job::ListGames(server_id));
        }
        if next_job.is_some() {
            continue;
        }
        if let Some(fetch) = &mut art_fetch {
            fetch.want(library_view.take_wanted());
        }
        if let Some(fetch) = &mut picture_fetch {
            fetch.want(library_view.pictures.take_wanted());
        }
        let shows_captures = screens::shows_captures(&shown, &library_view);
        let recordings = || {
            let set = running.recordings_folder.clone();
            set.or_else(recording::folder)
        };
        let screenshots = || {
            let set = running.screenshots_folder.clone();
            set.or_else(screenshot::folder)
        };
        capture_work.start(library_view.captures.follow(shows_captures), || {
            [recordings(), screenshots()]
                .into_iter()
                .flatten()
                .collect()
        });
        library_view
            .store_view
            .set_country(StoreCountry::wanted(running.store_country));
        if let Some(work) = &mut store_work {
            work.start(library_view.store_view.take_wanted());
        }
        let in_front = !screen.state.unfocused.load(Ordering::Relaxed);
        if library_view.store_view.came_back(in_front) {
            library_view.ask_owned_again();
        }
        if let Some(work) = &mut console_capture_work {
            let wanted = library_view.captures.xbox_live.take_wanted();
            work.start(wanted, |capture| {
                if capture.kind.is_picture() {
                    screenshots()
                } else {
                    recordings()
                }
            });
        }
        if !library_view.page_open() {
            asking_progress = None;
        } else if let Some(title_id) = library_view.take_wanted_progress() {
            match &xbox_api {
                Some(api) => asking_progress = Some(ask_progress(manager, api, title_id)),
                None => library_view.progress_answered(title_id, Err(ApiError::Unreachable)),
            }
        }
        if uninstalling.is_none()
            && let Some((server_id, product_id)) = uninstalls_to_ask.pop_front()
        {
            uninstalling = Some(ask_uninstall(
                manager,
                library.as_ref(),
                server_id,
                product_id,
            ));
        }
        if turning_on.is_none()
            && let Some(server_id) = to_turn_on.pop_front()
        {
            turning_on = Some(Box::pin(async move {
                let result = turn(manager, &server_id, Power::On).await;
                (server_id, result)
            }));
        }
        if asking_install.is_none()
            && let Some((server_id, product_id)) = installs_to_ask.pop_front()
        {
            asking_install = Some(ask_install(
                manager,
                library.as_ref(),
                server_id,
                product_id,
            ));
        }
        // An install that was listed or downloaded since the last time.
        for (game, installed) in library_view.take_install_ends() {
            if !running.notify_installs_off
                && screen.state.unfocused.load(Ordering::Relaxed)
                && let Some(notifier) = &notifier
            {
                notifier.notify(notices::install_line(&game, installed));
            }
        }
        let shows_library = library_view.tab == Tab::Library && screens::offers_library(&shown);
        let follows_install =
            !shows_library && !running.notify_installs_off && library_view.installs.waits_for_one();
        if follows_install {
            if let Some(server_id) = library_view.installs.take_due_in_background(Instant::now()) {
                asking_downloads = Some(ask_downloads(manager, library.as_ref(), server_id));
            }
        } else if !shows_library {
            asking_downloads = None;
            library_view.installs.not_asking();
        } else {
            if let Some(owned_library) = &owned_library
                && library_view.take_owned_wanted()
            {
                owned_list = Some(open_owned(manager, owned_library, &mut library_view));
            }
            if let Some(server_id) = library_view.take_installs_due(Instant::now()) {
                asking_downloads = Some(ask_downloads(manager, library.as_ref(), server_id));
            }
        }
        let downloads_at = if shows_library {
            library_view
                .installs
                .next_due()
                .filter(|_| library_view.has_owned())
        } else {
            library_view
                .installs
                .next_due_in_background()
                .filter(|_| follows_install)
        };
        let shows_friends = screens::shows_friends(&shown, &library_view);
        // Only once the user is signed in and the consoles are listed.
        let follows_friends = !shows_friends
            && running.notify_friends
            && xbox_api.is_some()
            && library_view.console.is_some();
        if !running.notify_friends {
            friends_online.forget();
        }
        let friends_due = if shows_friends {
            library_view.friends.take_due(Instant::now())
        } else {
            let now = Instant::now();
            follows_friends && asking_friends.is_none() && friends_online.next_due(now) <= now
        };
        if !shows_friends && !follows_friends {
            asking_friends = None;
            library_view.friends.given_up();
        } else if friends_due {
            friends_online.asked(Instant::now());
            match &xbox_api {
                Some(api) => asking_friends = Some(ask_friends(manager, api)),
                None => {
                    let failed = Err(ApiError::Unreachable);
                    library_view.friends.answered(failed, Instant::now());
                }
            }
        }
        if !shows_library {
            asking_history = None;
            library_view.history_given_up();
        } else if let Some(wanted) = library_view.take_wanted_history() {
            match &xbox_api {
                Some(api) => asking_history = Some(ask_history(manager, api, wanted)),
                None => library_view.history_answered(Err(ApiError::Unreachable)),
            }
        }
        let friends_at = if shows_friends {
            library_view.friends.next_due()
        } else {
            (follows_friends && asking_friends.is_none())
                .then(|| friends_online.next_due(Instant::now()))
        };
        if !screens::shows_cloud_region(&shown) {
            regions_asked = false;
        } else if !regions_asked && manager.cloud_regions().is_empty() {
            regions_asked = true;
            asking_regions = Some(Box::pin(manager.streaming_token(Offering::Cloud)));
        }
        if !release_check::OFFERED || running.check_releases != Some(true) {
            asking_release = None;
            release_asked = false;
            notes.releases.newer = None;
        } else if !release_asked {
            release_asked = true;
            asking_release = Some(Box::pin(release_check::newer()));
        }
        // A popup or a change that egui shows a frame after an input (B16).
        let repaint_at = screen.ui.repaint_at();
        tokio::select! {
            // A closed window, or a window thread that has gone.
            _ = stopped.as_mut() => return Ok(Exit::Closed),
            step = next_step(&mut work) => {
                work = None;
                match step {
                    Step::GamesListed(server_id, result, drives) => {
                        library_view.drives_listed(&server_id, drives);
                        if let Err(error) = &result {
                            tracing::info!(%error, "the library was not updated");
                        }
                        next_job = library_view.listed(&server_id, result).map(Job::FetchArt);
                    }
                    Step::ArtFetched => library_view.art_updated(),
                    mut step => {
                        match &mut step {
                            Step::Listed(Ok(entries)) => power_requests.mark(entries, Instant::now()),
                            Step::TurnedOff(result) => {
                                if let Some(console) = screens::asked_to_turn_off(&shown, result) {
                                    power_requests.asked(
                                        &console.server_id,
                                        Power::Off,
                                        Instant::now(),
                                    );
                                }
                            }
                            _ => {}
                        }
                        let listed = matches!(step, Step::Listed(_));
                        if matches!(step, Step::Waited(Ok(()))) {
                            if let Some(exit) = after_sign_in(manager, accounts, used).await {
                                return Ok(exit);
                            }
                            account_menu.follow(accounts, used);
                        }
                        if let Step::SignedOut(result) = &step {
                            // Also when its sign-in could not be deleted.
                            if let Some(folder) = folder {
                                library::clear_account(folder);
                            }
                            if result.is_ok()
                                && let Err(error) = accounts.sign_out(used)
                            {
                                tracing::warn!(%error, "the account stays in the list");
                            }
                            if accounts.current() != used {
                                tracing::info!("signed out; another account is used");
                                return Ok(Exit::To(accounts.current().clone(), None));
                            }
                            account_menu.follow(accounts, used);
                            library_view.signed_out();
                            friends_online.forget();
                            library_view.friends = FriendsView::default();
                        }
                        (shown, next_job, code) = after_step(&shown, step, session_start, folder);
                        if matches!(shown, UiScreen::Consoles { .. })
                            && let Some(line) = arrival.take()
                        {
                            shown = screens::switched(shown, line);
                        }
                        // The games last played show beside the consoles
                        // (#221).
                        if listed && next_job.is_none() {
                            next_job = open_library(&shown, &mut library_view, folder, None);
                            // After a session that the library started.
                            if let (Tab::Library, None, Some(cloud_library)) =
                                (library_view.tab, &cloud_list, &cloud_library)
                            {
                                cloud_list = open_cloud(
                                    &signed_in.cloud,
                                    cloud_library,
                                    &mut library_view,
                                );
                            }
                        }
                    }
                }
            }
            listed = next_cloud_list(&mut cloud_list) => {
                cloud_list = None;
                library_view.cloud_listed(listed.map_err(|error| {
                    tracing::info!(%error, "the cloud's games were not updated");
                    cloud_error::list_line(&error)
                }));
            }
            product_id = next_art(&mut art_fetch) => library_view.cloud_art_fetched(&product_id),
            (title_id, result) = next_list(&mut asking_progress) => {
                asking_progress = None;
                library_view.progress_answered(title_id, result);
            }
            answer = next_list(&mut asking_history) => {
                asking_history = None;
                library_view.history_answered(answer);
            }
            owned = next_list(&mut owned_list) => {
                owned_list = None;
                library_view.owned_listed(owned);
            }
            (server_id, product_id, result) = next_list(&mut uninstalling) => {
                uninstalling = None;
                tracing::info!(done = result.is_ok(), "an uninstall ended");
                library_view.uninstalled(&server_id, &product_id, result, Instant::now());
            }
            (server_id, result) = next_list(&mut turning_on) => {
                turning_on = None;
                if let Err(error) = result {
                    tracing::info!(%error, "a console did not turn on");
                    power_requests.forget(&server_id);
                    shown = screens::told(&shown, Some(error.turn_on_line()));
                    let consoles = screens::shown_consoles(&mut shown);
                    power_requests.mark(consoles, Instant::now());
                }
            }
            (server_id, product_id, result) = next_list(&mut asking_install) => {
                asking_install = None;
                library_view
                    .installs
                    .taken(&server_id, &product_id, result, Instant::now());
            }
            (server_id, downloads) = next_list(&mut asking_downloads) => {
                asking_downloads = None;
                library_view.installs_answered(&server_id, downloads, Instant::now());
            }
            // The loop asks for them again.
            () = repaint_due(downloads_at) => {}
            friends = next_list(&mut asking_friends) => {
                asking_friends = None;
                if let (true, Ok(friends)) = (running.notify_friends, &friends)
                    && let Some(line) = friends_online.line(friends)
                    && screen.state.unfocused.load(Ordering::Relaxed)
                    && let Some(notifier) = &notifier
                {
                    notifier.notify(line);
                }
                library_view.friends.answered(friends, Instant::now());
            }
            // The loop asks for them again.
            () = repaint_due(friends_at) => {}
            done = console_capture_work::next_of(&mut console_capture_work) => {
                let captures = &mut library_view.captures;
                if captures.xbox_live.done(screen.ui.context(), done) {
                    captures.read_again();
                }
            }
            done = store_work::next_of(&mut store_work) => {
                library_view.store_view.done(screen.ui.context(), done);
            }
            done = capture_work.next() => {
                library_view.captures.done(screen.ui.context(), done);
            }
            (name, picture) = next_picture(&mut picture_fetch) => {
                library_view.pictures.fetched(screen.ui.context(), name, picture);
            }
            _ = relist.tick(), if relisting.is_none()
                && work.is_none()
                && screens::shows_consoles(&shown) =>
            {
                shown = screens::before_relist(&shown);
                relisting = Some(Box::pin(signed_in.client.consoles()));
            }
            asked = next_list(&mut asking_regions) => {
                asking_regions = None;
                // The next frame takes the regions from the manager.
                if let Err(error) = asked {
                    tracing::info!(%error, "the cloud's regions could not be asked for");
                }
            }
            blocked = next_list(&mut asking_access) => {
                asking_access = None;
                notes.controllers.blocked = blocked;
            }
            newer = next_list(&mut asking_release) => {
                asking_release = None;
                match newer {
                    Ok(newer) => notes.releases.newer = newer,
                    Err(error) => tracing::debug!(%error, "no newer release could be looked for"),
                }
            }
            listed = next_list(&mut relisting) => {
                relisting = None;
                match listed {
                    Ok(list) => {
                        let mut entries = screens::entries(&list);
                        power_requests.mark(&mut entries, Instant::now());
                        shown = screens::after_relist(&shown, entries);
                    }
                    Err(error) => {
                        tracing::info!(%error, "the consoles' states could not be updated");
                    }
                }
            }
            // None when only the controller's battery changed: the loop
            // draws again to show it (#217).
            step = ui_pad::next_step(&mut ui_pad) => {
                // The press being set does nothing else.
                if let Some(step) = step
                    && screens::waiting(&shown).is_none()
                    && !screens::is_capturing(&shown)
                    && !screens::is_capturing_pad(&shown)
                {
                    let focused = screen.ui.focused();
                    // A controller has no keys to type with.
                    let types = step == Nav::Act && screen.ui.typing();
                    if types || (step == Nav::Search && screens::offers_library(&shown)) {
                        phone::ask_text();
                    }
                    screen.ui.add_events(ui_pad::events(step, focused));
                }
            }
            told = next_told(&mut button_reader) => {
                button_reader::log_told(told, screens::waiting(&shown));
                shown = screens::after_told(&shown, told, Instant::now());
            }
            picked = next_pick(&mut folder_pick) => {
                folder_pick = None;
                // Never the path: it can hold the user's name.
                tracing::info!(chosen = picked.is_some(), "the folder chooser closed");
                if let Some(folder) = picked {
                    shown = screens::after_pick(&shown, &folder);
                }
            }
            () = screen.next_input() => {}
            () = repaint_due(repaint_at) => {}
            () = controllers.changed() => {}
            _ = redraw.tick(), if matches!(shown, UiScreen::SignIn { stage: SignInStage::Waiting, .. }) => {}
            // The loading screen's spinner moves, and a press shown on the
            // controller's outline fades.
            _ = spinner.tick(), if matches!(shown, UiScreen::Checking)
                || screens::shows_press(&shown, Instant::now()) => {}
        }
    }
}

/// Waits until `at`, the frame egui asked for, or for ever when it asked for
/// none.
async fn repaint_due(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at.into()).await,
        None => std::future::pending().await,
    }
}

/// Shows the loading screen for `gap`, the wait before a try to
/// reconnect. False when the window closed meanwhile.
async fn wait_to_reconnect(
    screen: &mut Screen,
    gap: Duration,
    stopped: &mut Pin<&mut oneshot::Receiver<()>>,
    spinner: &mut tokio::time::Interval,
) -> Result<bool, StreamFault> {
    let gap = tokio::time::sleep(gap);
    tokio::pin!(gap);
    loop {
        screen.draw_loading().map_err(StreamFault::from)?;
        tokio::select! {
            // A closed window, or a window thread that has gone.
            _ = stopped.as_mut() => return Ok(false),
            () = &mut gap => return Ok(true),
            _ = spinner.tick() => {}
            () = screen.next_input() => {}
        }
    }
}

/// The settings screen's draft: the stored options, the window's mode,
/// and the controllers and backends there are to choose.
fn settings_draft(
    state: &WindowState,
    controllers: &ControllerList,
    manager: &TokenManager,
) -> SettingsDraft {
    let (settings, failure) = match config::load_default() {
        Ok(config) => (Settings::of(&config), None),
        Err(error) => {
            tracing::warn!(%error, "the settings could not be read");
            (
                Settings::default(),
                Some(SaveError::Unreadable.line().into()),
            )
        }
    };
    // Those known now; the open settings take what this finds (#241).
    controllers.refresh();
    let mut draft = SettingsDraft::new(
        &settings,
        Offered {
            controllers: controllers.names(),
            window_mode: state.mode(),
            exclusive_offered: state.exclusive_offered.load(Ordering::Relaxed),
            decoders: seriousx_pipeline::decoder_names(),
            renderers: seriousx_pipeline::renderer_choices(),
            cloud_regions: manager.cloud_regions(),
        },
    );
    draft.failure = failure;
    draft
}

/// The form in which the window's keyboard and mouse go to the session for
/// `choice`; none when they do not go.
fn window_form(choice: &DeviceChoice) -> Option<Form> {
    match choice {
        DeviceChoice::KeyboardMouse => Some(Form::KeyboardMouse),
        DeviceChoice::VirtualPad => Some(Form::Pad),
        DeviceChoice::FirstController | DeviceChoice::Named(_) => None,
    }
}

/// Makes the window's keyboard and mouse follow the input device, when the
/// form `wanted` differs from `in_use`, the form `receiver` gets. Gives the
/// window thread's handler: a sender whose input `receiver` then gets, with
/// its form, or none to drop it; nothing when nothing changes. Called only
/// between sessions, when no session holds `receiver`.
fn follow_keyboard_mouse(
    receiver: &mut Option<mpsc::UnboundedReceiver<WindowInput>>,
    in_use: Option<Form>,
    wanted: Option<Form>,
) -> Option<Option<(mpsc::UnboundedSender<WindowInput>, Form)>> {
    if in_use == wanted {
        return None;
    }
    match wanted {
        Some(form) => {
            let (sender, new_receiver) = mpsc::unbounded_channel();
            *receiver = Some(new_receiver);
            tracing::info!(?form, "the window's keyboard and mouse go to the console");
            Some(Some((sender, form)))
        }
        None => {
            *receiver = None;
            tracing::info!("the window's keyboard and mouse no longer go to the console");
            Some(None)
        }
    }
}

/// Stores `settings` in the configuration file. Gives why not, as the
/// settings screen says it.
fn save_settings(settings: &Settings) -> Result<(), &'static str> {
    let path = config::default_path().map_err(|_| SaveError::Unwritable.line())?;
    config_edit::save(&path, settings).map_err(|error| error.line())?;
    tracing::info!("the settings were saved");
    Ok(())
}

/// Stores whether a newer release is looked for (#218). The error is a line
/// for the log.
fn save_release_check(check: bool) -> Result<(), &'static str> {
    let path = config::default_path().map_err(|_| "no folder for the configuration file")?;
    config_edit::save_release_check(&path, check).map_err(|_| "the file could not be changed")
}

/// Makes `saved`, stored by the settings window on the picker or in the
/// session that just ended, the options of the next session and the
/// settings the client runs with, and makes the window's keyboard and
/// mouse follow the input device. Gives when the picker starts a session
/// by itself.
fn adopt_saved(
    saved: &Settings,
    options: &mut PlayOptions,
    running: &mut Settings,
    keyboard_mouse: &mut Option<mpsc::UnboundedReceiver<WindowInput>>,
    proxy: &EventLoopProxy<ToWindow>,
    clients: [&SignallingClient; 2],
) -> SessionStart {
    let [console, cloud] = clients;
    // No session runs, which would have to stay in its region (#238).
    cloud.set_region(saved.cloud_region.name());
    let resolution = saved.max_resolution.unwrap_or_default();
    tracing::debug!(
        max_resolution = resolution.name(),
        "the highest stream resolution"
    );
    for client in [console, cloud] {
        client.set_resolution(resolution.into());
    }
    let in_use = window_form(&options.input);
    apply_settings(saved, options);
    text::show_in(Language::wanted(saved.language));
    *running = setting_effect::applied(running, saved);
    let wanted = window_form(&options.input);
    if let Some(sender) = follow_keyboard_mouse(keyboard_mouse, in_use, wanted) {
        // The window thread has gone when the window is closing.
        let _ = proxy.send_event(ToWindow::KeyboardMouse(sender));
    }
    saved.session_start.unwrap_or_default()
}

/// Readies `renderer`, which scales with `in_use`, for a session with
/// `options`: the session scales with the options' filter (#195)
/// and view mode, and with
/// `--measure` the renderer measures the session's frames.
fn ready_renderer(renderer: &mut dyn Renderer, in_use: &mut ScalingFilter, options: &PlayOptions) {
    follow_scaling_filter(renderer, in_use, options.scaling_filter);
    renderer.set_view_mode(options.view_mode);
    if options.measure {
        renderer.measure();
        // The times of frames drawn before the session are not its own.
        let _ = renderer.take_measures();
    }
}

/// Makes `renderer`, which scales with `in_use`, scale with `wanted`. A
/// filter already in use leaves the renderer as it is, since changing it
/// rebuilds the renderer's scaling.
fn follow_scaling_filter(
    renderer: &mut dyn Renderer,
    in_use: &mut ScalingFilter,
    wanted: ScalingFilter,
) {
    if *in_use != wanted {
        renderer.set_scaling_filter(wanted);
        *in_use = wanted;
    }
}

/// Gives `options` the settings that apply from the next session.
fn apply_settings(settings: &Settings, options: &mut PlayOptions) {
    options.input = InputPick::of(settings.input_device.as_deref()).choice();
    options.recordings_folder = settings.recordings_folder.clone();
    options.screenshots_folder = settings.screenshots_folder.clone();
    options.end_combination = settings.end_combination.unwrap_or_default();
    options.end_hold = settings.end_hold.unwrap_or_default();
    options.turn_off_after = settings.turn_off_after;
    options.volume = settings.volume.unwrap_or_default();
    options.mute_unfocused = settings.mute_unfocused;
    options.connection_warning_off = settings.connection_warning_off;
    options.achievement_notice = settings.achievement_notice;
    options.language = settings.language;
    options.button_maps = settings.button_maps.clone();
    options.virtual_pad = settings.virtual_pad.clone();
    options.profiles = settings.profiles.clone();
    options.scaling_filter = settings.scaling_filter.unwrap_or_default().into();
    options.view_mode = settings.view_mode.unwrap_or_default().into();
    options.audio_catch_up = settings.audio_catch_up.unwrap_or_default().into();
    options.receive_buffer = settings.receive_buffer.unwrap_or_default();
    options.relay = settings
        .relay
        .then(|| settings.relay_port.unwrap_or_default());
    options.replay = settings
        .replay
        .then(|| settings.replay_seconds.unwrap_or_default());
}

/// The screen and the job after `step`, with the device code that a wait
/// for the user needs. Logs the outcome, never the code or a console's
/// name.
fn after_step(
    shown: &UiScreen,
    step: Step,
    start: SessionStart,
    folder: Option<&Path>,
) -> (UiScreen, Option<Job>, Option<DeviceCode>) {
    let note = match shown {
        UiScreen::SignIn { note, .. } => *note,
        _ => None,
    };
    match step {
        Step::Checked(result) => {
            match &result {
                Ok(()) => tracing::info!("the stored sign-in works"),
                Err(StoredSignInError::Missing) => tracing::info!("no sign-in is stored"),
                Err(error) => tracing::warn!(%error, "the stored sign-in cannot be used"),
            }
            let (next, job) = screens::after_check(&result);
            (next, job, None)
        }
        Step::Requested(result) => {
            if let Err(error) = &result {
                tracing::warn!(%error, "no sign-in code was given");
            }
            let (next, job) = screens::after_request(note, &result);
            (next, job, result.ok())
        }
        Step::Waited(result) => {
            match &result {
                Ok(()) => tracing::info!("signed in"),
                Err(error) => tracing::warn!(%error, "the sign-in did not complete"),
            }
            let (next, job) = screens::after_wait(note, &result);
            (next, job, None)
        }
        Step::Listed(result) => {
            match &result {
                Ok(entries) => tracing::info!(consoles = entries.len(), "consoles listed"),
                Err(error) => tracing::warn!(%error, "the consoles could not be listed"),
            }
            let ended = match shown {
                UiScreen::Consoles { ended, .. } => ended.clone(),
                _ => None,
            };
            let last = folder.and_then(last_console::of_account);
            let (next, job) = screens::after_list(ended, &result, start, last.as_deref());
            (next, job, None)
        }
        Step::TurnedOff(result) => {
            let (next, job) = screens::after_turn_off(result);
            (next, job, None)
        }
        // `run_screens` takes the library's steps itself (#212).
        Step::GamesListed(..) | Step::ArtFetched => (shown.clone(), None, None),
        Step::SignedOut(result) => {
            match &result {
                Ok(()) => tracing::info!("signed out"),
                Err(error) => tracing::warn!(
                    %error,
                    "signed out of this run; the stored sign-in could not be deleted"
                ),
            }
            let (next, job) = screens::after_sign_out(&result);
            (next, job, None)
        }
    }
}

/// Starts `job`, which is not a session. A wait for the user takes `code`;
/// without one, it ends at once as a failure.
fn start_job<'a>(
    signed_in: &'a SignedIn,
    job: Job,
    code: Option<DeviceCode>,
    library: Option<&'a Library>,
) -> Work<'a> {
    let manager = signed_in.manager.as_ref();
    match job {
        Job::ListGames(server_id) => Box::pin(async move {
            let (result, drives) = match library {
                Some(library) => match library::token(manager).await {
                    Ok(token) => tokio::join!(
                        library.refresh(&token, &server_id),
                        library.drives(&token, &server_id),
                    ),
                    Err(error) => (Err(error), Vec::new()),
                },
                None => (Err(CommandError::Unreachable), Vec::new()),
            };
            Step::GamesListed(server_id, result, drives)
        }),
        Job::FetchArt(games) => Box::pin(async move {
            if let Some(library) = library {
                let art = async {
                    if let Ok(token) = library::token(manager).await {
                        library.update_art(&token, &games).await;
                    }
                };
                tokio::join!(art, library.update_details(&games));
            }
            Step::ArtFetched
        }),
        Job::RequestCode => Box::pin(async { Step::Requested(manager.start_sign_in().await) }),
        Job::WaitForUser => Box::pin(async move {
            Step::Waited(match code {
                Some(code) => match manager.complete_sign_in(&code, tokio::time::sleep).await {
                    Ok(()) => {
                        // It says whose account it is (#286).
                        if let Err(error) = manager.web_token().await {
                            tracing::info!(%error, "whose account it is is not known yet");
                        }
                        Ok(())
                    }
                    failed => failed,
                },
                None => Err(AuthError::NotSignedIn),
            })
        }),
        Job::SignOut => Box::pin(async { Step::SignedOut(manager.sign_out().await) }),
        Job::TurnOff(console) => {
            Box::pin(
                async move { Step::TurnedOff(turn(manager, &console.server_id, Power::Off).await) },
            )
        }
        // `run_screens` runs a session itself and never passes one here;
        // were it passed, the consoles are listed again.
        Job::ListConsoles | Job::StartSession(_) | Job::StartGame(..) | Job::StartCloudGame(_) => {
            Box::pin(async {
                Step::Listed(
                    signed_in
                        .client
                        .consoles()
                        .await
                        .map(|list| screens::entries(&list)),
                )
            })
        }
    }
}

/// Shows the games of `console`, or else of the console the library opens
/// on, when `shown` lists the consoles. Gives the job that asks Xbox Live
/// for them (#212).
fn open_library(
    shown: &UiScreen,
    library: &mut LibraryView,
    folder: Option<&Path>,
    console: Option<String>,
) -> Option<Job> {
    let UiScreen::Consoles {
        stage: PickerStage::Choosing(entries),
        ..
    } = shown
    else {
        return None;
    };
    let last = folder.and_then(last_console::of_account);
    let server_id = console.or_else(|| library.console_to_show(entries, last.as_deref()))?;
    library.open(&server_id);
    Some(Job::ListGames(server_id))
}

/// Asks the console `server_id` to turn to `power` with the web token
/// (#211, #263).
async fn turn(manager: &TokenManager, server_id: &str, power: Power) -> Result<(), CommandError> {
    let token = manager.web_token().await.map_err(|error| {
        tracing::warn!(%error, "no token to turn the console on or off");
        CommandError::NoToken
    })?;
    let commands = ConsoleCommands::new().map_err(|error| {
        tracing::warn!(%error, "the console command service cannot be asked");
        CommandError::Unreachable
    })?;
    console_power::turn(&commands, &token, server_id, power).await
}

/// The end of the running job, or never when none runs.
async fn next_step(work: &mut Option<Work<'_>>) -> Step {
    match work {
        Some(work) => work.await,
        None => std::future::pending().await,
    }
}

/// The answer of a request beside the screens, such as the consoles asked
/// for again (#227), or never when there is none.
async fn next_list<F: Future + ?Sized>(relisting: &mut Option<Pin<Box<F>>>) -> F::Output {
    match relisting {
        Some(list) => list.as_mut().await,
        None => std::future::pending().await,
    }
}

async fn feed_test_pattern(
    screen: &mut Screen,
    stopped: oneshot::Receiver<()>,
) -> Result<(), StreamFault> {
    let mut tick = tokio::time::interval(TEST_FRAME_INTERVAL);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    tokio::pin!(stopped);
    loop {
        tokio::select! {
            // A closed window, or a window thread that has gone.
            _ = &mut stopped => return Ok(()),
            _ = tick.tick() => {
                screen.show(EncodedVideoFrame {
                    data: Arc::from(&[][..]),
                    timestamp: 0,
                    received_at: Instant::now(),
                    contiguous: true,
                })?;
            }
        }
    }
}

/// Signs in, starts a session, and shows the console's video until the
/// window closes or the session ends: the `play` subcommand.
fn show_console(
    signed_in: &SignedIn,
    runtime: &Runtime,
    options: &PlayOptions,
    screen: &mut Screen,
    stopped: oneshot::Receiver<()>,
    mut keyboard_mouse: Option<mpsc::UnboundedReceiver<WindowInput>>,
) -> Result<(), PlayError> {
    runtime.block_on(async {
        with_loading(
            screen,
            stored_sign_in::use_stored_sign_in(&signed_in.manager),
        )
        .await??;
        let console = match &options.game {
            Some(wanted) => {
                let (server_id, product_id) =
                    with_loading(screen, choose_game(signed_in, options, wanted)).await??;
                screen.pending_launch = Some(product_id);
                Some(server_id)
            }
            None => options.console.clone(),
        };
        let cloud_game = match &options.cloud_game {
            Some(wanted) => {
                Some(with_loading(screen, choose_cloud_game(signed_in, wanted)).await??)
            }
            None => None,
        };
        let target = match &cloud_game {
            Some(game) => {
                screen.loading_detail = Some(loading::starting_in_cloud(&game.name));
                Target::Cloud(game)
            }
            None => Target::Console(
                console.as_deref(),
                Some(&crate::console_prompt::ask_in_terminal),
            ),
        };
        let (leave, left) = oneshot::channel();
        screen.leave = Some(leave);
        let received = stream_console(
            signed_in,
            options,
            target,
            screen,
            async {
                tokio::select! {
                    // A closed window, or a window thread that has gone.
                    _ = stopped => {}
                    // "Cancel" while a cloud session starts.
                    Ok(()) = left => {}
                }
            },
            &mut keyboard_mouse,
        )
        .await?;
        writeln!(
            io::stdout(),
            "Frames received: {} ({} after a gap in the stream).",
            received.frames,
            received.after_gap
        )
        .map_err(|error| PlayError::Live(LiveError::Output(error)))?;
        Ok(())
    })
}

/// Starts a session on `target` and shows it until
/// `until` ends or the session does. The keyboard and mouse receiver is
/// lent to the session and given back. Until the first picture, the screen
/// shows the loading screen with the screen's `loading_detail`, which is
/// cleared when the session ends.
async fn stream_console(
    signed_in: &SignedIn,
    options: &PlayOptions,
    target: Target<'_>,
    screen: &mut Screen,
    until: impl Future<Output = ()>,
    keyboard_mouse: &mut Option<mpsc::UnboundedReceiver<WindowInput>>,
) -> Result<Received, PlayError> {
    let mut transport = WebRtcTransport::new(options.receive_buffer)
        .await
        .map_err(PlayError::Transport)?;
    // A controller's input is not the user's activity to the system, so
    // without this the screen turns off mid-game (#203). Held until return.
    let _awake = keep_awake();
    screen.relay = options.relay.and_then(start_relay);
    // A press before this session saves nothing in it.
    screen.state.save_replay.store(false, Ordering::Relaxed);
    screen.replay = options.replay.and_then(start_replay);
    screen.replay_folder = options.recordings_folder.clone();
    screen.state.save_screenshot.store(false, Ordering::Relaxed);
    screen.screenshots_folder = options.screenshots_folder.clone();
    let (console, ask_console, cloud_title) = match target {
        Target::Console(console, ask) => (console, ask, None),
        Target::Cloud(game) => (None, None, Some(game.title_id.as_str())),
    };
    screen.cloud = cloud_title.is_some();
    if let Some(bar) = &mut screen.bar {
        bar.cloud = screen.cloud;
    }
    screen.queue = None;
    let live = LiveOptions {
        console,
        ask_console,
        cloud_title,
        timeout: options.timeout,
        keepalive_interval: KEEPALIVE_INTERVAL,
        keyframe_interval: KEYFRAME_INTERVAL,
        figures_interval: FIGURES_INTERVAL,
        console_messages: None,
        connected_note: "Connected. Close the window to end the session.",
    };
    screen.sound = Sound::open(options.audio_catch_up, options.measure);
    // Each session starts with the sound on (#215).
    screen.state.muted.store(false, Ordering::Relaxed);
    screen.sound_level.start();
    screen.sound_level.volume = options.volume;
    screen.sound_level.mute_unfocused = options.mute_unfocused;
    screen.connection = ConnectionWatch::default();
    screen.connection_warning = !options.connection_warning_off;
    screen.picture_shown = false;
    screen.picture_at = None;
    screen.progress = if screen.cloud {
        Progress::of_cloud()
    } else {
        Progress::default()
    };
    screen.controller_mode.clear();
    // While a cloud session starts, the controller reaches "Cancel" (#235).
    screen.controller_mode.set_on(screen.cloud);
    // Only a session started from the UI has a bar to open and an end.
    let with_bar = screen.bar.is_some();
    let combination = (with_bar || screen.cloud).then(|| {
        let (steps, received) = std::sync::mpsc::channel();
        screen.controller_steps = Some(received);
        Combination {
            buttons: if with_bar {
                options.end_combination.bits()
            } else {
                0
            },
            hold: options.end_hold,
            mode: Arc::clone(&screen.controller_mode),
            steps,
        }
    });
    screen.session_battery.set(None);
    screen.low_battery.start();
    let (button_maps_to_pad, new_button_maps) = std::sync::mpsc::channel();
    screen.button_maps_to_pad = Some(button_maps_to_pad);
    let (mut gamepad, reader) = gamepad_reader(
        options.input.clone(),
        options.button_maps.clone(),
        Arc::clone(&screen.controller_held),
        combination,
        Arc::clone(&screen.session_battery),
        new_button_maps,
    );
    if options.measure_input_delay {
        gamepad.input_delay = InputDelayMeter::start()
            .inspect_err(|error| tracing::warn!(%error, "the input delay cannot be measured"))
            .ok();
    }
    gamepad.keyboard_mouse = keyboard_mouse.take();
    gamepad.virtual_pad =
        (options.input == DeviceChoice::VirtualPad).then(|| options.virtual_pad.clone());
    screen.pad_maps = gamepad.virtual_pad.is_some().then(|| {
        let (sender, receiver) = mpsc::unbounded_channel();
        gamepad.pad_maps = Some(receiver);
        sender
    });
    ready_renderer(
        screen.renderer.as_mut(),
        &mut screen.scaling_filter,
        options,
    );
    // A session starts with its normal settings, until the console names a
    // game with a profile (#214).
    screen.profiles = options.profiles.clone();
    screen.title = None;
    screen.normal = GameSettings {
        scaling_filter: options.scaling_filter,
        button_maps: options.button_maps.clone(),
        virtual_pad: options.virtual_pad.clone(),
    };
    screen.applied = screen.normal.clone();
    if options.measure {
        transport.measure();
        screen.performance = Some(PerformanceMeter::new());
    }
    let naming = name_titles(signed_in, screen);
    let launching = start_launcher(signed_in, screen);
    screen.achievements =
        SessionAchievements::start(Arc::clone(&signed_in.manager), options.achievement_notice);
    let received = live_session::run_live(
        if screen.cloud {
            &signed_in.cloud
        } else {
            &signed_in.client
        },
        &mut transport,
        &live,
        screen,
        Some(&mut gamepad),
        until,
        &mut io::stdout(),
    )
    .await;
    *keyboard_mouse = gamepad.keyboard_mouse.take();
    if let Some(performance) = screen.performance.take()
        && let Err(error) = performance.report(
            transport.socket_figures(),
            screen.sound.as_ref().and_then(Sound::report),
            &mut io::stdout(),
        )
    {
        tracing::warn!(%error, "the performance figures could not be written");
    }
    if let Some(meter) = gamepad.input_delay.take()
        && let Err(error) = meter.report(&mut io::stdout())
    {
        tracing::warn!(%error, "the input delay could not be written");
    }
    screen.button_maps_to_pad = None;
    screen.pad_maps = None;
    // The reader ends within its poll time once its receiver is gone.
    drop(gamepad);
    if let Some(reader) = reader {
        let _ = reader.join();
    }
    // The console's sound stops with the session.
    if let Some(sound) = &screen.sound {
        tracing::info!(
            decoded = sound.decoded,
            skipped = sound.skipped,
            "the session's sound stopped"
        );
    }
    screen.sound = None;
    // Ends the relay's thread, and logs what it sent.
    screen.relay = None;
    // Ends the replay's thread after a save that still runs, and logs
    // what it kept.
    screen.replay = None;
    screen.loading_detail = None;
    screen.queue = None;
    screen.titles = None;
    if let Some(naming) = naming {
        naming.abort();
    }
    screen.launcher = None;
    screen.achievements = None;
    screen.console_id = None;
    screen.pending_launch = None;
    if let Some(launching) = launching {
        launching.abort();
    }
    // The window thread has gone when the window is closing.
    let _ = screen.proxy.send_event(ToWindow::Title(None));
    let in_cloud = std::mem::take(&mut screen.cloud);
    received.map_err(|error| {
        let error = PlayError::from(error);
        if in_cloud {
            PlayError::Cloud(Box::new(error))
        } else {
            error
        }
    })
}

/// Asks the system to keep the screen on and not to sleep when idle while
/// the returned hold lives. The session goes on without it when refused.
fn keep_awake() -> Option<seriousx_keep_awake::Hold> {
    seriousx_keep_awake::hold(KEEP_AWAKE_REASON)
        .inspect(|hold| tracing::info!(by = hold.method(), "the screen is kept awake"))
        .inspect_err(|error| {
            tracing::warn!(%error, "the screen may turn off during the session");
        })
        .ok()
}

/// Starts the relay to OBS on `port` for one session. The session goes on
/// without it when it cannot start.
fn start_relay(port: RelayPort) -> Option<Relay> {
    Relay::start(port.number())
        .inspect(|_| tracing::info!(port = port.number(), "the relay to OBS started"))
        .inspect_err(|error| {
            tracing::warn!(kind = ?error.kind(), "the relay to OBS could not start");
        })
        .ok()
}

/// Starts the instant replay of `length` for one session. The session goes
/// on without it when it cannot start.
fn start_replay(length: ReplaySeconds) -> Option<Replay> {
    Replay::start(length.duration())
        .inspect(|_| tracing::info!(seconds = length.seconds(), "the instant replay started"))
        .inspect_err(|error| {
            tracing::warn!(kind = ?error.kind(), "the instant replay could not start");
        })
        .ok()
}

/// Starts the task that names the console's titles in the window's title
/// for one session, from Xbox Live's title service with the web token.
fn name_titles(signed_in: &SignedIn, screen: &mut Screen) -> Option<tokio::task::JoinHandle<()>> {
    let hub = match TitleHub::new() {
        Ok(hub) => hub,
        Err(error) => {
            tracing::warn!(%error, "titles will not be named");
            return None;
        }
    };
    let (sender, receiver) = mpsc::unbounded_channel();
    screen.titles = Some(sender);
    let manager = Arc::clone(&signed_in.manager);
    let proxy = screen.proxy.clone();
    let hub = Arc::new(hub);
    Some(tokio::spawn(window_title::follow(
        receiver,
        move |title| {
            let (manager, hub) = (Arc::clone(&manager), Arc::clone(&hub));
            async move {
                match manager.web_token().await {
                    Ok(token) => hub.name(&token, &title).await,
                    Err(error) => {
                        tracing::info!(%error, "no token to name the title");
                        None
                    }
                }
            }
        },
        move |text| {
            // The window thread has gone when the window is closing.
            let _ = proxy.send_event(ToWindow::Title(Some(text)));
        },
    )))
}

/// The window's title, size and icon, and on Linux the application name,
/// which the desktop uses to name the window and to find its icon: the
/// Wayland application ID and the X11 window class. The packages' desktop
/// file is named after the ID (B28).
fn window_attributes() -> WindowAttributes {
    let attributes = Window::default_attributes()
        .with_title(window_title::APP_TITLE)
        .with_inner_size(WINDOW_SIZE);
    // Windows paints a visible window white until its first frame, which
    // comes after the GPU is set up: the window shows with that frame
    // (B17). Wayland shows no window before its first frame anyway.
    #[cfg(windows)]
    let attributes = {
        use winit::platform::windows::IconExtWindows;
        use winit::{platform::windows::WindowAttributesExtWindows, window::Icon};
        // The icon the build script embedded, at the sizes Windows picks
        // for the title bar and the taskbar.
        let icon = || Icon::from_resource(crate::app_icon::RESOURCE_ID, None).ok();
        attributes
            .with_visible(false)
            .with_window_icon(icon())
            .with_taskbar_icon(icon())
    };
    // The Wayland and the X11 extension set the same name. Wayland ignores
    // a window's icon; X11 shows it.
    #[cfg(target_os = "linux")]
    let attributes = {
        use winit::{platform::wayland::WindowAttributesExtWayland, window::Icon};
        let pixels = crate::app_icon::rgba(LINUX_ICON_SIZE);
        attributes
            .with_name(APPLICATION_ID, PROGRAM_NAME)
            .with_window_icon(Icon::from_rgba(pixels, LINUX_ICON_SIZE, LINUX_ICON_SIZE).ok())
    };
    attributes
}

/// What the window thread tells the stream thread, which reads it before
/// each frame.
#[derive(Debug, Default)]
struct WindowState {
    /// The window's width and height, packed.
    size: AtomicU64,
    /// The window's scale, as the bits of an `f32`.
    scale: AtomicU32,
    overlay_shown: AtomicBool,
    /// Whether the key of saving the instant replay was pressed since the
    /// stream thread last looked (#207).
    save_replay: AtomicBool,
    /// Whether the screenshot's key was pressed since the draw thread last
    /// looked (#208).
    save_screenshot: AtomicBool,
    /// Whether the sound is muted, by the mute's key or the stream bar
    /// (#215).
    muted: AtomicBool,
    /// Whether the app is not on a phone's screen (#267).
    away: watch::Sender<bool>,
    /// Whether the window does not have the focus (#215).
    unfocused: AtomicBool,
    /// Whether keyboard and mouse hold the pointer for the console.
    pointer_held: AtomicBool,
    /// The window's mode, as `WindowMode::index` gives it.
    mode: AtomicU8,
    /// Whether the platform offers exclusive full screen.
    exclusive_offered: AtomicBool,
    /// Whether the settings screen is setting a binding by pressing it.
    capturing: AtomicBool,
    /// Whether the settings window is open over a session's video, which
    /// keeps clicks and key presses from the console (#163).
    settings_open: AtomicBool,
    /// How the setting of a binding ended, for the draw thread: the
    /// binding, or none when it was cancelled.
    captured: Mutex<Option<Option<Binding>>>,
    /// Whether the settings screen waits for a key or mouse button for the
    /// virtual pad (#202).
    capturing_pad: AtomicBool,
    /// The key or mouse button pressed for the virtual pad, for the draw
    /// thread, or none when the wait was cancelled.
    captured_pad: Mutex<Option<Option<PadInput>>>,
}

impl WindowState {
    /// Starts or stops the setting of a binding; a stop forgets any end
    /// not yet taken.
    fn set_capturing(&self, capturing: bool) {
        if !capturing {
            self.take_capture();
        }
        self.capturing.store(capturing, Ordering::Relaxed);
    }

    /// Ends the setting of a binding with `binding`, or none when it was
    /// cancelled.
    fn end_capture(&self, binding: Option<Binding>) {
        *self.captured.lock().unwrap_or_else(PoisonError::into_inner) = Some(binding);
        self.capturing.store(false, Ordering::Relaxed);
    }

    /// How the setting of a binding ended, once.
    fn take_capture(&self) -> Option<Option<Binding>> {
        self.captured
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Starts or stops the wait for a key or mouse button for the virtual
    /// pad; a stop forgets any input not yet taken (#202).
    fn set_capturing_pad(&self, capturing: bool) {
        if !capturing {
            self.take_pad_capture();
        }
        self.capturing_pad.store(capturing, Ordering::Relaxed);
    }

    /// Ends the wait for the virtual pad with `input`, or none when it was
    /// cancelled.
    fn end_pad_capture(&self, input: Option<PadInput>) {
        *self
            .captured_pad
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(input);
        self.capturing_pad.store(false, Ordering::Relaxed);
    }

    /// How the wait for the virtual pad ended, once.
    fn take_pad_capture(&self) -> Option<Option<PadInput>> {
        self.captured_pad
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    fn set_mode(&self, mode: WindowMode, exclusive_offered: bool) {
        self.mode.store(mode.index(), Ordering::Relaxed);
        self.exclusive_offered
            .store(exclusive_offered, Ordering::Relaxed);
    }

    fn mode(&self) -> WindowMode {
        WindowMode::from_index(self.mode.load(Ordering::Relaxed))
    }

    fn set_size(&self, width: u32, height: u32) {
        self.size.store(pack(width, height), Ordering::Relaxed);
    }

    fn set_scale(&self, scale: f64) {
        self.scale
            .store((scale as f32).to_bits(), Ordering::Relaxed);
    }

    fn scale(&self) -> f32 {
        f32::from_bits(self.scale.load(Ordering::Relaxed))
    }
}

/// How long the gamepad reader waits for an event before it plays a
/// waiting rumble and looks whether the session still wants its changes.
/// Input is not delayed by it: an event ends the wait at once.
pub(crate) const GAMEPAD_POLL: Duration = Duration::from_millis(10);

/// Reads the gamepad on a thread of its own, sends each change and plays
/// each rumble, until the session drops its end. While `held` is set, the
/// changes are held back as `ControllerHold` says. Without gamepad support
/// the session gets nothing, with a warning.
/// The end-session combination of a session's controller thread (#210).
struct Combination {
    /// Its buttons, as bits; 0 for none.
    buttons: u16,
    hold: EndHold,
    mode: Arc<ControllerMode>,
    /// Where the controller's steps go in the controller mode.
    steps: std::sync::mpsc::Sender<Nav>,
}

impl Combination {
    /// Takes the controller's `change` at `now`: starts the controller mode
    /// or asks for the end as the hold reaches them, and in the mode sends
    /// the controller's steps. Gives whether the mode is on.
    fn follow(
        &self,
        watch: &mut ComboWatch,
        repeat: &mut NavRepeat,
        change: Option<&GamepadChange>,
        now: Instant,
    ) -> bool {
        match change {
            Some(GamepadChange::State(state)) => {
                watch.state(state, now);
                if self.mode.is_on() {
                    self.send(repeat.state(state, now));
                } else {
                    // What is held as the mode starts is not a step.
                    repeat.state(state, now);
                }
            }
            Some(GamepadChange::Disconnected) => watch.reset(),
            Some(GamepadChange::Connected) | None => {}
        }
        match watch.tick(now) {
            Some(ComboEvent::Open) => {
                tracing::info!("the controller combination opened the controller mode");
                self.mode.set_on(true);
            }
            Some(ComboEvent::End) => self.mode.ask_end(),
            None => {}
        }
        self.mode.set_left(watch.left(now));
        let on = self.mode.is_on();
        if on {
            self.send(repeat.tick(now));
        }
        on
    }

    fn send(&self, steps: impl IntoIterator<Item = Nav>) {
        for step in steps {
            // The receiver is gone only when the session is ending.
            let _ = self.steps.send(step);
        }
    }
}

fn gamepad_reader(
    choice: DeviceChoice,
    maps: ButtonMaps,
    held: Arc<AtomicBool>,
    combination: Option<Combination>,
    battery: Arc<BatteryCell>,
    new_maps: std::sync::mpsc::Receiver<ButtonMaps>,
) -> (GamepadChannel, Option<JoinHandle<()>>) {
    let (sender, receiver) = mpsc::unbounded_channel();
    let (rumble, rumbles) = std::sync::mpsc::channel::<Rumble>();
    let reader = std::thread::Builder::new()
        .name("seriousx gamepad".to_owned())
        .spawn(move || {
            let mut gamepads = match Gamepads::new(choice, maps) {
                Ok(gamepads) => gamepads,
                Err(error) => {
                    tracing::warn!(%error, "the session goes on without a gamepad");
                    return;
                }
            };
            if let Some(state) = gamepads.state() {
                let _ = sender.send(GamepadChange::State(state));
            }
            let mut hold = ControllerHold::default();
            let (buttons, end_hold) = combination
                .as_ref()
                .map_or((0, EndHold::default()), |combination| {
                    (combination.buttons, combination.hold)
                });
            let mut watch = ComboWatch::new(buttons, end_hold.duration());
            let mut repeat = NavRepeat::default();
            let mut follow = BatteryFollow::default();
            'read: while !sender.is_closed() {
                while let Ok(rumble) = rumbles.try_recv() {
                    gamepads.rumble(&rumble);
                }
                // A game's profile changes the mapping at once (#214): the
                // state through the new mapping goes out as a change.
                let remapped = new_maps
                    .try_iter()
                    .last()
                    .and_then(|maps| gamepads.set_maps(maps))
                    .map(GamepadChange::State);
                let change = remapped.or_else(|| gamepads.next_change(Some(GAMEPAD_POLL)));
                // The draw thread reads it at its next frame (#217).
                follow.follow(&battery, Instant::now(), || gamepads.battery());
                // In the controller mode the console gets the controller as
                // released, as while a button is being set (#163, #210).
                let mode = combination.as_ref().is_some_and(|combination| {
                    combination.follow(&mut watch, &mut repeat, change.as_ref(), Instant::now())
                });
                let held = held.load(Ordering::Relaxed) || mode;
                let sent = hold.pass(held, change, || gamepads.state());
                for change in sent.into_iter().flatten() {
                    if sender.send(change).is_err() {
                        break 'read;
                    }
                }
            }
        });
    let channel = GamepadChannel {
        changes: receiver,
        rumble,
        keyboard_mouse: None,
        virtual_pad: None,
        pad_maps: None,
        input_delay: None,
    };
    match reader {
        Ok(reader) => (channel, Some(reader)),
        Err(error) => {
            tracing::warn!(%error, "the session goes on without a gamepad");
            (channel, None)
        }
    }
}

fn pack(width: u32, height: u32) -> u64 {
    (u64::from(width) << 32) | u64::from(height)
}

fn unpack(size: u64) -> (u32, u32) {
    ((size >> 32) as u32, size as u32)
}

/// Logs `step` as slow when it has taken longer than [`SLOW_PRESENT_STEP`]
/// since `started` (bug B21).
fn note_slow_step(step: &'static str, started: Instant) {
    let took = started.elapsed();
    if took > SLOW_PRESENT_STEP {
        tracing::warn!(
            step,
            ms = took.as_secs_f64() * 1000.0,
            "a step of presenting was slow"
        );
    }
}

/// Logs `step` of the stream, outside presenting, as slow when it has taken
/// longer than [`SLOW_PRESENT_STEP`] since `started` (bug B21, step 2).
pub(crate) fn note_slow_stream_step(step: &'static str, started: Instant) {
    let took = started.elapsed();
    if took > SLOW_PRESENT_STEP {
        tracing::warn!(
            step,
            ms = took.as_secs_f64() * 1000.0,
            "a step of the stream was slow"
        );
    }
}

/// Logs the overlay's figures of the last stretch, with `--verbose` (T142).
fn log_figures(
    figures: &Figures,
    audio: Option<&seriousx_audio::PlayoutStats>,
    connection: ConnectionFigures,
) {
    let ms = |duration: Duration| (duration.as_secs_f64() * 10_000.0).round() / 10.0;
    tracing::debug!(
        frames_per_second = format_args!("{:.1}", figures.frames_per_second),
        decode_mean_ms = ms(figures.decode.mean),
        decode_max_ms = ms(figures.decode.max),
        present_mean_ms = ms(figures.present.mean),
        present_max_ms = ms(figures.present.max),
        total_mean_ms = ms(figures.total.mean),
        total_max_ms = ms(figures.total.max),
        bitrate_mbit = figures
            .bits_per_second
            .map(|bits| (bits / 100_000.0).round() / 10.0),
        resolution = format_args!("{}x{}", figures.resolution.0, figures.resolution.1),
        audio_ms = audio.map(|stats| (stats.level_ms() * 10.0).round() / 10.0),
        audio_reserve_ms = audio.map(|stats| stats.reserve_ms().round()),
        audio_underruns = audio.map(|stats| stats.underruns),
        audio_catch_ups = audio.map(|stats| stats.catch_ups),
        // From the transport's statistics (#216).
        packet_loss_percent = connection
            .loss
            .map(|loss| (f64::from(loss) * 1000.0).round() / 10.0),
        round_trip_ms = connection.round_trip.map(ms),
        "overlay figures"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A renderer that records what it is told.
    #[derive(Default)]
    struct TestRenderer {
        filters: Vec<ScalingFilter>,
        view_mode: ViewMode,
        measuring: bool,
    }

    impl Renderer for TestRenderer {
        fn accepts_gpu_frames(&self) -> bool {
            false
        }

        fn present(
            &mut self,
            _frame: seriousx_core::VideoFrame,
            _over: &mut dyn seriousx_core::OverPainter,
        ) -> Result<(), RenderError> {
            Ok(())
        }

        fn redraw(
            &mut self,
            _over: &mut dyn seriousx_core::OverPainter,
        ) -> Result<(), RenderError> {
            Ok(())
        }

        fn target_format(&self) -> wgpu::TextureFormat {
            wgpu::TextureFormat::Bgra8Unorm
        }

        fn resize(&mut self, _size: (u32, u32)) {}

        fn set_scaling_filter(&mut self, filter: ScalingFilter) {
            self.filters.push(filter);
        }

        fn set_view_mode(&mut self, mode: ViewMode) {
            self.view_mode = mode;
        }

        fn measure(&mut self) {
            self.measuring = true;
        }
    }

    #[test]
    fn a_session_draws_with_the_filter_and_view_mode_of_its_options() {
        // Bug #195: a filter saved from the picker waited for the next start.
        let mut renderer = TestRenderer::default();
        let mut in_use = ScalingFilter::Bilinear;
        let options = PlayOptions {
            scaling_filter: ScalingFilter::Lanczos3,
            view_mode: ViewMode::Crop,
            ..PlayOptions::default()
        };

        ready_renderer(&mut renderer, &mut in_use, &options);

        assert_eq!(renderer.filters, [ScalingFilter::Lanczos3]);
        assert_eq!(in_use, ScalingFilter::Lanczos3);
        assert_eq!(renderer.view_mode, ViewMode::Crop);
    }

    #[test]
    fn a_filter_already_in_use_leaves_the_renderer_as_it_is() {
        let mut renderer = TestRenderer::default();
        let mut in_use = ScalingFilter::Fsr1;

        follow_scaling_filter(&mut renderer, &mut in_use, ScalingFilter::Fsr1);

        assert!(renderer.filters.is_empty());
        assert_eq!(in_use, ScalingFilter::Fsr1);
    }

    #[test]
    fn a_session_measures_its_frames_only_when_asked() {
        let mut renderer = TestRenderer::default();
        ready_renderer(
            &mut renderer,
            &mut ScalingFilter::Bilinear,
            &PlayOptions::default(),
        );
        assert!(!renderer.measuring);

        let options = PlayOptions {
            measure: true,
            ..PlayOptions::default()
        };
        ready_renderer(&mut renderer, &mut ScalingFilter::Bilinear, &options);
        assert!(renderer.measuring);
    }

    #[test]
    fn without_the_settings_window_presses_reach_the_console_unless_the_ui_took_them() {
        assert_eq!(
            route_press(Press::Click, false, false, false),
            Route::ClientAndConsole
        );
        assert_eq!(route_press(Press::Click, true, false, false), Route::Ui);
        assert_eq!(
            route_press(Press::Key, false, false, false),
            Route::ClientAndConsole
        );
        assert_eq!(route_press(Press::Key, false, true, false), Route::Ui);
    }

    #[test]
    fn with_the_settings_window_open_no_press_reaches_the_console() {
        // A click on the video does not hold the pointer for the console.
        assert_eq!(route_press(Press::Click, false, false, true), Route::Ui);
        // The client's own keys still act.
        assert_eq!(
            route_press(Press::Key, false, false, true),
            Route::ClientOnly
        );
        // A key typed into one of the window's fields is the field's alone.
        assert_eq!(route_press(Press::Key, true, true, true), Route::Ui);
    }

    #[test]
    fn a_size_survives_the_shared_value() {
        for size in [(0, 0), (1280, 720), (u32::MAX, 1), (7, u32::MAX)] {
            assert_eq!(unpack(pack(size.0, size.1)), size);
        }
    }

    #[test]
    fn the_window_is_titled_with_the_name() {
        assert_eq!(window_attributes().title, "SeriousX");
    }

    /// The desktop finds the window's desktop file, and its icon, by the
    /// application ID (B28).
    #[cfg(target_os = "linux")]
    #[test]
    fn the_desktop_file_is_named_after_the_application_id() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packaging/linux")
            .join(format!("{APPLICATION_ID}.desktop"));

        let text = std::fs::read_to_string(&path).expect("the desktop file exists");

        let lines: Vec<&str> = text.lines().collect();
        assert!(lines.contains(&format!("Icon={APPLICATION_ID}").as_str()));
        assert!(lines.contains(&format!("StartupWMClass={APPLICATION_ID}").as_str()));
    }

    fn key_a() -> WindowInput {
        WindowInput::KeyboardMouse(seriousx_input::KeyboardMouseInput::Key(
            seriousx_input::KeyChange {
                code: 0x41,
                pressed: true,
            },
        ))
    }

    #[test]
    fn choosing_keyboard_and_mouse_gives_the_window_a_way_to_the_receiver() {
        let mut receiver = None;

        let Some(Some((sender, form))) =
            follow_keyboard_mouse(&mut receiver, None, Some(Form::KeyboardMouse))
        else {
            panic!("the window was given no sender");
        };
        sender.send(key_a()).unwrap();

        assert_eq!(form, Form::KeyboardMouse);
        assert_eq!(receiver.as_mut().unwrap().try_recv(), Ok(key_a()));
    }

    #[test]
    fn choosing_the_virtual_pad_gives_the_window_a_new_way_in_the_pads_form() {
        let (_sender, kept) = mpsc::unbounded_channel();
        let mut receiver = Some(kept);

        let Some(Some((_, form))) = follow_keyboard_mouse(
            &mut receiver,
            window_form(&DeviceChoice::KeyboardMouse),
            window_form(&DeviceChoice::VirtualPad),
        ) else {
            panic!("the window was given no sender");
        };

        assert_eq!(form, Form::Pad);
        assert!(receiver.is_some());
    }

    #[test]
    fn choosing_a_controller_drops_the_receiver_and_the_window_handler() {
        let (_sender, kept) = mpsc::unbounded_channel();
        let mut receiver = Some(kept);

        assert!(matches!(
            follow_keyboard_mouse(&mut receiver, Some(Form::Pad), None),
            Some(None)
        ));
        assert!(receiver.is_none());
        assert_eq!(window_form(&DeviceChoice::FirstController), None);
        assert_eq!(window_form(&DeviceChoice::Named("Pad".to_owned())), None);
    }

    #[test]
    fn the_same_input_device_changes_nothing() {
        let (sender, kept) = mpsc::unbounded_channel();
        let mut receiver = Some(kept);

        assert!(
            follow_keyboard_mouse(
                &mut receiver,
                Some(Form::KeyboardMouse),
                Some(Form::KeyboardMouse)
            )
            .is_none()
        );
        sender.send(key_a()).unwrap();
        assert_eq!(receiver.as_mut().unwrap().try_recv(), Ok(key_a()));

        let mut none = None;
        assert!(follow_keyboard_mouse(&mut none, None, None).is_none());
        assert!(none.is_none());
    }
}
