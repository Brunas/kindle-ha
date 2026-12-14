//! Drawing of the home panel. Fixed geometry: Paperwhite 2 in landscape (1024 × 758), 8 px grid. On a Kindle
//! Touch the same frame is downscaled by `kindle_ui::display`.

use crate::clock::{epoch, iso_epoch};
use crate::state::{Action, Cta, Icon, State, View};
use crate::{BUILD, SENT_HIGHLIGHT, SUB_SCREEN_TIMEOUT};
use kindle_ui::canvas::{Canvas, Fonts, Weight, BLACK, GRAY, GRAY_BORDER, GRAY_DARK, GRAY_LIGHT, GRAY_TEXT, WHITE};
use kindle_ui::i18n::fill;
use kindle_ui::widgets::Rect;
use serde_json::Value;

pub const W: i32 = 1024;
pub const MARGIN: i32 = 32;
pub const RIGHT: i32 = W - MARGIN;
pub const Y_BAND: i32 = 100;
pub const H_BAND: i32 = 80;
/// Action button on the right of the band.
pub const W_CTA: i32 = 200;
pub const Y_ROOMS: i32 = 196;
pub const H_ROOM: i32 = 104;
/// Actions: one grid of 4 columns.
pub const Y_ACTIONS: i32 = 452;
/// 80 px tile + 12 px gap.
pub const ACTIONS_STEP: i32 = 92;
/// ≈ 9.6 mm on the Kindle screen.
pub const H_BUTTON: i32 = 80;
/// 4-column grid, shared by rooms and actions.
pub const W_TILE: i32 = (RIGHT - MARGIN - 3 * 8) / 4;
/// Roof window screen: weather strip, one ▲ / ■ / ▼ row per target, Back.
const Y_WINDOWS_WEATHER: i32 = 100;
pub const Y_WINDOW_ROWS: [i32; 2] = [220, 370];
pub const H_WINDOW_ROW: i32 = 100;
const X_WINDOW_BUTTONS: i32 = MARGIN + 290;
/// Back button of the sub-screens.
pub const Y_BACK: i32 = 656;
// Fireplace screen
pub const Y_FIRE_BAND: i32 = 100;
const H_FIRE_BAND: i32 = 80;
pub const W_FIRE_BUTTON: i32 = 250;
pub const H_FIRE_BUTTON: i32 = 56;
const Y_FIRE_TEMPS: i32 = 230;
const Y_BARS: [i32; 2] = [248, 478];
const Y_SKY: i32 = 512;
const Y_HOURS: i32 = 564;
// Set point screen
pub const Y_PLUS_MINUS: i32 = 230;
pub const H_PLUS_MINUS: i32 = 160;
pub const W_PLUS_MINUS: i32 = 200;
pub const Y_CONFIRM: i32 = 600;

/// Room tile k -> rectangle (4 columns).
pub fn room_rect(i: usize) -> Rect {
    (MARGIN + (i as i32 % 4) * (W_TILE + 8), Y_ROOMS + (i as i32 / 4) * (H_ROOM + 8), W_TILE, H_ROOM)
}

/// Action tile k -> rectangle.
pub fn action_rect(k: usize) -> Rect {
    (MARGIN + (k % 4) as i32 * (W_TILE + 8), Y_ACTIONS + (k / 4) as i32 * ACTIONS_STEP, W_TILE, H_BUTTON)
}

/// Position and width of button b (0 ▲, 1 ■, 2 ▼) of a roof window row; Stop is narrower.
pub fn window_button(b: usize) -> (i32, i32) {
    let w = RIGHT - X_WINDOW_BUTTONS;
    let (wide, narrow) = ((w - 16) * 38 / 100, (w - 16) - 2 * ((w - 16) * 38 / 100));
    match b {
        0 => (X_WINDOW_BUTTONS, wide),
        1 => (X_WINDOW_BUTTONS + wide + 8, narrow),
        _ => (RIGHT - wide, wide),
    }
}

/// Cancel / confirm buttons of the confirmation screens: (cancel rect, confirm rect).
pub fn confirm_rects() -> (Rect, Rect) {
    let w = (RIGHT - MARGIN - 32) / 2;
    ((MARGIN, Y_CONFIRM, w, H_BUTTON), (RIGHT - w, Y_CONFIRM, w, H_BUTTON))
}

pub fn back_rect() -> Rect {
    (MARGIN, Y_BACK, RIGHT - MARGIN, H_BUTTON)
}

pub fn fire_button_rect() -> Rect {
    (RIGHT - 12 - W_FIRE_BUTTON, Y_FIRE_BAND + 12, W_FIRE_BUTTON, H_FIRE_BUTTON)
}

pub fn cta_rect() -> Rect {
    (RIGHT - W_CTA, Y_BAND, W_CTA, H_BAND)
}

/// Room tile (one model): name + heating icon, current temperature, set point + humidity or air.
#[allow(clippy::too_many_arguments)]
fn room_tile(c: &mut Canvas, f: &mut Fonts, x: i32, y: i32, w: i32, name: &str, temp: Option<String>, bottom: &str, heating: bool) {
    c.rect(x, y, w, H_ROOM, GRAY);
    c.text(f, Weight::Regular, 16.0, x + 16, y + 28, name, GRAY_TEXT);
    if heating {
        c.icon_heat(x + w - 38, y + 10, 22.0, BLACK);
    }
    c.text(f, Weight::Regular, 32.0, x + 16, y + 68, &temp.unwrap_or_else(|| "–".into()), BLACK);
    c.text(f, Weight::Regular, 14.0, x + 16, y + 92, bottom, GRAY_TEXT);
}

