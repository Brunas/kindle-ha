//! The shared visual vocabulary, taken from the living-room panel.
//!
//! Rules: crisp rectangles with 2 px borders; black = active, selected or main action; gray = nothing to report;
//! targets of at least 80 px (≈ 9.6 mm at 212 dpi); one band at a time. Every size is a Paperwhite 2 size passed
//! through `Screen::u()`.

use crate::canvas::{Canvas, Fonts, Weight, BLACK, GRAY, GRAY_LIGHT, GRAY_TEXT, WHITE};
use crate::screen::Screen;

/// Side margin.
pub fn margin(s: &Screen) -> i32 {
    s.u(32)
}

/// Height of a button or an action tile.
pub fn button_height(s: &Screen) -> i32 {
    s.u(80)
}

/// Header: semibold title, gray subtitle.
pub fn header(c: &mut Canvas, f: &mut Fonts, s: &Screen, title: &str, subtitle: &str) {
    c.text(f, Weight::SemiBold, s.uf(28.0), margin(s), s.u(54), title, BLACK);
    c.text(f, Weight::Regular, s.uf(16.0), margin(s), s.u(80), subtitle, GRAY_TEXT);
}

/// Small top-right notice ("HA disconnected"…).
pub fn notice(c: &mut Canvas, f: &mut Fonts, s: &Screen, text: &str) {
    c.text_right(f, Weight::Regular, s.uf(16.0), c.w as i32 - margin(s), s.u(54), text, BLACK);
}

/// Full-width black band with an icon, a title and a detail, when there is something to say.
/// Returns the center of the icon, for the caller to draw it.
pub fn band(c: &mut Canvas, f: &mut Fonts, s: &Screen, y: i32, title: &str, detail: &str) -> (f32, f32) {
    let (x, w, h) = (margin(s), c.w as i32 - 2 * margin(s), s.u(80));
    c.rect(x, y, w, h, BLACK);
    c.rect(x, y, 6, h, WHITE);
    c.text(f, Weight::SemiBold, s.uf(20.0), x + s.u(66), y + s.u(36), title, WHITE);
    c.text(f, Weight::Regular, s.uf(16.0), x + s.u(66), y + s.u(62), detail, GRAY_LIGHT);
    ((x + s.u(36)) as f32, (y + h / 2) as f32)
}

/// Quiet gray band: nothing to report.
pub fn band_quiet(c: &mut Canvas, f: &mut Fonts, s: &Screen, y: i32, text: &str) {
    let (x, w, h) = (margin(s), c.w as i32 - 2 * margin(s), s.u(80));
    c.rect(x, y, w, h, GRAY);
    c.text(f, Weight::Regular, s.uf(18.0), x + 20, y + h / 2 + s.u(7), text, GRAY_TEXT);
}

/// Button frame: 2 px bordered rectangle, black if main, active or pressed.
/// Returns (background, ink) to draw the content.
pub fn button(c: &mut Canvas, s: &Screen, x: i32, y: i32, w: i32, black: bool) -> (u8, u8) {
    let (bg, ink) = if black { (BLACK, WHITE) } else { (WHITE, BLACK) };
    let h = button_height(s);
    c.rect(x, y, w, h, bg);
    c.frame(x, y, w, h, 2, BLACK);
    (bg, ink)
}

/// Button with a centered label.
#[allow(clippy::too_many_arguments)]
pub fn button_text(c: &mut Canvas, f: &mut Fonts, s: &Screen, x: i32, y: i32, w: i32, text: &str, black: bool) {
    let (_, ink) = button(c, s, x, y, w, black);
    let weight = if black { Weight::SemiBold } else { Weight::Regular };
    c.text_center(f, weight, s.uf(22.0), x + w / 2, y + button_height(s) / 2 + s.u(8), text, ink);
}

/// Icon drawing callback: `(canvas, cx, cy, ink, background)`.
pub type Icon<'a> = &'a dyn Fn(&mut Canvas, f32, f32, u8, u8);

