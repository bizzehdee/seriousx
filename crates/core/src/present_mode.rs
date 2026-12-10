/// How a renderer hands finished pictures to the display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PresentMode {
    /// The newest picture at the next refresh, without tearing: `Mailbox`
    /// where the driver has it, and `Vsync` elsewhere.
    #[default]
    NoTearing,
    /// Every picture in turn, one for each refresh. Every driver has it.
    Vsync,
    /// The newest picture at the next refresh. An older one that was not
    /// shown is dropped.
    Mailbox,
    /// At once, in the middle of a refresh. The picture can tear.
    Immediate,
}