/// Action tile (one room wide): icon, title, detail; black when active.
#[allow(clippy::too_many_arguments)]
fn action_tile(
    c: &mut Canvas,
    f: &mut Fonts,
    k: usize,
    title: &str,
    detail: &str,
    active: bool,
    icon: &dyn Fn(&mut Canvas, f32, f32, u8, u8),
) {
    let (x, y, w, h) = action_rect(k);
    let (bg, ink, sub) = if active { (BLACK, WHITE, GRAY_LIGHT) } else { (WHITE, BLACK, GRAY_TEXT) };
    c.rect(x, y, w, h, bg);
    c.frame(x, y, w, h, 2, BLACK);
    icon(c, (x + 30) as f32, (y + h / 2) as f32, ink, bg);
    c.text(f, Weight::SemiBold, 20.0, x + 58, y + 36, title, ink);
    c.text(f, Weight::Regular, 14.0, x + 58, y + 60, detail, sub);
}

/// Padlock: body with a keyhole, shackle closed or open (right side raised).
fn icon_lock(c: &mut Canvas, cx: f32, cy: f32, ink: u8, bg: u8, open: bool) {
    c.rect((cx - 11.0) as i32, (cy - 2.0) as i32, 22, 16, ink);
    c.disc(cx, cy + 5.0, 2.5, bg);
    let top = cy - 15.0;
    c.line(cx - 7.0, cy - 2.0, cx - 7.0, top + 4.0, 3.0, ink);
    c.line(cx - 7.0, top + 4.0, cx - 3.0, top, 3.0, ink);
    c.line(cx - 3.0, top, cx + 3.0, top, 3.0, ink);
    c.line(cx + 3.0, top, cx + 7.0, top + 4.0, 3.0, ink);
    c.line(cx + 7.0, top + 4.0, cx + 7.0, if open { cy - 7.0 } else { cy - 2.0 }, 3.0, ink);
}

fn icon_cup(c: &mut Canvas, cx: f32, cy: f32, ink: u8) {
    c.line(cx - 11.0, cy - 6.0, cx + 9.0, cy - 6.0, 3.0, ink);
    c.line(cx - 11.0, cy - 6.0, cx - 8.0, cy + 9.0, 3.0, ink);
    c.line(cx + 9.0, cy - 6.0, cx + 6.0, cy + 9.0, 3.0, ink);
    c.line(cx - 8.0, cy + 9.0, cx + 6.0, cy + 9.0, 3.0, ink);
    c.line(cx + 9.0, cy - 2.0, cx + 14.0, cy, 3.0, ink);
    c.line(cx + 14.0, cy, cx + 8.0, cy + 5.0, 3.0, ink);
    c.line(cx - 15.0, cy + 14.0, cx + 13.0, cy + 14.0, 3.0, ink);
    for k in [-5.0, 1.0] {
        c.line(cx + k, cy - 18.0, cx + k + 2.0, cy - 11.0, 2.0, ink); // steam
    }
}

/// Roof window seen in perspective: trapezoid and cross.
fn icon_roof_window(c: &mut Canvas, cx: f32, cy: f32, ink: u8) {
    c.line(cx - 10.0, cy - 14.0, cx + 10.0, cy - 14.0, 3.0, ink);
    c.line(cx + 10.0, cy - 14.0, cx + 14.0, cy + 14.0, 3.0, ink);
    c.line(cx + 14.0, cy + 14.0, cx - 14.0, cy + 14.0, 3.0, ink);
    c.line(cx - 14.0, cy + 14.0, cx - 10.0, cy - 14.0, 3.0, ink);
    c.line(cx, cy - 14.0, cx, cy + 14.0, 2.0, ink);
    c.line(cx - 12.0, cy, cx + 12.0, cy, 2.0, ink);
}

/// Suitcase: rounded body, handle, strap.
fn icon_suitcase(c: &mut Canvas, cx: f32, cy: f32, ink: u8, bg: u8) {
    c.rounded_rect((cx - 13.0) as i32, (cy - 7.0) as i32, 26, 20, 3, ink, None);
    c.frame((cx - 5.0) as i32, (cy - 13.0) as i32, 10, 7, 3, ink);
    c.rect((cx - 13.0) as i32, (cy + 1.0) as i32, 26, 2, bg);
}

/// Filled triangle, pointing up (▲) or down (▼).
fn triangle(c: &mut Canvas, cx: i32, cy: i32, up: bool, size: i32, ink: u8) {
    let h = size * 13 / 10;
    for k in 0..h {
        let half = size * k / h;
        let y = if up { cy - h / 2 + k } else { cy + h / 2 - k };
        c.rect(cx - half, y, 2 * half + 1, 1, ink);
    }
}

