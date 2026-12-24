//! Weather warnings above the forecast: one box each with what, when and the description; severe ones are black.
//! Read from the `alerts` attribute of a binary sensor (the Meteo.lt integration of Brunas), a list of objects with
//! `headline`, `description`, `severity`, `start` and `end`.

use crate::clock::{epoch, iso_epoch};
use crate::state::State;
use crate::texts::Texts;
use kindle_ui::canvas::{Canvas, Fonts, Weight, BLACK, GRAY_LIGHT, GRAY_TEXT, WHITE};
use kindle_ui::i18n::fill;
use kindle_ui::widgets::Rect;
use serde_json::Value;

const BOX_H: i32 = 52;
const GAP: i32 = 8;
const NAME: f32 = 19.0;
const DETAIL: f32 = 15.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    pub name: String,
    pub description: String,
    pub severe: bool,
    pub start: Option<i64>,
    pub end: Option<i64>,
}

/// Warnings of the list that are not over, severe ones first, then by start.
pub fn parse(list: &Value, now: i64) -> Vec<Warning> {
    let mut all: Vec<Warning> = vec![];
    for a in list.as_array().into_iter().flatten() {
        let text = |k: &str| a[k].as_str().unwrap_or("").trim().trim_end_matches('.').to_string();
        // "Fog: county A, county B": the entity is already about one place
        let headline = text("headline");
        let name = headline.split(':').next().unwrap_or("").trim().to_string();
        let mut w = Warning {
            name,
            description: text("description"),
            severe: matches!(a["severity"].as_str(), Some("High" | "Severe" | "Extreme")),
            start: a["start"].as_str().and_then(iso_epoch),
            end: a["end"].as_str().and_then(iso_epoch),
        };
        if w.name.is_empty() {
            w.name = std::mem::take(&mut w.description);
        }
        if w.name.to_lowercase() == w.description.to_lowercase() {
            w.description.clear();
        }
        // The list repeats a warning for every hour of the forecast it covers
        if !w.name.is_empty() && w.end.map(|e| e > now).unwrap_or(true) && !all.contains(&w) {
            all.push(w);
        }
    }
    all.sort_by_key(|w| (!w.severe, w.start));
    all
}

/// "until 06:00" once it has started, else "22:00 – Fri 06:00"; the day is named unless it is today.
fn when(t: &Texts, w: &Warning, now: i64, offset: i64) -> String {
    let day = |e: i64| (e + offset).div_euclid(86_400);
    let time = |e: i64, known: i64| {
        let local = (e + offset).rem_euclid(86_400);
        let hm = format!("{:02}:{:02}", local / 3600, local % 3600 / 60);
        if day(e) == known {
            hm
        } else {
            format!("{} {}", t.day_inline(day(e)), hm)
        }
    };
    let today = day(now);
    match (w.start.filter(|s| *s > now), w.end) {
        (Some(s), Some(e)) => format!("{} – {}", time(s, today), time(e, day(s))),
        (Some(s), None) => fill(t.from, &[("t", &time(s, today))]),
        (None, Some(e)) => fill(t.until, &[("t", &time(e, today))]),
        (None, None) => String::new(),
    }
}

/// Triangle with an exclamation mark, 26 px wide, centered.
fn sign(c: &mut Canvas, cx: f32, cy: f32, ink: u8) {
    let p = [(cx, cy - 11.0), (cx + 13.0, cy + 11.0), (cx - 13.0, cy + 11.0)];
    for i in 0..3 {
        let (a, b) = (p[i], p[(i + 1) % 3]);
        c.line(a.0, a.1, b.0, b.1, 2.5, ink);
    }
    c.line(cx, cy - 3.5, cx, cy + 3.0, 2.5, ink);
    c.disc(cx, cy + 7.0, 1.7, ink);
}

/// Draws the warnings of `entity` at the top of `area` and returns the area left below them.
pub fn draw(c: &mut Canvas, f: &mut Fonts, s: &State, entity: &str, area: Rect) -> Rect {
    // An unavailable entity keeps its last attributes in `State`
    if s.raw(entity, None) != "on" {
        return area;
    }
    let now = epoch();
    let list = s.attributes.get(entity).map(|a| parse(&a["alerts"], now)).unwrap_or_default();
    draw_list(c, f, s.t, &list, now, s.offset, area)
}

fn draw_list(c: &mut Canvas, f: &mut Fonts, t: &Texts, list: &[Warning], now: i64, offset: i64, area: Rect) -> Rect {
    let (x, y, w, h) = area;
    if list.is_empty() {
        return area;
    }
    let (per_row, rows) = if crate::draw::is_portrait() { (1, 4) } else { (3, 1) };
    let shown = &list[..list.len().min(per_row * rows)];
    let mut top = y;
    for (r, row) in shown.chunks(per_row).enumerate() {
        let n = row.len() as i32;
        let left = |i: usize| x + i as i32 * (w + GAP) / n;
        for (i, warning) in row.iter().enumerate() {
            let last = r * per_row + i + 1 == shown.len();
            let hidden = if last { list.len() - shown.len() } else { 0 };
            warning_box(c, f, warning, &when(t, warning, now, offset), hidden, (left(i), top, left(i + 1) - GAP - left(i), BOX_H));
        }
        top += BOX_H + GAP;
    }
    (x, top, w, h - (top - y))
}

