use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use cpal::{
    FromSample, SampleFormat, SizedSample, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use crate::{
    AudioBlock, CatchUp, Playout, PlayoutStats, SAMPLE_RATE,
    dry_watch::DryWatch,
    reserve,
    sound_measure::{Callback, SoundFigures, SoundMeasure},
};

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

/// The device's period that the output asks for on Linux, in frames:
/// 5.3 ms at 48 kHz. cpal's ALSA backend makes the buffer two periods. With
/// the system's default, PipeWire chose 512-frame periods and a predicted
/// latency of 32 ms (T156). Elsewhere the system's default stays until it
/// is measured there.
#[cfg(target_os = "linux")]
const DEVICE_PERIOD: Option<u32> = Some(256);
#[cfg(not(target_os = "linux"))]
const DEVICE_PERIOD: Option<u32> = None;

/// The sound that waits at the start, in samples for each channel.
const START_RESERVE: usize = if cfg!(target_os = "android") {
    reserve::PHONE_START
} else {
    reserve::LEAST
};

/// The buffer sizes to try, in order: the period above, where there is
/// one, then the system's default.
fn buffer_sizes() -> Vec<cpal::BufferSize> {
    DEVICE_PERIOD
        .map(cpal::BufferSize::Fixed)
        .into_iter()
        .chain([cpal::BufferSize::Default])
        .collect()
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

/// What the output's callback and the pushes share under one lock: the
/// playout, and its figures while measuring (T156).
struct Shared {
    playout: Playout,
    measure: Option<SoundMeasure>,
    dry: DryWatch,
}

/// Plays samples on the system's default output device.
pub struct AudioOutput {
    shared: Arc<Mutex<Shared>>,
    // Playing stops when the stream is dropped.
    _stream: cpal::Stream,
}

impl AudioOutput {
    /// `catch_up` is how the playout catches up when the sound is late.
    /// With `measure`, the sound path's figures are kept from the start
    /// (T156).
    pub fn open_default(catch_up: CatchUp, measure: bool) -> Result<Self, AudioOutputError> {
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
        let shared = Arc::new(Mutex::new(Shared {
            playout: Playout::with_reserve(catch_up, START_RESERVE),
            measure: measure.then(SoundMeasure::new),
            dry: DryWatch::new(),
        }));
        let mut refused = None;
        for buffer_size in buffer_sizes() {
            let config = StreamConfig {
                channels: offer.channels,
                sample_rate: SAMPLE_RATE,
                buffer_size,
            };
            match start(&device, offer.format, &config, &shared) {
                Ok(stream) => {
                    tracing::info!(
                        format = ?offer.format,
                        channels = offer.channels,
                        rate = SAMPLE_RATE,
                        ?buffer_size,
                        "audio output open"
                    );
                    return Ok(Self {
                        shared,
                        _stream: stream,
                    });
                }
                Err(error) => {
                    tracing::info!(%error, ?buffer_size, "the output did not start with this buffer size");
                    refused = Some(error);
                }
            }
        }
        Err(failed(&refused.map_or_else(
            || "no buffer size was tried".to_owned(),
            |error| error.to_string(),
        )))
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queues a decoded block to be played.
    pub fn push(&self, block: &AudioBlock) {
        let asked = Instant::now();
        let mut shared = self.lock();
        let wait = asked.elapsed();
        shared.playout.push(&block.samples);
        if let Some(measure) = &mut shared.measure {
            measure.push(wait);
        }
        // A block that stands in for lost sound goes before its packet's.
        let dry = if block.filled {
            None
        } else {
            shared.dry.packet(block.received_at, Instant::now())
        };
        drop(shared);
        if let Some(dry) = dry {
            let ms = |time: Duration| time.as_secs_f64() * 1000.0;
            tracing::debug!(
                packet_gap_ms = format_args!("{:.1}", ms(dry.packet_gap)),
                handover_ms = format_args!("{:.1}", ms(dry.handover)),
                block_ms = format_args!("{:.1}", ms(dry.block)),
                asked_ms = format_args!("{:.1}", ms(dry.asked)),
                "the sound ran dry"
            );
        }
    }

    /// Catches up as `catch_up` says from now on (#163).
    pub fn set_catch_up(&self, catch_up: CatchUp) {
        self.lock().playout.set_catch_up(catch_up);
    }

    /// Plays at `gain`, from 0 to 1, from now on (#215).
    pub fn set_gain(&self, gain: f32) {
        self.lock().playout.set_gain(gain);
    }

    /// What the playout buffer is doing.
    pub fn stats(&self) -> PlayoutStats {
        self.lock().playout.stats()
    }

    /// Samples for each channel that wait to be played.
    pub fn level(&self) -> usize {
        self.lock().playout.level()
    }

    /// The sound path's figures so far; none unless opened to measure.
    pub fn measures(&self) -> Option<SoundFigures> {
        self.lock().measure.as_ref().map(SoundMeasure::figures)
    }
}

/// Builds and starts the stream of `format` with `config`.
fn start(
    device: &cpal::Device,
    format: SampleFormat,
    config: &StreamConfig,
    shared: &Arc<Mutex<Shared>>,
) -> Result<cpal::Stream, Box<dyn std::error::Error>> {
    let stream = match format {
        SampleFormat::F32 => build::<f32>(device, config, shared),
        SampleFormat::I16 => build::<i16>(device, config, shared),
        _ => build::<u16>(device, config, shared),
    }?;
    stream.play()?;
    Ok(stream)
}

fn build<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    shared: &Arc<Mutex<Shared>>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels);
    let shared = Arc::clone(shared);
    let mut scratch = Vec::new();
    // The work of the call before, noted at the next, so that a call takes
    // the lock once.
    let mut previous_work: Option<Duration> = None;
    device.build_output_stream::<T, _, _>(
        *config,
        move |output: &mut [T], info: &cpal::OutputCallbackInfo| {
            let called = Instant::now();
            scratch.resize(output.len(), 0.0);
            let (locked, measuring) = {
                let mut shared = shared.lock().unwrap_or_else(PoisonError::into_inner);
                let locked = Instant::now();
                let level = shared.playout.is_playing().then(|| shared.playout.level());
                let ran_dry = shared.playout.stats().underruns;
                shared.playout.fill(&mut scratch, channels);
                let ran_dry = shared.playout.stats().underruns > ran_dry;
                let frames = output.len() / channels.max(1);
                shared.dry.called(called, frames, ran_dry);
                let measuring = match &mut shared.measure {
                    Some(measure) => {
                        let timestamp = info.timestamp();
                        measure.callback(&Callback {
                            wait: locked.saturating_duration_since(called),
                            previous_work,
                            frames: output.len() / channels.max(1),
                            latency: timestamp
                                .playback
                                .checked_duration_since(timestamp.callback),
                            level,
                        });
                        true
                    }
                    None => false,
                };
                (locked, measuring)
            };
            for (sample, value) in output.iter_mut().zip(&scratch) {
                *sample = T::from_sample(*value);
            }
            previous_work = measuring.then(|| locked.elapsed());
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
            AudioOutput::open_default(CatchUp::default(), true).expect("the default device opens");
        let silence = AudioBlock {
            samples: vec![0.0; 4800 * crate::CHANNELS],
            timestamp: 0,
            received_at: std::time::Instant::now(),
            filled: false,
        };

        output.push(&silence);

        assert!(output.level() <= 4800);
        std::thread::sleep(std::time::Duration::from_millis(300));
        let figures = output.measures().expect("opened to measure");
        assert!(figures.push_wait.is_some());
        let buffer = figures.device_buffer.expect("the callback was called");
        println!(
            "device buffer {:?}, latency {:?}",
            buffer.max,
            figures.latency.map(|latency| latency.median)
        );
    }

    #[test]
    fn the_system_default_buffer_size_is_tried_last() {
        let sizes = buffer_sizes();

        assert_eq!(sizes.last(), Some(&cpal::BufferSize::Default));
        #[cfg(target_os = "linux")]
        assert_eq!(
            sizes,
            [cpal::BufferSize::Fixed(256), cpal::BufferSize::Default]
        );
        #[cfg(not(target_os = "linux"))]
        assert_eq!(sizes, [cpal::BufferSize::Default]);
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