/// Large roof window (trapezoid, middle bar), with a blind pulled if `blind`.
fn roof_window(c: &mut Canvas, cx: f32, cy: f32, blind: bool) {
    let (w, h) = (90.0, 64.0);
    let (tl, tr, bl, br) = (
        (cx - w / 2.0 + 12.0, cy - h / 2.0),
        (cx + w / 2.0 - 12.0, cy - h / 2.0),
        (cx - w / 2.0, cy + h / 2.0),
        (cx + w / 2.0, cy + h / 2.0),
    );
    for (a, b) in [(tl, tr), (tr, br), (br, bl), (bl, tl)] {
        c.line(a.0, a.1, b.0, b.1, 4.0, BLACK);
    }
    if blind {
        c.rect((tl.0 - 4.0) as i32, (tl.1 - 8.0) as i32, (tr.0 - tl.0 + 8.0) as i32, 10, BLACK);
        for k in [10.0, 20.0, 30.0] {
            let r = k / h;
            c.line(tl.0 - 12.0 * r + 3.0, tl.1 + k, tr.0 + 12.0 * r - 3.0, tl.1 + k, 2.0, GRAY_TEXT);
        }
    } else {
        c.line(cx, cy - h / 2.0, cx, cy + h / 2.0, 2.0, GRAY_BORDER);
    }
}

/// Cloud outline (three bumps and a base), center (cx, cy), scale k.
fn icon_cloud(c: &mut Canvas, cx: f32, cy: f32, k: f32, ink: u8, bg: u8) {
    let bumps = [(-11.0, 4.0, 9.0), (0.0, -3.0, 12.0), (12.0, 4.0, 9.0)];
    for (x, y, r) in bumps {
        c.disc(cx + x * k, cy + y * k, r * k, ink);
    }
    c.rect((cx - 11.0 * k) as i32, (cy + 4.0 * k) as i32, (23.0 * k) as i32, (9.0 * k) as i32, ink);
    for (x, y, r) in bumps {
        c.disc(cx + x * k, cy + y * k, (r - 3.0) * k, bg);
    }
    c.rect((cx - 11.0 * k) as i32, (cy + 4.0 * k) as i32, (23.0 * k) as i32, (6.0 * k) as i32, bg);
}

/// Sky symbol for one forecast hour (`weather.*` conditions).
fn icon_sky(c: &mut Canvas, cx: f32, cy: f32, condition: &str, bg: u8) {
    match condition {
        "sunny" => c.icon_sun(cx, cy, 16.0, BLACK, bg),
        "clear-night" => c.icon_moon(cx, cy, 14.0, GRAY_TEXT, bg),
        "partlycloudy" => {
            c.icon_sun(cx - 7.0, cy - 7.0, 12.0, BLACK, bg);
            c.disc(cx + 4.0, cy + 6.0, 15.0, bg);
            icon_cloud(c, cx + 4.0, cy + 5.0, 0.8, BLACK, bg);
        }
        "rainy" | "pouring" | "lightning-rainy" | "snowy" | "snowy-rainy" | "hail" => {
            icon_cloud(c, cx, cy - 4.0, 0.9, BLACK, bg);
            for k in [-8.0, 0.0, 8.0] {
                c.line(cx + k, cy + 12.0, cx + k - 3.0, cy + 19.0, 2.5, BLACK);
            }
        }
        _ => icon_cloud(c, cx, cy, 1.0, BLACK, bg),
    }
}

/// Band icon of a suggestion (white on black).
fn band_icon(c: &mut Canvas, icon: Icon, cx: f32, cy: f32) {
    match icon {
        Icon::Flame => c.icon_flame(cx, cy, 13.0, WHITE),
        Icon::Bin => {
            c.line(cx - 11.0, cy - 9.0, cx + 11.0, cy - 9.0, 3.0, WHITE);
            c.line(cx - 4.0, cy - 13.0, cx + 4.0, cy - 13.0, 3.0, WHITE);
            c.line(cx - 9.0, cy - 6.0, cx - 7.0, cy + 13.0, 3.0, WHITE);
            c.line(cx + 9.0, cy - 6.0, cx + 7.0, cy + 13.0, 3.0, WHITE);
            c.line(cx - 7.0, cy + 13.0, cx + 7.0, cy + 13.0, 3.0, WHITE);
        }
        Icon::Door => {
            c.frame(cx as i32 - 9, cy as i32 - 14, 18, 28, 3, WHITE);
            c.disc(cx + 4.0, cy, 2.0, WHITE);
        }
        Icon::Air => {
            for k in 0..3 {
                let y = cy - 8.0 + 8.0 * k as f32;
                c.line(cx - 12.0, y, cx + 8.0 - 4.0 * k as f32, y, 3.0, WHITE);
            }
        }
        Icon::Suitcase => icon_suitcase(c, cx, cy, WHITE, BLACK),
        Icon::Bolt => {
            c.line(cx + 4.0, cy - 14.0, cx - 6.0, cy + 1.0, 3.0, WHITE);
            c.line(cx - 6.0, cy + 1.0, cx + 6.0, cy - 1.0, 3.0, WHITE);
            c.line(cx + 6.0, cy - 1.0, cx - 4.0, cy + 14.0, 3.0, WHITE);
        }
    }
}

fn sub_footer(c: &mut Canvas, f: &mut Fonts, s: &State, y: i32) {
    let text = fill(s.t.sub_footer, &[("build", &BUILD.to_string()), ("s", &SUB_SCREEN_TIMEOUT.to_string())]);
    c.text(f, Weight::Regular, 14.0, MARGIN, y, &text, GRAY_TEXT);
}

