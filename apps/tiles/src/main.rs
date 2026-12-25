//! tiles — a config-driven Home Assistant tile panel for a Kindle Paperwhite, in landscape (1024 × 758) or portrait (`"orientation": "portrait"`).
//!
//! A header (clock, Wi-Fi signal, Kindle battery, outside temperature, sky), then one or more pages of tiles described in `tiles.json` (see
//! `tiles.example.json` and `config.rs`): readings, pictures, and controls for lights, switches, scripts, locks and
//! vacuums. With several pages, a bottom bar has ‹ › buttons; a horizontal swipe also changes page, and the panel
//! goes back to the first page after `home_after_seconds` without a touch. With `auto_scroll_seconds` the pages also
//! turn by themselves (`scroll.rs`). States arrive live over the HA WebSocket. A tile inverts as soon as the finger
//! touches it (fast waveform), the command is sent when the finger lifts, and HA's real state then confirms it.
//!
//! With an `mqtt` file in the app folder, the Kindle also appears in HA as a device with its battery (`report.rs`).
//!
//! On the Paperwhite it is started by `kindle/paperwhite/app.sh` (folder `/mnt/us/hadash`, binary named in
//! `app_name`). Preview on a computer: `TILES_CONFIG_FILE=tiles.json tools/preview.sh tiles [PREVIEW_PAGE=2]` with
//! HA_HOST and HA_TOKEN.

mod clock;
mod config;
mod draw;
mod forecast;
mod icons;
mod image;
mod light;
mod night;
mod report;
mod scroll;
mod state;
mod texts;
mod wan;
mod warnings;
mod wifi;

use clock::epoch;
use config::{Kind, Tile};
use draw::Layout;
use kindle_ui::canvas::{Canvas, Fonts};
use kindle_ui::screen::{app_dir, setting, Model, Screen};
use kindle_ui::{display, ha, i18n, input};
use state::{State, Target};
use std::collections::HashSet;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const BUILD: u32 = 22;
const DEFAULT_DIR: &str = "/mnt/us/hadash";
/// Written on a deliberate exit (X button, or 3 s press): the Paperwhite scripts do not restart the app until the next boot.
const PAUSE_FILE: &str = "/tmp/kindle-ha-pause";
/// Written when the power button is pressed: the Paperwhite scripts give the Kindle back its UI and real sleep.
const SLEEP_FILE: &str = "/tmp/kindle-ha-sleep";
/// Full refresh (clears e-ink ghosts) at most this often, besides reconnections and page changes.
const FLASH_EVERY: Duration = Duration::from_secs(30 * 60);
/// HA changes are grouped: at most one redraw this often (power sensors change every few seconds, and each
/// gray refresh takes ~0.7 s during which touches wait). Override with the `refresh_seconds` file.
const DEFAULT_REFRESH: u64 = 5;
/// Resting at night, a refresh first asks HA for the states: drawn when they are in, or after this long without them.
const SNAPSHOT_WAIT: Duration = Duration::from_secs(3);
/// States of one answer arrive together: drawn this long after the last one.
const SNAPSHOT_CALM: Duration = Duration::from_millis(200);
/// A swipe: the finger moves at least this far sideways, clearly more than up or down.
const SWIPE_MIN: i32 = 120;

enum Event {
    Ha(ha::Message),
    Touch(input::Touch),
    Power,
    /// The Wi-Fi restart is over.
    Wifi,
}

fn lipc(prop: &str, value: Option<&str>) -> String {
    let mut c = Command::new(if value.is_some() { "lipc-set-prop" } else { "lipc-get-prop" });
    c.args(["com.lab126.powerd", prop]);
    if let Some(v) = value {
        c.arg(v);
    }
    c.output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

fn battery() -> Option<(u32, bool)> {
    // Preview on a computer: "52" or "52+" (charging)
    if let Ok(v) = std::env::var("PREVIEW_BATTERY") {
        return v.trim_end_matches('+').parse().ok().map(|l| (l, v.ends_with('+')));
    }
    let level = lipc("battLevel", None).parse().ok()?;
    Some((level, lipc("isCharging", None) == "1"))
}

/// Tile `k` of the current page.
fn tile<'a>(s: &'a State, layouts: &[Layout], k: usize) -> &'a Tile {
    let (si, ti, _) = layouts[s.page].tiles[k];
    &s.cfg.pages[s.page].sections[si].tiles[ti]
}

