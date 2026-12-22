//! The poor connection warning (#216): whether the connection to the
//! console has been poor long enough to say so, and why.
//!
//! The connection is judged at each one-second period of the delay meter,
//! from the period's frame rate and the transport's latest figures.

use std::time::{Duration, Instant};

use seriousx_core::ConnectionFigures;

/// How long the connection must be poor at every judgement before the
/// warning shows.
const POOR_FOR: Duration = Duration::from_secs(3);

/// How long the connection must be good at every judgement before the
/// warning goes.
const GOOD_FOR: Duration = Duration::from_secs(5);

/// The packet loss, as a fraction, from which the connection is poor.
const LOSS_LIMIT: f32 = 0.05;

/// The round trip from which the connection is poor.
const ROUND_TRIP_LIMIT: Duration = Duration::from_millis(150);

/// The share of the stream's rate under which the frame rate is poor.
const RATE_SHARE: f64 = 0.75;

/// How many periods in a row must hold a frame rate before it counts as the
/// stream's rate: frames held up by a stall arrive in a burst (#226).
const RATE_HELD_FOR: usize = 3;

/// Why the connection is poor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Reason {
    /// The fraction of the video's packets lost.
    Loss(f32),
    RoundTrip(Duration),
    LowRate,
}

impl Reason {
    /// The warning's text.
    pub(crate) fn text(self) -> String {
        match self {
            Self::Loss(loss) => format!("Poor connection: {:.0} % packet loss", loss * 100.0),
            Self::RoundTrip(round_trip) => {
                format!("Poor connection: {} ms round trip", round_trip.as_millis())
            }
            Self::LowRate => "Poor connection: low frame rate".to_owned(),
        }
    }
}

/// Why the connection is poor with `figures` and a period's
/// `frames_per_second`, when the stream runs at `stream_rate`: the first
/// reason of loss, round trip and frame rate that holds; none when it is
/// good. A figure the transport does not know never makes it poor.
pub(crate) fn judge(
    figures: ConnectionFigures,
    frames_per_second: f64,
    stream_rate: f64,
) -> Option<Reason> {
    if let Some(loss) = figures.loss.filter(|loss| *loss >= LOSS_LIMIT) {
        return Some(Reason::Loss(loss));
    }
    if let Some(round_trip) = figures
        .round_trip
        .filter(|round_trip| *round_trip >= ROUND_TRIP_LIMIT)
    {
        return Some(Reason::RoundTrip(round_trip));
    }
    (frames_per_second < stream_rate * RATE_SHARE).then_some(Reason::LowRate)
}

/// The judgements of one session.
#[derive(Debug, Default)]
pub(crate) struct ConnectionWatch {
    /// The transport's latest figures.
    figures: ConnectionFigures,
    /// The highest frame rate that the stream has held for
    /// [`RATE_HELD_FOR`] periods; 0 before that. The client is not told the
    /// stream's rate.
    stream_rate: f64,
    /// The frame rates of the latest periods, the oldest first; 0 for one
    /// not yet run.
    latest_rates: [f64; RATE_HELD_FOR],
    /// The first of an unbroken run of poor judgements.
    poor_since: Option<Instant>,
    /// The first of an unbroken run of good judgements while the warning
    /// shows.
    good_since: Option<Instant>,
    /// Why the connection is poor, while the warning shows.
    shown: Option<Reason>,
}

impl ConnectionWatch {
    /// Takes the transport's latest figures.
    pub(crate) fn figures(&mut self, figures: ConnectionFigures) {
        self.figures = figures;
    }

    /// The transport's latest figures.
    pub(crate) fn latest(&self) -> ConnectionFigures {
        self.figures
    }

    /// Judges the connection at the end of a period, at `now`, with the
    /// period's `frames_per_second`.
    pub(crate) fn period(&mut self, frames_per_second: f64, now: Instant) {
        self.latest_rates.rotate_left(1);
        self.latest_rates[RATE_HELD_FOR - 1] = frames_per_second;
        let held = self.latest_rates.into_iter().fold(f64::INFINITY, f64::min);
        self.stream_rate = self.stream_rate.max(held);
        match judge(self.figures, frames_per_second, self.stream_rate) {
            Some(reason) => {
                self.good_since = None;
                let since = *self.poor_since.get_or_insert(now);
                if self.shown.is_some() {
                    self.shown = Some(reason);
                } else if now.saturating_duration_since(since) >= POOR_FOR {
                    tracing::warn!(
                        ?reason,
                        frames_per_second,
                        stream_rate = self.stream_rate,
                        "the poor connection warning shows"
                    );
                    self.shown = Some(reason);
                }
            }
            None => {
                self.poor_since = None;
                if self.shown.is_some() {
                    let since = *self.good_since.get_or_insert(now);
                    if now.saturating_duration_since(since) >= GOOD_FOR {
                        tracing::info!("the poor connection warning went");
                        self.shown = None;
                        self.good_since = None;
                    }
                }
            }
        }
    }