fn back_button(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let (x, y, w, h) = back_rect();
    c.frame(x, y, w, h, 2, BLACK);
    c.text_center(f, Weight::Regular, 22.0, W / 2, y + h / 2 + 8, s.t.back, BLACK);
}

fn sub_header(c: &mut Canvas, f: &mut Fonts, s: &State, title: &str, subtitle: &str) {
    c.clear(WHITE);
    c.text(f, Weight::SemiBold, 28.0, MARGIN, 54, title, BLACK);
    c.text(f, Weight::Regular, 16.0, MARGIN, 80, subtitle, GRAY_TEXT);
    let (time, _) = s.clock();
    c.text_right(f, Weight::Light, 40.0, RIGHT, 70, &time, GRAY_TEXT);
}

/// Whatever the state asks for: alert, sub-screen or main screen.
pub fn screen(c: &mut Canvas, f: &mut Fonts, s: &State) {
    if s.alert() {
        return alert(c, f, s);
    }
    match s.view {
        View::SetPoint(room, value) => set_point(c, f, s, room, value),
        View::RoofWindows => roof_windows(c, f, s),
        View::Fireplace => fireplace(c, f, s),
        View::Leaving => leaving(c, f, s),
        View::Main => main(c, f, s),
    }
}

/// Short rain text for the main screen tile.
fn rain_short(s: &State) -> String {
    let Some(w) = &s.cfg.roof_windows else { return String::new() };
    match w.rain.as_deref().and_then(|r| s.values.get(r)) {
        Some(v) if !v.is_empty() && v != "unknown" && v != "unavailable" => match &w.rain_short_strip {
            Some(strip) => v.replace(strip.as_str(), ""),
            None => v.clone(),
        },
        _ => s.t.windows_and_blinds.into(),
    }
}

