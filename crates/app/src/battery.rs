//! The followed controller's battery in the UI (#217): a cell that the
//! controller threads set and the draw thread reads, its texts, and the
//! notice when it is low.

use std::{
    sync::atomic::{AtomicU16, Ordering},
    time::{Duration, Instant},
};

use seriousx_input::{Battery, BatteryLevel};

/// The notice shown once a session when the battery is low.
pub(crate) const LOW: &str = "Controller battery low";

/// How often a controller thread looks at its controller's battery: the
/// backend reads it every 10 s.
const FOLLOW_EVERY: Duration = Duration::from_secs(1);

/// The cell's value for no battery.
const NONE: u16 = 0;
/// The cell's flag of a level; a percentage is stored as itself plus 1.
const LEVEL: u16 = 0x100;

/// The followed controller's battery, shared between the thread that reads
/// the controller and the draw thread.
#[derive(Debug, Default)]
pub(crate) struct BatteryCell(AtomicU16);

impl BatteryCell {
    pub(crate) fn set(&self, battery: Option<Battery>) {
        self.0.store(encode(battery), Ordering::Relaxed);
    }

    pub(crate) fn get(&self) -> Option<Battery> {
        decode(self.0.load(Ordering::Relaxed))
    }
}

const LEVELS: [BatteryLevel; 5] = [
    BatteryLevel::Critical,
    BatteryLevel::Low,
    BatteryLevel::Normal,
    BatteryLevel::High,
    BatteryLevel::Full,
];

fn encode(battery: Option<Battery>) -> u16 {
    match battery {
        None => NONE,
        Some(Battery::Percent(percent)) => u16::from(percent.min(100)) + 1,
        Some(Battery::Level(level)) => {
            // Every level is in `LEVELS`.
            let index = LEVELS.iter().position(|known| *known == level).unwrap_or(0);
            LEVEL | index as u16
        }
    }
}

fn decode(value: u16) -> Option<Battery> {
    match value {
        NONE => None,
        _ if value & LEVEL != 0 => LEVELS
            .get(usize::from(value & !LEVEL))
            .map(|level| Battery::Level(*level)),
        _ => u8::try_from(value - 1).ok().map(Battery::Percent),
    }
}

/// A controller thread's look at its controller's battery, at most once a
/// second.
#[derive(Debug, Default)]
pub(crate) struct BatteryFollow {
    looked: Option<Instant>,
}

impl BatteryFollow {
    /// Puts the battery that `read` gives in `cell` when a second has
    /// passed since the last look, at `now`. Gives whether it changed.
    pub(crate) fn follow(
        &mut self,
        cell: &BatteryCell,
        now: Instant,
        read: impl FnOnce() -> Option<Battery>,
    ) -> bool {
        if self
            .looked
            .is_some_and(|looked| now.saturating_duration_since(looked) < FOLLOW_EVERY)
        {
            return false;
        }
        self.looked = Some(now);
        let battery = read();
        let changed = cell.get() != battery;
        cell.set(battery);
        changed
    }
}

/// The text the picker and the stream bar show for `battery`.
pub(crate) fn text(battery: Battery) -> String {
    match battery {
        Battery::Percent(percent) => format!("Controller {percent} %"),
        Battery::Level(level) => format!(
            "Controller battery {}",
            match level {
                BatteryLevel::Critical => "critical",
                BatteryLevel::Low => "low",
                BatteryLevel::Normal => "normal",
                BatteryLevel::High => "high",
                BatteryLevel::Full => "full",
            }
        ),
    }
}

/// Whether the low battery's notice has shown in this session.
#[derive(Debug, Default)]
pub(crate) struct LowNotice {
    shown: bool,
}

impl LowNotice {
    /// A new session: the notice may show again.
    pub(crate) fn start(&mut self) {
        self.shown = false;
    }

    /// Whether to show the notice now, with the battery at `battery`: the
    /// first time in the session that it is low.
    pub(crate) fn due(&mut self, battery: Option<Battery>) -> bool {
        let due = !self.shown && battery.is_some_and(Battery::is_low);
        if due {
            self.shown = true;
            tracing::info!("the controller's low battery notice shows");
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cell_keeps_each_battery_and_clears() {
        let cell = BatteryCell::default();
        assert_eq!(cell.get(), None);
        for battery in [
            Battery::Percent(0),
            Battery::Percent(64),
            Battery::Percent(100),
            Battery::Level(BatteryLevel::Critical),
            Battery::Level(BatteryLevel::Full),
        ] {
            cell.set(Some(battery));
            assert_eq!(cell.get(), Some(battery));
        }

        cell.set(None);

        assert_eq!(cell.get(), None);
    }

    #[test]
    fn a_thread_looks_at_most_once_a_second_and_says_when_it_changed() {
        let cell = BatteryCell::default();
        let mut follow = BatteryFollow::default();
        let start = Instant::now();

        assert!(follow.follow(&cell, start, || Some(Battery::Percent(50))));
        assert!(
            !follow.follow(&cell, start + Duration::from_millis(500), || {
                panic!("looked again within the second")
            })
        );
        assert!(!follow.follow(&cell, start + Duration::from_secs(1), || {
            Some(Battery::Percent(50))
        }));
        assert!(follow.follow(&cell, start + Duration::from_secs(2), || None));
        assert_eq!(cell.get(), None);
    }

    #[test]
    fn each_battery_has_its_text() {
        assert_eq!(text(Battery::Percent(60)), "Controller 60 %");
        assert_eq!(
            text(Battery::Level(BatteryLevel::Critical)),
            "Controller battery critical"
        );
        assert_eq!(
            text(Battery::Level(BatteryLevel::Low)),
            "Controller battery low"
        );
        assert_eq!(
            text(Battery::Level(BatteryLevel::Normal)),
            "Controller battery normal"
        );
        assert_eq!(
            text(Battery::Level(BatteryLevel::High)),
            "Controller battery high"
        );
        assert_eq!(
            text(Battery::Level(BatteryLevel::Full)),
            "Controller battery full"
        );
    }

    #[test]
    fn the_notice_shows_once_a_session_at_the_first_low_reading() {
        let mut notice = LowNotice::default();
        assert!(!notice.due(None));
        assert!(!notice.due(Some(Battery::Percent(50))));
        assert!(notice.due(Some(Battery::Percent(20))));
        assert!(!notice.due(Some(Battery::Percent(10))));

        notice.start();

        assert!(notice.due(Some(Battery::Level(BatteryLevel::Low))));
    }
}
