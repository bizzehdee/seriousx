//! The delay from a press of the A button to the input packet that carries
//! it (T151), for `seriousx play --measure-input-delay`: the same measure
//! for either input system, from a watcher of its own to the packet's
//! hand-over to the transport.

use std::{
    fmt,
    io::{self, Write},
    time::{Duration, Instant},
};

use seriousx_input::{Button, GamepadState, NativeError, PressWatch};

/// The most presses, and the most packets, one session keeps.
const LIMIT: usize = 10_000;
/// How long before its packet a press can be, and still be paired with it.
const BEFORE: Duration = Duration::from_millis(100);
/// How long after its packet a press can be: the Windows watcher's poll
/// can see A up to about 1 ms after the native system's does.
const AFTER: Duration = Duration::from_millis(2);

/// Watches A and notes each packet in which A goes down.
pub struct InputDelayMeter {
    watch: PressWatch,
    record: Record,
}

impl InputDelayMeter {
    /// Starts watching A on every gamepad.
    pub fn start() -> Result<Self, NativeError> {
        Ok(Self {
            watch: PressWatch::start()?,
            record: Record::default(),
        })
    }

    /// Drops the presses seen so far: those before the connection.
    pub(crate) fn begin(&mut self) {
        let _ = self.watch.presses();
        self.record = Record::default();
    }

    /// Notes `state`, handed to the transport at `at`.
    pub(crate) fn sent(&mut self, state: &GamepadState, at: Instant) {
        if self.record.sent(state, at) {
            for press in self.watch.presses() {
                self.record.press(press);
            }
        }
    }

    /// Stops watching, writes the summary to `out` and logs it.
    pub fn report(self, out: &mut impl Write) -> io::Result<()> {
        let Self { watch, mut record } = self;
        for press in watch.presses() {
            record.press(press);
        }
        drop(watch);
        let summary = record.summary();
        match summary.figures {
            Some(figures) => tracing::info!(
                delays = summary.delays,
                presses_unpaired = summary.presses_unpaired,
                packets_unpaired = summary.packets_unpaired,
                minimum_ms = figures.minimum,
                median_ms = figures.median,
                p95_ms = figures.p95,
                maximum_ms = figures.maximum,
                "input delay measured"
            ),
            None => tracing::info!(
                presses_unpaired = summary.presses_unpaired,
                packets_unpaired = summary.packets_unpaired,
                "no input delay measured"
            ),
        }
        writeln!(out, "{summary}")
    }
}

/// The presses and the packets of one session.
#[derive(Debug, Default)]
struct Record {
    presses: Vec<Instant>,
    /// When each packet in which A went down was handed over.
    packets: Vec<Instant>,
    a_held: bool,
}

impl Record {
    fn press(&mut self, at: Instant) {
        if self.presses.len() < LIMIT {
            self.presses.push(at);
        }
    }

    /// Notes a state sent at `at`; whether A went down in it.
    fn sent(&mut self, state: &GamepadState, at: Instant) -> bool {
        let held = state.is_pressed(Button::A);
        let down = held && !self.a_held;
        self.a_held = held;
        if down && self.packets.len() < LIMIT {
            self.packets.push(at);
        }
        down
    }

    fn summary(&self) -> Summary {
        let (mut delays, presses_unpaired, packets_unpaired) = pair(&self.presses, &self.packets);
        delays.sort_by(f64::total_cmp);
        Summary {
            delays: delays.len(),
            presses_unpaired,
            packets_unpaired,
            figures: Figures::of(&delays),
        }
    }
}

/// Pairs each packet in turn with the nearest unpaired press from
/// [`BEFORE`] it to [`AFTER`] it. Gives the delays in milliseconds, below
/// zero for a press after its packet, and the presses and packets left.
fn pair(presses: &[Instant], packets: &[Instant]) -> (Vec<f64>, usize, usize) {
    let mut presses = presses.to_vec();
    presses.sort();
    let mut used = vec![false; presses.len()];
    let mut delays = Vec::new();
    let mut packets_unpaired = 0;
    for &packet in packets {
        let from = packet
            .checked_sub(BEFORE)
            .map_or(0, |from| presses.partition_point(|press| *press < from));
        let to = presses.partition_point(|press| *press <= packet + AFTER);
        let nearest = (from..to)
            .filter(|index| !used[*index])
            .map(|index| (index, milliseconds(presses[index], packet)))
            .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
        match nearest {
            Some((index, delay)) => {
                used[index] = true;
                delays.push(delay);
            }
            None => packets_unpaired += 1,
        }
    }
    let presses_unpaired = used.iter().filter(|used| !**used).count();
    (delays, presses_unpaired, packets_unpaired)
}

