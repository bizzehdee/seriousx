//! A controller's battery, as each system reports it (#217).

/// How often a connected controller's battery is read again. Android tells
/// of a change.
#[cfg(any(windows, target_os = "linux"))]
pub(crate) const BATTERY_EVERY: std::time::Duration = std::time::Duration::from_secs(10);

/// The percentage at or under which a battery is low.
const LOW_PERCENT: u8 = 20;

/// A controller's battery: a percentage when the system gives one, or else
/// a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Battery {
    Percent(u8),
    Level(BatteryLevel),
}

/// A battery's level, as Linux's `capacity_level` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryLevel {
    Critical,
    Low,
    Normal,
    High,
    Full,
}

impl Battery {
    /// Whether the battery is low: at 20 % or under, or at a critical or
    /// low level.
    pub fn is_low(self) -> bool {
        match self {
            Self::Percent(percent) => percent <= LOW_PERCENT,
            Self::Level(level) => matches!(level, BatteryLevel::Critical | BatteryLevel::Low),
        }
    }
}

/// The percentage left from Windows' capacities in milliwatt-hours; none
/// when either is missing or the full capacity is not above 0.
#[cfg(any(windows, test))]
pub(crate) fn percent_of(remaining: Option<i32>, full: Option<i32>) -> Option<Battery> {
    let (remaining, full) = (i64::from(remaining?), i64::from(full?));
    if full <= 0 {
        return None;
    }
    let percent = (remaining.max(0) * 100 / full).min(100);
    // Held from 0 to 100 above.
    Some(Battery::Percent(u8::try_from(percent).unwrap_or(100)))
}

