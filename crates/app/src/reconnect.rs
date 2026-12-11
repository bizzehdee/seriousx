//! When a session whose connection was lost is started again, and when the
//! client gives up.

use std::time::Duration;

/// How many tries follow a lost connection before the client gives up.
pub(crate) const TRIES: u32 = 3;

/// The wait before each try.
pub(crate) const GAP: Duration = Duration::from_secs(3);

/// How a session or a try ended, as far as reconnecting cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Outcome {
    /// The connection to the console was lost.
    pub(crate) connection_lost: bool,
    /// It ended with an error.
    pub(crate) failed: bool,
    /// It showed a picture.
    pub(crate) picture_shown: bool,
}

/// What follows a session or a try.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    /// Start try `n` of [`TRIES`] after the gap.
    Try(u32),
    /// The tries are used up: give up.
    GiveUp,
    /// The session ended for another reason: no reconnecting.
    End,
}

/// The tries used for one session started from the picker. They are
/// never given back: a try that loses its picture again uses another, so
/// that a console that keeps dropping the stream ends the tries.
#[derive(Debug, Default)]
pub(crate) struct Reconnect {
    used: u32,
}

impl Reconnect {
    /// What follows `outcome`.
    pub(crate) fn after(&mut self, outcome: Outcome) -> Next {
        let reconnecting = self.used > 0;
        let try_failed = reconnecting && (outcome.failed || outcome.connection_lost);
        let dropped = outcome.picture_shown && outcome.connection_lost;
        if !(try_failed || dropped) {
            return Next::End;
        }
        if self.used >= TRIES {
            return Next::GiveUp;
        }
        self.used += 1;
        Next::Try(self.used)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DROPPED: Outcome = Outcome {
        connection_lost: true,
        failed: false,
        picture_shown: true,
    };
    const FAILED_TRY: Outcome = Outcome {
        connection_lost: false,
        failed: true,
        picture_shown: false,
    };

    #[test]
    fn a_drop_after_a_picture_reconnects() {
        assert_eq!(Reconnect::default().after(DROPPED), Next::Try(1));
    }

    #[test]
    fn other_endings_do_not_reconnect() {
        for outcome in [
            // Lost before any picture: a failed start.
            Outcome {
                picture_shown: false,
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
                picture_shown: false,
            }),
            Next::Try(3)
        );
        assert_eq!(reconnect.after(FAILED_TRY), Next::GiveUp);
    }

    #[test]
    fn a_try_that_drops_again_uses_a_try() {
        let mut reconnect = Reconnect::default();
        assert_eq!(reconnect.after(DROPPED), Next::Try(1));
        assert_eq!(reconnect.after(DROPPED), Next::Try(2));
        assert_eq!(reconnect.after(DROPPED), Next::Try(3));
        assert_eq!(reconnect.after(DROPPED), Next::GiveUp);
    }

    #[test]
    fn a_try_that_ends_otherwise_ends_the_session() {
        let mut reconnect = Reconnect::default();
        reconnect.after(DROPPED);

        assert_eq!(
            reconnect.after(Outcome {
                connection_lost: false,
                ..DROPPED
            }),
            Next::End
        );
    }
}
