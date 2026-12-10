use std::fmt;

/// One of the data channels between the client and the console.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    /// Voice chat. Declared, and unused in version 1.
    Chat,
    /// Session control, for example keyframe requests.
    Control,
    /// Gamepad state to the console and rumble from it.
    Input,
    /// JSON messages between the client and the console.
    Message,
}

impl Channel {
    /// Every channel, in the order in which the client opens them.
    pub const ALL: [Channel; 4] = [
        Channel::Chat,
        Channel::Control,
        Channel::Input,
        Channel::Message,
    ];
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Channel::Chat => "chat",
            Channel::Control => "control",
            Channel::Input => "input",
            Channel::Message => "message",
        })
    }
}
