//! The `play` subcommand: a window that shows the video of a console, or
//! the test pattern.
//!
//! The window thread handles only window events. A stream thread holds the
//! GPU set-up, the decoder, the renderer and the network, so that each
//! frame goes from the transport to the decoder to the renderer with no
//! queue between them.

use std::{
    error::Error,
    io::{self, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use seriousx_audio::{AudioDecoder, AudioOutput};
use seriousx_auth::TokenManager;
use seriousx_core::{
    EncodedAudioPacket, EncodedVideoFrame, GraphicsContext, Overlay, PresentMode, RenderError,
    Renderer, TransportError,
};
use seriousx_input::{DeviceChoice, GamepadChange, Gamepads, KeyboardMouseInput, Rumble};
use seriousx_pipeline::{
    Decoded, DelayMeter, GraphicsError, RecoveringDecoder, RecoveryError, SelectionError,
};
use seriousx_signalling::{KEEPALIVE_INTERVAL, SignallingClient};
use seriousx_transport::{KEYFRAME_INTERVAL, WebRtcTransport};
use tokio::{
    runtime::Runtime,
    sync::{mpsc, oneshot},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    error::{EventLoopError, OsError},
    event::{DeviceEvent, DeviceId, ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

use crate::{
    keyboard_mouse_window::WindowKeyboardMouse,
    live_session::{self, FrameSink, GamepadChannel, LiveError, LiveOptions, Wants},
    stored_sign_in::{self, StoredSignInError},
};

/// The decoder that ignores its input, and so needs no console.
const TEST_PATTERN: &str = "test-pattern";
const WINDOW_TITLE: &str = "SeriousX";
/// Hides and shows the delay overlay.
const OVERLAY_KEY: KeyCode = KeyCode::F3;
const WINDOW_SIZE: LogicalSize<f64> = LogicalSize::new(1280.0, 720.0);
/// The rate at which the test pattern is fed: 60 frames per second.
const TEST_FRAME_INTERVAL: Duration = Duration::from_nanos(16_666_667);

/// What `play` shows and how.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayOptions {
    /// The only decoder to try. Without it, the selection decides.
    pub decoder: Option<String>,
    /// The only renderer to try. Without it, the selection decides.
    pub renderer: Option<String>,
    pub present_mode: PresentMode,
    /// The name or the server ID of the console. Without it the account
    /// must have one console.
    pub console: Option<String>,
    /// How long to wait for the session, and for each answer of the console
    /// while connecting.
    pub timeout: Duration,
    /// Which controller to follow.
    pub input: DeviceChoice,
}

/// What the stored sign-in gives: the token manager, the client of the
/// streaming service, and the runtime that drives them.
pub struct SignedIn {
    pub manager: Arc<TokenManager>,
    pub client: SignallingClient,
    pub runtime: Runtime,
}

/// Prepares the sign-in on the stream thread. It is not called for the
/// test pattern, which needs no console.
pub type SignIn = Box<dyn FnOnce() -> Result<SignedIn, Box<dyn Error + Send + Sync>> + Send>;

/// Why a frame could not be shown.
#[derive(Debug, thiserror::Error)]
pub enum StreamFault {
    #[error(transparent)]
    Recovery(#[from] RecoveryError),
    #[error("a frame could not be shown")]
    Render(#[from] RenderError),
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
    #[error("the video thread ended without a result")]
    StreamThreadLost,
}

/// Opens the window and shows the video until the window is closed.
pub fn play(options: PlayOptions, sign_in: SignIn) -> Result<(), PlayError> {
    let event_loop = EventLoop::<Ended>::with_user_event()
        .build()
        .map_err(PlayError::EventLoop)?;
    let mut app = PlayWindow {
        start: Some((options, sign_in)),
        proxy: event_loop.create_proxy(),
        window: None,
        state: Arc::new(WindowState::default()),
        stop: None,
        worker: None,
        error: None,
        keyboard_mouse: None,
    };
    event_loop.run_app(&mut app).map_err(PlayError::EventLoop)?;
    if let Some(worker) = app.worker.take() {
        // The stream thread has sent its result, or panicked; either way it
        // is finished or about to be.
        let _ = worker.join();
    }
    app.error.map_or(Ok(()), Err)
}

/// The stream thread's result, sent to the window thread.
struct Ended(Result<(), PlayError>);

struct PlayWindow {
    start: Option<(PlayOptions, SignIn)>,
    proxy: EventLoopProxy<Ended>,
    window: Option<Arc<Window>>,
    state: Arc<WindowState>,
    stop: Option<oneshot::Sender<()>>,
    worker: Option<JoinHandle<()>>,
    error: Option<PlayError>,
    /// The keyboard and mouse, when the input device setting chooses them.
    keyboard_mouse: Option<WindowKeyboardMouse>,
}

impl PlayWindow {
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<(), PlayError> {
        let Some((options, sign_in)) = self.start.take() else {
            return Ok(());
        };
        let attributes = Window::default_attributes()
            .with_title(WINDOW_TITLE)
            .with_inner_size(WINDOW_SIZE);
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(PlayError::Window)?,
        );
        let inner = window.inner_size();
        self.state.set_size(inner.width, inner.height);
        self.state.set_scale(window.scale_factor());
        self.state.overlay_shown.store(true, Ordering::Relaxed);
        // Made here: on Windows, `winit` gives the window's handle only on
        // the window's own thread.
        let instance = seriousx_pipeline::create_instance();
        let surface = instance
            .create_surface(Arc::clone(&window))
            .map_err(PlayError::Surface)?;
        let (stop, stopped) = oneshot::channel();
        let keyboard_mouse = (options.input == DeviceChoice::KeyboardMouse).then(|| {
            let (sender, receiver) = mpsc::unbounded_channel();
            self.keyboard_mouse = Some(WindowKeyboardMouse::new(sender));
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
        };
        let guard = EndGuard {
            proxy: Some(self.proxy.clone()),
        };
        self.worker = Some(
            std::thread::Builder::new()
                .name("seriousx stream".to_owned())
                .spawn(move || guard.send(worker.run()))
                .map_err(PlayError::Runtime)?,
        );
        self.window = Some(window);
        self.stop = Some(stop);
        Ok(())
    }
}

impl ApplicationHandler<Ended> for PlayWindow {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Err(error) = self.open(event_loop) {
            self.error = Some(error);
            event_loop.exit();
        }
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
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
            WindowEvent::Resized(size) => self.state.set_size(size.width, size.height),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.state.set_scale(scale_factor);
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && event.physical_key == PhysicalKey::Code(OVERLAY_KEY) =>
            {
                self.state.overlay_shown.fetch_xor(true, Ordering::Relaxed);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let (Some(input), Some(window)) = (&mut self.keyboard_mouse, &self.window) {
                    input.key(window.as_ref(), event.physical_key, event.state);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if let (Some(input), Some(window)) = (&mut self.keyboard_mouse, &self.window) {
                    input.button(window.as_ref(), button, state);
                }
            }
            WindowEvent::Focused(false) => {
                if let (Some(input), Some(window)) = (&mut self.keyboard_mouse, &self.window) {
                    input.focus_lost(window.as_ref());
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let (DeviceEvent::MouseMotion { delta }, Some(input)) = (event, &mut self.keyboard_mouse)
        {
            input.motion(delta);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, Ended(result): Ended) {
        if let Err(error) = result {
            self.error = Some(error);
        }
        event_loop.exit();
    }
}

/// Sends the stream thread's result to the window thread, also when the
/// thread panics, so that the window does not stay open with nothing
/// behind it.
struct EndGuard {
    proxy: Option<EventLoopProxy<Ended>>,
}

impl EndGuard {
    fn send(mut self, result: Result<(), PlayError>) {
        if let Some(proxy) = self.proxy.take() {
            // The event loop has gone when the window thread failed first.
            let _ = proxy.send_event(Ended(result));
        }
    }
}

impl Drop for EndGuard {
    fn drop(&mut self) {
        if let Some(proxy) = self.proxy.take() {
            let _ = proxy.send_event(Ended(Err(PlayError::StreamThreadLost)));
        }
    }
}

/// What the stream thread starts with.
struct Stream {
    window: Arc<Window>,
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    state: Arc<WindowState>,
    options: PlayOptions,
    sign_in: SignIn,
    stopped: oneshot::Receiver<()>,
    /// The window's keyboard and mouse changes, when they are chosen.
    keyboard_mouse: Option<mpsc::UnboundedReceiver<KeyboardMouseInput>>,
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
        } = self;
        let test_pattern = options.decoder.as_deref() == Some(TEST_PATTERN);
        let signed_in = if test_pattern {
            None
        } else {
            Some(sign_in().map_err(PlayError::Setup)?)
        };
        let runtime = match &signed_in {
            Some(_) => None,
            None => Some(
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(PlayError::Runtime)?,
            ),
        };
        let runtime = signed_in
            .as_ref()
            .map(|signed_in| &signed_in.runtime)
            .or(runtime.as_ref())
            .ok_or(PlayError::StreamThreadLost)?;

        let gfx = runtime.block_on(seriousx_pipeline::create_graphics(instance, Some(surface)))?;
        let mut screen = Screen::new(gfx, &options, window, state)?;

        match signed_in {
            None => runtime.block_on(feed_test_pattern(&mut screen, stopped))?,
            Some(signed_in) => {
                show_console(&signed_in, &options, &mut screen, stopped, keyboard_mouse)?;
            }
        }
        Ok(())
    }
}

/// The decoder and the renderer, in front of the window.
struct Screen {
    window: Arc<Window>,
    decoder: RecoveringDecoder,
    renderer: Box<dyn Renderer>,
    state: Arc<WindowState>,
    shown_size: u64,
    awaiting_keyframe: bool,
    meter: DelayMeter,
    /// The overlay's lines from the last summary of the meter.
    delay_lines: Vec<String>,
    /// What the renderer was last given, so that it is told only of a change.
    overlay: Overlay,
    /// The console's sound, once `open_sound` has run and the device opened.
    sound: Option<Sound>,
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
    ) -> Result<Self, PlayError> {
        let decoder = RecoveringDecoder::select(&gfx, options.decoder.as_deref())?;
        let (renderer_name, renderer) = seriousx_pipeline::select_renderer(
            &gfx,
            options.renderer.as_deref(),
            options.present_mode,
        )?;
        tracing::info!(
            decoder = decoder.name(),
            renderer = renderer_name,
            present_mode = ?options.present_mode,
            "playing"
        );
        Ok(Self {
            window,
            decoder,
            renderer,
            state,
            shown_size: 0,
            awaiting_keyframe: false,
            meter: DelayMeter::new(),
            delay_lines: Vec::new(),
            overlay: Overlay::default(),
            sound: None,
            _gfx: gfx,
        })
    }

    /// Decodes one frame and shows the picture it gives.
    fn show(&mut self, frame: EncodedVideoFrame) -> Result<Wants, StreamFault> {
        let size = self.state.size.load(Ordering::Relaxed);
        if size != self.shown_size {
            self.shown_size = size;
            self.renderer.resize(unpack(size));
        }
        match self.decoder.submit(&frame)? {
            Decoded::Picture(picture) => {
                self.awaiting_keyframe = false;
                let (received_at, decoded_at) = (picture.received_at, picture.decoded_at);
                self.window.pre_present_notify();
                self.renderer.present(picture)?;
                if let Some(summary) = self.meter.record(received_at, decoded_at, Instant::now()) {
                    self.delay_lines = summary.lines();
                    if let Some(sound) = &self.sound {
                        self.delay_lines.push(sound.output.stats().line());
                    }
                }
                self.update_overlay();
                Ok(Wants::Nothing)
            }
            Decoded::Nothing => Ok(Wants::Nothing),
            Decoded::KeyframeWanted => {
                if !self.awaiting_keyframe {
                    tracing::warn!(
                        decoder = self.decoder.name(),
                        "frames are dropped until a keyframe arrives"
                    );
                    self.awaiting_keyframe = true;
                }
                Ok(Wants::Keyframe)
            }
        }
    }
}

impl Screen {
    /// Gives the renderer the delay lines, or none while the overlay is
    /// hidden, when that or the window's scale has changed.
    fn update_overlay(&mut self) {
        let overlay = Overlay {
            lines: if self.state.overlay_shown.load(Ordering::Relaxed) {
                self.delay_lines.clone()
            } else {
                Vec::new()
            },
            scale: self.state.scale(),
        };
        if overlay != self.overlay {
            self.overlay = overlay.clone();
            self.renderer.set_overlay(overlay);
        }
    }
}

impl FrameSink for Screen {
    type Error = StreamFault;

    fn take(&mut self, frame: EncodedVideoFrame) -> Result<Wants, StreamFault> {
        self.show(frame)
    }

    fn take_audio(&mut self, packet: EncodedAudioPacket) -> Result<(), StreamFault> {
        if let Some(sound) = &mut self.sound {
            sound.play(&packet);
        }
        Ok(())
    }
}

/// The decoder and the output of the console's sound.
struct Sound {
    decoder: AudioDecoder,
    output: AudioOutput,
}

impl Sound {
    /// The default output device and a decoder, or nothing, with a warning,
    /// when either cannot start: the session goes on without sound.
    fn open() -> Option<Self> {
        let opened = AudioDecoder::new()
            .map_err(|error| error.to_string())
            .and_then(|decoder| {
                AudioOutput::open_default()
                    .map(|output| Self { decoder, output })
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

    fn play(&mut self, packet: &EncodedAudioPacket) {
        match self.decoder.decode(packet) {
            Ok(blocks) => {
                for block in &blocks {
                    self.output.push(block);
                }
            }
            Err(error) => tracing::debug!(%error, "audio packet skipped"),
        }
    }
}

/// Feeds the test pattern one empty frame at each tick until the window
/// closes. A tick that was missed is not made up.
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
/// window closes or the session ends.
fn show_console(
    signed_in: &SignedIn,
    options: &PlayOptions,
    screen: &mut Screen,
    stopped: oneshot::Receiver<()>,
    keyboard_mouse: Option<mpsc::UnboundedReceiver<KeyboardMouseInput>>,
) -> Result<(), PlayError> {
    signed_in.runtime.block_on(async {
        stored_sign_in::use_stored_sign_in(&signed_in.manager).await?;
        let mut transport = WebRtcTransport::new().await.map_err(PlayError::Transport)?;
        let live = LiveOptions {
            console: options.console.as_deref(),
            ask_console: Some(&crate::console_prompt::ask_in_terminal),
            timeout: options.timeout,
            keepalive_interval: KEEPALIVE_INTERVAL,
            keyframe_interval: KEYFRAME_INTERVAL,
            console_messages: None,
            connected_note: "Connected. Close the window to end the session.",
        };
        screen.sound = Sound::open();
        let (mut gamepad, reader) = gamepad_reader(options.input.clone());
        gamepad.keyboard_mouse = keyboard_mouse;
        let mut out = io::stdout();
        let received = live_session::run_live(
            &signed_in.client,
            &mut transport,
            &live,
            screen,
            Some(&mut gamepad),
            async {
                // A closed window, or a window thread that has gone.
                let _ = stopped.await;
            },
            &mut out,
        )
        .await;
        // The reader ends within its poll time once its receiver is gone.
        drop(gamepad);
        if let Some(reader) = reader {
            let _ = reader.join();
        }
        let received = received?;
        writeln!(
            out,
            "Frames received: {} ({} after a gap in the stream).",
            received.frames, received.after_gap
        )
        .map_err(|error| PlayError::Live(LiveError::Output(error)))?;
        Ok(())
    })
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
}

impl WindowState {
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
const GAMEPAD_POLL: Duration = Duration::from_millis(10);

/// Reads the gamepad on a thread of its own, sends each change and plays
/// each rumble, until the session drops its end. Without gamepad support
/// the session gets nothing, with a warning.
fn gamepad_reader(choice: DeviceChoice) -> (GamepadChannel, Option<JoinHandle<()>>) {
    let (sender, receiver) = mpsc::unbounded_channel();
    let (rumble, rumbles) = std::sync::mpsc::channel::<Rumble>();
    let reader = std::thread::Builder::new()
        .name("seriousx gamepad".to_owned())
        .spawn(move || {
            let mut gamepads = match Gamepads::new(choice) {
                Ok(gamepads) => gamepads,
                Err(error) => {
                    tracing::warn!(%error, "the session goes on without a gamepad");
                    return;
                }
            };
            if let Some(state) = gamepads.state() {
                let _ = sender.send(GamepadChange::State(state));
            }
            while !sender.is_closed() {
                while let Ok(rumble) = rumbles.try_recv() {
                    gamepads.rumble(&rumble);
                }
                if let Some(change) = gamepads.next_change(Some(GAMEPAD_POLL))
                    && sender.send(change).is_err()
                {
                    break;
                }
            }
        });
    let channel = GamepadChannel {
        changes: receiver,
        rumble,
        keyboard_mouse: None,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_survives_the_shared_value() {
        for size in [(0, 0), (1280, 720), (u32::MAX, 1), (7, u32::MAX)] {
            assert_eq!(unpack(pack(size.0, size.1)), size);
        }
    }
}
