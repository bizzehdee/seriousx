use std::time::Instant;

use opus_pure::OpusDecoder;
use seriousx_core::EncodedAudioPacket;

/// The rate of the console's audio and of the decoded samples.
pub const SAMPLE_RATE: u32 = 48_000;
/// The console sends stereo.
pub const CHANNELS: usize = 2;

/// The longest gap that is filled, in samples for each channel: 200 ms. A
/// longer loss is a break in the stream, and a guess that long would only
/// delay the sound that follows.
const MAX_FILLED_GAP: u64 = SAMPLE_RATE as u64 / 5;
/// Concealment works in steps of at most 20 ms.
const CONCEAL_STEP: usize = SAMPLE_RATE as usize / 50;

/// Decoded samples, interleaved left and right, at 48 kHz.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioBlock {
    pub samples: Vec<f32>,
    /// The RTP time of the first sample, in units of 1/48000 second.
    pub timestamp: u64,
    /// When the packet that gave or followed these samples arrived.
    pub received_at: Instant,
    /// True when the samples stand in for lost packets.
    pub filled: bool,
}

impl AudioBlock {
    /// The number of samples for each channel.
    pub fn frames(&self) -> usize {
        self.samples.len() / CHANNELS
    }
}

/// An Opus packet could not be decoded. The text comes from `opus-pure`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("an audio packet could not be decoded: {0}")]
pub struct AudioDecodeError(String);

impl From<opus_pure::Error> for AudioDecodeError {
    fn from(error: opus_pure::Error) -> Self {
        Self(error.to_string())
    }
}

/// Decodes the console's Opus packets, and fills short gaps that lost
/// packets leave.
pub struct AudioDecoder {
    decoder: OpusDecoder,
    /// The RTP time that the next packet should have.
    next_timestamp: Option<u64>,
}

impl AudioDecoder {
    pub fn new() -> Result<Self, AudioDecodeError> {
        Ok(Self {
            decoder: OpusDecoder::new(SAMPLE_RATE as i32, CHANNELS)?,
            next_timestamp: None,
        })
    }

    /// The blocks that one packet gives: the filled gap before it, if any,
    /// and its own samples. An old packet gives none.
    pub fn decode(
        &mut self,
        packet: &EncodedAudioPacket,
    ) -> Result<Vec<AudioBlock>, AudioDecodeError> {
        let frames = opus_pure::packet::samples_48k(&packet.data)?;
        let mut blocks = Vec::new();
        if let Some(expected) = self.next_timestamp {
            if packet.timestamp < expected {
                return Ok(blocks);
            }
            let gap = packet.timestamp - expected;
            if gap > MAX_FILLED_GAP {
                self.decoder = OpusDecoder::new(SAMPLE_RATE as i32, CHANNELS)?;
            } else if gap > 0 {
                blocks.push(self.fill(packet, expected, gap as usize, frames)?);
            }
        }
        let mut samples = vec![0.0; frames * CHANNELS];
        let decoded = self.decoder.decode(&packet.data, frames, &mut samples)?;
        samples.truncate(decoded * CHANNELS);
        self.next_timestamp = Some(packet.timestamp + decoded as u64);
        blocks.push(AudioBlock {
            samples,
            timestamp: packet.timestamp,
            received_at: packet.received_at,
            filled: false,
        });
        Ok(blocks)
    }

