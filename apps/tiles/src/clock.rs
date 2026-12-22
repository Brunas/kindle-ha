//! Dates without a time library: the Kindle clock runs in UTC, the local offset comes from Home Assistant.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn epoch() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Civil date from days since 1970 (Howard Hinnant's algorithm): (year, month, day).
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

/// Days since 1970 for a civil date (inverse of `civil`).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// "2026-03-18T10:00:00+01:00" -> seconds since the epoch. Without an offset the time is read as UTC.
pub fn iso_epoch(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let days = days_from_civil(n(0, 4)?, n(5, 7)? as u32, n(8, 10)? as u32);
    let mut t = days * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19).unwrap_or(0);
    if let Some(i) = s.get(19..).and_then(|r| r.find(['+', '-'])).map(|i| i + 19) {
        let offset = n(i + 1, i + 3)? * 3600 + n(i + 4, i + 6)? * 60;
        t -= if &s[i..i + 1] == "+" { offset } else { -offset };
    }
    Some(t)
}

/// Local offset from a local date-time read as UTC, compared with the clock: rounded to 15 minutes, so a
/// sensor updated once a minute and a clock a few seconds off still give the exact offset.
pub fn offset_from_local(local_as_utc: i64, now: i64) -> i64 {
    ((local_as_utc - now) as f64 / 900.0).round() as i64 * 900
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_round_trip() {
        for days in [-1000, 0, 1, 19_000, 20_800, 40_000] {
            let (y, m, d) = civil(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
        assert_eq!(civil(0), (1970, 1, 1));
    }

    #[test]
    fn iso_dates() {
        assert_eq!(iso_epoch("1970-01-02T00:00:00+00:00"), Some(86_400));
        assert_eq!(iso_epoch("1970-01-01T05:00:00+05:00"), Some(0));
        assert_eq!(iso_epoch("1970-01-01T02:00:00"), Some(7200));
        assert_eq!(iso_epoch("not a date"), None);
    }

    #[test]
    fn offset_is_rounded_to_a_quarter_hour() {
        let local = iso_epoch("2026-12-21T22:26:00").unwrap();
        let utc = iso_epoch("2026-12-21T20:26:41+00:00").unwrap();
        assert_eq!(offset_from_local(local, utc), 7200);
        assert_eq!(offset_from_local(local, utc - 30), 7200);
        assert_eq!(offset_from_local(iso_epoch("2026-07-01T03:00:00").unwrap(), iso_epoch("2026-07-01T00:00:10Z").unwrap()), 10_800);
    }
}