/// Can tile `k` of the current page be pressed now?
fn pressable(s: &State, layouts: &[Layout], k: usize) -> bool {
    let v = s.view(tile(s, layouts, k), k);
    s.connected && v.control && !v.disabled
}

/// What a finger at (x, y) would press: the X button, a navigation button, or a tile that can be pressed.
fn target_at(s: &State, layouts: &[Layout], x: i32, y: i32) -> Option<Target> {
    draw::exit_hit(x, y)
        .or_else(|| draw::nav_hit(s.cfg.pages.len(), x, y))
        .or_else(|| layouts.get(s.page).and_then(|l| l.hit(x, y)).filter(|k| pressable(s, layouts, *k)).map(Target::Tile))
}

/// Acts on a tap on tile `k` of the current page. Returns true if the screen should change.
fn tap(s: &mut State, ha: &ha::Ha, layouts: &[Layout], k: usize) -> bool {
    if !pressable(s, layouts, k) {
        return false;
    }
    let tile = tile(s, layouts, k);
    let raw = s.raw(&tile.entity, None);
    let domain = tile.domain().to_string();
    let kind = tile.kind();
    // (service, state shown at once, confirmation needed by default)
    let (service, optimistic, confirm) = match kind {
        Kind::Sensor | Kind::Image => return false,
        Kind::Toggle => {
            let on = tile.is_on(&raw);
            (format!("{}.{}", domain, if on { "turn_off" } else { "turn_on" }), Some(if on { "off" } else { "on" }), false)
        }
        Kind::Button => {
            let service = if matches!(domain.as_str(), "button" | "input_button") { "press" } else { "turn_on" };
            (format!("{}.{}", domain, service), None, false)
        }
        Kind::Lock => {
            let locked = raw == "locked";
            (if locked { "lock.unlock" } else { "lock.lock" }.to_string(), Some(if locked { "unlocking" } else { "locking" }), locked)
        }
        Kind::Vacuum => {
            let busy = matches!(raw.as_str(), "cleaning" | "returning");
            let service = if busy { "vacuum.return_to_base" } else { "vacuum.start" };
            (service.to_string(), Some(if busy { "returning" } else { "cleaning" }), false)
        }
    };
    let service = tile.service.clone().unwrap_or(service);
    let entity = tile.entity.clone();
    if tile.confirm.unwrap_or(confirm) && !s.is_armed(k) {
        eprintln!("tiles: {} → waiting for confirmation", entity);
        s.armed = Some((k, Instant::now()));
        return true;
    }
    s.armed = None;
    let Some((d, sv)) = service.split_once('.') else {
        eprintln!("tiles: invalid service {}", service);
        return false;
    };
    eprintln!("tiles: {} → {}", entity, service);
    ha.service(d, sv, &entity);
    if let Some(o) = optimistic {
        s.values.insert(entity, o.into());
    }
    if kind == Kind::Button {
        s.sent = Some((k, Instant::now()));
    }
    true
}

/// Shows page `page`; confirmations and "sent" marks belong to the page left.
fn go_to(s: &mut State, page: usize) {
    s.page = page;
    s.pressed = None;
    s.armed = None;
    s.sent = None;
    s.exit_armed = None;
}

/// Page after a swipe from `from` to (x, y): left → next, right → previous.
fn swipe(s: &State, from: (i32, i32), x: i32, y: i32) -> Option<usize> {
    let n = s.cfg.pages.len();
    let (dx, dy) = (x - from.0, y - from.1);
    if n < 2 || dx.abs() < SWIPE_MIN || dx.abs() < 2 * dy.abs() {
        return None;
    }
    Some(if dx < 0 { (s.page + 1) % n } else { (s.page + n - 1) % n })
}