    /// The warning's text, while it shows.
    pub(crate) fn warning(&self) -> Option<String> {
        self.shown.map(Reason::text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: ConnectionFigures = ConnectionFigures {
        loss: Some(0.0),
        round_trip: None,
    };

    fn lossy() -> ConnectionFigures {
        ConnectionFigures {
            loss: Some(0.08),
            round_trip: None,
        }
    }

    /// A watch that has seen the stream run at 60 frames a second, and
    /// the time of that period.
    fn running() -> (ConnectionWatch, Instant) {
        let mut watch = ConnectionWatch::default();
        let start = Instant::now();
        watch.figures(GOOD);
        watch.period(60.0, start);
        (watch, start)
    }

    fn at(start: Instant, seconds: u64) -> Instant {
        start + Duration::from_secs(seconds)
    }

    #[test]
    fn poor_for_three_seconds_shows_and_less_does_not() {
        let (mut watch, start) = running();
        watch.figures(lossy());

        for second in 1..=3 {
            watch.period(60.0, at(start, second));
            assert_eq!(watch.warning(), None, "at {second} s");
        }
        watch.period(60.0, at(start, 4));

        assert_eq!(
            watch.warning().as_deref(),
            Some("Poor connection: 8 % packet loss")
        );
    }

    #[test]
    fn one_good_judgement_starts_the_three_seconds_again() {
        let (mut watch, start) = running();
        watch.figures(lossy());
        watch.period(60.0, at(start, 1));
        watch.period(60.0, at(start, 2));
        watch.figures(GOOD);
        watch.period(60.0, at(start, 3));
        watch.figures(lossy());
        watch.period(60.0, at(start, 4));
        watch.period(60.0, at(start, 5));
        watch.period(60.0, at(start, 6));
        assert_eq!(watch.warning(), None);

        watch.period(60.0, at(start, 7));

        assert!(watch.warning().is_some());
    }

    #[test]
    fn good_for_five_seconds_clears_and_less_does_not() {
        let (mut watch, start) = running();
        watch.figures(lossy());
        watch.period(60.0, at(start, 1));
        watch.period(60.0, at(start, 4));
        assert!(watch.warning().is_some());
        watch.figures(GOOD);

        for second in 5..=9 {
            watch.period(60.0, at(start, second));
            assert!(watch.warning().is_some(), "at {second} s");
        }
        watch.period(60.0, at(start, 10));

        assert_eq!(watch.warning(), None);
    }

    #[test]
    fn the_warning_follows_the_latest_reason_while_it_shows() {
        let (mut watch, start) = running();
        watch.figures(lossy());
        watch.period(60.0, at(start, 1));
        watch.period(60.0, at(start, 4));
        watch.figures(GOOD);

        watch.period(20.0, at(start, 5));

        assert_eq!(
            watch.warning().as_deref(),
            Some("Poor connection: low frame rate")
        );
    }

    #[test]
    fn each_limit_is_poor_at_it_and_good_just_under_it() {
        let loss = |loss| ConnectionFigures {
            loss: Some(loss),
            round_trip: None,
        };
        let round_trip = |milliseconds| ConnectionFigures {
            loss: None,
            round_trip: Some(Duration::from_millis(milliseconds)),
        };

        assert_eq!(judge(loss(0.05), 60.0, 60.0), Some(Reason::Loss(0.05)));
        assert_eq!(judge(loss(0.049), 60.0, 60.0), None);
        assert_eq!(
            judge(round_trip(150), 60.0, 60.0),
            Some(Reason::RoundTrip(Duration::from_millis(150)))
        );
        assert_eq!(judge(round_trip(149), 60.0, 60.0), None);
        assert_eq!(judge(GOOD, 44.9, 60.0), Some(Reason::LowRate));
        assert_eq!(judge(GOOD, 45.0, 60.0), None);
    }

    #[test]
    fn the_loss_comes_before_the_round_trip_and_the_rate() {
        let both = ConnectionFigures {
            loss: Some(0.1),
            round_trip: Some(Duration::from_millis(400)),
        };
        let slow = ConnectionFigures {
            loss: Some(0.0),
            round_trip: Some(Duration::from_millis(400)),
        };

        assert_eq!(judge(both, 10.0, 60.0), Some(Reason::Loss(0.1)));
        assert_eq!(
            judge(slow, 10.0, 60.0).map(Reason::text).as_deref(),
            Some("Poor connection: 400 ms round trip")
        );
    }

    #[test]
    fn figures_that_are_not_known_never_make_it_poor() {
        assert_eq!(judge(ConnectionFigures::default(), 60.0, 60.0), None);
    }

    #[test]
    fn the_streams_rate_is_the_highest_held_for_three_periods() {
        let (mut watch, start) = running();
        watch.period(60.0, at(start, 1));
        watch.period(60.0, at(start, 2));
        for second in 3..=5 {
            watch.period(30.0, at(start, second));
            assert_eq!(watch.warning(), None, "at {second} s");
        }
        watch.period(30.0, at(start, 6));

        assert_eq!(
            watch.warning().as_deref(),
            Some("Poor connection: low frame rate"),
            "30 is under three quarters of the 60 held first"
        );
    }

    #[test]
    fn a_stream_that_starts_slow_is_judged_by_its_own_rate() {
        let mut watch = ConnectionWatch::default();
        let start = Instant::now();
        for second in 0..=5 {
            watch.period(30.0, at(start, second));
        }

        assert_eq!(watch.warning(), None);
    }

    #[test]
    fn a_burst_of_frames_does_not_raise_the_streams_rate() {
        let (mut watch, start) = running();
        watch.period(61.0, at(start, 1));
        // Frames held up by a stall, presented together (#226).
        watch.period(100.0, at(start, 2));
        watch.period(90.0, at(start, 3));

        for second in 4..=10 {
            watch.period(61.0, at(start, second));
            assert_eq!(watch.warning(), None, "at {second} s");
        }
    }
}
