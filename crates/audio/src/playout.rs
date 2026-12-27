use std::collections::VecDeque;

use crate::{
    CHANNELS, SAMPLE_RATE,
    reserve::{self, Reserve},
};

/// The most that may wait, in samples for each channel: 200 ms. More would
/// put the sound behind the picture.
const MAX_LEVEL: usize = SAMPLE_RATE as usize / 5;
/// The furthest the playback rate moves from the device's: 0.5 %, which
/// cannot be heard as a change of pitch.
const MAX_RATE_OFFSET: f64 = 0.005;
/// How strongly the rate follows the level's error: 10 ms too much plays
/// 0.5 % fast.
const RATE_GAIN: f64 = 0.5;
/// So much more than the reserve waiting, in samples for each channel, means
/// the sound is late, as after the output stopped for a moment (B21, T144):
/// 60 ms.
const LATE: usize = SAMPLE_RATE as usize * 60 / 1000;
/// Speeding up stops when no more than this waits beyond the reserve: 5 ms.
const CAUGHT_UP: usize = SAMPLE_RATE as usize / 200;
/// The rate of "Speed up audio": 5 % fast, so that 135 ms too much plays
/// away in about 3 seconds.
const CATCH_UP_RATE: f64 = 1.05;
/// The time over which the level is smoothed, so that the gaps between
/// packets do not move the rate: one second of samples.
const SMOOTHING: f64 = SAMPLE_RATE as f64;
/// The most the gain moves in one frame, so that a change of the volume or
/// the mute takes 10 ms and does not click (#215).
const GAIN_STEP: f32 = 1.0 / (SAMPLE_RATE as f32 / 100.0);

/// How the playout catches up when the sound is late (T144).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CatchUp {
    /// Drops the oldest samples at once, down to the level: a short skip.
    #[default]
    Drop,
    /// Plays fast until the level is back: a slight rise in pitch for a
    /// few seconds.
    SpeedUp,
}

/// What the playout buffer is doing, for the overlay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayoutStats {
    /// Samples for each channel that wait, smoothed.
    pub level: f64,
    /// Samples for each channel that are to wait (#276).
    pub reserve: usize,
    /// Samples of the console's clock played for each sample of the
    /// device's clock.
    pub rate: f64,
    /// Times that the buffer ran dry after playing started.
    pub underruns: u64,
    /// Samples for each channel dropped because too much waited.
    pub dropped: u64,
    /// Times that the sound was late and caught up.
    pub catch_ups: u64,
}

/// The samples waiting to be played, interleaved left and right.
///
/// It keeps its level at the reserve, 40 ms or more (#276), by playing slightly faster or slower than
/// the device's rate, which corrects the drift between the console's
/// clock and the device's. The samples between are found by linear
/// interpolation, so none is dropped or repeated. When the sound is late it catches up as [`CatchUp`] says.
#[derive(Debug)]
pub struct Playout {
    samples: VecDeque<f32>,
    /// How much waits before playing starts, and the level that playing
    /// keeps. The sound trails the picture by this much.
    reserve: Reserve,
    playing: bool,
    dropped: u64,
    underruns: u64,
    /// The level, smoothed, in samples for each channel.
    smoothed: f64,
    rate: f64,
    /// How far playing is between the first two waiting frames, from 0 to 1.
    position: f64,
    catch_up: CatchUp,
    /// Whether "Speed up audio" is playing fast.
    speeding: bool,
    catch_ups: u64,
    /// The gain each sample is played at, from 0 to 1 (#215).
    gain: f32,
    /// The gain that `gain` moves to, by [`GAIN_STEP`] a frame.
    target_gain: f32,
}

impl Default for Playout {
    fn default() -> Self {
        Self::new(CatchUp::default())
    }
}

impl PlayoutStats {
    /// The smoothed level in milliseconds.
    pub fn level_ms(&self) -> f64 {
        self.level * 1000.0 / f64::from(SAMPLE_RATE)
    }