/// Action tile: icon on the left, title, one line of explanation; black when active.
#[allow(clippy::too_many_arguments)]
pub fn action_tile(c: &mut Canvas, f: &mut Fonts, s: &Screen, x: i32, y: i32, w: i32, title: &str, detail: &str, active: bool, icon: Icon) {
    let (bg, ink) = button(c, s, x, y, w, active);
    let sub = if active { GRAY_LIGHT } else { GRAY_TEXT };
    icon(c, (x + s.u(30)) as f32, (y + button_height(s) / 2) as f32, ink, bg);
    c.text(f, Weight::SemiBold, s.uf(20.0), x + s.u(58), y + s.u(36), title, ink);
    c.text(f, Weight::Regular, s.uf(14.0), x + s.u(58), y + s.u(60), detail, sub);
}

/// Gray information tile: small name, big value, bottom line.
#[allow(clippy::too_many_arguments)]
pub fn info_tile(c: &mut Canvas, f: &mut Fonts, s: &Screen, x: i32, y: i32, w: i32, name: &str, value: &str, bottom: &str) {
    c.rect(x, y, w, s.u(104), GRAY);
    c.text(f, Weight::Regular, s.uf(16.0), x + s.u(16), y + s.u(28), name, GRAY_TEXT);
    c.text(f, Weight::Regular, s.uf(32.0), x + s.u(16), y + s.u(68), value, BLACK);
    c.text(f, Weight::Regular, s.uf(14.0), x + s.u(16), y + s.u(92), bottom, GRAY_TEXT);
}

/// Footer note (build number, help).
pub fn footer(c: &mut Canvas, f: &mut Fonts, s: &Screen, text: &str) {
    c.text(f, Weight::Regular, s.uf(14.0), margin(s), c.h as i32 - s.u(18), text, GRAY_TEXT);
}

/// Shortens a text that is too long, with "…".
pub fn ellipsize(t: &str, n: usize) -> String {
    if t.chars().count() > n {
        format!("{}…", t.chars().take(n - 1).collect::<String>())
    } else {
        t.to_string()
    }
}

/// A rectangle: (x, y, width, height).
pub type Rect = (i32, i32, i32, i32);

