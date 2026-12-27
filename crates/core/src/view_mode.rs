/// How a renderer places the picture in a window of another shape (#269).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    /// The whole picture with its shape kept, and black bars beside it.
    #[default]
    Native,
    /// The picture fills the window, and its shape changes.
    Stretch,
    /// The picture fills the window with its shape kept, and what does not
    /// fit is cut off.
    Crop,
}
