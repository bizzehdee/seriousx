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
        atomic::{AtomicU64, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use seriousx_auth::TokenManager;
use seriousx_core::{
    DecodeError, EncodedVideoFrame, GraphicsContext, PresentMode, RenderError, Renderer,
    TransportError, VideoDecoder,
};
use seriousx_pipeline::{GraphicsError, SelectionError};
use seriousx_signalling::{KEEPALIVE_INTERVAL, SignallingClient};
use seriousx_transport::{KEYFRAME_INTERVAL, WebRtcTransport};
use tokio::{runtime::Runtime, sync::oneshot};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    error::{EventLoopError, OsError},
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    window::{Window, WindowId},
};

use crate::{
    live_session::{self, FrameSink, LiveError, LiveOptions},
    stored_sign_in::{self, StoredSignInError},
};

/// The decoder that ignores its input, and so needs no console.
const TEST_PATTERN: &str = "test-pattern";
const WINDOW_TITLE: &str = "SeriousX";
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
    #[error("a frame could not be decoded")]
    Decode(#[from] DecodeError),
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
        size: Arc::new(AtomicU64::new(0)),
        stop: None,
        worker: None,
        error: None,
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
    /// The window's size, written by the window thread and read by the
    /// stream thread before each frame.
    size: Arc<AtomicU64>,
    stop: Option<oneshot::Sender<()>>,
    worker: Option<JoinHandle<()>>,
    error: Option<PlayError>,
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
        self.size
            .store(pack(inner.width, inner.height), Ordering::Relaxed);
        // Made here: on Windows, `winit` gives the window's handle only on
        // the window's own thread.
        let instance = seriousx_pipeline::create_instance();
        let surface = instance
            .create_surface(Arc::clone(&window))
            .map_err(PlayError::Surface)?;
        let (stop, stopped) = oneshot::channel();
        let worker = Stream {
            window: Arc::clone(&window),
            instance,
            surface,
            size: Arc::clone(&self.size),
            options,
            sign_in,
            stopped,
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
            WindowEvent::Resized(size) => self
                .size
                .store(pack(size.width, size.height), Ordering::Relaxed),
            _ => {}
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
    size: Arc<AtomicU64>,
    options: PlayOptions,
    sign_in: SignIn,
    stopped: oneshot::Receiver<()>,
}

impl Stream {
    fn run(self) -> Result<(), PlayError> {
        let Stream {
            window,
            instance,
            surface,
            size,
            options,
            sign_in,
            stopped,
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
        let mut screen = Screen::new(gfx, &options, window, size)?;

        match signed_in {
            None => runtime.block_on(feed_test_pattern(&mut screen, stopped))?,
            Some(signed_in) => show_console(&signed_in, &options, &mut screen, stopped)?,
        }
        Ok(())
    }
}

/// The decoder and the renderer, in front of the window.
struct Screen {
    window: Arc<Window>,
    decoder: Box<dyn VideoDecoder>,
    renderer: Box<dyn Renderer>,
    size: Arc<AtomicU64>,
    shown_size: u64,
    awaiting_keyframe: bool,
    // Dropped last: the decoder and the renderer use its device and
    // surface.
    _gfx: GraphicsContext,
}

impl Screen {
    fn new(
        gfx: GraphicsContext,
        options: &PlayOptions,
        window: Arc<Window>,
        size: Arc<AtomicU64>,
    ) -> Result<Self, PlayError> {
        let (decoder_name, decoder) =
            seriousx_pipeline::select_decoder(&gfx, options.decoder.as_deref())?;
        let (renderer_name, renderer) = seriousx_pipeline::select_renderer(
            &gfx,
            options.renderer.as_deref(),
            options.present_mode,
        )?;
        tracing::info!(
            decoder = decoder_name,
            renderer = renderer_name,
            present_mode = ?options.present_mode,
            "playing"
        );
        Ok(Self {
            window,
            decoder,
            renderer,
            size,
            shown_size: 0,
            awaiting_keyframe: false,
            _gfx: gfx,
        })
    }

    /// Decodes one frame and shows the picture it gives.
    fn show(&mut self, frame: EncodedVideoFrame) -> Result<(), StreamFault> {
        let size = self.size.load(Ordering::Relaxed);
        if size != self.shown_size {
            self.shown_size = size;
            self.renderer.resize(unpack(size));
        }
        match self.decoder.submit(&frame) {
            Ok(()) => self.awaiting_keyframe = false,
            Err(error) if error.keyframe_required() => {
                // The next keyframe heals the picture. Recovery with an
                // immediate keyframe request is a later task.
                if !self.awaiting_keyframe {
                    tracing::warn!(%error, "frames are dropped until the next keyframe");
                    self.awaiting_keyframe = true;
                }
                return Ok(());
            }
            Err(error) => return Err(error.into()),
        }
        if let Some(picture) = self.decoder.next_frame() {
            self.window.pre_present_notify();
            self.renderer.present(picture)?;
        }
        Ok(())
    }
}

impl FrameSink for Screen {
    type Error = StreamFault;

    fn take(&mut self, frame: EncodedVideoFrame) -> Result<(), StreamFault> {
        self.show(frame)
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
            _ = tick.tick() => screen.show(EncodedVideoFrame {
                data: Arc::from(&[][..]),
                timestamp: 0,
                received_at: Instant::now(),
                contiguous: true,
            })?,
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
) -> Result<(), PlayError> {
    signed_in.runtime.block_on(async {
        stored_sign_in::use_stored_sign_in(&signed_in.manager).await?;
        let mut transport = WebRtcTransport::new().await.map_err(PlayError::Transport)?;
        let live = LiveOptions {
            console: options.console.as_deref(),
            timeout: options.timeout,
            keepalive_interval: KEEPALIVE_INTERVAL,
            keyframe_interval: KEYFRAME_INTERVAL,
            console_messages: None,
            connected_note: "Connected. Close the window to end the session.",
        };
        let mut out = io::stdout();
        let received = live_session::run_live(
            &signed_in.client,
            &mut transport,
            &live,
            screen,
            async {
                // A closed window, or a window thread that has gone.
                let _ = stopped.await;
            },
            &mut out,
        )
        .await?;
        writeln!(
            out,
            "Frames received: {} ({} after a gap in the stream).",
            received.frames, received.after_gap
        )
        .map_err(|error| PlayError::Live(LiveError::Output(error)))?;
        Ok(())
    })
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
