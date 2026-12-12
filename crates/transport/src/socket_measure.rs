//! What the transport measures of its socket for `play --measure` (T154):
//! the stretches in which the socket is not read, and the time to handle
//! each packet.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use seriousx_core::{Spread, SpreadFigures};

/// The step of the spreads, and the duration above which all fall in one
/// count.
const UNREAD_STEP: Duration = Duration::from_micros(10);
const UNREAD_LIMIT: Duration = Duration::from_millis(250);
const HANDLING_STEP: Duration = Duration::from_micros(1);
const HANDLING_LIMIT: Duration = Duration::from_millis(10);

/// The socket's figures over a session.
#[derive(Debug, Clone, PartialEq)]
pub struct SocketFigures {
    /// The stretches between two reads of the socket.
    pub unread: Option<SpreadFigures>,
    /// Their sum, as a share of the time from the first to the last.
    pub unread_share: f64,
    /// From a packet's read to the end of `str0m`'s handling of it.
    pub handling: Option<SpreadFigures>,
    /// The socket's receive buffer, in bytes, as the system reports it.
    pub receive_buffer: Option<usize>,
}

pub(crate) struct SocketMeasure {
    unread: Spread,
    unread_total: Duration,
    handling: Spread,
    /// When the caller last stopped reading: set when `next_event` returns
    /// or its future is dropped, by [`Away`].
    left_at: Arc<Mutex<Option<Instant>>>,
    first_left: Option<Instant>,
    last_back: Option<Instant>,
    receive_buffer: Option<usize>,
}

impl SocketMeasure {
    pub(crate) fn new(receive_buffer: Option<usize>) -> Self {
        Self {
            unread: Spread::new(UNREAD_STEP, UNREAD_LIMIT),
            unread_total: Duration::ZERO,
            handling: Spread::new(HANDLING_STEP, HANDLING_LIMIT),
            left_at: Arc::default(),
            first_left: None,
            last_back: None,
            receive_buffer,
        }
    }

    /// The caller reads the socket again at `now`. The guard notes when it
    /// stops.
    pub(crate) fn back(&mut self, now: Instant) -> Away {
        let left = self.left_at.lock().ok().and_then(|mut left| left.take());
        if let Some(left) = left {
            let unread = now.saturating_duration_since(left);
            self.unread.add(unread);
            self.unread_total += unread;
            self.first_left.get_or_insert(left);
            self.last_back = Some(now);
        }
        Away(Arc::clone(&self.left_at))
    }

    /// A packet read at `read_at` was handled by `now`.
    pub(crate) fn handled(&mut self, read_at: Instant, now: Instant) {
        self.handling.add(now.saturating_duration_since(read_at));
    }

    pub(crate) fn figures(&self) -> SocketFigures {
        let span = self
            .first_left
            .zip(self.last_back)
            .map_or(Duration::ZERO, |(first, last)| {
                last.saturating_duration_since(first)
            });
        SocketFigures {
            unread: self.unread.figures(),
            unread_share: if span.is_zero() {
                0.0
            } else {
                self.unread_total.as_secs_f64() / span.as_secs_f64()
            },
            handling: self.handling.figures(),
            receive_buffer: self.receive_buffer,
        }
    }
}

/// Notes, when dropped, that the caller has stopped reading the socket:
/// when `next_event` returns, or when its future is dropped because the
/// caller's other branch won.
pub(crate) struct Away(Arc<Mutex<Option<Instant>>>);

impl Drop for Away {
    fn drop(&mut self) {
        if let Ok(mut left) = self.0.lock() {
            *left = Some(Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stretch_runs_from_leaving_to_coming_back() {
        let mut measure = SocketMeasure::new(Some(212_992));
        let start = Instant::now();

        drop(measure.back(start));
        let left = measure
            .left_at
            .lock()
            .unwrap()
            .expect("left when the guard dropped");
        drop(measure.back(left + Duration::from_millis(3)));
        let left = measure.left_at.lock().unwrap().unwrap();
        drop(measure.back(left + Duration::from_millis(1)));

        let figures = measure.figures();
        let unread = figures.unread.unwrap();
        assert_eq!(unread.max, Duration::from_millis(3));
        // A percentile is the upper edge of its 10 µs step.
        assert_eq!(unread.median, Duration::from_micros(1_010));
        assert!(figures.unread_share > 0.99, "{}", figures.unread_share);
        assert_eq!(figures.receive_buffer, Some(212_992));
    }

    #[test]
    fn the_first_call_has_no_stretch_before_it() {
        let mut measure = SocketMeasure::new(None);

        let _away = measure.back(Instant::now());

        assert_eq!(measure.figures().unread, None);
        assert_eq!(measure.figures().unread_share, 0.0);
    }

    #[test]
    fn each_packet_handling_is_counted() {
        let mut measure = SocketMeasure::new(None);
        let read = Instant::now();

        measure.handled(read, read + Duration::from_micros(12));
        measure.handled(read, read + Duration::from_micros(40));

        let handling = measure.figures().handling.unwrap();
        // A percentile is the upper edge of its 1 µs step.
        assert_eq!(handling.median, Duration::from_micros(13));
        assert_eq!(handling.max, Duration::from_micros(40));
    }
}
