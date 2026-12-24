//! Saving power at night (`night_rest`): during the night hours, a while after the last touch, the panel rests. The clock
//! goes on, but the tiles no longer follow Home Assistant: they stay as they are, or are read again every
//! `night_refresh_minutes`.

use std::time::Duration;

/// Without a return to the first page (`home_after_seconds` = 0), the panel rests this long after a touch.
const DEFAULT_AWAKE: u64 = 60;
/// Without a refresh of the tiles, the clock offset is still read this often: daylight saving time changes at night.
const CLOCK_MINUTES: u64 = 60;
/// Battery, charger and Wi-Fi are read this often while resting (every minute otherwise).
const CHECK_EVERY: Duration = Duration::from_secs(10 * 60);
/// Milliseconds between two looks at the power button.
pub const BUTTON_POLL: u64 = 100;
pub const BUTTON_POLL_RESTING: u64 = 500;

pub struct Night {
    on: bool,
    /// Minutes between two reads of the tiles while resting, 0 = never.
    refresh: u64,
    awake: Duration,
}

impl Night {
    pub fn new(on: bool, refresh: u64, home_after: Option<u64>) -> Night {
        Night { on, refresh, awake: Duration::from_secs(home_after.filter(|s| *s > 0).unwrap_or(DEFAULT_AWAKE)) }
    }

    pub fn saves(&self) -> bool {
        self.on
    }

    /// Does the panel rest, `idle` after the last touch?
    pub fn rests(&self, night: bool, idle: Duration) -> bool {
        self.on && night && idle >= self.awake
    }

    /// Are the tiles read again while resting?
    pub fn refreshes(&self) -> bool {
        self.refresh > 0
    }

    /// Is Home Assistant read at this `minute` (since the epoch) while resting?
    pub fn reads(&self, minute: i64) -> bool {
        let every = if self.refreshes() { self.refresh } else { CLOCK_MINUTES };
        minute % every as i64 == 0
    }

    /// Is it time to read the battery and the Wi-Fi again, `since` the last time?
    pub fn checks(&self, resting: bool, since: Duration) -> bool {
        // Wake-ups are a little irregular: half a minute early is on time
        !resting || since + Duration::from_secs(30) >= CHECK_EVERY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn rests_at_night_a_while_after_the_last_touch() {
        let n = Night::new(true, 0, Some(90));
        assert!(!n.rests(false, s(9_000)) && !n.rests(true, s(89)) && n.rests(true, s(90)));
        assert!(Night::new(true, 0, Some(0)).rests(true, s(60)) && !Night::new(true, 0, None).rests(true, s(59)));
    }

    #[test]
    fn off_by_default() {
        let n = Night::new(false, 5, None);
        assert!(!n.saves() && !n.rests(true, s(9_000)));
    }

    #[test]
    fn tiles_or_only_the_clock_offset_are_read_while_resting() {
        let reads = |refresh| (0..121).filter(|m| Night::new(true, refresh, None).reads(*m)).collect::<Vec<i64>>();
        assert_eq!((reads(0), reads(50)), (vec![0, 60, 120], vec![0, 50, 100]));
        assert!(!Night::new(true, 0, None).refreshes() && Night::new(true, 5, None).refreshes());
    }

    #[test]
    fn battery_and_wifi_are_read_every_ten_minutes_while_resting() {
        let n = Night::new(true, 0, None);
        assert!(n.checks(false, s(0)) && !n.checks(true, s(301)) && n.checks(true, s(599)));
    }
}
