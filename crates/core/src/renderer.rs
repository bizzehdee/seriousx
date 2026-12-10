use crate::{RenderError, VideoFrame};

/// Shows pictures in the window.
pub trait Renderer {
    /// False when the renderer takes frames in system memory only. Every
    /// renderer takes those.
    fn accepts_gpu_frames(&self) -> bool;

    fn present(&mut self, frame: VideoFrame) -> Result<(), RenderError>;

    /// `size` is the new width and height of the window's surface in
    /// pixels.
    fn resize(&mut self, size: (u32, u32));
}
