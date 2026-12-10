//! The `play` subcommand: a window that shows the decoder's pictures.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use seriousx_core::{
    DecodeError, EncodedVideoFrame, GraphicsContext, PresentMode, RenderError, Renderer,
    VideoDecoder,
};
use seriousx_pipeline::{GraphicsError, SelectionError};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    error::{EventLoopError, OsError},
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

use crate::frame_clock::FrameClock;

/// The one decoder that plays without a console until the live stream is
/// built.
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
}

/// Why `play` ended with an error.
#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    #[error(
        "only the test pattern plays yet; the live stream is not built. Use --decoder={TEST_PATTERN}"
    )]
    LiveStreamNotBuilt,
    #[error("the window system could not be reached")]
    EventLoop(#[source] EventLoopError),
    #[error("the window could not be opened")]
    Window(#[source] OsError),
    #[error("the GPU set-up could not start")]
    Runtime(#[source] std::io::Error),
    #[error(transparent)]
    Graphics(#[from] GraphicsError),
    #[error(transparent)]
    Selection(#[from] SelectionError),
    #[error("a frame could not be decoded")]
    Decode(#[from] DecodeError),
    #[error("a frame could not be shown")]
    Render(#[from] RenderError),
}

/// Opens the window and shows pictures until it is closed.
pub fn play(options: PlayOptions) -> Result<(), PlayError> {
    if options.decoder.is_none() {
        return Err(PlayError::LiveStreamNotBuilt);
    }
    let event_loop = EventLoop::new().map_err(PlayError::EventLoop)?;
    let mut app = PlayWindow {
        options,
        stream: None,
        clock: FrameClock::new(Instant::now(), TEST_FRAME_INTERVAL),
        error: None,
    };
    event_loop.run_app(&mut app).map_err(PlayError::EventLoop)?;
    app.error.map_or(Ok(()), Err)
}

struct PlayWindow {
    options: PlayOptions,
    stream: Option<Stream>,
    clock: FrameClock,
    error: Option<PlayError>,
}

/// What exists once the window is open.
struct Stream {
    window: Arc<Window>,
    decoder: Box<dyn VideoDecoder>,
    renderer: Box<dyn Renderer>,
    // Kept for the life of the stream: the decoder and renderer use its
    // device and surface.
    _gfx: GraphicsContext,
}

impl PlayWindow {
    fn open(&self, event_loop: &ActiveEventLoop) -> Result<Stream, PlayError> {
        let attributes = Window::default_attributes()
            .with_title(WINDOW_TITLE)
            .with_inner_size(WINDOW_SIZE);
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(PlayError::Window)?,
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .map_err(PlayError::Runtime)?;
        let target = wgpu::SurfaceTarget::from(window.clone());
        let gfx = runtime.block_on(seriousx_pipeline::create_graphics(Some(target)))?;
        let (decoder_name, decoder) =
            seriousx_pipeline::select_decoder(&gfx, self.options.decoder.as_deref())?;
        if decoder_name != TEST_PATTERN {
            return Err(PlayError::LiveStreamNotBuilt);
        }
        let (renderer_name, mut renderer) = seriousx_pipeline::select_renderer(
            &gfx,
            self.options.renderer.as_deref(),
            self.options.present_mode,
        )?;
        let size = window.inner_size();
        renderer.resize((size.width, size.height));
        tracing::info!(
            decoder = decoder_name,
            renderer = renderer_name,
            present_mode = ?self.options.present_mode,
            "playing"
        );
        Ok(Stream {
            window,
            decoder,
            renderer,
            _gfx: gfx,
        })
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: PlayError) {
        self.error = Some(error);
        event_loop.exit();
    }
}

impl Stream {
    /// Feeds the decoder one empty frame and shows the picture it gives.
    fn show_test_frame(&mut self) -> Result<(), PlayError> {
        let frame = EncodedVideoFrame {
            data: Arc::from(&[][..]),
            timestamp: 0,
            received_at: Instant::now(),
            contiguous: true,
        };
        self.decoder.submit(&frame)?;
        if let Some(picture) = self.decoder.next_frame() {
            self.window.pre_present_notify();
            self.renderer.present(picture)?;
        }
        Ok(())
    }
}

impl ApplicationHandler for PlayWindow {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.stream.is_some() {
            return;
        }
        match self.open(event_loop) {
            Ok(stream) => self.stream = Some(stream),
            Err(error) => self.fail(event_loop, error),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(stream) = &mut self.stream else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => stream.renderer.resize((size.width, size.height)),
            WindowEvent::RedrawRequested => {
                if let Err(error) = stream.show_test_frame() {
                    self.fail(event_loop, error);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(stream) = &self.stream else {
            return;
        };
        if self.clock.tick(Instant::now()) {
            stream.window.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.clock.next()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_decoder_name_play_is_refused_until_the_live_stream_exists() {
        let refused = play(PlayOptions::default());

        assert!(matches!(refused, Err(PlayError::LiveStreamNotBuilt)));
    }
}
