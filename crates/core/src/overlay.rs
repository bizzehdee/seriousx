/// Text that a renderer draws over the video.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Overlay {
    /// One entry for each line. No lines: no overlay.
    pub lines: Vec<String>,
    /// The window's scale: physical pixels for each logical pixel.
    pub scale: f32,
}