fn main(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let (cfg, t) = (&s.cfg, s.t);
    c.clear(WHITE);
    let (time, date) = s.clock();

    // Header: title, date; battery and clock on the right
    c.text(f, Weight::SemiBold, 28.0, MARGIN, 54, cfg.title.as_deref().unwrap_or(t.title), BLACK);
    let mut subtitle = date;
    if let Some(w) = &cfg.waste {
        if let (Some(types), Some(day)) = (s.attr_str(&w.sensor, &w.types_attribute), s.attr_str(&w.sensor, &w.day_attribute)) {
            subtitle += &fill(t.collection_subtitle, &[("day", day), ("types", &types.to_lowercase())]);
        }
    }
    c.text(f, Weight::Regular, 16.0, MARGIN, 80, &subtitle, GRAY_TEXT);
    c.text_right(f, Weight::Light, 60.0, RIGHT, 84, &time, BLACK);
    let tw = f.width(Weight::Light, 60.0, &time);
    // Battery: the Kindle is always plugged in; shown only when not charging or low
    if let Some((level, charging)) = s.battery.filter(|(n, ch)| !*ch || *n < 20) {
        let text = if charging { fill(t.battery_charging, &[("n", &level.to_string())]) } else { format!("{} %", level) };
        let xt = RIGHT - tw - 24 - f.width(Weight::Regular, 16.0, &text);
        c.text(f, Weight::Regular, 16.0, xt, 78, &text, GRAY_TEXT);
        let xb = xt - 38;
        c.frame(xb, 64, 26, 14, 2, BLACK);
        c.rect(xb + 27, 68, 3, 6, BLACK);
        c.rect(xb + 3, 67, (20 * level.min(100) as i32) / 100, 8, BLACK);
    }

    // Suggestion band: one at a time; nothing to suggest = the space stays empty
    if let Some(sug) = s.suggestion() {
        c.rect(MARGIN, Y_BAND, RIGHT - MARGIN, H_BAND, BLACK);
        c.rect(MARGIN, Y_BAND, 6, H_BAND, WHITE);
        band_icon(c, sug.icon, (MARGIN + 36) as f32, (Y_BAND + H_BAND / 2) as f32);
        c.text(f, Weight::SemiBold, 20.0, MARGIN + 66, Y_BAND + 36, &sug.title, WHITE);
        c.text(f, Weight::Regular, 16.0, MARGIN + 66, Y_BAND + 62, &sug.detail, GRAY_LIGHT);
        if let Some(cta) = sug.action {
            let label = match &cta {
                Cta::Service(l, _, _, _) => l.as_str(),
                Cta::Fireplace => t.see,
            };
            let (xa, ya, wa, ha) = cta_rect();
            c.rect(xa, ya, wa, ha, GRAY_DARK);
            c.text(f, Weight::SemiBold, 18.0, xa + 20, ya + ha / 2 + 6, label, WHITE);
        }
    }

    // Rooms (one model for all) + Outside
    for (i, r) in cfg.rooms.iter().enumerate().take(7) {
        let (x, y, w, _) = room_rect(i);
        let mut bottom = s
            .attr_f64(&r.climate, "temperature")
            .map(|v| fill(t.set_to, &[("v", &s.set_point(v))]))
            .unwrap_or_else(|| t.set_unknown.into());
        if let Some(rt) = r.return_timer.as_ref().filter(|rt| s.values.get(&rt.timer).map(|v| v == "active").unwrap_or(false)) {
            if let Some(end) = s.attr_str(&rt.timer, "finishes_at").and_then(iso_epoch) {
                let m = ((end - epoch()) as f64 / 60.0).ceil().max(1.0);
                bottom += &fill(t.back_to, &[("t", &s.set_point(rt.temperature)), ("m", &m.to_string())]);
            }
        }
        if let Some(co2) = r.co2.as_deref().and_then(|e| s.num(e)) {
            bottom += if co2 > 1200.0 {
                t.air_out
            } else if co2 > 1000.0 {
                t.air_so_so
            } else {
                ""
            };
        } else if let Some(h) = r.humidity.as_deref().and_then(|e| s.num(e)) {
            bottom += &format!(" · {:.0} %", h);
        }
        room_tile(c, f, x, y, w, &r.name, s.room_temperature(i).map(|v| s.degrees(v)), &bottom, s.heating(&r.climate));
    }
    let (x, y, w, h) = room_rect(7);
    c.frame(x, y, w, h, 2, GRAY_BORDER);
    c.text(f, Weight::Regular, 16.0, x + 16, y + 28, t.outside, GRAY_TEXT);
    c.text(f, Weight::Regular, 32.0, x + 16, y + 68, &s.outside().map(|v| s.degrees(v)).unwrap_or_else(|| "–".into()), BLACK);
    // Feels like, only when 1° away or more; tonight's minimum
    let whole = |v: f64| format!("{:.0}°", v.round() + 0.0).replace('-', "−");
    let feels =
        cfg.outside.feels_like.as_deref().and_then(|e| s.num(e)).filter(|r| s.outside().map(|o| (r - o).abs() >= 1.0).unwrap_or(false));
    let night = cfg.outside.night_min.as_deref().and_then(|e| s.num(e));
    let bottom = match (feels, night) {
        (Some(r), Some(n)) => format!("{} · {}", fill(t.feels, &[("t", &whole(r))]), fill(t.tonight_lower, &[("t", &whole(n))])),
        (Some(r), None) => fill(t.feels, &[("t", &whole(r))]),
        (None, Some(n)) => fill(t.tonight, &[("t", &whole(n))]),
        (None, None) => String::new(),
    };
    c.text(f, Weight::Regular, 14.0, x + 16, y + 92, &bottom, GRAY_TEXT);

    // Actions
    let actions = s.actions();
    if !actions.is_empty() {
        c.text(f, Weight::Regular, 16.0, MARGIN, Y_ACTIONS - 10, t.actions, GRAY_TEXT);
    }
    let scene = s.scene();
    for (k, a) in actions.iter().enumerate() {
        match a {
            Action::Bright | Action::Dim => {
                let bright = *a == Action::Bright;
                let active = scene == Some(*a);
                let detail = if active {
                    t.tap_off
                } else if bright {
                    t.bright_detail
                } else {
                    t.dim_detail
                };
                action_tile(c, f, k, if bright { t.bright } else { t.dim }, detail, active, &|c, cx, cy, ink, bg| {
                    if bright {
                        c.icon_sun(cx, cy, 12.0, ink, bg)
                    } else {
                        c.icon_candle(cx, cy, 12.0, ink)
                    }
                });
            }
            Action::Coffee => {
                let Some(cf) = &cfg.coffee else { continue };
                // Countdown of the heating, then of the automatic switch-off
                let detail = match (s.is_on(&cf.switch), s.changes.get(&cf.switch)) {
                    (true, Some(lc)) => {
                        let since = epoch() as f64 - lc;
                        if since < cf.heat_minutes * 60.0 {
                            fill(t.coffee_heating, &[("m", &((cf.heat_minutes * 60.0 - since) / 60.0).ceil().max(1.0).to_string())])
                        } else {
                            fill(t.coffee_ready, &[("m", &((cf.off_minutes * 60.0 - since) / 60.0).ceil().max(1.0).to_string())])
                        }
                    }
                    (true, None) => t.coffee_on.into(),
                    _ => t.tap_on.into(),
                };
                action_tile(c, f, k, t.coffee, &detail, s.is_on(&cf.switch), &|c, cx, cy, ink, _| icon_cup(c, cx, cy, ink));
            }
            Action::RoofWindows => {
                let Some(rw) = &cfg.roof_windows else { continue };
                action_tile(c, f, k, &format!("{}  ›", rw.title), &rain_short(s), false, &|c, cx, cy, ink, _| {
                    icon_roof_window(c, cx, cy, ink)
                });
            }
            Action::Fireplace => {
                let Some(fp) = &cfg.fireplace else { continue };
                let detail = if s.fire_lit() {
                    t.fire_lit.to_string()
                } else {
                    s.values
                        .get(&fp.forecast)
                        .filter(|v| *v != "unknown" && *v != "unavailable")
                        .cloned()
                        .unwrap_or_else(|| t.hourly_weather.into())
                };
                action_tile(c, f, k, &format!("{}  ›", t.fireplace), &detail, s.fire_lit(), &|c, cx, cy, ink, _| {
                    c.icon_flame(cx, cy, 13.0, ink)
                });
            }
            Action::Door => {
                let Some(d) = &cfg.door else { continue };
                // Tap = open for `minutes`; during the countdown (black), tap = lock again
                let (detail, active, open) = if s.door_timer() {
                    let end = s
                        .attr_str(&d.timer, "finishes_at")
                        .and_then(iso_epoch)
                        .or_else(|| s.changes.get(&d.timer).map(|lc| *lc as i64 + d.minutes * 60));
                    let left = end.map(|e| ((e - epoch()) as f64 / 60.0).ceil().max(1.0)).unwrap_or(d.minutes as f64);
                    (fill(t.door_open_left, &[("m", &left.to_string())]), true, true)
                } else {
                    match s.values.get(&d.lock).map(|v| v.as_str()) {
                        Some("locked") => (fill(t.door_tap_open, &[("m", &d.minutes.to_string())]), false, false),
                        Some("unlocked") | Some("open") | Some("unlatched") => (t.unlocked.to_string(), false, true),
                        Some("locking") => (t.locking.to_string(), false, false),
                        Some("unlocking") | Some("opening") => (t.unlocking.to_string(), false, true),
                        Some("jammed") => (t.jammed.to_string(), false, false),
                        _ => (t.lock_unreachable.to_string(), false, false),
                    }
                };
                action_tile(c, f, k, t.door, &detail, active, &|c, cx, cy, ink, bg| icon_lock(c, cx, cy, ink, bg, open));
            }
            Action::Away => {
                // Tap = confirmation screen; while away (black), tap = back home
                let away = s.away();
                let (title, detail) = if away { (t.away, t.tap_back) } else { (t.leaving, t.tap_away) };
                action_tile(c, f, k, title, detail, away, &|c, cx, cy, ink, bg| icon_suitcase(c, cx, cy, ink, bg));
            }
        }
    }

    // Footer: nothing when all is well; only the loss of HA
    if !s.connected {
        let text = match &s.disconnected_at {
            Some(h) => fill(t.ha_disconnected_since, &[("time", h)]),
            None => t.ha_disconnected.into(),
        };
        c.text(f, Weight::SemiBold, 16.0, MARGIN, 742, &text, BLACK);
    }
}