/// The battery of the input device whose sysfs folder is `input`, from the
/// power supplies in the folder `supplies` (`/sys/class/power_supply`): the
/// first supply of the scope "Device" whose device is `input` or one of its
/// parents. Its `capacity`, or else its `capacity_level`; none when it has
/// neither, or the level is unknown.
#[cfg(target_os = "linux")]
pub(crate) fn battery_of(input: &std::path::Path, supplies: &std::path::Path) -> Option<Battery> {
    let input = std::fs::canonicalize(input).ok()?;
    let read = |folder: &std::path::Path, file: &str| {
        std::fs::read_to_string(folder.join(file))
            .ok()
            .map(|text| text.trim().to_owned())
    };
    let mut entries: Vec<_> = std::fs::read_dir(supplies)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    // The same supply each time, whatever order the folder lists them in.
    entries.sort();
    entries.into_iter().find_map(|supply| {
        if read(&supply, "scope").as_deref() != Some("Device") {
            return None;
        }
        let device = std::fs::canonicalize(supply.join("device")).ok()?;
        if !input.starts_with(&device) {
            return None;
        }
        if let Some(percent) = read(&supply, "capacity").and_then(|text| text.parse::<u8>().ok()) {
            return Some(Battery::Percent(percent.min(100)));
        }
        let level = match read(&supply, "capacity_level")?.as_str() {
            "Critical" => BatteryLevel::Critical,
            "Low" => BatteryLevel::Low,
            "Normal" => BatteryLevel::Normal,
            "High" => BatteryLevel::High,
            "Full" => BatteryLevel::Full,
            _ => return None,
        };
        Some(Battery::Level(level))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_battery_is_low_at_twenty_percent_or_a_low_level() {
        assert!(Battery::Percent(20).is_low());
        assert!(Battery::Percent(0).is_low());
        assert!(!Battery::Percent(21).is_low());
        assert!(Battery::Level(BatteryLevel::Critical).is_low());
        assert!(Battery::Level(BatteryLevel::Low).is_low());
        assert!(!Battery::Level(BatteryLevel::Normal).is_low());
        assert!(!Battery::Level(BatteryLevel::High).is_low());
        assert!(!Battery::Level(BatteryLevel::Full).is_low());
    }

    #[test]
    fn windows_capacities_give_a_percentage() {
        assert_eq!(
            percent_of(Some(600), Some(1000)),
            Some(Battery::Percent(60))
        );
        assert_eq!(
            percent_of(Some(1200), Some(1000)),
            Some(Battery::Percent(100))
        );
        assert_eq!(percent_of(Some(-5), Some(1000)), Some(Battery::Percent(0)));
        assert_eq!(percent_of(Some(600), Some(0)), None);
        assert_eq!(percent_of(None, Some(1000)), None);
        assert_eq!(percent_of(Some(600), None), None);
    }

    #[cfg(target_os = "linux")]
    mod sysfs {
        use std::path::PathBuf;

        use super::super::*;

        /// A made-up sysfs tree under the system's temporary folder: a
        /// controller's input device under a HID device, and a folder for
        /// power supplies. Removed when dropped.
        struct Tree {
            root: PathBuf,
        }

        impl Tree {
            fn new(name: &str) -> Self {
                let root = std::env::temp_dir()
                    .join(format!("seriousx-battery-{}-{name}", std::process::id()));
                let _ = std::fs::remove_dir_all(&root);
                std::fs::create_dir_all(root.join("devices/hid/input/input5/event5")).unwrap();
                std::fs::create_dir_all(root.join("devices/other")).unwrap();
                std::fs::create_dir_all(root.join("power_supply")).unwrap();
                Self { root }
            }

            fn input(&self) -> PathBuf {
                self.root.join("devices/hid/input/input5/event5")
            }

            fn supplies(&self) -> PathBuf {
                self.root.join("power_supply")
            }

            /// A supply named `name` of the device `device` (under
            /// `devices`), with each file of `files`.
            fn supply(&self, name: &str, device: &str, files: &[(&str, &str)]) {
                let folder = self.supplies().join(name);
                std::fs::create_dir_all(&folder).unwrap();
                std::os::unix::fs::symlink(
                    self.root.join("devices").join(device),
                    folder.join("device"),
                )
                .unwrap();
                for (file, text) in files {
                    std::fs::write(folder.join(file), format!("{text}\n")).unwrap();
                }
            }

            fn battery(&self) -> Option<Battery> {
                battery_of(&self.input(), &self.supplies())
            }
        }

        impl Drop for Tree {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.root);
            }
        }

        #[test]
        fn the_supply_of_a_parent_device_gives_its_capacity() {
            let tree = Tree::new("parent");
            tree.supply(
                "hid-battery",
                "hid",
                &[("scope", "Device"), ("capacity", "64")],
            );

            assert_eq!(tree.battery(), Some(Battery::Percent(64)));
        }

        #[test]
        fn a_supply_of_another_device_or_of_the_system_is_left_out() {
            let tree = Tree::new("others");
            tree.supply(
                "mouse-battery",
                "other",
                &[("scope", "Device"), ("capacity", "71")],
            );
            tree.supply("BAT0", "hid", &[("scope", "System"), ("capacity", "90")]);

            assert_eq!(tree.battery(), None);
        }

        #[test]
        fn the_capacity_comes_before_the_level_and_an_unknown_level_is_none() {
            let both = Tree::new("both");
            both.supply(
                "hid-battery",
                "hid",
                &[
                    ("scope", "Device"),
                    ("capacity", "30"),
                    ("capacity_level", "Low"),
                ],
            );
            assert_eq!(both.battery(), Some(Battery::Percent(30)));

            let level = Tree::new("level");
            level.supply(
                "xpad0-battery",
                "hid",
                &[("scope", "Device"), ("capacity_level", "High")],
            );
            assert_eq!(level.battery(), Some(Battery::Level(BatteryLevel::High)));

            let unknown = Tree::new("unknown");
            unknown.supply(
                "xpad0-battery",
                "hid",
                &[("scope", "Device"), ("capacity_level", "Unknown")],
            );
            assert_eq!(unknown.battery(), None);
        }

        #[test]
        fn a_controller_without_a_supply_has_no_battery() {
            let tree = Tree::new("wired");

            assert_eq!(tree.battery(), None);
        }
    }
}
