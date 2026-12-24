//! Grid layout and drawing: header (clock, weather), the current page's sections and tiles, and the navigation
//! bar when there are several pages. Canvas of the Paperwhite: landscape 1024 × 758, or portrait 758 × 1024 (`set_portrait`).

use crate::config::{Config, Kind, Page, Tile};
use crate::icons::Icon;
use crate::image::Gray;
use crate::state::{State, Target, View};
use kindle_ui::canvas::{Canvas, Fonts, Weight, BLACK, GRAY, GRAY_BORDER, GRAY_LIGHT, GRAY_TEXT, WHITE};
use kindle_ui::i18n::fill;
use kindle_ui::widgets::{inside, Rect};
use std::collections::HashMap;

thread_local! {
    static PORTRAIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Chooses the canvas: portrait 758 × 1024, else landscape 1024 × 758. Set once at start, before any layout.
pub fn set_portrait(on: bool) {
    PORTRAIT.with(|p| p.set(on));
}

pub fn is_portrait() -> bool {
    PORTRAIT.with(|p| p.get())
}

pub fn w() -> i32 {
    if is_portrait() {
        758
    } else {
        1024
    }
}

pub fn h() -> i32 {
    if is_portrait() {
        1024
    } else {
        758
    }
}
const MARGIN: i32 = 20;
const GAP: i32 = 10;
/// Top of the grid, below the header and its rule.
const TOP: i32 = 104;
/// Height of a row of section titles.
const LABEL: i32 = 30;
const MAX_TILE_H: i32 = 300;
/// Navigation bar (several pages): top and height; the grid ends a gap above it.
fn nav_y() -> i32 {
    h() - 82
}
const NAV_H: i32 = 72;
/// Width of the previous and next buttons; narrower on the portrait canvas, to leave room for the page title.
fn nav_w() -> i32 {
    if is_portrait() {
        210
    } else {
        250
    }
}
/// The X button at the right end of the header.
const EXIT_SIZE: i32 = 76;
const HEADER_H: i32 = 96;
/// Radius of the current sky icon in the header.
const SKY_R: f32 = 26.0;
/// Side of the "Zzz" shown while the panel rests at night.
const REST_SIZE: i32 = 34;
/// Tile size the text sizes are designed for; bigger tiles get bigger text.
const BASE_TILE_H: f32 = 125.0;

/// Where each tile and section title of one page goes.
pub struct Layout {
    /// (section, tile, rectangle), in reading order; touches and confirmations use the index in this list.
    pub tiles: Vec<(usize, usize, Rect)>,
    /// (section, x, baseline) of the titled sections.
    pub labels: Vec<(usize, i32, i32)>,
    /// Pictures of the image tiles, already shrunk to their area, by tile index.
    pub images: HashMap<usize, Gray>,
}

/// Bottom of the grid.
fn grid_bottom(pages: usize) -> i32 {
    if pages > 1 {
        nav_y() - GAP
    } else {
        h() - 16
    }
}

/// Columns that fill the area best with `n` tiles: few empty cells, little unused height (tiles are at most
/// `MAX_TILE_H` tall), tiles a bit wider than tall.
fn auto_columns(n: usize, w: i32, h: i32) -> usize {
    let score = |c: usize| {
        let r = n.div_ceil(c);
        let tw = (w - (c as i32 - 1) * GAP) as f32 / c as f32;
        let th = (((h - (r as i32 - 1) * GAP) / r as i32).min(MAX_TILE_H)) as f32;
        let unused = 1.0 - (r as f32 * th + (r as f32 - 1.0) * GAP as f32) / h as f32;
        (r * c - n) as f32 + 2.0 * unused + (tw / th / 1.5).ln().abs()
    };
    (1..=n.clamp(1, 8)).min_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(1)
}

impl Layout {
    /// One page: sections fill the grid row by row; a section starts a new row unless it asks for `same_row`
    /// and the row has columns left. Rows share the height left by the header, the titles and the bar.
    pub fn new(page: &Page, columns: Option<usize>, pages: usize) -> Layout {
        let sections: Vec<(usize, &crate::config::Section)> =
            page.sections.iter().enumerate().filter(|(_, s)| !s.tiles.is_empty()).collect();
        let span = |t: &Tile, cols: usize| t.span.unwrap_or(1).clamp(1, cols);
        let n: usize = sections.iter().flat_map(|(_, s)| &s.tiles).map(|t| span(t, 12)).sum();
        if n == 0 {
            return Layout { tiles: vec![], labels: vec![], images: HashMap::new() };
        }
        let bottom = grid_bottom(pages);
        let titles = sections.iter().filter(|(_, s)| !s.title.is_empty()).count() as i32;
        let page_columns = if is_portrait() { page.portrait_columns } else { page.columns };
        let cols =
            page_columns.or(columns).unwrap_or_else(|| auto_columns(n, w() - 2 * MARGIN, bottom - TOP - titles * LABEL)).clamp(1, 12);
        let (mut cells, mut starts) = (vec![], vec![]);
        let (mut row, mut col, mut first) = (0usize, 0usize, true);
        for (si, sec) in sections {
            if !first && (col >= cols || (col > 0 && !sec.same_row)) {
                row += 1;
                col = 0;
            }
            first = false;
            if !sec.title.is_empty() {
                starts.push((si, row, col));
            }
            for (ti, t) in sec.tiles.iter().enumerate() {
                let sp = span(t, cols);
                if col + sp > cols {
                    row += 1;
                    col = 0;
                }
                cells.push((si, ti, row, col, sp));
                col += sp;
            }
        }
        let rows = row + 1;
        let titled: Vec<bool> = (0..rows).map(|r| starts.iter().any(|s| s.1 == r)).collect();
        let n_titled = titled.iter().filter(|b| **b).count() as i32;
        let tile_h = ((bottom - TOP - n_titled * LABEL - (rows as i32 - 1) * GAP) / rows as i32).min(MAX_TILE_H);
        let tile_w = (w() - 2 * MARGIN - (cols as i32 - 1) * GAP) / cols as i32;
        let mut ys = vec![];
        let mut y = TOP;
        for t in &titled {
            if *t {
                y += LABEL;
            }
            ys.push(y);
            y += tile_h + GAP;
        }
        let x = |c: usize| MARGIN + c as i32 * (tile_w + GAP);
        Layout {
            tiles: cells.iter().map(|&(si, ti, r, c, sp)| (si, ti, (x(c), ys[r], sp as i32 * (tile_w + GAP) - GAP, tile_h))).collect(),
            labels: starts.iter().map(|&(si, r, c)| (si, x(c), ys[r] - 9)).collect(),
            images: HashMap::new(),
        }
    }

    /// Layouts of every page. With `dir` (the app folder), the pictures of image tiles are loaded and fitted.
    pub fn all(cfg: &Config, dir: Option<&str>) -> Vec<Layout> {
        let mut layouts: Vec<Layout> = cfg
            .pages
            .iter()
            .map(|p| Layout::new(p, if is_portrait() { cfg.portrait_columns } else { cfg.columns }, cfg.pages.len()))
            .collect();
        let Some(dir) = dir else { return layouts };
        for (page, layout) in cfg.pages.iter().zip(layouts.iter_mut()) {
            for (k, &(si, ti, r)) in layout.tiles.iter().enumerate() {
                let tile = &page.sections[si].tiles[ti];
                if let Some(img) = tile.image.as_deref().and_then(|p| crate::image::load(dir, p)) {
                    let (_, _, w, h) = image_area(r, tile);
                    layout.images.insert(k, crate::image::fit(&img, w.max(1) as usize, h.max(1) as usize));
                }
            }
        }
        layouts
    }

    /// Tile under (x, y).
    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        self.tiles.iter().position(|t| inside(t.2, x, y))
    }
}