/// From `press` to `packet` in milliseconds, below zero when the press is
/// later.
fn milliseconds(press: Instant, packet: Instant) -> f64 {
    if packet >= press {
        (packet - press).as_secs_f64() * 1000.0
    } else {
        -(press - packet).as_secs_f64() * 1000.0
    }
}

/// What one session measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Summary {
    pub delays: usize,
    pub presses_unpaired: usize,
    pub packets_unpaired: usize,
    /// None without a delay.
    pub figures: Option<Figures>,
}

/// The delays' spread, in milliseconds; each percentile by nearest rank.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figures {
    pub minimum: f64,
    pub median: f64,
    pub p95: f64,
    pub maximum: f64,
}

impl Figures {
    /// The figures of `sorted`, which is in ascending order.
    fn of(sorted: &[f64]) -> Option<Self> {
        let rank = |share: f64| {
            let rank = (share * sorted.len() as f64).ceil() as usize;
            sorted[rank.clamp(1, sorted.len()) - 1]
        };
        Some(Self {
            minimum: *sorted.first()?,
            median: rank(0.5),
            p95: rank(0.95),
            maximum: *sorted.last()?,
        })
    }
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.figures {
            Some(figures) => write!(
                f,
                "Input delay from a press of A to its input packet, over {} presses: minimum {:.2} ms, median {:.2} ms, 95th percentile {:.2} ms, maximum {:.2} ms.",
                self.delays, figures.minimum, figures.median, figures.p95, figures.maximum
            )?,
            None => write!(f, "No press of A was paired with an input packet.")?,
        }
        write!(
            f,
            " Presses without a packet: {}. Packets without a press: {}.",
            self.presses_unpaired, self.packets_unpaired
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn state(a: bool) -> GamepadState {
        GamepadState {
            buttons: if a { Button::A as u16 } else { 0 },
            ..GamepadState::default()
        }
    }

    #[test]
    fn each_packet_takes_the_nearest_press_in_its_window() {
        let base = Instant::now() + ms(1000);
        let presses = [
            base,            // 5 ms before the first packet
            base + ms(400),  // 1 ms after the second packet
            base + ms(800),  // 150 ms before the third: outside
            base + ms(1200), // no packet
        ];
        let packets = [
            base + ms(5),
            base + ms(399),
            base + ms(950),
            base + ms(2000),
        ];

        let (delays, presses_unpaired, packets_unpaired) = pair(&presses, &packets);

        assert_eq!(delays.len(), 2);
        assert!((delays[0] - 5.0).abs() < 1e-6);
        assert!((delays[1] + 1.0).abs() < 1e-6);
        assert_eq!(presses_unpaired, 2);
        assert_eq!(packets_unpaired, 2);
    }

    #[test]
    fn a_press_is_paired_once() {
        let base = Instant::now() + ms(1000);

        let (delays, presses_unpaired, packets_unpaired) =
            pair(&[base], &[base + ms(3), base + ms(6)]);

        assert_eq!(delays.len(), 1);
        assert_eq!((presses_unpaired, packets_unpaired), (0, 1));
    }

    #[test]
    fn only_a_packet_in_which_a_goes_down_is_kept() {
        let mut record = Record::default();
        let at = Instant::now();

        assert!(record.sent(&state(true), at));
        assert!(!record.sent(&state(true), at + ms(1)));
        assert!(!record.sent(&state(false), at + ms(2)));
        assert!(record.sent(&state(true), at + ms(3)));
        assert_eq!(record.packets, [at, at + ms(3)]);
    }

    #[test]
    fn the_figures_are_by_nearest_rank() {
        let delays: Vec<f64> = (1..=20).map(f64::from).collect();

        assert_eq!(
            Figures::of(&delays),
            Some(Figures {
                minimum: 1.0,
                median: 10.0,
                p95: 19.0,
                maximum: 20.0,
            })
        );
        assert_eq!(
            Figures::of(&[4.0]),
            Some(Figures {
                minimum: 4.0,
                median: 4.0,
                p95: 4.0,
                maximum: 4.0,
            })
        );
        assert_eq!(Figures::of(&[]), None);
    }

    #[test]
    fn the_summary_reads_in_milliseconds_to_two_decimals() {
        let mut record = Record::default();
        let at = Instant::now() + ms(1000);
        record.press(at);
        record.sent(&state(true), at + Duration::from_micros(2_346));
        record.press(at + ms(500));

        assert_eq!(
            record.summary().to_string(),
            "Input delay from a press of A to its input packet, over 1 presses: minimum 2.35 ms, median 2.35 ms, 95th percentile 2.35 ms, maximum 2.35 ms. Presses without a packet: 1. Packets without a press: 0."
        );
        assert_eq!(
            Record::default().summary().to_string(),
            "No press of A was paired with an input packet. Presses without a packet: 0. Packets without a press: 0."
        );
    }
}