/// Roof window screen: the weather to decide, then up / ■ / down per row. No state: the button touched stays
/// black a few seconds and "… sent" is shown below.
fn roof_windows(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let Some(rw) = &s.cfg.roof_windows else { return };
    let t = s.t;
    sub_header(c, f, s, &rw.title, &rw.subtitle);
    // Weather strip: current sky and temperature, next rain
    c.rect(MARGIN, Y_WINDOWS_WEATHER, RIGHT - MARGIN, 70, 0xEE);
    let mut line = t.sky(s.cfg.weather.as_deref().and_then(|w| s.values.get(w)).map(String::as_str).unwrap_or("")).to_string();
    if let Some(v) = s.outside() {
        line = format!("{}, {}", line, s.degrees(v));
    }
    c.text(f, Weight::SemiBold, 22.0, MARGIN + 20, Y_WINDOWS_WEATHER + 32, &line, BLACK);
    if let Some(v) = rw.rain.as_deref().and_then(|r| s.values.get(r)).filter(|v| !v.is_empty() && *v != "unknown" && *v != "unavailable") {
        c.text(f, Weight::Regular, 16.0, MARGIN + 20, Y_WINDOWS_WEATHER + 58, v, GRAY_TEXT);
    }
    let now = epoch();
    for (i, row) in rw.rows.iter().enumerate().take(2) {
        let y = Y_WINDOW_ROWS[i];
        roof_window(c, (MARGIN + 60) as f32, (y + H_WINDOW_ROW / 2) as f32, i == 1);
        c.text(f, Weight::SemiBold, 24.0, MARGIN + 130, y + H_WINDOW_ROW / 2 + 9, &row.name, BLACK);
        for b in 0..3 {
            let (x, w) = window_button(b);
            let pressed = matches!(s.window_sent, Some((r, k, when)) if r == i && k == b && now - when < SENT_HIGHLIGHT);
            let (bg, ink) = if pressed { (BLACK, WHITE) } else { (WHITE, BLACK) };
            c.rect(x, y, w, H_WINDOW_ROW, bg);
            c.frame(x, y, w, H_WINDOW_ROW, 3, BLACK);
            let cy = y + H_WINDOW_ROW / 2;
            if b == 1 {
                c.rect(x + w / 2 - 10, cy - 10, 20, 20, ink);
            } else {
                let label = if b == 0 { &row.up } else { &row.down };
                let lw = f.width(Weight::SemiBold, 22.0, label);
                let start = x + w / 2 - (lw + 32) / 2;
                triangle(c, start + 12, cy, b == 0, 13, ink);
                c.text(f, Weight::SemiBold, 22.0, start + 32, cy + 8, label, ink);
            }
        }
    }
    if let Some((r, b, _)) = s.window_sent {
        if let Some(row) = rw.rows.get(r) {
            let what = match b {
                0 => row.up.as_str(),
                1 => t.stop,
                _ => row.down.as_str(),
            };
            c.text(
                f,
                Weight::SemiBold,
                16.0,
                X_WINDOW_BUTTONS,
                Y_WINDOW_ROWS[1] + H_WINDOW_ROW + 40,
                &fill(t.sent, &[("what", what)]),
                BLACK,
            );
        }
    }
    back_button(c, f, s);
    sub_footer(c, f, s, 750);
}