pub fn prev_rect() -> Rect {
    (MARGIN, nav_y(), nav_w(), NAV_H)
}

pub fn next_rect() -> Rect {
    (w() - MARGIN - nav_w(), nav_y(), nav_w(), NAV_H)
}

/// Box of the X button.
pub fn exit_rect() -> Rect {
    (w() - MARGIN - EXIT_SIZE, 10, EXIT_SIZE, EXIT_SIZE)
}

/// The X button under (x, y). The touch area is bigger than the drawn box: it reaches the corner of the screen.
pub fn exit_hit(x: i32, y: i32) -> Option<Target> {
    let (bx, _, bw, _) = exit_rect();
    inside((bx - 10, 0, bw + 10 + MARGIN, HEADER_H), x, y).then_some(Target::Exit)
}

/// Navigation button under (x, y), when there are several pages.
pub fn nav_hit(pages: usize, x: i32, y: i32) -> Option<Target> {
    if pages < 2 {
        None
    } else if inside(prev_rect(), x, y) {
        Some(Target::Prev)
    } else if inside(next_rect(), x, y) {
        Some(Target::Next)
    } else {
        None
    }
}

/// The text, shortened with "…" to fit `max` pixels.
fn fit(f: &mut Fonts, w: Weight, size: f32, text: &str, max: i32) -> String {
    f.fit(w, size, text, max)
}

