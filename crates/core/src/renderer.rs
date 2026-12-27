use std::time::Duration;

use crate::{RenderError, ScalingFilter, Snapshot, VideoFrame, ViewMode};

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

    /// Scales the next pictures with `filter`, as the settings changed it
    /// during a session (#163).
    fn set_scaling_filter(&mut self, filter: ScalingFilter);

    /// Places the next pictures in the window by `mode` (#269).
    fn set_view_mode(&mut self, mode: ViewMode);

    /// Starts measuring each frame, for `play --measure` (T153, T155). A
    /// renderer that cannot measure does nothing.
    fn measure(&mut self) {}

    /// What was measured of the frames since the last call; nothing unless
    /// [`Renderer::measure`] was called.
    fn take_measures(&mut self) -> RendererMeasures {
        RendererMeasures::default()
    }

    /// The GPU memory the renderer's device holds, in bytes, where the
    /// backend reports it (T155).
    fn gpu_memory(&self) -> Option<u64> {
        None
    }

    /// Asks for a [`Snapshot`] of the next picture that
    /// [`Renderer::present`] draws, for a screenshot (#208). False when the
    /// renderer cannot take one.
    fn snapshot_next(&mut self) -> bool {
        false
    }

    /// The snapshot asked for, once the GPU has finished it, which can be a
    /// frame or more after the picture was presented; or why it failed.
    /// Never waits.
    fn take_snapshot(&mut self) -> Option<Result<Snapshot, RenderError>> {
        None
    }
}

/// What a renderer measured of its frames (T153, T155).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RendererMeasures {
    /// The GPU time of each frame's drawing, from before its first pass to
    /// after its last.
    pub gpu: Vec<Duration>,
    /// The steps of presenting each picture.
    pub steps: Vec<PresentSteps>,
    /// When the GPU finished each picture's frame.
    pub gpu_done: Vec<GpuDone>,
}

/// The steps of presenting one picture, on the CPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentSteps {
    /// Waiting for the surface's next texture.
    pub acquire: Duration,
    /// Copying a picture in system memory to the GPU; none for a picture
    /// already there.
    pub upload: Option<Duration>,
    /// Recording the frame and submitting it.
    pub draw: Duration,
    /// Handing the frame to the surface.
    pub present: Duration,
}

/// When the GPU finished the work of one picture's frame, its decoding
/// included where the decoder's work is on the same queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuDone {
    /// From the return of the frame's present.
    pub after_present: Duration,
    /// From the arrival of the frame's last packet.
    pub after_received: Duration,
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
