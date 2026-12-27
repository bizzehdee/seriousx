//! How much sound the playout keeps waiting (#276). Packets that come
//! unevenly, and a system that takes large blocks, use up a small reserve,
//! while a large one puts the sound further behind the picture. So it grows
//! when it was nearly or fully used up, and shrinks while much is left over.

use crate::SAMPLE_RATE;

/// Samples for each channel in one millisecond.
const MS: usize = SAMPLE_RATE as usize / 1000;

/// The least reserve, and the one at the start on computers: 40 ms.
pub(crate) const LEAST: usize = 40 * MS;
/// The reserve at the start on phones, whose Wi-Fi and blocks of up to 20 ms
/// used up the least in the first seconds of a session (#277): 60 ms.
pub(crate) const PHONE_START: usize = 60 * MS;
/// The most: 100 ms, as later sound is noticed beside the picture.
const MOST: usize = 100 * MS;
/// What it grows by when the sound ran dry.
const AFTER_DRY: usize = 20 * MS;
/// With less than this left after a call, the next delay can be heard.
const NEARLY_DRY: usize = 5 * MS;
/// What it grows by then, at most once in [`SETTLING`], as the level follows
/// the reserve slowly.
const AFTER_NEARLY_DRY: usize = 10 * MS;
const SETTLING: usize = 3 * SAMPLE_RATE as usize;
/// Over this time the least left after a call is watched.
const WATCHED: usize = 20 * SAMPLE_RATE as usize;
/// More than this left all that time is not needed.
const SPARE: usize = 15 * MS;
/// What it shrinks by then.
const SHRINK: usize = 5 * MS;

#[derive(Debug)]
pub(crate) struct Reserve {
    target: usize,
    /// The least left after a call since the reserve last changed or was
    /// judged.
    least_left: usize,
    /// The samples for each channel played since then.
    played: usize,
}

impl Reserve {
    /// A reserve that starts at `start` samples for each channel.
    pub(crate) fn starting_at(start: usize) -> Self {
        Self {
            target: start.clamp(LEAST, MOST),
            least_left: usize::MAX,
            played: 0,
        }
    }

    /// The samples for each channel that are to wait.
    pub(crate) fn target(&self) -> usize {
        self.target
    }

    /// Notes that the sound ran dry.
    pub(crate) fn ran_dry(&mut self) {
        self.change_to(self.target + AFTER_DRY);
    }

    /// Notes that `left` samples for each channel wait after a call that
    /// played `played`.
    pub(crate) fn called(&mut self, left: usize, played: usize) {
        self.least_left = self.least_left.min(left);
        self.played += played;
        if left < NEARLY_DRY && self.played >= SETTLING {
            self.change_to(self.target + AFTER_NEARLY_DRY);
        } else if self.played >= WATCHED {
            let spare = self.least_left > SPARE;
            self.change_to(self.target - if spare { SHRINK } else { 0 });
        }
    }

    fn change_to(&mut self, target: usize) {
        self.target = target.clamp(LEAST, MOST);
        self.least_left = usize::MAX;
        self.played = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: usize = 10 * MS;

    /// Notes `seconds` of calls that each leave `left`.
    fn play(reserve: &mut Reserve, left: usize, seconds: usize) {
        for _ in 0..seconds * 100 {
            reserve.called(left, BLOCK);
        }
    }

    #[test]
    fn it_grows_each_time_that_the_sound_runs_dry_up_to_the_most() {
        let mut reserve = Reserve::starting_at(LEAST);
        reserve.ran_dry();
        assert_eq!(reserve.target(), 60 * MS);

        for _ in 0..10 {
            reserve.ran_dry();
        }

        assert_eq!(reserve.target(), MOST);
    }

    #[test]
    fn it_grows_before_the_sound_runs_dry_but_not_at_every_call() {
        let mut reserve = Reserve::starting_at(LEAST);
        play(&mut reserve, 20 * MS, 3);

        play(&mut reserve, 2 * MS, 1);

        assert_eq!(reserve.target(), 50 * MS);
    }

    #[test]
    fn it_shrinks_slowly_to_the_least_while_much_is_left() {
        let mut reserve = Reserve::starting_at(LEAST);
        reserve.ran_dry();

        play(&mut reserve, 30 * MS, 20);
        assert_eq!(reserve.target(), 55 * MS);
        play(&mut reserve, 30 * MS, 200);

        assert_eq!(reserve.target(), LEAST);
    }

    #[test]
    fn one_call_that_used_most_of_it_keeps_it() {
        let mut reserve = Reserve::starting_at(LEAST);
        reserve.ran_dry();

        play(&mut reserve, 30 * MS, 10);
        reserve.called(10 * MS, BLOCK);
        play(&mut reserve, 30 * MS, 10);

        assert_eq!(reserve.target(), 60 * MS);
    }
}