/// Sets the front light without waiting for powerd.
fn set_light(level: u32) {
    eprintln!("tiles: light {}", level);
    std::thread::spawn(move || {
        drop(lipc("flIntensity", Some(&level.to_string())));
        if level == 0 {
            let _ = std::fs::write(light::SYSFS, "0");
        }
    });
}

/// Leaves the light at its day level and Wi-Fi power saving on for the Kindle UI, then exits.
fn exit(light: &Option<light::FrontLight>, power_save: bool) -> ! {
    if let Some(l) = light {
        lipc("flIntensity", Some(&l.day_level.to_string()));
    }
    if power_save {
        wifi::set(true);
    }
    wifi::restore();
    wan::restore();
    std::process::exit(0);
}

/// Leaves the panel for the Kindle UI, which stays until the next boot or until the dashboard is started again
/// from the Kindle (`documents/hadash-start.sh` removes the pause file).
fn leave(light: &Option<light::FrontLight>, power_save: bool) -> ! {
    let _ = std::fs::write(PAUSE_FILE, "");
    exit(light, power_save)
}

fn show(canvas: &mut Canvas, fonts: &mut Fonts, s: &State, layouts: &[Layout], flash: bool, wf: display::Waveform) {
    draw::screen(canvas, fonts, s, layouts, BUILD);
    if let Err(e) = display::show_with(canvas, flash, wf) {
        eprintln!("tiles: display: {}", e);
    }
}

