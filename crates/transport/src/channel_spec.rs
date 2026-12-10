//! The label and the protocol string of each data channel.
//!
//! The values are those of `xbox-xcloud-player` (see `NOTICE`).

use seriousx_core::Channel;

/// The label that names the channel to the console.
pub(crate) fn label(channel: Channel) -> &'static str {
    match channel {
        Channel::Chat => "chat",
        Channel::Control => "control",
        Channel::Input => "input",
        Channel::Message => "message",
    }
}

/// The protocol string of the channel.
pub(crate) fn protocol(channel: Channel) -> &'static str {
    match channel {
        Channel::Chat => "chatV1",
        Channel::Control => "controlV1",
        Channel::Input => "1.0",
        Channel::Message => "messageV1",
    }
}

/// The channel with this label.
pub(crate) fn by_label(text: &str) -> Option<Channel> {
    Channel::ALL
        .into_iter()
        .find(|channel| label(*channel) == text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_channel_has_the_values_of_the_reference() {
        let values: Vec<_> = Channel::ALL
            .into_iter()
            .map(|channel| (label(channel), protocol(channel)))
            .collect();

        assert_eq!(
            values,
            [
                ("chat", "chatV1"),
                ("control", "controlV1"),
                ("input", "1.0"),
                ("message", "messageV1"),
            ]
        );
    }

    #[test]
    fn a_channel_is_found_by_its_label_only() {
        assert_eq!(by_label("input"), Some(Channel::Input));
        assert_eq!(by_label("Input"), None);
        assert_eq!(by_label("debug"), None);
    }
}
