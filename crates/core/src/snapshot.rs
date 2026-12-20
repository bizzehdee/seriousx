/// A picture as the window shows it, at the stream's own size, for a
/// screenshot (#208).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// Width and height in pixels.
    pub size: (u32, u32),
    /// Four bytes for each pixel, red, green, blue and alpha, row by row
    /// with no padding, gamma-encoded as the window shows them.
    pub rgba: Vec<u8>,
}