/// Is (x, y) inside the rectangle?
pub fn inside(r: Rect, x: i32, y: i32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

/// Line icons. `r` = half height in pixels of this screen.
pub mod icons {
    use crate::canvas::Canvas;

    pub fn play(c: &mut Canvas, cx: f32, cy: f32, r: f32, ink: u8) {
        let n = (r * 1.6) as i32;
        for k in 0..n {
            let x = cx - r * 0.6 + k as f32;
            let h = r * (1.0 - k as f32 / n as f32);
            c.line(x, cy - h, x, cy + h, 1.4, ink);
        }
    }

    pub fn pause(c: &mut Canvas, cx: f32, cy: f32, r: f32, ink: u8) {
        c.rect((cx - r * 0.7) as i32, (cy - r) as i32, (r * 0.5) as i32, (r * 2.0) as i32, ink);
        c.rect((cx + r * 0.2) as i32, (cy - r) as i32, (r * 0.5) as i32, (r * 2.0) as i32, ink);
    }

    /// Previous track (`dir` = -1) or next track (`dir` = 1).
    pub fn track(c: &mut Canvas, cx: f32, cy: f32, r: f32, dir: f32, ink: u8) {
        let n = (r * 1.4) as i32;
        for k in 0..n {
            let x = cx - dir * r * 0.6 + dir * k as f32;
            let h = r * (1.0 - k as f32 / n as f32);
            c.line(x, cy - h, x, cy + h, 1.4, ink);
        }
        let xb = cx + dir * r * 0.85;
        c.rect((xb - 2.0) as i32, (cy - r) as i32, 4, (r * 2.0) as i32, ink);
    }

    pub fn headphones(c: &mut Canvas, cx: f32, cy: f32, r: f32, ink: u8) {
        let mut prev: Option<(f32, f32)> = None;
        for k in 0..=12 {
            let a = std::f32::consts::PI * (1.0 + k as f32 / 12.0);
            let pt = (cx + r * a.cos(), cy + 2.0 + r * a.sin());
            if let Some(q) = prev {
                c.line(q.0, q.1, pt.0, pt.1, 3.0, ink);
            }
            prev = Some(pt);
        }
        c.rect((cx - r - 3.0) as i32, (cy + 1.0) as i32, 7, (r * 0.9) as i32, ink);
        c.rect((cx + r - 4.0) as i32, (cy + 1.0) as i32, 7, (r * 0.9) as i32, ink);
    }

    /// Smart speaker.
    pub fn speaker(c: &mut Canvas, cx: f32, cy: f32, r: f32, ink: u8, bg: u8) {
        c.rounded_rect((cx - r * 0.85) as i32, (cy - r) as i32, (r * 1.7) as i32, (r * 2.0) as i32, (r * 0.6) as i32, ink, None);
        for k in 0..3 {
            c.rect((cx - r * 0.45) as i32, (cy - r * 0.45 + r * 0.45 * k as f32) as i32, (r * 0.9) as i32, 2, bg);
        }
    }

    /// Minus or plus.
    pub fn minus_plus(c: &mut Canvas, cx: f32, cy: f32, r: f32, plus: bool, ink: u8) {
        c.line(cx - r, cy, cx + r, cy, 5.0, ink);
        if plus {
            c.line(cx, cy - r, cx, cy + r, 5.0, ink);
        }
    }

    /// Microphone: capsule, cradle, stand.
    pub fn mic(c: &mut Canvas, cx: f32, cy: f32, r: f32, ink: u8) {
        let (wc, hc) = (r * 0.7, r * 1.15);
        c.rounded_rect((cx - wc / 2.0) as i32, (cy - r) as i32, wc as i32, hc as i32, (wc / 2.0) as i32, ink, None);
        let (ra, ya) = (r * 0.62, cy - r + hc * 0.55);
        let mut prev: Option<(f32, f32)> = None;
        for k in 0..=12 {
            let a = std::f32::consts::PI * (k as f32 / 12.0);
            let pt = (cx + ra * a.cos(), ya + ra * a.sin());
            if let Some(q) = prev {
                c.line(q.0, q.1, pt.0, pt.1, 3.0, ink);
            }
            prev = Some(pt);
        }
        c.line(cx, ya + ra, cx, cy + r * 0.85, 3.0, ink);
        c.line(cx - r * 0.35, cy + r * 0.85, cx + r * 0.35, cy + r * 0.85, 3.0, ink);
    }

    /// Beamed eighth notes.
    pub fn note(c: &mut Canvas, cx: f32, cy: f32, r: f32, ink: u8) {
        let (left, right) = (cx - r * 0.55, cx + r * 0.65);
        let (bottom_l, bottom_r, top) = (cy + r * 0.7, cy + r * 0.5, cy - r * 0.85);
        let rh = r * 0.32;
        c.disc(left - rh * 0.8, bottom_l, rh, ink);
        c.disc(right - rh * 0.8, bottom_r, rh, ink);
        let t = (r * 0.14).max(2.0);
        c.line(left, bottom_l, left, top + r * 0.2, t, ink);
        c.line(right, bottom_r, right, top, t, ink);
        for k in 0..3 {
            let dy = k as f32 * t * 0.8;
            c.line(left, top + r * 0.2 + dy, right, top + dy, t, ink);
        }
    }

    /// House: roof, walls, door.
    pub fn house(c: &mut Canvas, cx: f32, cy: f32, r: f32, ink: u8) {
        let t = (r * 0.16).max(3.0);
        let (left, right, top, eaves, bottom) = (cx - r * 0.75, cx + r * 0.75, cy - r * 0.9, cy - r * 0.1, cy + r * 0.85);
        c.line(cx - r, eaves + r * 0.1, cx, top, t, ink);
        c.line(cx, top, cx + r, eaves + r * 0.1, t, ink);
        c.line(left, eaves, left, bottom, t, ink);
        c.line(right, eaves, right, bottom, t, ink);
        c.line(left, bottom, right, bottom, t, ink);
        c.rect((cx - r * 0.2) as i32, (cy + r * 0.25) as i32, (r * 0.4) as i32, (r * 0.6) as i32, ink);
    }
}