pub fn screen(c: &mut Canvas, f: &mut Fonts, s: &State, layouts: &[Layout], build: u32) {
    c.clear(WHITE);
    header(c, f, s, build);
    let (Some(page), Some(layout)) = (s.cfg.pages.get(s.page), layouts.get(s.page)) else { return };
    if page.forecast.is_some() {
        crate::forecast::draw(c, f, s, page, (MARGIN, TOP + 4, w() - 2 * MARGIN, grid_bottom(s.cfg.pages.len()) - TOP - 4));
        if s.cfg.pages.len() > 1 {
            nav(c, f, s);
        }
        return;
    }
    for &(si, x, y) in &layout.labels {
        c.text(f, Weight::SemiBold, 17.0, x, y, &page.sections[si].title, GRAY_TEXT);
    }
    for (k, &(si, ti, r)) in layout.tiles.iter().enumerate() {
        let tile = &page.sections[si].tiles[ti];
        if tile.kind() == Kind::Image {
            image_tile(c, f, tile, &s.view(tile, k), r, layout.images.get(&k));
        } else {
            tile_box(c, f, &tile.name, &s.view(tile, k), r, s.pressed == Some(Target::Tile(k)));
        }
    }
    if s.cfg.pages.len() > 1 {
        nav(c, f, s);
    }
}

fn header(c: &mut Canvas, f: &mut Fonts, s: &State, build: u32) {
    let (time, date) = s.clock();
    let end = c.text(f, Weight::SemiBold, 50.0, MARGIN, 62, &time, BLACK);
    // Portrait: the Wi-Fi and battery icons take the room of the date, which goes to the second row
    let end = if is_portrait() { end } else { c.text(f, Weight::Regular, 22.0, end + 18, 62, &date, GRAY_TEXT) };
    let left_end = if s.connected {
        c.text(f, Weight::Regular, 14.0, MARGIN, 88, &fill(s.t.footer, &[("build", &build.to_string())]), GRAY_TEXT)
    } else {
        let msg = match s.disconnected_at {
            Some(t) => fill(s.t.ha_disconnected_since, &[("time", &s.time_of(t))]),
            None => s.t.ha_disconnected.to_string(),
        };
        c.text(f, Weight::SemiBold, 16.0, MARGIN, 88, &msg, BLACK)
    };
    let (outside, sky) = s.weather();
    let exit = exit_rect();
    let edge = exit.0 - 24;
    close_button(c, exit, (s.pressed == Some(Target::Exit)) != s.is_exit_armed());
    let mut right = edge;
    if let Some(o) = outside {
        c.text_right(f, Weight::Regular, 46.0, right, 62, &o, BLACK);
        right -= f.width(Weight::Regular, 46.0, &o) + 12;
    }
    if let Some(sky) = s.sky() {
        crate::forecast::icon(c, right as f32 - SKY_R, 44.0, SKY_R, sky);
        right -= 2 * SKY_R as i32;
    }
    if right < edge {
        right -= 28;
    }
    if let Some((n, charging)) = s.battery {
        right = battery(c, f, right, 62, n, charging) - 22;
    }
    wifi(c, right, 62, s.wifi);
    if s.resting {
        // Closer to the date when a long temperature moves the Wi-Fi icon left
        let x = (end + 16).min(right - 40 - REST_SIZE);
        if let Some(icon) = Icon::named("sleep") {
            icon.draw(c, x, 30, REST_SIZE, WHITE, BLACK);
        }
    }
    let (note, weight, ink) =
        if s.is_exit_armed() { (s.t.exit_confirm, Weight::SemiBold, BLACK) } else { (sky.as_str(), Weight::Regular, GRAY_TEXT) };
    c.text_right(f, weight, 16.0, edge, 88, note, ink);
    if is_portrait() {
        let x = left_end + 16;
        let room = edge - f.width(weight, 16.0, note) - 16 - x;
        let date = fit(f, Weight::Regular, 16.0, &date, room);
        c.text(f, Weight::Regular, 16.0, x, 88, &date, GRAY_TEXT);
    }
    c.rect(MARGIN, HEADER_H, w() - 2 * MARGIN, 2, BLACK);
}

