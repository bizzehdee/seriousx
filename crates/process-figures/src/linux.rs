//! The figures on Linux, from `/proc/self`.

use std::time::Duration;

use crate::ThreadTime;

pub(crate) fn threads() -> Vec<ThreadTime> {
    let Ok(entries) = std::fs::read_dir("/proc/self/task") else {
        return Vec::new();
    };
    let tick = clock_tick();
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let id = entry.file_name().to_str()?.parse().ok()?;
            let stat = std::fs::read_to_string(entry.path().join("stat")).ok()?;
            let ticks = cpu_ticks(&stat)?;
            let name = std::fs::read_to_string(entry.path().join("comm")).unwrap_or_default();
            Some(ThreadTime {
                id,
                name: name.trim_end_matches('\n').to_owned(),
                time: tick * u32::try_from(ticks).unwrap_or(u32::MAX),
            })
        })
        .collect()
}

pub(crate) fn resident_memory() -> Option<u64> {
    resident_kilobytes(&std::fs::read_to_string("/proc/self/status").ok()?).map(|kb| kb * 1024)
}

/// The length of one clock tick of `/proc`'s times.
fn clock_tick() -> Duration {
    // SAFETY: sysconf reads a system value and has no other effect.
    let per_second = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    let per_second = u64::try_from(per_second)
        .ok()
        .filter(|ticks| *ticks > 0)
        .unwrap_or(100);
    Duration::from_nanos(1_000_000_000 / per_second)
}

/// The user and system ticks of a thread's `stat`: fields 14 and 15,
/// counted after the name, which is in parentheses and can hold spaces and
/// parentheses of its own.
fn cpu_ticks(stat: &str) -> Option<u64> {
    let after_name = &stat[stat.rfind(')')? + 1..];
    let mut fields = after_name.split_whitespace();
    // Field 3 is the first after the name; 14 is the 12th from there.
    let user: u64 = fields.nth(11)?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    Some(user + system)
}

/// `VmRSS` of `/proc/self/status`, in kilobytes.
fn resident_kilobytes(status: &str) -> Option<u64> {
    status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?
        .trim()
        .strip_suffix("kB")?
        .trim()
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_times_are_read_after_a_name_with_spaces_and_parentheses() {
        let stat = "4242 (a (b) c) S 1 2 3 4 5 6 7 8 9 10 250 75 0 0 20 0 1 0 100 0 0";

        assert_eq!(cpu_ticks(stat), Some(325));
        assert_eq!(cpu_ticks("4242 (short"), None);
        assert_eq!(cpu_ticks("4242 (x) S 1 2"), None);
    }

    #[test]
    fn the_resident_memory_is_vmrss() {
        let status = "Name:\tseriousx\nVmPeak:\t  900 kB\nVmRSS:\t  123456 kB\nThreads:\t9\n";

        assert_eq!(resident_kilobytes(status), Some(123_456));
        assert_eq!(resident_kilobytes("Name:\tseriousx\n"), None);
    }

    #[test]
    fn a_clock_tick_is_a_hundredth_of_a_second_on_this_system() {
        assert_eq!(clock_tick(), Duration::from_millis(10));
    }
}