    /// Fills `gap` samples for each channel before `packet`: the last
    /// `frames` of them from the packet's FEC data, the rest by concealment.
    fn fill(
        &mut self,
        packet: &EncodedAudioPacket,
        start: u64,
        gap: usize,
        frames: usize,
    ) -> Result<AudioBlock, AudioDecodeError> {
        let from_fec = if gap >= frames { frames } else { 0 };
        let mut samples = Vec::with_capacity(gap * CHANNELS);
        let mut concealed = 0;
        while concealed < gap - from_fec {
            let step = CONCEAL_STEP.min(gap - from_fec - concealed);
            let mut part = vec![0.0; step * CHANNELS];
            let made = self.decoder.decode(&[], step, &mut part)?;
            samples.extend_from_slice(&part[..made * CHANNELS]);
            concealed += step;
        }
        if from_fec > 0 {
            let mut part = vec![0.0; from_fec * CHANNELS];
            let made = self.decoder.decode_fec(&packet.data, from_fec, &mut part)?;
            samples.extend_from_slice(&part[..made * CHANNELS]);
        }
        Ok(AudioBlock {
            samples,
            timestamp: start,
            received_at: packet.received_at,
            filled: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use opus_pure::{Application, MAX_PACKET_BYTES, OpusEncoder};

    use super::*;

    /// 20 ms at 48 kHz.
    const FRAME: usize = 960;

    /// Packets of a 440 Hz tone, 20 ms each, as `opus-pure` encodes them.
    fn tone_packets(count: usize) -> Vec<Vec<u8>> {
        let mut encoder =
            OpusEncoder::new(SAMPLE_RATE as i32, CHANNELS, Application::Audio).unwrap();
        (0..count)
            .map(|index| {
                let pcm: Vec<f32> = (0..FRAME)
                    .flat_map(|sample| {
                        let time = (index * FRAME + sample) as f32 / SAMPLE_RATE as f32;
                        let value = 0.3 * (std::f32::consts::TAU * 440.0 * time).sin();
                        [value, value]
                    })
                    .collect();
                let mut packet = vec![0; MAX_PACKET_BYTES];
                let length = encoder.encode(&pcm, FRAME, &mut packet).unwrap();
                packet.truncate(length);
                packet
            })
            .collect()
    }

    fn packet(data: &[u8], timestamp: u64) -> EncodedAudioPacket {
        EncodedAudioPacket {
            data: Arc::from(data),
            timestamp,
            received_at: Instant::now(),
            contiguous: true,
        }
    }

    /// Decodes each packet at its time and gives (time, frames, filled) of
    /// every block.
    fn decode_all(packets: &[(Vec<u8>, u64)]) -> Vec<(u64, usize, bool)> {
        let mut decoder = AudioDecoder::new().unwrap();
        packets
            .iter()
            .flat_map(|(data, timestamp)| decoder.decode(&packet(data, *timestamp)).unwrap())
            .map(|block| (block.timestamp, block.frames(), block.filled))
            .collect()
    }

    #[test]
    fn each_packet_gives_a_block_of_its_length_at_its_time() {
        let packets: Vec<_> = tone_packets(3)
            .into_iter()
            .enumerate()
            .map(|(index, data)| (data, 1000 + (index * FRAME) as u64))
            .collect();

        assert_eq!(
            decode_all(&packets),
            [
                (1000, FRAME, false),
                (1960, FRAME, false),
                (2920, FRAME, false)
            ]
        );
    }

    #[test]
    fn a_lost_packet_is_filled_before_the_next_one() {
        let tone = tone_packets(3);
        let packets = [(tone[0].clone(), 0), (tone[2].clone(), 2 * FRAME as u64)];

        assert_eq!(
            decode_all(&packets),
            [(0, FRAME, false), (960, FRAME, true), (1920, FRAME, false)]
        );
    }

    #[test]
    fn a_gap_of_several_packets_is_filled_in_full() {
        let tone = tone_packets(6);
        let packets = [(tone[0].clone(), 0), (tone[5].clone(), 5 * FRAME as u64)];

        assert_eq!(
            decode_all(&packets),
            [
                (0, FRAME, false),
                (960, 4 * FRAME, true),
                (4800, FRAME, false)
            ]
        );
    }

    #[test]
    fn a_gap_over_the_limit_is_not_filled() {
        let tone = tone_packets(2);
        let far = FRAME as u64 + MAX_FILLED_GAP + 1;
        let packets = [(tone[0].clone(), 0), (tone[1].clone(), far)];

        assert_eq!(
            decode_all(&packets),
            [(0, FRAME, false), (far, FRAME, false)]
        );
    }

    #[test]
    fn an_old_packet_is_dropped() {
        let tone = tone_packets(2);
        let packets = [
            (tone[0].clone(), FRAME as u64),
            (tone[1].clone(), 0),
            (tone[1].clone(), 2 * FRAME as u64),
        ];

        assert_eq!(
            decode_all(&packets),
            [(960, FRAME, false), (1920, FRAME, false)]
        );
    }

    #[test]
    fn a_packet_that_is_not_opus_is_an_error_and_the_next_one_decodes() {
        let tone = tone_packets(1);
        let mut decoder = AudioDecoder::new().unwrap();

        assert!(decoder.decode(&packet(&[], 0)).is_err());
        let blocks = decoder.decode(&packet(&tone[0], 0)).unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].frames(), FRAME);
    }
}