/// An X in a bordered box; black while pressed or waiting for the second tap.
fn close_button(c: &mut Canvas, r: Rect, black: bool) {
    let (x, y, w, h) = r;
    let (bg, ink) = if black { (BLACK, WHITE) } else { (WHITE, BLACK) };
    c.rect(x, y, w, h, bg);
    c.frame(x, y, w, h, 2, BLACK);
    let (cx, cy, arm) = ((x + w / 2) as f32, (y + h / 2) as f32, 15.0);
    c.line(cx - arm, cy - arm, cx + arm, cy + arm, 5.0, ink);
    c.line(cx - arm, cy + arm, cx + arm, cy - arm, 5.0, ink);
}

/// Kindle battery ending at `right` on baseline `base`: one icon filled to the level with "52 %" inside, a bolt
/// before it while charging. Returns the left edge of what it drew.
fn battery(c: &mut Canvas, f: &mut Fonts, right: i32, base: i32, level: u32, charging: bool) -> i32 {
    let level = level.min(100);
    let (bw, bh, nub) = (88, 36, 5);
    let (bx, by) = (right - nub - bw, base - bh + 4);
    c.frame(bx, by, bw, bh, 3, BLACK);
    c.rect(bx + bw, by + 11, nub, bh - 22, BLACK);
    // Light gray fill: the black number stays readable at every level
    let inner = bw - 10;
    c.rect(bx + 5, by + 5, (inner * level as i32 / 100).max(1), bh - 10, GRAY_LIGHT);
    c.text_center(f, Weight::SemiBold, 22.0, bx + bw / 2, by + bh / 2 + 8, &format!("{} %", level), BLACK);
    if charging {
        let (x, y) = ((bx - 22) as f32, (by + 2) as f32);
        for (a, b) in [((12.0, 0.0), (2.0, 15.0)), ((2.0, 15.0), (14.0, 13.0)), ((14.0, 13.0), (4.0, 28.0))] {
            c.line(x + a.0, y + a.1, x + b.0, y + b.1, 3.0, BLACK);
        }
        return bx - 22;
    }
    bx
}
/// Wi-Fi fan ending at `right` on baseline `base`: a dot and three arcs, black up to the signal strength.
/// Without a link: gray arcs, crossed out.
fn wifi(c: &mut Canvas, right: i32, base: i32, dbm: Option<i32>) {
    let (cx, cy) = ((right - 18) as f32, (base - 1) as f32);
    let filled = dbm.map(crate::wifi::bars).unwrap_or(0);
    c.disc(cx, cy - 2.0, 3.5, if dbm.is_some() { BLACK } else { GRAY_LIGHT });
    for (i, r) in [10.0f32, 17.5, 25.0].into_iter().enumerate() {
        let ink = if (i as u32) < filled { BLACK } else { GRAY_LIGHT };
        let steps = 8;
        let point = |k: i32| {
            let a = (-135.0 + 90.0 * k as f32 / steps as f32).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        };
        for k in 0..steps {
            let ((x0, y0), (x1, y1)) = (point(k), point(k + 1));
            c.line(x0, y0, x1, y1, 3.5, ink);
        }
    }
    if dbm.is_none() {
        c.line(cx - 15.0, cy - 25.0, cx + 15.0, cy + 2.0, 3.5, BLACK);
    }
}
/// Bottom bar: ‹ previous page, current page title and dots, next page ›.
fn nav(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let n = s.cfg.pages.len();
    let title = |i: usize| s.cfg.pages[i % n].title.as_str();
    for (target, rect, label) in [(Target::Prev, prev_rect(), title(s.page + n - 1)), (Target::Next, next_rect(), title(s.page + 1))] {
        let (x, y, w, h) = rect;
        let black = s.pressed == Some(target);
        let (bg, ink) = if black { (BLACK, WHITE) } else { (WHITE, BLACK) };
        c.rect(x, y, w, h, bg);
        c.frame(x, y, w, h, 2, BLACK);
        let (cy, size) = (y + h / 2, 11.0);
        let label = fit(f, Weight::Regular, 19.0, label, w - 76);
        if target == Target::Prev {
            let cx = (x + 30) as f32;
            c.line(cx + size * 0.5, cy as f32 - size, cx - size * 0.5, cy as f32, 3.5, ink);
            c.line(cx - size * 0.5, cy as f32, cx + size * 0.5, cy as f32 + size, 3.5, ink);
            c.text(f, Weight::Regular, 19.0, x + 54, cy + 7, &label, ink);
        } else {
            let cx = (x + w - 30) as f32;
            c.line(cx - size * 0.5, cy as f32 - size, cx + size * 0.5, cy as f32, 3.5, ink);
            c.line(cx + size * 0.5, cy as f32, cx - size * 0.5, cy as f32 + size, 3.5, ink);
            c.text_right(f, Weight::Regular, 19.0, x + w - 54, cy + 7, &label, ink);
        }
    }
    let mid = w() / 2;
    let current = fit(f, Weight::SemiBold, 22.0, title(s.page), w() - 2 * (MARGIN + nav_w() + 16));
    c.text_center(f, Weight::SemiBold, 22.0, mid, nav_y() + 32, &current, BLACK);
    let step = 20;
    let x0 = mid - (n as i32 - 1) * step / 2;
    for i in 0..n {
        let (dx, dy) = ((x0 + i as i32 * step) as f32, (nav_y() + 54) as f32);
        c.disc(dx, dy, 5.5, BLACK);
        if i != s.page {
            c.disc(dx, dy, 3.5, WHITE);
        }
    }
}

