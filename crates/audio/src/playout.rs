use std::collections::VecDeque;

use crate::{CHANNELS, SAMPLE_RATE};

/// How much waits before playing starts, in samples for each channel: 40 ms.
const START_LEVEL: usize = SAMPLE_RATE as usize / 25;
/// The most that may wait, in samples for each channel: 200 ms. More would
/// put the sound behind the picture.
const MAX_LEVEL: usize = SAMPLE_RATE as usize / 5;

/// The samples waiting to be played, interleaved left and right.
#[derive(Debug, Default)]
pub struct Playout {
    samples: VecDeque<f32>,
    playing: bool,
    /// Samples for each channel dropped because too much waited.
    dropped: u64,
}

impl Playout {
    /// Adds decoded samples, and drops the oldest beyond the limit.
    pub fn push(&mut self, samples: &[f32]) {
        self.samples.extend(samples);
        let excess = self.samples.len().saturating_sub(MAX_LEVEL * CHANNELS);
        if excess > 0 {
            self.samples.drain(..excess);
            self.dropped += (excess / CHANNELS) as u64;
        }
    }

    /// Fills `output`, interleaved with `device_channels` channels: left and
    /// right on the first two, silence on any others, and silence while too
    /// little waits.
    pub fn fill(&mut self, output: &mut [f32], device_channels: usize) {
        if !self.playing && self.samples.len() >= START_LEVEL * CHANNELS {
            self.playing = true;
        }
        for frame in output.chunks_mut(device_channels.max(1)) {
            let pair = if self.playing && self.samples.len() >= CHANNELS {
                [self.samples.pop_front(), self.samples.pop_front()]
            } else {
                self.playing = false;
                [None, None]
            };
            for (channel, sample) in frame.iter_mut().enumerate() {
                *sample = match channel {
                    0 | 1 => pair[channel].unwrap_or(0.0).clamp(-1.0, 1.0),
                    _ => 0.0,
                };
            }
        }
    }

    /// Samples for each channel that wait.
    pub fn level(&self) -> usize {
        self.samples.len() / CHANNELS
    }

    /// Samples for each channel dropped so far because too much waited.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `frames` stereo frames whose left sample counts up from `first` in
    /// steps of 1/1000 and whose right sample is its negative.
    fn ramp(first: usize, frames: usize) -> Vec<f32> {
        (first..first + frames)
            .flat_map(|index| {
                let value = index as f32 / 1000.0 % 1.0;
                [value, -value]
            })
            .collect()
    }

    #[test]
    fn silence_plays_until_enough_waits() {
        let mut playout = Playout::default();
        playout.push(&ramp(1, START_LEVEL - 1));
        let mut output = vec![9.0; 8];

        playout.fill(&mut output, 2);

        assert_eq!(output, [0.0; 8]);
        assert_eq!(playout.level(), START_LEVEL - 1);
    }

    #[test]
    fn the_samples_play_in_order_once_enough_waits() {
        let mut playout = Playout::default();
        playout.push(&ramp(1, START_LEVEL));
        let mut output = vec![0.0; 6];

        playout.fill(&mut output, 2);

        assert_eq!(output, ramp(1, 3));
        assert_eq!(playout.level(), START_LEVEL - 3);
    }

    #[test]
    fn running_dry_plays_silence_and_waits_again() {
        let mut playout = Playout::default();
        playout.push(&ramp(1, START_LEVEL));
        let mut output = vec![0.0; (START_LEVEL + 2) * 2];
        playout.fill(&mut output, 2);
        assert_eq!(&output[output.len() - 4..], [0.0; 4]);

        playout.push(&ramp(1, 4));
        let mut next = vec![9.0; 4];
        playout.fill(&mut next, 2);

        assert_eq!(next, [0.0; 4], "too little waits to start again");
    }

    #[test]
    fn the_oldest_samples_are_dropped_beyond_the_limit() {
        let mut playout = Playout::default();
        playout.push(&ramp(1, MAX_LEVEL));

        playout.push(&ramp(MAX_LEVEL + 1, 10));

        assert_eq!(playout.level(), MAX_LEVEL);
        assert_eq!(playout.dropped(), 10);
        let mut output = vec![0.0; 2];
        playout.fill(&mut output, 2);
        assert_eq!(output, ramp(11, 1));
    }

    #[test]
    fn stereo_goes_to_the_first_two_channels_of_a_larger_device() {
        let mut playout = Playout::default();
        playout.push(&ramp(1, START_LEVEL));
        let mut output = vec![9.0; 6];

        playout.fill(&mut output, 3);

        assert_eq!(output, [0.001, -0.001, 0.0, 0.002, -0.002, 0.0]);
    }

    #[test]
    fn samples_past_full_scale_are_limited() {
        let mut playout = Playout::default();
        playout.push(&[1.5, -1.5].repeat(START_LEVEL));
        let mut output = vec![0.0; 2];

        playout.fill(&mut output, 2);

        assert_eq!(output, [1.0, -1.0]);
    }
}