/// Fireplace screen: advice and "Fire lit" button in the band, then the next 12 hours (temperature, cloud cover
/// bar, sky). Night on gray; the advised hour is framed.
fn fireplace(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let Some(fp) = &s.cfg.fireplace else { return };
    let t = s.t;
    sub_header(c, f, s, t.fireplace, t.fireplace_subtitle);
    c.rect(MARGIN, Y_FIRE_BAND, RIGHT - MARGIN, H_FIRE_BAND, 0xEE);
    let text =
        s.values.get(&fp.forecast).map(String::as_str).filter(|v| *v != "unknown" && *v != "unavailable").unwrap_or(t.forecast_unavailable);
    c.text(f, Weight::SemiBold, 24.0, MARGIN + 20, Y_FIRE_BAND + 36, &s.fire_title(text), BLACK);
    if let Some(reason) = s.attr_str(&fp.forecast, &fp.reason_attribute) {
        c.text(f, Weight::Regular, 16.0, MARGIN + 20, Y_FIRE_BAND + 62, reason, GRAY_TEXT);
    }
    let (bx, by, bw, bh) = fire_button_rect();
    if s.fire_lit() {
        c.rect(bx, by, bw, bh, BLACK);
        c.icon_flame((bx + 30) as f32, (by + bh / 2) as f32, 12.0, WHITE);
        let since = s
            .changes
            .get(&fp.fire)
            .map(|lc| fill(t.lit_at, &[("time", &s.time_of(*lc as i64))]))
            .unwrap_or_else(|| t.fire_lit_button.into());
        c.text(f, Weight::SemiBold, 20.0, bx + 56, by + 26, &since, WHITE);
        c.text(f, Weight::Regular, 14.0, bx + 56, by + 46, t.tap_cancel, GRAY_LIGHT);
    } else {
        c.rect(bx, by, bw, bh, WHITE);
        c.frame(bx, by, bw, bh, 3, BLACK);
        c.icon_flame((bx + 30) as f32, (by + bh / 2) as f32, 12.0, BLACK);
        c.text(f, Weight::SemiBold, 20.0, bx + 56, by + bh / 2 + 7, t.fire_lit_button, BLACK);
    }

    // The 12 hours
    let advised = s.attr(&fp.forecast, &fp.hour_attribute).and_then(Value::as_i64);
    let hours = s.attr(&fp.forecast, &fp.hours_attribute).and_then(Value::as_array).cloned().unwrap_or_default();
    let w = (RIGHT - MARGIN) as f32 / 12.0;
    let (top, bottom) = (Y_BARS[0], Y_BARS[1]);
    for (i, h) in hours.iter().take(12).enumerate() {
        let (xa, xb) = ((MARGIN as f32 + i as f32 * w) as i32, (MARGIN as f32 + (i + 1) as f32 * w) as i32);
        let cx = (xa + xb) / 2;
        let night = h[fp.day_key.as_str()].as_bool() == Some(false);
        let bg = if night { 0xEE } else { WHITE };
        if night {
            c.rect(xa, Y_FIRE_TEMPS - 32, xb - xa, Y_HOURS + 24 - (Y_FIRE_TEMPS - 32), bg);
        }
        if let Some(temp) = h["t"].as_i64() {
            c.text_center(f, Weight::SemiBold, 24.0, cx, Y_FIRE_TEMPS, &format!("{}°", temp), BLACK);
        }
        let n = h["n"].as_i64().unwrap_or(0).clamp(0, 100) as i32;
        c.frame(xa + 14, top, xb - xa - 28, bottom - top, 1, GRAY_LIGHT);
        let hh = (bottom - top) * n / 100;
        c.rect(xa + 14, bottom - hh, xb - xa - 28, hh, if night { 0x99 } else { GRAY_TEXT });
        let pc = format!("{} %", n);
        if n >= 88 {
            c.text_center(f, Weight::Regular, 15.0, cx, bottom - hh + 18, &pc, WHITE);
        } else {
            c.text_center(f, Weight::Regular, 15.0, cx, bottom - hh - 8, &pc, BLACK);
        }
        icon_sky(c, cx as f32, Y_SKY as f32, h["c"].as_str().unwrap_or(""), bg);
        if let Some(hour) = h["h"].as_i64() {
            c.text_center(f, Weight::Regular, 18.0, cx, Y_HOURS, &t.hour(hour), GRAY_TEXT);
            if advised == Some(hour) {
                c.frame(xa + 2, Y_FIRE_TEMPS - 34, xb - xa - 4, Y_HOURS + 26 - (Y_FIRE_TEMPS - 34), 4, BLACK);
            }
        }
    }
    if hours.is_empty() {
        c.text_center(f, Weight::Regular, 20.0, W / 2, 380, t.forecast_waiting, GRAY_TEXT);
    }
    back_button(c, f, s);
    sub_footer(c, f, s, 750);
}

