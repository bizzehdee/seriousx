use std::sync::{Arc, Mutex, PoisonError};

use cpal::{
    FromSample, SampleFormat, SizedSample, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use crate::{AudioBlock, CatchUp, Playout, PlayoutStats, SAMPLE_RATE};

/// The output device could not be opened.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the audio output could not be opened: {0}")]
pub struct AudioOutputError(String);

/// One kind of stream that a device offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) channels: u16,
    pub(crate) min_rate: u32,
    pub(crate) max_rate: u32,
    pub(crate) format: SampleFormat,
}

/// The sample formats that the output writes, best first.
const FORMATS: [SampleFormat; 3] = [SampleFormat::F32, SampleFormat::I16, SampleFormat::U16];

/// The best offer at 48 kHz with two channels or more: the best format, and
/// for it the fewest channels.
pub(crate) fn choose(offers: &[Offer]) -> Result<Offer, AudioOutputError> {
    let usable = |offer: &&Offer| {
        offer.channels >= 2 && (offer.min_rate..=offer.max_rate).contains(&SAMPLE_RATE)
    };
    FORMATS
        .iter()
        .find_map(|format| {
            offers
                .iter()
                .filter(usable)
                .filter(|offer| offer.format == *format)
                .min_by_key(|offer| offer.channels)
        })
        .copied()
        .ok_or_else(|| {
            AudioOutputError(
                "the device takes no stereo stream at 48 kHz in a format the client writes"
                    .to_owned(),
            )
        })
}

/// Plays samples on the system's default output device.
pub struct AudioOutput {
    playout: Arc<Mutex<Playout>>,
    // Playing stops when the stream is dropped.
    _stream: cpal::Stream,
}

impl AudioOutput {
    /// `catch_up` is how the playout catches up when the sound is late.
    pub fn open_default(catch_up: CatchUp) -> Result<Self, AudioOutputError> {
        let failed = |error: &dyn std::fmt::Display| AudioOutputError(error.to_string());
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| AudioOutputError("the system has no output device".to_owned()))?;
        let offers: Vec<Offer> = device
            .supported_output_configs()
            .map_err(|error| failed(&error))?
            .map(|range| Offer {
                channels: range.channels(),
                min_rate: range.min_sample_rate(),
                max_rate: range.max_sample_rate(),
                format: range.sample_format(),
            })
            .collect();
        let offer = choose(&offers)?;
        let config = StreamConfig {
            channels: offer.channels,
            sample_rate: SAMPLE_RATE,
            buffer_size: cpal::BufferSize::Default,
        };
        let playout = Arc::new(Mutex::new(Playout::new(catch_up)));
        let stream = match offer.format {
            SampleFormat::F32 => build::<f32>(&device, &config, &playout),
            SampleFormat::I16 => build::<i16>(&device, &config, &playout),
            _ => build::<u16>(&device, &config, &playout),
        }
        .map_err(|error| failed(&error))?;
        stream.play().map_err(|error| failed(&error))?;
        tracing::info!(
            format = ?offer.format,
            channels = offer.channels,
            rate = SAMPLE_RATE,
            "audio output open"
        );
        Ok(Self {
            playout,
            _stream: stream,
        })
    }

    /// Queues a decoded block to be played.
    pub fn push(&self, block: &AudioBlock) {
        self.playout
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(&block.samples);
    }

    /// What the playout buffer is doing.
    pub fn stats(&self) -> PlayoutStats {
        self.playout
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .stats()
    }

    /// Samples for each channel that wait to be played.
    pub fn level(&self) -> usize {
        self.playout
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .level()
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    playout: &Arc<Mutex<Playout>>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels);
    let playout = Arc::clone(playout);
    let mut scratch = Vec::new();
    device.build_output_stream::<T, _, _>(
        *config,
        move |output: &mut [T], _| {
            scratch.resize(output.len(), 0.0);
            playout
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .fill(&mut scratch, channels);
            for (sample, value) in output.iter_mut().zip(&scratch) {
                *sample = T::from_sample(*value);
            }
        },
        |error| tracing::warn!(%error, "audio output error"),
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(channels: u16, rates: (u32, u32), format: SampleFormat) -> Offer {
        Offer {
            channels,
            min_rate: rates.0,
            max_rate: rates.1,
            format,
        }
    }

    #[test]
    #[ignore = "needs an audio output device; run with --ignored"]
    fn the_default_device_opens_and_takes_samples() {
        let output =
            AudioOutput::open_default(CatchUp::default()).expect("the default device opens");
        let silence = AudioBlock {
            samples: vec![0.0; 4800 * crate::CHANNELS],
            timestamp: 0,
            received_at: std::time::Instant::now(),
            filled: false,
        };

        output.push(&silence);

        assert!(output.level() <= 4800);
    }

    #[test]
    fn f32_is_taken_before_i16_and_the_fewest_channels_win() {
        let offers = [
            offer(2, (8_000, 96_000), SampleFormat::I16),
            offer(6, (48_000, 48_000), SampleFormat::F32),
            offer(2, (44_100, 48_000), SampleFormat::F32),
        ];

        assert_eq!(choose(&offers), Ok(offers[2]));
    }

    #[test]
    fn i16_is_taken_when_no_f32_offer_fits() {
        let offers = [
            offer(2, (44_100, 44_100), SampleFormat::F32),
            offer(2, (48_000, 48_000), SampleFormat::I16),
        ];

        assert_eq!(choose(&offers), Ok(offers[1]));
    }

    #[test]
    fn a_device_without_stereo_at_48_khz_is_refused_with_the_reason() {
        let offers = [
            offer(2, (44_100, 44_100), SampleFormat::F32),
            offer(1, (48_000, 48_000), SampleFormat::F32),
            offer(2, (48_000, 48_000), SampleFormat::I32),
        ];

        assert_eq!(
            choose(&offers).unwrap_err().to_string(),
            "the audio output could not be opened: the device takes no stereo stream at 48 kHz in a format the client writes"
        );
    }
}
