//! The SDP offer of the client.
//!
//! The sections, their directions and the data channels follow
//! `xbox-xcloud-player` (see `NOTICE`).

use std::time::Duration;

use seriousx_core::{Channel, TransportError};
use str0m::{
    Rtc, RtcConfig,
    change::{SdpOffer, SdpPendingOffer},
    channel::ChannelConfig,
    media::{Direction, MediaKind, Mid},
};

use crate::channel_spec::{label, protocol};

/// What the client offered, and what it needs to apply the answer.
pub(crate) struct Offered {
    pub(crate) offer: SdpOffer,
    pub(crate) pending: SdpPendingOffer,
    /// The video section, for keyframe requests and to tell video from audio.
    pub(crate) video: Mid,
    /// The audio section.
    pub(crate) audio: Mid,
}

/// The configuration of the connection: H.264 is the only video codec and
/// Opus the only audio codec, because the client decodes no other.
pub(crate) fn rtc_config() -> RtcConfig {
    Rtc::builder()
        .clear_codecs()
        .enable_opus(true, false)
        .enable_h264(true)
        .set_stats_interval(Some(STATS_INTERVAL))
}

/// How often `str0m` gives its statistics, from which the poor connection
/// warning is judged (#216).
pub(crate) const STATS_INTERVAL: Duration = Duration::from_secs(1);

/// Adds the audio section, the video section and the data channels to
/// `rtc`, and writes the offer.
pub(crate) fn write_offer(rtc: &mut Rtc) -> Result<Offered, TransportError> {
    let mut changes = rtc.sdp_api();
    // The reference offers to send audio, for voice chat, and sends none.
    let audio = changes.add_media(MediaKind::Audio, Direction::SendRecv, None, None, None);
    let video = changes.add_media(MediaKind::Video, Direction::RecvOnly, None, None, None);
    for channel in Channel::ALL {
        changes.add_channel_with_config(ChannelConfig {
            label: label(channel).to_owned(),
            protocol: protocol(channel).to_owned(),
            ordered: true,
            ..ChannelConfig::default()
        });
    }
    let (offer, pending) = changes
        .apply()
        .ok_or_else(|| TransportError::Offer("nothing to offer".to_owned()))?;
    Ok(Offered {
        offer,
        pending,
        video,
        audio,
    })
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    fn offer_text() -> String {
        let mut rtc = rtc_config().build(Instant::now());
        write_offer(&mut rtc)
            .expect("the offer is written")
            .offer
            .to_sdp_string()
    }

    /// The lines of the media section that starts with `m=<kind>`.
    fn section<'a>(offer: &'a str, kind: &str) -> Vec<&'a str> {
        offer
            .lines()
            .skip_while(|line| !line.starts_with(&format!("m={kind}")))
            .enumerate()
            .take_while(|(index, line)| *index == 0 || !line.starts_with("m="))
            .map(|(_, line)| line)
            .collect()
    }

    #[test]
    fn statistics_are_asked_for_every_second() {
        assert_eq!(rtc_config().stats_interval(), Some(Duration::from_secs(1)));
    }

    #[test]
    fn the_offer_has_audio_then_video_then_the_data_section() {
        let offer = offer_text();

        let kinds: Vec<&str> = offer
            .lines()
            .filter_map(|line| line.strip_prefix("m="))
            .filter_map(|line| line.split(' ').next())
            .collect();

        assert_eq!(kinds, ["audio", "video", "application"]);
    }

    #[test]
    fn audio_is_opus_in_both_directions() {
        let offer = offer_text();
        let audio = section(&offer, "audio");

        assert!(audio.contains(&"a=sendrecv"), "{audio:?}");
        assert!(
            audio
                .iter()
                .any(|line| line.starts_with("a=rtpmap:") && line.ends_with("opus/48000/2")),
            "{audio:?}"
        );
    }

    #[test]
    fn video_is_received_only_and_is_h264_with_nack_and_rtx() {
        let offer = offer_text();
        let video = section(&offer, "video");
        let codecs: Vec<&str> = video
            .iter()
            .filter_map(|line| line.strip_prefix("a=rtpmap:"))
            .filter_map(|line| line.split(' ').nth(1))
            .collect();

        assert!(video.contains(&"a=recvonly"), "{video:?}");
        assert!(codecs.contains(&"H264/90000"), "{codecs:?}");
        assert!(codecs.contains(&"rtx/90000"), "{codecs:?}");
        assert!(
            codecs
                .iter()
                .all(|codec| matches!(*codec, "H264/90000" | "rtx/90000")),
            "{codecs:?}"
        );
        assert!(
            video
                .iter()
                .any(|line| line.starts_with("a=rtcp-fb:") && line.ends_with(" nack")),
            "{video:?}"
        );
    }

    #[test]
    fn the_data_section_is_a_webrtc_data_channel() {
        let offer = offer_text();
        let data = section(&offer, "application");

        assert!(data[0].contains("webrtc-datachannel"), "{data:?}");
    }
}