/// Text scale of a tile: bigger tiles get bigger text.
fn scale(h: i32) -> f32 {
    (h as f32 / BASE_TILE_H).clamp(1.0, 1.8)
}

/// Where the picture of an image tile goes: between the name and the detail line.
fn image_area(r: Rect, tile: &Tile) -> Rect {
    let (x, y, w, h) = r;
    let k = scale(h);
    let top = if tile.name.is_empty() { 4 } else { (36.0 * k) as i32 };
    let bottom = if tile.detail.is_none() { 4 } else { (28.0 * k) as i32 };
    (x + 4, y + top, w - 8, h - top - bottom)
}

/// Image tile: white, no border; the name above, the picture centered, the detail below.
fn image_tile(c: &mut Canvas, f: &mut Fonts, tile: &Tile, v: &View, r: Rect, img: Option<&Gray>) {
    let (x, y, w, h) = r;
    let k = scale(h);
    let pad = (14.0 * k) as i32;
    if !tile.name.is_empty() {
        let name = fit(f, Weight::Regular, 16.0 * k, &tile.name, w - 2 * pad);
        c.text(f, Weight::Regular, 16.0 * k, x + pad, y + (28.0 * k) as i32, &name, GRAY_TEXT);
    }
    if let Some(img) = img {
        let (ax, ay, aw, ah) = image_area(r, tile);
        c.image(ax + (aw - img.w as i32) / 2, ay + (ah - img.h as i32) / 2, img.w, img.h, &img.px);
    }
    let detail = if v.alerts.is_empty() { v.detail.clone() } else { v.alerts.join(", ") };
    if !detail.is_empty() {
        let d = fit(f, Weight::Regular, 14.0 * k, &detail, w - 2 * pad);
        c.text_center(f, Weight::Regular, 14.0 * k, x + w / 2, y + h - (13.0 * k) as i32, &d, GRAY_TEXT);
    }
}

