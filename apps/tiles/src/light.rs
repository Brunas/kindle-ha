//! Front light of the Paperwhite (`config::Light`): on at the day level, off after a while without a touch; at
//! night off, and dim for a short while after a touch. Set through powerd (`flIntensity`, 0–24).

use crate::config::Light;
use std::time::Duration;

pub const MAX: u32 = 24;
/// Driver of the Paperwhite 1 front light. powerd keeps it at its lowest step (a faint glow) when told level 0; only a
/// write of 0 here turns it fully off.
pub const SYSFS: &str = "/sys/devices/system/fl_tps6116x/fl_tps6116x0/fl_intensity";
const DEFAULT_NIGHT_LEVEL: u32 = 4;
const DEFAULT_NIGHT_SECONDS: u64 = 30;

pub struct FrontLight {
    cfg: Light,
    pub day_level: u32,
    /// Last level set.
    current: Option<u32>,
}

impl FrontLight {
    /// `found`: the level at start, used when the config gives none.
    pub fn new(cfg: Light, found: Option<u32>) -> FrontLight {
        let day_level = cfg.level.or(found).filter(|l| *l > 0).unwrap_or(12).min(MAX);
        FrontLight { cfg, day_level, current: None }
    }

    fn night_on(&self) -> Duration {
        Duration::from_secs(self.cfg.night_seconds.unwrap_or(DEFAULT_NIGHT_SECONDS))
    }

    fn off_after(&self) -> Option<Duration> {
        self.cfg.off_after_minutes.filter(|m| *m > 0).map(|m| Duration::from_secs(m * 60))
    }

    pub fn is_night(&self, minute_of_day: u32) -> bool {
        self.cfg.is_night(minute_of_day)
    }

    /// Level wanted `idle` after the last touch.
    pub fn wanted(&self, idle: Duration, night: bool) -> u32 {
        if night {
            if idle < self.night_on() {
                self.cfg.night_level.unwrap_or(DEFAULT_NIGHT_LEVEL).min(MAX)
            } else {
                0
            }
        } else {
            match self.off_after() {
                Some(d) if idle >= d => 0,
                _ => self.day_level,
            }
        }
    }

    /// Time until the wanted level changes by itself (idle timeout), if it will.
    pub fn next_change(&self, idle: Duration, night: bool) -> Option<Duration> {
        let limit = if night { Some(self.night_on()) } else { self.off_after() };
        limit.filter(|d| idle < *d).map(|d| d - idle)
    }

    /// Is the light off (so a touch should only turn it on)?
    pub fn is_off(&self) -> bool {
        self.current == Some(0)
    }

    /// Remembers `level`; returns it if it has to be sent to the light.
    pub fn set(&mut self, level: u32) -> Option<u32> {
        if self.current == Some(level) {
            return None;
        }
        self.current = Some(level);
        Some(level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light() -> FrontLight {
        FrontLight::new(Light { off_after_minutes: Some(5), night: Some("23:00-06:30".into()), ..Default::default() }, Some(22))
    }

    #[test]
    fn day_light_goes_off_after_the_timeout() {
        let l = light();
        assert_eq!(l.day_level, 22);
        assert_eq!(l.wanted(Duration::from_secs(10), false), 22);
        assert_eq!(l.wanted(Duration::from_secs(300), false), 0);
        assert_eq!(l.next_change(Duration::from_secs(100), false), Some(Duration::from_secs(200)));
        assert_eq!(l.next_change(Duration::from_secs(400), false), None);
    }

    #[test]
    fn night_light_is_dim_and_short() {
        let l = light();
        assert!(l.is_night(23 * 60 + 5) && !l.is_night(12 * 60));
        assert_eq!(l.wanted(Duration::from_secs(5), true), DEFAULT_NIGHT_LEVEL);
        assert_eq!(l.wanted(Duration::from_secs(31), true), 0);
    }

    #[test]
    fn only_changes_are_sent() {
        let mut l = light();
        assert!(!l.is_off());
        assert_eq!(l.set(22), Some(22));
        assert_eq!(l.set(22), None);
        assert_eq!(l.set(0), Some(0));
        assert!(l.is_off());
        // no timeout: always on
        let always = FrontLight::new(Light::default(), Some(0));
        assert_eq!((always.day_level, always.wanted(Duration::from_secs(99_999), false)), (12, 12));
    }
}