    /// The reserve in milliseconds.
    pub fn reserve_ms(&self) -> f64 {
        self.reserve as f64 * 1000.0 / f64::from(SAMPLE_RATE)
    }

    /// The overlay's line: the smoothed level in milliseconds and the
    /// playback rate's distance from the device's.
    pub fn line(&self) -> String {
        format!(
            "{:<8}{:>6.1} ms {:+.2} %",
            "audio",
            self.level_ms(),
            (self.rate - 1.0) * 100.0
        )
    }
}

impl Playout {
    pub fn new(catch_up: CatchUp) -> Self {
        Self::with_reserve(catch_up, reserve::LEAST)
    }

    /// As [`Playout::new`], with a reserve that starts at `start` samples for
    /// each channel.
    pub(crate) fn with_reserve(catch_up: CatchUp, start: usize) -> Self {
        Self {
            samples: VecDeque::new(),
            reserve: Reserve::starting_at(start),
            playing: false,
            dropped: 0,
            underruns: 0,
            smoothed: 0.0,
            rate: 1.0,
            position: 0.0,
            catch_up,
            speeding: false,
            catch_ups: 0,
            gain: 1.0,
            target_gain: 1.0,
        }
    }

    /// Plays at `gain` from now on, held from 0 to 1, reached over 10 ms
    /// (#215).
    pub fn set_gain(&mut self, gain: f32) {
        self.target_gain = if gain.is_nan() {
            0.0
        } else {
            gain.clamp(0.0, 1.0)
        };
    }

