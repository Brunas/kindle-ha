//! Weather forecast page: the next hours (time, sky, temperature curve, precipitation bars), then the next days
//! (sky, highest and lowest temperature, precipitation). Data from HA's `weather/subscribe_forecast`.

use crate::clock::{civil, epoch, iso_epoch};
use crate::config::Page;
use crate::state::State;
use kindle_ui::canvas::{Canvas, Fonts, Weight, BLACK, GRAY, GRAY_BORDER, GRAY_TEXT, WHITE};
use kindle_ui::i18n::fill;
use kindle_ui::widgets::Rect;
use serde_json::Value;

pub const DEFAULT_HOURS: usize = 24;
pub const DEFAULT_DAYS: usize = 7;
/// Radius of the weather icons, the same in the hourly and daily parts.
const ICON_R: f32 = 32.0;

/// One forecast entry.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Point {
    /// Seconds since the epoch; local time read as UTC when `naive`.
    pub t: i64,
    /// The date-time had no offset: it is already local (Meteo.lt daily entries: "2026-12-22T00:00:00").
    pub naive: bool,
    pub condition: String,
    pub temp: Option<f64>,
    pub low: Option<f64>,
    pub precip: Option<f64>,
}

impl Point {
    /// Local time, read as UTC.
    pub fn local(&self, offset: i64) -> i64 {
        if self.naive {
            self.t
        } else {
            self.t + offset
        }
    }
}

/// HA forecast list -> points (entries without a readable `datetime` are skipped).
pub fn parse(v: &Value) -> Vec<Point> {
    let Some(list) = v.as_array() else { return vec![] };
    list.iter()
        .filter_map(|p| {
            let dt = p["datetime"].as_str()?;
            Some(Point {
                t: iso_epoch(dt)?,
                naive: !dt.get(19..).unwrap_or("").contains(['+', '-', 'Z']),
                condition: p["condition"].as_str().unwrap_or("").to_string(),
                temp: p["temperature"].as_f64(),
                low: p["templow"].as_f64(),
                precip: p["precipitation"].as_f64(),
            })
        })
        .collect()
}

/// The next `n` hours, from the current one.
pub fn next_hours(points: &[Point], now: i64, offset: i64, n: usize) -> Vec<&Point> {
    points.iter().filter(|p| p.local(offset) + 3600 > now + offset).take(n).collect()
}

/// The next `n` days, from today.
pub fn next_days(points: &[Point], now: i64, offset: i64, n: usize) -> Vec<&Point> {
    let today = (now + offset).div_euclid(86_400);
    points.iter().filter(|p| p.local(offset).div_euclid(86_400) >= today).take(n).collect()
}

/// "7°", "-3°" (never "-0°").
fn degrees(v: f64) -> String {
    let r = v.round();
    format!("{}°", if r == 0.0 { 0.0 } else { r })
}

/// Cloud with a black outline, filled with `fill`; about 1.7 r wide.
fn cloud(c: &mut Canvas, cx: f32, cy: f32, r: f32, fill: u8) {
    let parts = [(-0.45, 0.15, 0.38), (0.0, -0.12, 0.52), (0.48, 0.12, 0.40)];
    let t = (r * 0.1).max(2.0);
    let (x0, y0, x1, y1) = (cx - 0.45 * r, cy + 0.1 * r, cx + 0.48 * r, cy + 0.53 * r);
    for (pass, extra, color) in [(0, t, BLACK), (1, 0.0, fill)] {
        for (dx, dy, rr) in parts {
            c.disc(cx + dx * r, cy + dy * r, rr * r + extra, color);
        }
        let grow = if pass == 0 { t } else { 0.0 };
        c.rect(x0 as i32, (y0 - grow) as i32, (x1 - x0) as i32, (y1 - y0 + grow) as i32, color);
        if pass == 0 {
            c.rect(x0 as i32, y1 as i32, (x1 - x0) as i32, t as i32, color);
        }
    }
}

fn drops(c: &mut Canvas, cx: f32, cy: f32, r: f32, n: usize) {
    for i in 0..n {
        let x = cx + (i as f32 - (n as f32 - 1.0) / 2.0) * r * 0.32;
        c.line(x + r * 0.08, cy + r * 0.42, x - r * 0.08, cy + r * 0.85, (r * 0.1).max(2.0), BLACK);
    }
}