/// One warning per line; the last of the `max` lines holds those left.
fn alert_lines(alerts: &[String], max: usize) -> Vec<String> {
    let (alone, rest) = alerts.split_at(if alerts.len() > max { max - 1 } else { alerts.len() });
    alone.iter().cloned().chain((!rest.is_empty()).then(|| rest.join(", "))).collect()
}

/// Side of a tile's icon: grows with the text, but leaves room for the name on a narrow tile.
fn icon_size(w: i32, h: i32) -> i32 {
    ((34.0 * scale(h)).round() as i32).min(w / 6)
}

/// Size of a tile's name: up to a quarter smaller when it does not fit in `max` pixels.
fn name_size(f: &mut Fonts, w: Weight, size: f32, name: &str, max: i32) -> f32 {
    let mut s = size;
    while s > size * 0.75 && f.width(w, s, name) > max {
        s -= 1.0;
    }
    s
}

/// One tile: name at the top, warnings below it, value (and unit) in the middle, detail at the bottom. Controls are white with a
/// black border, readings gray; black when on or active. `pressed` inverts it under the finger. Text grows with
/// the tile.
fn tile_box(c: &mut Canvas, f: &mut Fonts, name: &str, v: &View, r: Rect, pressed: bool) {
    let (x, y, w, h) = r;
    let k = scale(h);
    let u = |v: f32| (v * k).round() as i32;
    let black = v.black != pressed;
    let (bg, ink, sub) = if black { (BLACK, WHITE, GRAY_LIGHT) } else { (if v.control { WHITE } else { GRAY }, BLACK, GRAY_TEXT) };
    c.rect(x, y, w, h, bg);
    if v.control {
        c.frame(x, y, w, h, 2, if v.disabled { GRAY_BORDER } else { BLACK });
    }
    let main = if v.disabled { sub } else { ink };
    let pad = u(14.0);
    let inner = w - 2 * pad;
    let (nw, ns, nc) = if v.control { (Weight::SemiBold, 19.0 * k, main) } else { (Weight::Regular, 16.0 * k, sub) };
    let icon_w = icon_size(w, h);
    let name_w = if v.icon.is_some() { inner - icon_w - u(8.0) } else { inner };
    let ns = name_size(f, nw, ns, name, name_w);
    let label = fit(f, nw, ns, name, name_w);
    c.text(f, nw, ns, x + pad, y + u(28.0), &label, nc);
    if let Some(icon) = v.icon {
        // Centered on the name, and above the first warning
        icon.draw(c, x + w - pad - icon_w, y + u(22.0) - icon_w / 2, icon_w, bg, main);
    }

    let baseline = y + h - u(36.0);
    let (pw, ph) = (u(44.0), u(24.0));
    let reserve = if v.switch.is_some() { pw + u(12.0) } else { 0 };
    let unit_size = 17.0 * k;
    let unit_w = if v.unit.is_empty() { 0 } else { f.width(Weight::Regular, unit_size, &v.unit) + u(5.0) };
    let mut size: f32 = if v.control { 24.0 } else { 34.0 } * k;
    while size > 16.0 && f.width(Weight::Regular, size, &v.value) + unit_w > inner - reserve {
        size -= 2.0;
    }
    let value = fit(f, Weight::Regular, size, &v.value, inner - reserve - unit_w);
    let end = c.text(f, Weight::Regular, size, x + pad, baseline, &value, main);
    if !v.unit.is_empty() {
        c.text(f, Weight::Regular, unit_size, end + u(5.0), baseline, &v.unit, sub);
    }
    if let Some(on) = v.switch {
        let (px, py) = (x + w - pad - pw, baseline - ph + u(2.0));
        c.rounded_rect(px, py, pw, ph, ph / 2, bg, Some((2, main)));
        let knob_x = if on { px + pw - ph / 2 } else { px + ph / 2 };
        c.disc(knob_x as f32, (py + ph / 2) as f32, 7.0 * k, main);
    }
    if !v.detail.is_empty() {
        let mut ds = 14.0 * k;
        while ds > 12.0 * k && f.width(Weight::Regular, ds, &v.detail) > inner {
            ds -= 0.5;
        }
        let d = fit(f, Weight::Regular, ds, &v.detail, inner);
        c.text(f, Weight::Regular, ds, x + pad, y + h - u(13.0), &d, sub);
    }
    for (i, line) in alert_lines(&v.alerts, ((h - u(98.0)) / u(18.0)).max(1) as usize).iter().enumerate() {
        let line = fit(f, Weight::SemiBold, 14.0 * k, line, inner);
        c.text(f, Weight::SemiBold, 14.0 * k, x + pad, y + u(50.0) + i as i32 * u(18.0), &line, main);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_fills_the_screen_and_keeps_same_row_sections_together() {
        let cfg = Config::parse(
            r#"{"columns": 6, "sections": [
                {"title": "A", "tiles": [{"name": "a1", "entity": "sensor.a"}, {"name": "a2", "entity": "sensor.b"}]},
                {"title": "B", "same_row": true, "tiles": [{"name": "b1", "entity": "sensor.c"}]},
                {"title": "C", "tiles": [{"name": "c1", "entity": "sensor.d"}]}
            ]}"#,
        )
        .unwrap();
        let l = &Layout::all(&cfg, None)[0];
        assert_eq!(l.tiles.len(), 4);
        // b1 continues the first row, C starts a second one
        assert_eq!(l.tiles[2].2 .1, l.tiles[0].2 .1);
        assert!(l.tiles[3].2 .1 > l.tiles[0].2 .1);
        assert_eq!(l.labels.len(), 3);
        let last = l.tiles[3].2;
        assert!(last.1 + last.3 <= grid_bottom(1) && last.0 + last.2 <= w() - MARGIN);
        assert_eq!(l.hit(last.0 + 5, last.1 + 5), Some(3));
        assert_eq!(l.hit(0, 0), None);
    }

    #[test]
    fn warnings_share_the_last_line_when_there_are_too_many() {
        let a: Vec<String> = ["a", "b", "c"].map(String::from).into();
        assert_eq!(alert_lines(&a, 3), ["a", "b", "c"]);
        assert_eq!(alert_lines(&a, 2), ["a", "b, c"]);
        assert_eq!(alert_lines(&a, 1), ["a, b, c"]);
        assert!(alert_lines(&[], 1).is_empty());
    }

    #[test]
    fn icons_parse_and_unknown_ones_are_refused() {
        let page =
            |icon: &str| format!(r#"{{"pages": [{{"title": "A", "tiles": [{{"name": "a", "entity": "climate.a", "icon": "{icon}"}}]}}]}}"#);
        let ok = Config::parse(&page("ac")).unwrap();
        assert_eq!(ok.tiles().next().unwrap().icon, Some(Icon::Ac));
        assert!(Config::parse(&page("bogus")).is_err());
    }

    #[test]
    fn a_name_next_to_an_icon_shrinks_before_it_is_cut() {
        let mut f = Fonts::load();
        // a tall and narrow tile, as with four columns and two rows
        let (w, h) = (238, 275);
        let k = scale(h);
        let room = w - 2 * (14.0 * k) as i32 - icon_size(w, h) - (8.0 * k) as i32;
        let size = name_size(&mut f, Weight::SemiBold, 19.0 * k, "Charging", room);
        assert!(size < 19.0 * k && size >= 19.0 * k * 0.75 - 1.0);
        assert_eq!(fit(&mut f, Weight::SemiBold, size, "Charging", room), "Charging");
        assert_eq!(name_size(&mut f, Weight::SemiBold, 19.0 * k, "Car", room), 19.0 * k);
    }

    #[test]
    fn a_wide_tile_covers_two_columns() {
        let cfg = Config::parse(
            r#"{"columns": 4, "tiles_note": null}"#
                .replace(
                    r#", "tiles_note": null"#,
                    r#", "pages": [{"title": "Car", "tiles": [
                {"name": "", "image": "car.pgm", "span": 2}, {"name": "a", "entity": "sensor.a"}, {"name": "b", "entity": "sensor.b"},
                {"name": "c", "entity": "sensor.c"}]}]"#,
                )
                .as_str(),
        )
        .unwrap();
        let l = &Layout::all(&cfg, None)[0];
        let (wide, one) = (l.tiles[0].2, l.tiles[1].2);
        assert_eq!(wide.2, 2 * one.2 + GAP);
        assert_eq!(one.0, wide.0 + wide.2 + GAP);
        // the fourth tile does not fit in the first row
        assert!(l.tiles[3].2 .1 > wide.1);
    }

    #[test]
    fn columns_are_chosen_to_fill_the_page() {
        let (w, h) = (w() - 2 * MARGIN, grid_bottom(2) - TOP);
        assert_eq!(auto_columns(6, w, h), 3);
        assert_eq!(auto_columns(8, w, h), 4);
        assert_eq!(auto_columns(4, w, h), 2);
        // not one short row with the page empty below
        assert_eq!(auto_columns(5, w, h), 3);
        assert_eq!(auto_columns(1, w, h), 1);
    }

    #[test]
    fn pages_leave_room_for_the_navigation_bar() {
        let cfg = Config::parse(include_str!("../tiles.example.json")).unwrap();
        for l in Layout::all(&cfg, None) {
            assert!(l.tiles.iter().all(|t| t.2 .2 >= 80 && t.2 .3 >= 80 && t.2 .1 + t.2 .3 <= nav_y() - GAP));
        }
        assert_eq!(nav_hit(2, prev_rect().0 + 1, nav_y() + 1), Some(Target::Prev));
        assert_eq!(nav_hit(2, w() - MARGIN - 1, nav_y() + 1), Some(Target::Next));
        assert_eq!(nav_hit(1, prev_rect().0 + 1, nav_y() + 1), None);
    }

    #[test]
    fn portrait_layouts_stay_on_the_portrait_canvas() {
        set_portrait(true);
        assert_eq!((w(), h()), (758, 1024));
        let cfg = Config::parse(
            r#"{"orientation": "portrait", "columns": 4, "portrait_columns": 3, "pages": [
                {"title": "A", "tiles": [{"name": "a", "entity": "sensor.a"}, {"name": "b", "entity": "sensor.b"},
                    {"name": "c", "entity": "sensor.c"}, {"name": "d", "entity": "sensor.d"}]},
                {"title": "B", "portrait_columns": 2, "tiles": [{"name": "a", "entity": "sensor.a"}, {"name": "b", "entity": "sensor.b"},
                    {"name": "c", "entity": "sensor.c"}]}]}"#,
        )
        .unwrap();
        let layouts = Layout::all(&cfg, None);
        // the page's portrait columns win over the global ones; `columns` is not used in portrait
        let xs = |l: &Layout| l.tiles.iter().map(|t| t.2 .0).collect::<std::collections::BTreeSet<_>>().len();
        assert_eq!((xs(&layouts[0]), xs(&layouts[1])), (3, 2));
        for l in &layouts {
            assert!(l.tiles.iter().all(|t| t.2 .0 + t.2 .2 <= w() - MARGIN && t.2 .1 + t.2 .3 <= nav_y() - GAP));
        }
        let (prev, next) = (prev_rect(), next_rect());
        assert!(prev.0 + prev.2 < next.0 && next.0 + next.2 <= w() - MARGIN);
        assert_eq!(nav_hit(2, next.0 + 1, nav_y() + 1), Some(Target::Next));
        let (x, y, bw, bh) = exit_rect();
        assert!(x + bw <= w() - MARGIN && y + bh < HEADER_H);
        assert_eq!(exit_hit(w() - 1, 0), Some(Target::Exit));
    }

    #[test]
    fn the_x_button_is_in_the_header_and_easy_to_hit() {
        let (x, y, bw, bh) = exit_rect();
        assert!(x + bw <= w() - MARGIN && y + bh < HEADER_H && HEADER_H < TOP);
        assert_eq!(exit_hit(x + bw / 2, y + bh / 2), Some(Target::Exit));
        // the touch area reaches the corner of the screen, so it is bigger than the box
        assert_eq!(exit_hit(w() - 1, 0), Some(Target::Exit));
        assert_eq!(exit_hit(x - 10, HEADER_H - 1), Some(Target::Exit));
        assert_eq!(exit_hit(x - 11, 40), None);
        assert_eq!(exit_hit(x + bw / 2, HEADER_H), None);
    }
}
