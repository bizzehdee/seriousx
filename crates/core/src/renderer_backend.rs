use crate::{GraphicsContext, Renderer, Unsupported};

/// One way to show video, which may or may not work on this machine.
pub trait RendererBackend {
    /// The name in the log and in the `--renderer` option.
    fn name(&self) -> &'static str;

    /// A renderer on the shared device, or the reason why this backend
    /// cannot work here.
    fn probe(&self, gfx: &GraphicsContext) -> Result<Box<dyn Renderer>, Unsupported>;
}