fn main() {
    let dir = app_dir(DEFAULT_DIR);
    let t = texts::texts(i18n::lang(&dir));
    eprintln!("tiles: build {}", BUILD);
    let token = setting("HA_TOKEN", &dir, "token").expect("no Home Assistant token");
    let cfg = config::Config::load(&dir);
    let portrait = cfg.orientation == config::Orientation::Portrait;
    draw::set_portrait(portrait);
    let layouts = Layout::all(&cfg, Some(&dir));
    let refresh =
        Duration::from_secs(setting("REFRESH_SECONDS", &dir, "refresh_seconds").and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_REFRESH));

    let (tx, rx) = channel();
    let (tx_ha, rx_ha) = channel();
    let (tx_touch, rx_touch) = channel();
    let (tx_power, rx_power) = channel();
    let screen = Screen::new(Model::Paperwhite2, !portrait);
    let ha = ha::connect_with_forecasts(&dir, token, cfg.entities(), cfg.forecasts(), tx_ha);
    let mut report = report::start(&dir, BUILD);
    input::listen_with_down(tx_touch, screen, setting("TOUCH", &dir, "touch").unwrap_or_default());
    input::home_button(tx_power.clone());
    // Paperwhite 1: the power button is not an input key but `yoshi_button/pbutton_sense`, polled
    let button_poll = Arc::new(AtomicU64::new(night::BUTTON_POLL));
    input::power_button_every(tx_power, button_poll.clone());
    let t1 = tx.clone();
    std::thread::spawn(move || rx_ha.into_iter().for_each(|m| drop(t1.send(Event::Ha(m)))));
    let t2 = tx.clone();
    std::thread::spawn(move || rx_power.into_iter().for_each(|_| drop(t2.send(Event::Power))));
    let tx_wifi = tx.clone();
    std::thread::spawn(move || rx_touch.into_iter().for_each(|m| drop(tx.send(Event::Touch(m)))));

    let mut fonts = Fonts::load();
    let mut canvas = Canvas::new(&screen);
    let mut s = State::new(cfg, t);
    let mut scroll = scroll::Scroll::new(s.cfg.home_after_seconds, s.cfg.auto_scroll_seconds, s.cfg.pages.len(), Instant::now());
    // Preview of another page, as if just chosen by hand: it stays until the auto-return
    if let Some(p) = std::env::var("PREVIEW_PAGE").ok().and_then(|v| v.parse::<usize>().ok()) {
        s.page = p.saturating_sub(1).min(s.cfg.pages.len().saturating_sub(1));
        scroll.touched(Instant::now());
    }
    // Preview of the X button waiting for its second tap; an hour ahead, so it does not time out during the preview
    if std::env::var("PREVIEW_EXIT").is_ok() {
        s.exit_armed = Some(Instant::now() + Duration::from_secs(3600));
    }
    // Preview of the night rest: the "Zzz" in the header
    let preview_rest = std::env::var("PREVIEW_REST").is_ok();
    s.resting = preview_rest;
    // Preview of states the home is not in now: "cover.trunk=open,sensor.car_charging=charging"
    let preview: std::collections::HashMap<String, String> = std::env::var("PREVIEW_STATES")
        .map(|v| v.split(',').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect())
        .unwrap_or_default();
    s.battery = battery();
    s.wifi = wifi::read();
    let charger = wifi::Charger::new();
    let power_save = s.cfg.wifi_power_save_on_battery_only;
    if power_save {
        wifi::set(!charger.connected());
    }
    if s.cfg.stop_3g {
        wan::stop();
    }
    if let Some(r) = report.as_mut() {
        r.battery(s.battery);
    }
    let mut redraw = true;
    // Redraw at once, without waiting for `refresh` (confirmation over, connection lost or back)
    let mut urgent = true;
    let mut flash_next = true;
    let mut last_flash: Option<Instant> = None;
    let mut last_draw: Option<Instant> = None;
    let mut fast_until: Option<Instant> = None;
    let mut last_touch = Instant::now();
    // Where the finger went down
    let mut down_at: Option<(i32, i32)> = None;
    let shown: Vec<HashSet<String>> = (0..s.cfg.pages.len()).map(|p| s.cfg.page_entities(p).into_iter().collect()).collect();
    let saver = night::Night::new(s.cfg.night_rest, s.cfg.night_refresh_minutes, s.cfg.home_after_seconds);
    let mut restarts = s.cfg.restart_wifi.then(wifi::Restarts::new);
    if let Some(r) = restarts.as_mut() {
        r.power(charger.connected());
    }
    let mut was_night = false;
    // Resting: when to draw what the last snapshot brought
    let mut draw_at: Option<Instant> = None;
    // Minute last handled, and when the battery and the Wi-Fi were last read
    let mut tick = epoch() / 60;
    let mut last_check = Instant::now();
    let mut light = s.cfg.light.clone().map(|l| light::FrontLight::new(l, lipc("flIntensity", None).parse().ok()));
    // The touch that turned the light on: nothing else happens until the finger lifts
    let mut waking = false;

    loop {
        let now = Instant::now();
        let night = light.as_ref().map(|l| l.is_night(((epoch() + s.offset).rem_euclid(86_400) / 60) as u32)).unwrap_or(false);
        if was_night && !night && saver.saves() {
            // The night went by without the regular flashes
            flash_next = true;
        }
        was_night = night;
        // With the night rest, the panel goes to rest first: a closed connection then stays quiet
        if s.resting || !(night && saver.saves()) {
            if let Some(r) = restarts.as_mut().filter(|_| !preview_rest) {
                if r.due(night, last_touch.elapsed()) {
                    ha.reconnect();
                    let tx = tx_wifi.clone();
                    wifi::restart(move || drop(tx.send(Event::Wifi)));
                }
            }
        }
        // The night is over, but not yet the Wi-Fi restart: the tiles are still those of the evening
        let held = s.resting && !night && restarts.as_ref().is_some_and(|r| r.running()) && saver.rests(true, last_touch.elapsed());
        // Not on a page about to be left: its tiles would be the ones that stay
        let rests = preview_rest || held || saver.rests(night, last_touch.elapsed()) && scroll.next(s.page, now, night).is_none();
        if rests != s.resting {
            s.resting = rests;
            eprintln!("tiles: {}", if rests { "resting for the night" } else { "live again" });
            button_poll.store(if rests { night::BUTTON_POLL_RESTING } else { night::BUTTON_POLL }, Ordering::Relaxed);
            if let Some(r) = &report {
                r.rest(rests);
            }
            if rests {
                ha.pause(if saver.refreshes() { s.cfg.page_entities(s.page) } else { s.cfg.clock_entities() });
                redraw = true;
                urgent = true;
            } else {
                ha.resume();
                flash_next |= !night;
                // What the rest left behind is caught up at once: checks now, one redraw when HA's states are in
                tick = -1;
                draw_at = Some(now + SNAPSHOT_WAIT);
            }
        }
        let mut wait = if redraw {
            // Group a burst of changes; and no more than one HA-driven redraw per `refresh`
            let calm = Duration::from_millis(150);
            if urgent {
                calm
            } else {
                last_draw.map(|d| refresh.saturating_sub(d.elapsed()).max(calm)).unwrap_or(calm)
            }
        } else {
            Duration::from_secs((60 - epoch() % 60) as u64)
        };
        if tick < 0 {
            wait = Duration::ZERO;
        }
        if let Some(at) = draw_at {
            wait = wait.min(at.saturating_duration_since(now));
        }
        for (slot, d) in [(s.armed, state::CONFIRM), (s.sent, state::SENT)] {
            if let Some((_, when)) = slot {
                wait = wait.min(d.saturating_sub(when.elapsed()) + Duration::from_millis(50));
            }
        }
        if let Some(when) = s.exit_armed {
            wait = wait.min(state::CONFIRM.saturating_sub(when.elapsed()) + Duration::from_millis(50));
        }
        if fast_until.map(|u| u > now).unwrap_or(false) {
            wait = wait.min(Duration::from_millis(250));
        }
        if let Some((_, left)) = scroll.next(s.page, now, night || held) {
            wait = wait.min(left + Duration::from_millis(50));
        }
        if let Some(l) = light.as_mut() {
            if let Some(level) = l.set(l.wanted(last_touch.elapsed(), night)) {
                set_light(level);
            }
            if let Some(d) = l.next_change(last_touch.elapsed(), night) {
                wait = wait.min(d + Duration::from_millis(50));
            }
        }
        match rx.recv_timeout(wait) {
            Ok(Event::Ha(ha::Message::Connected(c))) => {
                // The first frame is drawn before HA's states arrive: flash again once they are in
                if c && !s.connected {
                    flash_next = true;
                }
                if !c && s.connected {
                    s.disconnected_at = Some(if s.resting && s.states_at > 0 { s.states_at } else { epoch() });
                }
                s.connected = c;
                redraw = true;
                urgent = true;
            }
            Ok(Event::Ha(ha::Message::State(id, state, attrs, _))) => {
                s.update(&id, preview.get(&id).cloned().unwrap_or(state), &attrs);
                if s.resting || draw_at.is_some() {
                    draw_at = Some(Instant::now() + SNAPSHOT_CALM);
                } else if shown.get(s.page).map(|e| e.contains(&id)).unwrap_or(true) {
                    redraw = true;
                }
            }
            Ok(Event::Ha(ha::Message::Forecast(entity, kind, list))) => {
                let points = forecast::parse(&list);
                eprintln!("tiles: forecast {} {}: {} entries", entity, kind, points.len());
                if s.cfg.pages.get(s.page).and_then(|p| p.forecast.as_ref()) == Some(&entity) {
                    redraw = true;
                }
                s.forecasts.insert((entity, kind), points);
            }
            Ok(Event::Touch(tc)) if tc.down => {
                last_touch = Instant::now();
                scroll.touched(last_touch);
                if light.as_ref().map(|l| l.is_off()).unwrap_or(false) {
                    // Turned on at the top of the loop; this touch does nothing else
                    waking = true;
                    continue;
                }
                down_at = Some((tc.x, tc.y));
                if let Some(target) = target_at(&s, &layouts, tc.x, tc.y) {
                    s.pressed = Some(target);
                    show(&mut canvas, &mut fonts, &s, &layouts, false, display::Waveform::Fast);
                    fast_until = Some(Instant::now() + Duration::from_secs(2));
                }
            }
            Ok(Event::Touch(tc)) => {
                last_touch = Instant::now();
                scroll.touched(last_touch);
                if std::mem::take(&mut waking) {
                    down_at = None;
                    continue;
                }
                if tc.duration_ms >= 3000 {
                    eprintln!("tiles: exit requested (paused until the next boot)");
                    leave(&light, power_save);
                }
                let was = s.pressed.take();
                let swiped = down_at.take().and_then(|from| swipe(&s, from, tc.x, tc.y));
                let n = s.cfg.pages.len().max(1);
                let page = match (was, target_at(&s, &layouts, tc.x, tc.y)) {
                    _ if swiped.is_some() => swiped,
                    (Some(Target::Prev), Some(Target::Prev)) => Some((s.page + n - 1) % n),
                    (Some(Target::Next), Some(Target::Next)) => Some((s.page + 1) % n),
                    _ => None,
                };
                if let Some(p) = page {
                    eprintln!("tiles: page {}", p + 1);
                    go_to(&mut s, p);
                    scroll.turned(Instant::now());
                    // A page change rewrites most of the screen: one GC16 flash, no ghost of the page left
                    show(&mut canvas, &mut fonts, &s, &layouts, true, display::Waveform::Gray);
                    last_flash = Some(Instant::now());
                    last_draw = last_flash;
                    redraw = false;
                    urgent = false;
                    continue;
                }
                let changed = match (was, target_at(&s, &layouts, tc.x, tc.y)) {
                    (Some(Target::Exit), Some(Target::Exit)) => {
                        if s.is_exit_armed() {
                            eprintln!("tiles: exit button confirmed (paused until the next boot)");
                            leave(&light, power_save);
                        }
                        s.exit_armed = Some(Instant::now());
                        true
                    }
                    (Some(Target::Tile(a)), Some(Target::Tile(b))) if a == b => {
                        tap(&mut s, &ha, &layouts, a);
                        true
                    }
                    (Some(_), _) => true, // finger slid off: nothing sent
                    _ => false,
                };
                if changed {
                    show(&mut canvas, &mut fonts, &s, &layouts, false, display::Waveform::Fast);
                    fast_until = Some(Instant::now() + Duration::from_secs(2));
                }
            }
            Ok(Event::Wifi) => {
                if let Some(r) = restarts.as_mut() {
                    r.done();
                }
                s.wifi = wifi::read();
                if power_save {
                    wifi::set(!charger.connected());
                }
                redraw = true;
            }
            Ok(Event::Power) => {
                // Power button: the app exits; app.sh gives the Kindle back its UI and real sleep
                eprintln!("tiles: button → exit");
                let _ = std::fs::write(SLEEP_FILE, "");
                exit(&light, power_save);
            }
            Err(RecvTimeoutError::Timeout) => {
                if s.armed.map(|(_, w)| w.elapsed() >= state::CONFIRM).unwrap_or(false) {
                    s.armed = None;
                    redraw = true;
                    urgent = true;
                }
                if s.sent.map(|(_, w)| w.elapsed() >= state::SENT).unwrap_or(false) {
                    s.sent = None;
                    redraw = true;
                    urgent = true;
                }
                if s.exit_armed.is_some() && !s.is_exit_armed() {
                    s.exit_armed = None;
                    redraw = true;
                    urgent = true;
                }
                let in_use = s.pressed.is_some() || s.armed.is_some() || s.exit_armed.is_some();
                let now = Instant::now();
                if let Some((p, _)) = scroll.next(s.page, now, night || held).filter(|(_, left)| left.is_zero() && !in_use) {
                    eprintln!("tiles: page {} (automatic)", p + 1);
                    go_to(&mut s, p);
                    scroll.scrolled(now);
                    flash_next = true;
                    redraw = true;
                    urgent = true;
                }
                if epoch() / 60 != tick {
                    // New minute: clock, restart request, battery, Wi-Fi signal and power saving, keep the screensaver away
                    tick = epoch() / 60;
                    if s.resting && saver.reads(tick) {
                        ha.snapshot();
                        draw_at = Some(Instant::now() + SNAPSHOT_WAIT);
                    } else if draw_at.is_none() {
                        redraw = true;
                    }
                    if Path::new(&format!("{}/restart", dir)).exists() {
                        eprintln!("tiles: restart requested");
                        exit(&light, power_save);
                    }
                    if saver.checks(s.resting, last_check.elapsed()) {
                        last_check = Instant::now();
                        s.battery = battery();
                        s.wifi = wifi::read();
                        let connected = charger.connected();
                        if power_save {
                            wifi::set(!connected);
                        }
                        if let Some(r) = restarts.as_mut() {
                            r.power(connected);
                        }
                        if let Some(r) = report.as_mut() {
                            r.battery(s.battery);
                        }
                        lipc("preventScreenSaver", Some("1"));
                    }
                }
                if draw_at.map(|at| at <= Instant::now()).unwrap_or(false) {
                    draw_at = None;
                    redraw = true;
                    urgent = true;
                }
                let due = urgent || last_draw.map(|d| d.elapsed() >= refresh).unwrap_or(true);
                if redraw && due {
                    let flash_every = if night && saver.saves() { Duration::MAX } else { FLASH_EVERY };
                    let flash = std::mem::take(&mut flash_next) || last_flash.map(|f| f.elapsed() >= flash_every).unwrap_or(true);
                    if flash {
                        last_flash = Some(Instant::now());
                    }
                    // Gray (GL16): tiles are full of gray, and DU leaves stale text behind
                    show(&mut canvas, &mut fonts, &s, &layouts, flash, display::Waveform::Gray);
                    last_draw = Some(Instant::now());
                    redraw = false;
                    urgent = false;
                } else if let Err(e) = display::idle() {
                    eprintln!("tiles: display: {}", e);
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        let cfg = config::Config::parse(include_str!("../tiles.example.json")).unwrap();
        State::new(cfg, texts::texts(i18n::Lang::En))
    }

    #[test]
    fn swipes_change_page_and_wrap() {
        let mut s = state();
        let n = s.cfg.pages.len();
        assert_eq!(swipe(&s, (600, 400), 300, 420), Some(1));
        assert_eq!(swipe(&s, (300, 400), 600, 380), Some(n - 1));
        // too short, or mostly vertical: a tap or a scroll, not a swipe
        assert_eq!(swipe(&s, (600, 400), 560, 400), None);
        assert_eq!(swipe(&s, (600, 200), 450, 600), None);
        s.page = n - 1;
        assert_eq!(swipe(&s, (600, 400), 300, 400), Some(0));
    }

    #[test]
    fn page_change_forgets_confirmations() {
        let mut s = state();
        s.armed = Some((1, Instant::now()));
        s.sent = Some((2, Instant::now()));
        s.pressed = Some(Target::Next);
        s.exit_armed = Some(Instant::now());
        go_to(&mut s, 2);
        assert_eq!((s.page, s.armed, s.sent, s.pressed, s.exit_armed), (2, None, None, None, None));
    }

    #[test]
    fn the_exit_button_needs_a_second_tap_in_time() {
        let mut s = state();
        assert!(!s.is_exit_armed());
        s.exit_armed = Some(Instant::now());
        assert!(s.is_exit_armed());
        s.exit_armed = Instant::now().checked_sub(state::CONFIRM + Duration::from_millis(1));
        assert!(!s.is_exit_armed());
        // the X button is found in the top right corner
        let layouts = Layout::all(&s.cfg, None);
        let (x, y, w, h) = draw::exit_rect();
        assert_eq!(target_at(&s, &layouts, x + w / 2, y + h / 2), Some(Target::Exit));
    }
}