fn warning_box(c: &mut Canvas, f: &mut Fonts, warning: &Warning, when: &str, hidden: usize, r: Rect) {
    let (x, y, w, h) = r;
    let (bg, ink, sub) = if warning.severe { (BLACK, WHITE, GRAY_LIGHT) } else { (WHITE, BLACK, GRAY_TEXT) };
    c.rect(x, y, w, h, bg);
    c.frame(x, y, w, h, 2, BLACK);
    sign(c, (x + 28) as f32, (y + h / 2) as f32, ink);
    let left = x + 52;
    let mut room = w - 52 - 12;
    if hidden > 0 {
        let more = format!("+{}", hidden);
        c.text_right(f, Weight::SemiBold, NAME, x + w - 12, y + h / 2 + 7, &more, ink);
        room -= f.width(Weight::SemiBold, NAME, &more) + 12;
    }
    let name = f.fit(Weight::SemiBold, NAME, &warning.name, room);
    c.text(f, Weight::SemiBold, NAME, left, y + 22, &name, ink);
    let detail: Vec<&str> = [when, warning.description.as_str()].into_iter().filter(|p| !p.is_empty()).collect();
    let detail = f.fit(Weight::Regular, DETAIL, &detail.join(" · "), room);
    c.text(f, Weight::Regular, DETAIL, left, y + 42, &detail, sub);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texts::texts;
    use kindle_ui::i18n::Lang;
    use serde_json::json;

    const OFFSET: i64 = 7200;

    fn at(s: &str) -> i64 {
        iso_epoch(s).unwrap()
    }

    fn fog(start: &str, end: &str, hour: &str) -> Value {
        json!({"headline": "Rūkas: Utenos apskritis, Vilniaus apskritis", "description": "Vietomis rūkas.", "severity": "Moderate",
               "start": start, "end": end, "forecast_time": hour})
    }

    #[test]
    fn repeated_and_finished_warnings_are_left_out() {
        let (a, b) = ("2026-12-24T20:00:00+00:00", "2026-12-25T04:00:00+00:00");
        let list = json!([
            fog("2026-12-25T13:30:00+00:00", "2026-12-25T18:00:00+00:00", "13"),
            fog(a, b, "20"),
            fog(a, b, "21"),
            {"headline": "Vėjas", "description": "vėjas", "severity": "Severe", "start": "2026-12-25T15:00:00+00:00", "end": "2026-12-25T18:00:00+00:00"},
            {"headline": "", "description": ""}
        ]);
        let w = parse(&list, at("2026-12-24T21:00:00+00:00"));
        let names: Vec<(&str, &str)> = w.iter().map(|w| (w.name.as_str(), w.description.as_str())).collect();
        assert_eq!(names, [("Vėjas", ""), ("Rūkas", "Vietomis rūkas"), ("Rūkas", "Vietomis rūkas")]);
        assert!(w[0].severe && !w[1].severe && w[1].start < w[2].start);
        assert_eq!(parse(&list, at(b)).len(), 2);
        assert!(parse(&Value::Null, 0).is_empty());
    }

    #[test]
    fn the_day_is_named_unless_it_is_today() {
        let w = &parse(&json!([fog("2026-12-24T20:00:00+00:00", "2026-12-25T04:00:00+00:00", "")]), 0)[0];
        let read = |lang, now| when(texts(lang), w, at(now), OFFSET);
        assert_eq!(read(Lang::Lt, "2026-12-24T19:00:00+00:00"), "22:00 – penkt. 06:00");
        assert_eq!(read(Lang::Lt, "2026-12-24T20:00:00+00:00"), "iki penkt. 06:00");
        // Midnight in Vilnius
        assert_eq!(read(Lang::Lt, "2026-12-24T22:00:00+00:00"), "iki 06:00");
        assert_eq!(read(Lang::En, "2026-12-23T12:00:00+00:00"), "Thu 22:00 – Fri 06:00");
        assert_eq!(when(texts(Lang::En), &Warning { end: None, ..w.clone() }, at("2026-12-24T19:00:00+00:00"), OFFSET), "from 22:00");
    }

    #[test]
    fn the_forecast_gets_the_room_the_warnings_leave() {
        let screen = kindle_ui::screen::Screen::new(kindle_ui::screen::Model::Paperwhite2, true);
        let (mut c, mut f) = (Canvas::new(&screen), Fonts::load());
        let area = (20, 108, 984, 558);
        let one = Warning { name: "Rūkas".into(), description: String::new(), severe: false, start: None, end: None };
        let mut left = |n: usize, portrait: bool| {
            crate::draw::set_portrait(portrait);
            draw_list(&mut c, &mut f, texts(Lang::Lt), &vec![one.clone(); n], 0, 0, area)
        };
        assert_eq!(left(0, false), area);
        let row = BOX_H + GAP;
        assert_eq!(left(1, false), (20, 108 + row, 984, 558 - row));
        assert_eq!(left(5, false), left(1, false));
        assert_eq!(left(2, true).1, 108 + 2 * row);
        assert_eq!(left(9, true).1, 108 + 4 * row);
        crate::draw::set_portrait(false);
    }
}
