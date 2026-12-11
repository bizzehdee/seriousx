//! When a session whose connection was lost is started again, and when the
//! client gives up.

use std::time::Duration;

/// The wait before each try, in order: the tries back off.
const GAPS: [Duration; 3] = [
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(30),
];

/// How many tries follow a lost connection before the client gives up.
pub(crate) const TRIES: u32 = GAPS.len() as u32;

/// How long a session must stay connected after its first picture for a
/// later drop to get every try again.
pub(crate) const STEADY: Duration = Duration::from_secs(60);

/// The wait before try `number`, counted from 1.
pub(crate) fn gap(number: u32) -> Duration {
    let index = number.saturating_sub(1) as usize;
    GAPS[index.min(GAPS.len() - 1)]
}

/// How a session or a try ended, as far as reconnecting cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Outcome {
    /// The connection to the console was lost.
    pub(crate) connection_lost: bool,
    /// It ended with an error.
    pub(crate) failed: bool,
    /// How long it ran after its first picture; `None` when it showed
    /// none.
    pub(crate) shown_for: Option<Duration>,
}

/// What follows a session or a try.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    /// Start try `n` of [`TRIES`] after its [`gap`].
    Try(u32),
    /// The tries are used up: give up.
    GiveUp,
    /// The session ended for another reason: no reconnecting.
    End,
}

/// The tries used since the connection was last steady.
#[derive(Debug, Default)]
pub(crate) struct Reconnect {
    used: u32,
}

impl Reconnect {
    /// What follows `outcome`.
    pub(crate) fn after(&mut self, outcome: Outcome) -> Next {
        if outcome.shown_for.is_some_and(|shown| shown >= STEADY) {
            // A steady session again: its drop gets every try.
            self.used = 0;
        }
        let reconnecting = self.used > 0;
        let try_failed = reconnecting && (outcome.failed || outcome.connection_lost);
        let dropped = outcome.shown_for.is_some() && outcome.connection_lost;
        if !(try_failed || dropped) {
            self.used = 0;
            return Next::End;
        }
        if self.used >= TRIES {
            self.used = 0;
            return Next::GiveUp;
        }
        self.used += 1;
        Next::Try(self.used)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A drop after a picture, sooner than [`STEADY`].
    const DROPPED: Outcome = Outcome {
        connection_lost: true,
        failed: false,
        shown_for: Some(Duration::from_secs(5)),
    };
    /// A drop after a picture, once steady.
    const DROPPED_STEADY: Outcome = Outcome {
        shown_for: Some(STEADY),
        ..DROPPED
    };
    const FAILED_TRY: Outcome = Outcome {
        connection_lost: false,
        failed: true,
        shown_for: None,
    };

    #[test]
    fn a_drop_after_a_picture_reconnects() {
        assert_eq!(Reconnect::default().after(DROPPED), Next::Try(1));
        assert_eq!(Reconnect::default().after(DROPPED_STEADY), Next::Try(1));
    }

    #[test]
    fn other_endings_do_not_reconnect() {
        for outcome in [
            // Lost before any picture: a failed start.
            Outcome {
                shown_for: None,
                ..DROPPED
            },
            // Ended by the user or the service.
            Outcome {
                connection_lost: false,
                ..DROPPED
            },
            FAILED_TRY,
        ] {
            assert_eq!(
                Reconnect::default().after(outcome),
                Next::End,
                "{outcome:?}"
            );
        }
    }

    #[test]
    fn failed_tries_use_up_the_tries() {
        let mut reconnect = Reconnect::default();
        assert_eq!(reconnect.after(DROPPED), Next::Try(1));
        assert_eq!(reconnect.after(FAILED_TRY), Next::Try(2));
        assert_eq!(
            reconnect.after(Outcome {
                connection_lost: true,
                failed: false,
                shown_for: None,
            }),
            Next::Try(3)
        );
        assert_eq!(reconnect.after(FAILED_TRY), Next::GiveUp);
        assert_eq!(reconnect.after(FAILED_TRY), Next::End);
    }

    #[test]
    fn quick_drops_after_a_picture_give_up_after_three_tries() {
        // B14: two clients on one console, each try showing a picture.
        let mut reconnect = Reconnect::default();
        assert_eq!(reconnect.after(DROPPED), Next::Try(1));
        assert_eq!(reconnect.after(DROPPED), Next::Try(2));
        assert_eq!(reconnect.after(DROPPED), Next::Try(3));
        assert_eq!(reconnect.after(DROPPED), Next::GiveUp);
    }

    #[test]
    fn a_steady_try_resets_the_tries() {
        let mut reconnect = Reconnect::default();
        reconnect.after(DROPPED);
        reconnect.after(FAILED_TRY);
        assert_eq!(reconnect.after(DROPPED), Next::Try(3));

        assert_eq!(reconnect.after(DROPPED_STEADY), Next::Try(1));
        assert_eq!(
            reconnect.after(Outcome {
                connection_lost: false,
                ..DROPPED_STEADY
            }),
            Next::End
        );
    }

    #[test]
    fn a_drop_just_short_of_steady_uses_a_try() {
        let mut reconnect = Reconnect::default();
        reconnect.after(DROPPED);
        let almost = Outcome {
            shown_for: Some(STEADY - Duration::from_millis(1)),
            ..DROPPED
        };
        assert_eq!(reconnect.after(almost), Next::Try(2));
    }

    #[test]
    fn the_gaps_back_off() {
        assert_eq!(gap(1), Duration::from_secs(5));
        assert_eq!(gap(2), Duration::from_secs(15));
        assert_eq!(gap(3), Duration::from_secs(30));
        assert_eq!(TRIES, 3);
    }
}