/// Full-screen alert (set by HA): the patio door is open while a room heats. Goes away when it is closed.
fn alert(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let Some(p) = &s.cfg.patio_door else { return };
    let t = s.t;
    c.clear(BLACK);
    let minutes = s.changes.get(&p.sensor).map(|lc| ((epoch() as f64 - lc) / 60.0) as i64).unwrap_or(0);
    let rooms: Vec<&str> = p
        .alert_rooms
        .iter()
        .filter(|(_, room)| s.cfg.room(room).map(|r| s.heating(&r.climate)).unwrap_or(false))
        .map(|(label, _)| label.as_str())
        .collect();
    let heating = if rooms.is_empty() { t.heating_on.to_string() } else { fill(t.heating_on_in, &[("rooms", &rooms.join(t.and))]) };
    // Stylized door
    c.frame(452, 120, 120, 200, 6, WHITE);
    c.disc(545.0, 222.0, 8.0, WHITE);
    c.text_center(f, Weight::SemiBold, 56.0, W / 2, 420, t.patio_open, WHITE);
    c.text_center(
        f,
        Weight::Regular,
        28.0,
        W / 2,
        476,
        &fill(t.alert_detail, &[("heating", &heating), ("m", &minutes.to_string())]),
        GRAY_LIGHT,
    );
    c.text_center(f, Weight::Regular, 24.0, W / 2, 560, t.alert_close, WHITE);
    let (time, _) = s.clock();
    c.text_right(f, Weight::Light, 40.0, RIGHT, 70, &time, GRAY_LIGHT);
}

fn confirm_buttons(c: &mut Canvas, f: &mut Fonts, cancel: &str, confirm: &str) {
    let ((x, y, w, h), (x2, _, _, _)) = confirm_rects();
    c.rect(x, y, w, h, WHITE);
    c.frame(x, y, w, h, 2, BLACK);
    c.text_center(f, Weight::Regular, 22.0, x + w / 2, y + h / 2 + 8, cancel, BLACK);
    c.rect(x2, y, w, h, BLACK);
    c.text_center(f, Weight::SemiBold, 22.0, x2 + w / 2, y + h / 2 + 8, confirm, WHITE);
}

/// Set point screen of a room: − / + by 1 °C, Cancel / OK.
fn set_point(c: &mut Canvas, f: &mut Fonts, s: &State, room: usize, value: f64) {
    let Some(r) = s.cfg.rooms.get(room) else { return };
    let t = s.t;
    c.clear(WHITE);
    c.text(f, Weight::SemiBold, 28.0, MARGIN, 54, &r.name, BLACK);
    let current = s.attr_f64(&r.climate, "temperature");
    c.text(
        f,
        Weight::Regular,
        16.0,
        MARGIN,
        80,
        &current.map(|v| fill(t.currently_set, &[("v", &s.set_point(v))])).unwrap_or_default(),
        GRAY_TEXT,
    );
    if let Some(temp) = s.room_temperature(room) {
        c.text_right(f, Weight::Regular, 20.0, RIGHT, 54, &fill(t.it_is, &[("t", &s.degrees(temp))]), GRAY_TEXT);
    }
    if s.heating(&r.climate) {
        c.icon_heat(RIGHT - 24, 64, 22.0, BLACK);
    }
    // − and + on both sides of the new set point
    for (x, plus) in [(MARGIN + 40, false), (RIGHT - 40 - W_PLUS_MINUS, true)] {
        c.rect(x, Y_PLUS_MINUS, W_PLUS_MINUS, H_PLUS_MINUS, WHITE);
        c.frame(x, Y_PLUS_MINUS, W_PLUS_MINUS, H_PLUS_MINUS, 2, BLACK);
        let (cx, cy) = ((x + W_PLUS_MINUS / 2) as f32, (Y_PLUS_MINUS + H_PLUS_MINUS / 2) as f32);
        c.line(cx - 30.0, cy, cx + 30.0, cy, 6.0, BLACK);
        if plus {
            c.line(cx, cy - 30.0, cx, cy + 30.0, 6.0, BLACK);
        }
    }
    c.text_center(f, Weight::Light, 104.0, W / 2, Y_PLUS_MINUS + 116, &format!("{}°", s.set_point(value)), BLACK);
    let changed = current.map(|v| (v - value).abs() >= 0.05).unwrap_or(true);
    c.text_center(
        f,
        Weight::Regular,
        18.0,
        W / 2,
        Y_PLUS_MINUS + H_PLUS_MINUS + 40,
        if changed { t.new_set_point } else { t.current_set_point },
        GRAY_TEXT,
    );
    confirm_buttons(c, f, t.cancel, t.ok);
    sub_footer(c, f, s, 742);
}

/// "Leaving?" screen: what away mode does, then Cancel / Leave.
fn leaving(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let Some(a) = &s.cfg.away else { return };
    let t = s.t;
    c.clear(WHITE);
    c.text(f, Weight::SemiBold, 28.0, MARGIN, 54, t.leaving_question, BLACK);
    c.text(f, Weight::Regular, 16.0, MARGIN, 80, &a.summary, GRAY_TEXT);
    for (i, (title, text)) in a.details.iter().enumerate().take(6) {
        let y = 170 + 72 * i as i32;
        c.text(f, Weight::SemiBold, 20.0, MARGIN, y, title, BLACK);
        c.text(f, Weight::Regular, 20.0, MARGIN + 170, y, text, BLACK);
        c.rect(MARGIN, y + 24, RIGHT - MARGIN, 1, GRAY);
    }
    confirm_buttons(c, f, t.cancel, t.leave);
    sub_footer(c, f, s, 742);
}
