use std::time::Duration;

use crate::{RenderError, VideoFrame};

/// A step of presenting a frame that takes longer than this is logged as
/// slow (bug B21): one frame at 60 frames per second.
pub const SLOW_PRESENT_STEP: Duration = Duration::from_millis(17);

/// The GPU features a renderer needs to time each frame's drawing (T153).
/// A device is requested with those of them that its adapter offers.
pub const GPU_TIMER_FEATURES: wgpu::Features =
    wgpu::Features::TIMESTAMP_QUERY.union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);

/// Shows pictures in the window.
pub trait Renderer {
    /// False when the renderer takes frames in system memory only. Every
    /// renderer takes those.
    fn accepts_gpu_frames(&self) -> bool;

    /// Draws `frame`, then `over` on top of it, and shows the result.
    fn present(&mut self, frame: VideoFrame, over: &mut dyn OverPainter)
    -> Result<(), RenderError>;

    /// Draws black, then `over` on top of it, and shows the result: for a
    /// window that shows no video.
    fn redraw(&mut self, over: &mut dyn OverPainter) -> Result<(), RenderError>;

    /// The format of the targets that an [`OverPainter`] is given.
    fn target_format(&self) -> wgpu::TextureFormat;

    /// `size` is the new width and height of the window's surface in
    /// pixels.
    fn resize(&mut self, size: (u32, u32));

    /// Asks for the GPU time of each frame's drawing from now on, for
    /// measuring (T153). A renderer that cannot time the GPU does nothing.
    fn measure_gpu(&mut self) {}

    /// The GPU times of the frames drawn since the last call that have
    /// come back; none unless [`Renderer::measure_gpu`] was called.
    fn take_gpu_times(&mut self) -> Vec<Duration> {
        Vec::new()
    }
}

/// One frame of a renderer, after the renderer has drawn into it.
pub struct PaintTarget<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    /// The frame's encoder, submitted after the painter returns.
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub view: &'a wgpu::TextureView,
    /// Width and height in pixels.
    pub size: (u32, u32),
}

/// Paints over what a renderer has drawn, in the same frame: the UI.
pub trait OverPainter {
    /// Records the painting into `target.encoder`. Gives the command
    /// buffers that must be submitted before the encoder.
    fn paint(&mut self, target: PaintTarget<'_>) -> Vec<wgpu::CommandBuffer>;
}

/// Paints nothing.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoPainter;

impl OverPainter for NoPainter {
    fn paint(&mut self, _target: PaintTarget<'_>) -> Vec<wgpu::CommandBuffer> {
        Vec::new()
    }
}