    /// Catches up as `catch_up` says from now on, as the settings changed
    /// it during a session (#163). A speed-up in progress ends, and the
    /// rate follows the level again.
    pub fn set_catch_up(&mut self, catch_up: CatchUp) {
        self.catch_up = catch_up;
        if self.speeding {
            self.speeding = false;
            self.smoothed = self.level() as f64;
        }
    }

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
        let device_channels = device_channels.max(1);
        if !self.playing && self.level() >= self.reserve.target() {
            self.playing = true;
            self.smoothed = self.level() as f64;
            self.position = 0.0;
        }
        if self.playing {
            self.catch_up();
            if self.speeding {
                self.rate = CATCH_UP_RATE;
            } else {
                self.adjust_rate(output.len() / device_channels);
            }
        }
        for frame in output.chunks_mut(device_channels) {
            let pair = self.next_pair();
            self.gain += (self.target_gain - self.gain).clamp(-GAIN_STEP, GAIN_STEP);
            for (channel, sample) in frame.iter_mut().enumerate() {
                *sample = match channel {
                    0 | 1 => (pair[channel] * self.gain).clamp(-1.0, 1.0),
                    _ => 0.0,
                };
            }
        }
        if self.playing {
            self.reserve
                .called(self.level(), output.len() / device_channels);
        }
    }

    /// When [`LATE`] more than the reserve waits, drops the oldest down to
    /// the reserve, or starts playing fast until only [`CAUGHT_UP`] more
    /// waits.
    fn catch_up(&mut self) {
        let level = self.level();
        let reserve = self.reserve.target();
        match self.catch_up {
            CatchUp::Drop if level > reserve + LATE => {
                let excess = level - reserve;
                self.samples.drain(..excess * CHANNELS);
                self.dropped += excess as u64;
                self.position = 0.0;
                self.smoothed = reserve as f64;
                self.catch_ups += 1;
            }
            CatchUp::SpeedUp if !self.speeding && level > reserve + LATE => {
                self.speeding = true;
                self.catch_ups += 1;
            }
            CatchUp::SpeedUp if self.speeding && level <= reserve + CAUGHT_UP => {
                self.speeding = false;
                self.smoothed = level as f64;
            }
            _ => {}
        }
    }

    /// Moves the smoothed level towards the level, and the rate with the
    /// smoothed level's distance from the reserve.
    fn adjust_rate(&mut self, frames: usize) {
        let weight = (frames as f64 / SMOOTHING).min(1.0);
        self.smoothed += weight * (self.level() as f64 - self.smoothed);
        let error = (self.smoothed - self.reserve.target() as f64) / f64::from(SAMPLE_RATE);
        self.rate = 1.0 + (RATE_GAIN * error).clamp(-MAX_RATE_OFFSET, MAX_RATE_OFFSET);
    }

    /// The next left and right sample, between the first two waiting
    /// frames; silence when fewer than two wait.
    fn next_pair(&mut self) -> [f32; 2] {
        if !self.playing || self.level() < 2 {
            if self.playing {
                self.playing = false;
                self.underruns += 1;
                self.reserve.ran_dry();
            }
            return [0.0, 0.0];
        }
        let position = self.position as f32;
        let pair = [0, 1].map(|channel| {
            let first = self.samples[channel];
            let second = self.samples[CHANNELS + channel];
            first + (second - first) * position
        });
        self.position += self.rate;
        while self.position >= 1.0 && self.level() >= 1 {
            self.samples.drain(..CHANNELS);
            self.position -= 1.0;
        }
        pair
    }

    /// Whether the samples are playing: from when enough waits until the
    /// buffer runs dry.
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Samples for each channel that wait.
    pub fn level(&self) -> usize {
        self.samples.len() / CHANNELS
    }

    /// Samples for each channel dropped so far because too much waited.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    pub fn stats(&self) -> PlayoutStats {
        PlayoutStats {
            level: self.smoothed,
            reserve: self.reserve.target(),
            rate: self.rate,
            underruns: self.underruns,
            dropped: self.dropped,
            catch_ups: self.catch_ups,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reserve::{LEAST as START_LEVEL, PHONE_START};

    /// The levels at which the sound is late and has caught up, with the
    /// reserve of the start.
    const CATCH_UP_LEVEL: usize = START_LEVEL + LATE;
    const CAUGHT_UP_LEVEL: usize = START_LEVEL + CAUGHT_UP;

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
        // Speeding up drops nothing more, so the cap alone shows.
        let mut playout = Playout::new(CatchUp::SpeedUp);
        playout.push(&ramp(1, MAX_LEVEL));

        playout.push(&ramp(MAX_LEVEL + 1, 10));

        assert_eq!(playout.level(), MAX_LEVEL);
        assert_eq!(playout.dropped(), 10);
        let mut output = vec![0.0; 2];
        playout.fill(&mut output, 2);
        assert_eq!(output, ramp(11, 1));
    }

    #[test]
    fn late_sound_is_dropped_down_to_the_level_at_once() {
        let mut playout = Playout::new(CatchUp::Drop);
        let waiting = CATCH_UP_LEVEL + 500;
        playout.push(&ramp(1, waiting));
        let mut output = vec![0.0; 2];

        playout.fill(&mut output, 2);

        assert_eq!(output, ramp(waiting - START_LEVEL + 1, 1));
        assert_eq!(playout.level(), START_LEVEL - 1);
        let stats = playout.stats();
        assert_eq!(stats.catch_ups, 1);
        assert_eq!(stats.dropped, (waiting - START_LEVEL) as u64);
    }

    #[test]
    fn up_to_the_catch_up_level_nothing_is_caught_up() {
        for catch_up in [CatchUp::Drop, CatchUp::SpeedUp] {
            let mut playout = Playout::new(catch_up);
            playout.push(&ramp(1, CATCH_UP_LEVEL));
            let mut output = vec![0.0; 2];

            playout.fill(&mut output, 2);

            assert_eq!(output, ramp(1, 1), "{catch_up:?}");
            assert_eq!(playout.stats().catch_ups, 0, "{catch_up:?}");
            assert!(playout.stats().rate < 1.01, "{catch_up:?}");
        }
    }

    #[test]
    fn late_sound_plays_fast_until_it_is_back_near_the_level() {
        let mut playout = Playout::new(CatchUp::SpeedUp);
        playout.push(&ramp(1, CATCH_UP_LEVEL + 500));
        // 10 ms device buffers.
        let mut output = vec![0.0; 960];

        playout.fill(&mut output, 2);
        assert_eq!(playout.stats().rate, CATCH_UP_RATE);
        assert_eq!(playout.stats().catch_ups, 1);
        assert_eq!(playout.stats().dropped, 0);

        let mut fills = 1;
        while playout.level() > CAUGHT_UP_LEVEL {
            // The console keeps sending at the device's rate.
            playout.push(&ramp(1, 480));
            playout.fill(&mut output, 2);
            fills += 1;
            assert!(fills < 1000, "never caught up");
        }
        playout.fill(&mut output, 2);

        assert!(playout.stats().rate < 1.01, "{:?}", playout.stats());
        assert_eq!(playout.stats().catch_ups, 1);
        // After the first buffer about 4,800 samples wait for 2,160 wanted; at
        // 5 % fast each 10 ms buffer plays 24 more than arrive: about 110
        // buffers, 1.1 seconds.
        assert!((105..=115).contains(&fills), "{fills}");
    }

    #[test]
    fn a_change_to_drop_ends_a_speed_up_in_progress() {
        let mut playout = Playout::new(CatchUp::SpeedUp);
        playout.push(&ramp(1, CATCH_UP_LEVEL + 500));
        let mut output = vec![0.0; 960];
        playout.fill(&mut output, 2);
        assert_eq!(playout.stats().rate, CATCH_UP_RATE);

        playout.set_catch_up(CatchUp::Drop);
        // Late again, so Drop catches up at once instead.
        playout.push(&ramp(1, 1000));
        playout.fill(&mut output, 2);

        assert!(playout.stats().rate < 1.01, "{:?}", playout.stats());
        assert_eq!(playout.stats().catch_ups, 2);
        assert!(playout.level() < START_LEVEL, "{}", playout.level());
    }

    #[test]
    fn the_new_catch_up_acts_on_the_next_late_sound() {
        let mut playout = Playout::new(CatchUp::Drop);
        playout.set_catch_up(CatchUp::SpeedUp);
        playout.push(&ramp(1, CATCH_UP_LEVEL + 500));
        let mut output = vec![0.0; 960];

        playout.fill(&mut output, 2);

        assert_eq!(playout.stats().rate, CATCH_UP_RATE);
        assert_eq!(playout.stats().dropped, 0);
    }

    #[test]
    fn stereo_goes_to_the_first_two_channels_of_a_larger_device() {
        let mut playout = Playout::default();
        playout.push(&ramp(1, START_LEVEL));
        let mut output = vec![9.0; 6];

        playout.fill(&mut output, 3);

        assert_eq!(output, [0.001, -0.001, 0.0, 0.002, -0.002, 0.0]);
    }

    /// Plays for `seconds` while a source fills the buffer `speed` times as
    /// fast as the device plays, in packets of 20 ms. Gives the smoothed
    /// level, which the rate holds, for each 10 ms of the last second, and
    /// the final statistics.
    fn run_with_drift(speed: f64, seconds: usize) -> (Vec<f64>, PlayoutStats) {
        let mut playout = Playout::default();
        let packet = [0.1f32; 960 * CHANNELS];
        let mut owed = 960.0 * 2.0;
        let mut output = vec![0.0; 480 * 2];
        let mut last_second = Vec::new();
        let steps = seconds * 100;
        for step in 0..steps {
            while owed >= 960.0 {
                playout.push(&packet);
                owed -= 960.0;
            }
            playout.fill(&mut output, 2);
            owed += 480.0 * speed;
            if step >= steps - 100 {
                last_second.push(playout.stats().level);
            }
        }
        (last_second, playout.stats())
    }

    fn mean(levels: &[f64]) -> f64 {
        levels.iter().sum::<f64>() / levels.len() as f64
    }

    /// Plays `seconds` of sound to a system that takes 20 ms at once, from
    /// packets of 20 ms. While `uneven` says so of a second, its packets come
    /// up to 6 ms late, and one of them 35 ms late, with those behind it.
    /// Gives the times that the sound ran dry in each second.
    fn run_over_wifi(
        playout: &mut Playout,
        seconds: usize,
        uneven: impl Fn(usize) -> bool,
    ) -> Vec<u64> {
        let packet = [0.1f32; 960 * CHANNELS];
        let mut output = vec![0.0; 960 * 2];
        let mut dry = Vec::new();
        let mut before = playout.stats().underruns;
        let mut arrivals = VecDeque::new();
        let mut last = 0;
        for index in 0..seconds * 50 {
            let late = match (uneven(index / 50), index % 50) {
                (false, _) => 0,
                (true, 25) => 35,
                (true, step) => step * 7 % 6,
            };
            last = last.max(index * 20 + late);
            arrivals.push_back(last);
        }
        for call in 0..seconds * 50 {
            while arrivals.front().is_some_and(|at| *at <= call * 20 + 10) {
                arrivals.pop_front();
                playout.push(&packet);
            }
            playout.fill(&mut output, 2);
            if call % 50 == 49 {
                let now = playout.stats().underruns;
                dry.push(now - before);
                before = now;
            }
        }
        dry
    }

    #[test]
    fn uneven_packets_stop_running_it_dry_once_the_reserve_has_grown() {
        let mut playout = Playout::default();

        let dry = run_over_wifi(&mut playout, 120, |_| true);

        assert!(dry[..10].iter().sum::<u64>() > 0, "never dry: {dry:?}");
        assert!(dry[10..].iter().sum::<u64>() <= 1, "{dry:?}");
        assert!(playout.stats().reserve > START_LEVEL);
    }

    #[test]
    fn the_reserve_shrinks_again_once_the_packets_come_evenly() {
        let mut playout = Playout::default();
        run_over_wifi(&mut playout, 30, |_| true);
        assert!(playout.stats().reserve > START_LEVEL);

        let dry = run_over_wifi(&mut playout, 400, |_| false);

        assert_eq!(playout.stats().reserve, START_LEVEL);
        assert_eq!(dry[1..].iter().sum::<u64>(), 0, "{dry:?}");
    }

    #[test]
    fn a_larger_start_waits_for_as_much_and_shrinks_on_even_packets() {
        let mut playout = Playout::with_reserve(CatchUp::Drop, PHONE_START);
        playout.push(&ramp(1, PHONE_START - 1));
        let mut output = vec![9.0; 2];
        playout.fill(&mut output, 2);
        assert_eq!(output, [0.0; 2], "too little waits to start");
        playout.push(&ramp(PHONE_START, 1));
        playout.fill(&mut output, 2);
        assert_eq!(output, ramp(1, 1));

        run_over_wifi(&mut playout, 200, |_| false);

        assert_eq!(playout.stats().reserve, START_LEVEL);
        assert_eq!(playout.stats().underruns, 0);
    }

    #[test]
    fn even_packets_never_grow_the_reserve() {
        let mut playout = Playout::default();

        run_over_wifi(&mut playout, 120, |_| false);

        assert_eq!(playout.stats().reserve, START_LEVEL);
        assert_eq!(playout.stats().underruns, 0);
    }

    /// 10 ms, in samples for each channel.
    const TEN_MS: f64 = SAMPLE_RATE as f64 / 100.0;

    #[test]
    fn fed_and_played_at_one_rate_the_level_stays_at_the_start_level() {
        let (levels, stats) = run_with_drift(1.0, 60);

        assert!(
            (mean(&levels) - START_LEVEL as f64).abs() < TEN_MS,
            "{}",
            mean(&levels)
        );
        assert!((stats.rate - 1.0).abs() < 0.001, "{}", stats.rate);
        assert_eq!((stats.underruns, stats.dropped), (0, 0));
    }

    #[test]
    fn a_source_that_runs_fast_does_not_fill_the_buffer() {
        let (levels, stats) = run_with_drift(1.004, 60);

        assert!(
            (mean(&levels) - START_LEVEL as f64).abs() < TEN_MS,
            "{}",
            mean(&levels)
        );
        assert!(stats.rate > 1.0, "{}", stats.rate);
        assert_eq!(stats.dropped, 0);
    }

    #[test]
    fn a_source_that_runs_slow_does_not_run_the_buffer_dry() {
        let (levels, stats) = run_with_drift(0.996, 60);

        assert!(
            (mean(&levels) - START_LEVEL as f64).abs() < TEN_MS,
            "{}",
            mean(&levels)
        );
        assert!(stats.rate < 1.0, "{}", stats.rate);
        assert_eq!(stats.underruns, 0);
    }

    #[test]
    fn without_correction_the_same_drift_would_reach_the_limit() {
        // The two tests above do not pass by accident: 0.4 % of a minute is
        // more than the room between the start level and the limit, and
        // more than the start level that would run dry.
        let excess = 0.004 * 60.0 * SAMPLE_RATE as f64;

        assert!(excess > START_LEVEL as f64);

        assert!(excess > (MAX_LEVEL - START_LEVEL) as f64);
    }

    #[test]
    fn a_steady_signal_is_unchanged_by_a_changed_rate() {
        // Speeding up keeps the samples, and plays them at another rate.
        let mut playout = Playout::new(CatchUp::SpeedUp);
        playout.push(&[0.25, -0.5].repeat(MAX_LEVEL));
        let mut output = vec![0.0; 2000];

        playout.fill(&mut output, 2);

        assert!(playout.stats().rate > 1.0);
        assert!(output.chunks(2).all(|frame| frame == [0.25, -0.5]));
    }

    #[test]
    fn the_overlay_line_gives_the_level_and_the_rate() {
        let stats = PlayoutStats {
            level: 1968.0,
            reserve: START_LEVEL,
            rate: 1.0012,
            underruns: 0,
            dropped: 0,
            catch_ups: 0,
        };

        assert_eq!(stats.line(), "audio     41.0 ms +0.12 %");
    }

    #[test]
    fn samples_past_full_scale_are_limited() {
        let mut playout = Playout::default();
        playout.push(&[1.5, -1.5].repeat(START_LEVEL));
        let mut output = vec![0.0; 2];

        playout.fill(&mut output, 2);

        assert_eq!(output, [1.0, -1.0]);
    }

    /// A playout that plays a steady 0.5 on both channels.
    fn steady() -> Playout {
        let mut playout = Playout::default();
        playout.push(&[0.5; 2].repeat(START_LEVEL * 4));
        playout
    }

    /// The left samples of the next `frames` frames.
    fn left(playout: &mut Playout, frames: usize) -> Vec<f32> {
        let mut output = vec![0.0; frames * 2];
        playout.fill(&mut output, 2);
        output.iter().step_by(2).copied().collect()
    }

    #[test]
    fn a_steady_signal_plays_at_the_gain_once_the_ramp_has_ended() {
        let mut playout = steady();
        playout.set_gain(0.25);

        let played = left(&mut playout, 600);

        assert!((played[599] - 0.125).abs() < 1e-6, "{}", played[599]);
    }

    #[test]
    fn a_change_of_gain_takes_480_frames_in_small_steps() {
        let mut playout = steady();
        playout.set_gain(0.0);

        let played = left(&mut playout, 600);

        let steps: Vec<f32> = played.windows(2).map(|pair| pair[0] - pair[1]).collect();
        assert!(steps.iter().all(|step| *step <= 0.5 * GAIN_STEP + 1e-6));
        assert!(played[478] > 0.0, "still moving before 480 frames");
        assert_eq!(played[479], 0.0, "silent from the 480th frame");
    }

    #[test]
    fn a_gain_of_zero_plays_silence() {
        let mut playout = steady();
        playout.set_gain(0.0);
        left(&mut playout, 480);

        assert!(left(&mut playout, 100).iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn a_gain_outside_zero_to_one_is_held_within_it() {
        let mut playout = steady();
        playout.set_gain(3.0);
        assert_eq!(left(&mut playout, 10)[9], 0.5);

        playout.set_gain(-1.0);
        left(&mut playout, 480);
        assert_eq!(left(&mut playout, 1)[0], 0.0);
    }
}