fn flakes(c: &mut Canvas, cx: f32, cy: f32, r: f32, n: usize) {
    for i in 0..n {
        let (x, y) = (cx + (i as f32 - (n as f32 - 1.0) / 2.0) * r * 0.4, cy + r * 0.66);
        for k in 0..3 {
            let (s, co) = (k as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
            let l = r * 0.16;
            c.line(x - co * l, y - s * l, x + co * l, y + s * l, (r * 0.07).max(1.5), BLACK);
        }
    }
}

/// Weather icon of an HA condition, centered, about 2 r wide.
pub fn icon(c: &mut Canvas, cx: f32, cy: f32, r: f32, condition: &str) {
    let up = cy - r * 0.22;
    match condition {
        "sunny" => c.icon_sun(cx, cy, r, BLACK, WHITE),
        "clear-night" => c.icon_moon(cx, cy, r, BLACK, WHITE),
        "partlycloudy" => {
            c.icon_sun(cx - r * 0.3, cy - r * 0.3, r * 0.68, BLACK, WHITE);
            cloud(c, cx + r * 0.12, cy + r * 0.12, r * 0.78, WHITE);
        }
        "cloudy" => {
            cloud(c, cx + r * 0.25, cy - r * 0.2, r * 0.6, GRAY);
            cloud(c, cx - r * 0.1, cy + r * 0.05, r * 0.8, WHITE);
        }
        "fog" => {
            cloud(c, cx, up, r * 0.8, WHITE);
            for (i, w) in [0.7f32, 0.5].iter().enumerate() {
                let y = cy + r * (0.5 + 0.25 * i as f32);
                c.line(cx - r * w, y, cx + r * w, y, (r * 0.1).max(2.0), BLACK);
            }
        }
        "rainy" => {
            cloud(c, cx, up, r * 0.85, GRAY);
            drops(c, cx, cy, r, 3);
        }
        "pouring" => {
            cloud(c, cx, up, r * 0.85, GRAY_BORDER);
            drops(c, cx, cy, r, 4);
        }
        "snowy" => {
            cloud(c, cx, up, r * 0.85, WHITE);
            flakes(c, cx, cy, r, 3);
        }
        "snowy-rainy" => {
            cloud(c, cx, up, r * 0.85, GRAY);
            flakes(c, cx - r * 0.2, cy, r, 2);
            drops(c, cx + r * 0.45, cy, r, 1);
        }
        "hail" => {
            cloud(c, cx, up, r * 0.85, GRAY);
            for i in 0..3 {
                c.disc(cx + (i as f32 - 1.0) * r * 0.35, cy + r * 0.62 + (i % 2) as f32 * r * 0.18, r * 0.1, BLACK);
            }
        }
        "lightning" | "lightning-rainy" => {
            cloud(c, cx, up, r * 0.85, GRAY_BORDER);
            let p = [(0.12, 0.3), (-0.1, 0.62), (0.1, 0.6), (-0.08, 0.98)];
            for w in p.windows(2) {
                c.line(cx + w[0].0 * r, cy + w[0].1 * r, cx + w[1].0 * r, cy + w[1].1 * r, (r * 0.11).max(2.0), BLACK);
            }
            if condition == "lightning-rainy" {
                drops(c, cx - r * 0.42, cy, r, 1);
                drops(c, cx + r * 0.42, cy, r, 1);
            }
        }
        "windy" | "windy-variant" => {
            for (i, w) in [0.8f32, 0.55, 0.7].iter().enumerate() {
                let y = cy + r * (-0.45 + 0.45 * i as f32);
                c.line(cx - r * 0.8, y, cx - r * 0.8 + 2.0 * r * w, y, (r * 0.11).max(2.0), BLACK);
            }
        }
        "" => {}
        _ => {
            // exceptional, or unknown
            c.line(cx, cy - r * 0.7, cx, cy + r * 0.25, r * 0.16, BLACK);
            c.disc(cx, cy + r * 0.62, r * 0.11, BLACK);
        }
    }
}

/// Draws the forecast of `page` in `area`.
pub fn draw(c: &mut Canvas, f: &mut Fonts, s: &State, page: &Page, area: Rect) {
    let Some(entity) = page.forecast.as_deref() else { return };
    // Taken before the warnings: they cost the temperature curve its height, not the days
    let days_h = (area.3 * 40 / 100).min(230);
    let (x, y, w, h) = page.warnings.as_deref().map(|e| crate::warnings::draw(c, f, s, e, area)).unwrap_or(area);
    let get = |kind: &str| s.forecasts.get(&(entity.to_string(), kind.to_string()));
    let (now, offset) = (epoch(), s.offset);
    let hours = get("hourly").map(|p| next_hours(p, now, offset, page.hours.unwrap_or(DEFAULT_HOURS))).unwrap_or_default();
    let days = get("daily").map(|p| next_days(p, now, offset, page.days.unwrap_or(DEFAULT_DAYS))).unwrap_or_default();
    if hours.is_empty() && days.is_empty() {
        c.text_center(f, Weight::Regular, 22.0, x + w / 2, y + h / 2, s.t.forecast_waiting, GRAY_TEXT);
        return;
    }
    let split = if days.is_empty() {
        y + h
    } else if hours.is_empty() {
        y
    } else {
        // The daily row needs about 210 px: a tall (portrait) page gives the rest to the hourly part
        y + h - days_h
    };
    if !hours.is_empty() {
        hourly(c, f, s, &hours, (x, y, w, split - y));
    }
    if !days.is_empty() {
        if !hours.is_empty() {
            c.rect(x, split, w, 1, GRAY_BORDER);
        }
        daily(c, f, s, &days, (x, split + 8, w, y + h - split - 8));
    }
}

fn hourly(c: &mut Canvas, f: &mut Fonts, s: &State, hours: &[&Point], area: Rect) {
    let (x, y, w, h) = area;
    let n = hours.len();
    let step = w as f32 / n as f32;
    let cx = |i: usize| x as f32 + step * (i as f32 + 0.5);
    let every = n.div_ceil(8).max(1);
    // rows: time, icon, curve, bars, caption
    let (time_y, icon_y) = (y + 22, y + 64);
    let (curve_top, curve_bottom) = (y + 130, y + h - 92);
    let (bars_top, bars_bottom) = (y + h - 76, y + h - 30);
    let temps: Vec<f64> = hours.iter().filter_map(|p| p.temp).collect();
    let (lo, hi) = temps.iter().fold((f64::MAX, f64::MIN), |(a, b), t| (a.min(*t), b.max(*t)));
    let span = (hi - lo).max(4.0);
    let mid = (hi + lo) / 2.0;
    let ty = |t: f64| curve_bottom as f32 - ((t - (mid - span / 2.0)) / span) as f32 * (curve_bottom - curve_top) as f32;
    if lo < 0.0 && hi > 0.0 {
        let zy = ty(0.0);
        let mut px = x as f32;
        while px < (x + w) as f32 {
            c.line(px, zy, px + 6.0, zy, 1.5, GRAY_BORDER);
            px += 14.0;
        }
    }
    let pts: Vec<Option<(f32, f32)>> = hours.iter().enumerate().map(|(i, p)| p.temp.map(|t| (cx(i), ty(t)))).collect();
    for wnd in pts.windows(2) {
        if let (Some(a), Some(b)) = (wnd[0], wnd[1]) {
            c.line(a.0, a.1, b.0, b.1, 3.0, BLACK);
        }
    }
    let scale = hours.iter().filter_map(|p| p.precip).fold(2.0f64, f64::max);
    c.rect(x, bars_bottom, w, 1, GRAY_BORDER);
    let mut total = 0.0;
    for (i, p) in hours.iter().enumerate() {
        let mm = p.precip.unwrap_or(0.0);
        total += mm;
        if mm > 0.0 {
            let bh = ((mm / scale) as f32 * (bars_bottom - bars_top) as f32).max(3.0) as i32;
            c.rect((cx(i) - step / 2.0 + 3.0) as i32, bars_bottom - bh, (step - 6.0) as i32, bh, GRAY_BORDER);
        }
        if i % every != 0 {
            continue;
        }
        let local = p.local(s.offset).rem_euclid(86_400);
        c.text_center(f, Weight::Regular, 17.0, cx(i) as i32, time_y, &format!("{:02}:00", local / 3600), GRAY_TEXT);
        icon(c, cx(i), icon_y as f32, ICON_R, &p.condition);
        if let (Some((px, py)), Some(t)) = (pts[i], p.temp) {
            c.disc(px, py, 5.0, BLACK);
            c.text_center(f, Weight::SemiBold, 21.0, px as i32, py as i32 - 12, &degrees(t), BLACK);
        }
    }
    let hrs = n.to_string();
    let caption = if total >= 0.05 {
        fill(s.t.precip_total, &[("h", &hrs), ("mm", &s.t.decimal(crate::state::number(total, Some(1))))])
    } else {
        fill(s.t.no_precip, &[("h", &hrs)])
    };
    c.text(f, Weight::Regular, 15.0, x, y + h - 8, &caption, GRAY_TEXT);
}

fn daily(c: &mut Canvas, f: &mut Fonts, s: &State, days: &[&Point], area: Rect) {
    let (x, y, w, _h) = area;
    let col = w as f32 / days.len() as f32;
    let today = (epoch() + s.offset).div_euclid(86_400);
    for (i, p) in days.iter().enumerate() {
        let cx = (x as f32 + col * (i as f32 + 0.5)) as i32;
        let day = p.local(s.offset).div_euclid(86_400);
        let label =
            if day == today { s.t.today.to_string() } else { format!("{} {}", s.t.days_short[day.rem_euclid(7) as usize], civil(day).2) };
        c.text_center(f, Weight::SemiBold, 19.0, cx, y + 22, &label, BLACK);
        icon(c, cx as f32, (y + 66) as f32, ICON_R, &p.condition);
        if let Some(t) = p.temp {
            c.text_center(f, Weight::Regular, 30.0, cx, y + 138, &degrees(t), BLACK);
        }
        if let Some(t) = p.low {
            c.text_center(f, Weight::Regular, 21.0, cx, y + 168, &degrees(t), GRAY_TEXT);
        }
        if let Some(mm) = p.precip.filter(|mm| *mm >= 0.1) {
            c.text_center(
                f,
                Weight::Regular,
                16.0,
                cx,
                y + 196,
                &format!("{} mm", s.t.decimal(crate::state::number(mm, Some(1)))),
                GRAY_TEXT,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_hourly_utc_and_daily_local_entries() {
        let p = parse(&json!([
            {"datetime": "2026-12-21T22:00:00+00:00", "condition": "cloudy", "temperature": 2.1, "precipitation": 0.4},
            {"datetime": "2026-12-22T00:00:00", "condition": "rainy", "temperature": 3.7, "templow": 1.6},
            {"condition": "sunny"}
        ]));
        assert_eq!(p.len(), 2);
        assert!(!p[0].naive && p[1].naive);
        assert_eq!((p[1].temp, p[1].low, p[0].precip), (Some(3.7), Some(1.6), Some(0.4)));
        // 22:00 UTC is midnight in Vilnius in winter
        assert_eq!(p[0].local(7200), p[1].t);
        assert!(parse(&Value::Null).is_empty());
    }

    #[test]
    fn selects_from_the_current_hour_and_today() {
        let hour = |h: i64| Point { t: 1_800_000_000 + h * 3600, ..Default::default() };
        let hours: Vec<Point> = (0..48).map(hour).collect();
        let now = 1_800_000_000 + 5 * 3600 + 1200; // 20 minutes into hour 5
        let next = next_hours(&hours, now, 7200, 24);
        assert_eq!((next.len(), next[0].t), (24, hour(5).t));
        let day0 = iso_epoch("2026-12-21T00:00:00").unwrap();
        let days: Vec<Point> = (0..8).map(|d| Point { t: day0 + d * 86_400, naive: true, ..Default::default() }).collect();
        // 23:30 in Vilnius on the 22nd = 21:30 UTC
        let now = iso_epoch("2026-12-22T21:30:00+00:00").unwrap();
        let next = next_days(&days, now, 7200, 7);
        assert_eq!((next.len(), next[0].t), (7, day0 + 86_400));
    }

    #[test]
    fn degrees_have_no_negative_zero() {
        assert_eq!((degrees(-0.3), degrees(2.5), degrees(-3.6)), ("0°".to_string(), "3°".to_string(), "-4°".to_string()));
    }

    #[test]
    fn every_condition_draws_inside_its_box() {
        let screen = kindle_ui::screen::Screen::new(kindle_ui::screen::Model::Paperwhite2, true);
        for cond in [
            "sunny",
            "clear-night",
            "partlycloudy",
            "cloudy",
            "fog",
            "rainy",
            "pouring",
            "snowy",
            "snowy-rainy",
            "hail",
            "lightning",
            "lightning-rainy",
            "windy",
            "exceptional",
        ] {
            let mut c = Canvas::new(&screen);
            c.clear(WHITE);
            icon(&mut c, 100.0, 100.0, 26.0, cond);
            let ink: Vec<(usize, usize)> =
                (0..200).flat_map(|y| (0..200).map(move |x| (x, y))).filter(|&(x, y)| c.px[y * c.w + x] != WHITE).collect();
            assert!(!ink.is_empty(), "{} draws nothing", cond);
            assert!(ink.iter().all(|&(x, y)| (68..=132).contains(&x) && (68..=132).contains(&y)), "{} overflows", cond);
        }
    }
}
