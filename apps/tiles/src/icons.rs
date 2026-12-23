//! Tile icons: Material Design Icons, the set Home Assistant uses, from a small embedded font (`icons/icons.txt` lists
//! them, `tools/build-icons.sh` rebuilds it). `for_entity` gives the icon HA shows for an entity.

use fontdue::{Font, FontSettings};
use kindle_ui::canvas::Canvas;
use serde::Deserialize;
use serde_json::Value;
use std::sync::OnceLock;

/// "name code" per line, the code in hexadecimal.
const NAMES: &str = include_str!("../icons/icons.txt");
/// Height of the baseline above the bottom of the em square, as a share of it (ascent 448, descent 64).
const DESCENT: f32 = 64.0 / 512.0;

/// A small picture at the top right of a tile.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(try_from = "String")]
pub enum Icon {
    /// No icon, even if Home Assistant has one.
    None,
    /// Wall-mounted air conditioner (cooling and heating alike), drawn here.
    Ac,
    /// Character of the icon font.
    Glyph(char),
}

impl TryFrom<String> for Icon {
    type Error = String;

    fn try_from(name: String) -> Result<Icon, String> {
        Icon::named(&name).ok_or_else(|| format!("unknown icon \"{}\" (see apps/tiles/icons/icons.txt)", name))
    }
}

impl Icon {
    /// Icon by name, with or without Home Assistant's "mdi:" prefix.
    pub fn named(name: &str) -> Option<Icon> {
        let name = name.strip_prefix("mdi:").unwrap_or(name);
        match name {
            "none" => Some(Icon::None),
            "ac" => Some(Icon::Ac),
            _ => NAMES
                .lines()
                .filter_map(|l| l.split_once(' '))
                .find(|(n, _)| *n == name)
                .and_then(|(_, code)| u32::from_str_radix(code.trim(), 16).ok())
                .and_then(char::from_u32)
                .map(Icon::Glyph),
        }
    }

    /// Draws the icon in a square of side `s` with its top left corner at (x, y).
    pub fn draw(self, c: &mut Canvas, x: i32, y: i32, s: i32, bg: u8, ink: u8) {
        match self {
            Icon::None => {}
            Icon::Ac => air_conditioner(c, x, y, s, bg, ink),
            Icon::Glyph(ch) => glyph(c, ch, x, y, s, ink),
        }
    }
}

fn font() -> &'static Font {
    static FONT: OnceLock<Font> = OnceLock::new();
    FONT.get_or_init(|| {
        Font::from_bytes(include_bytes!("../icons/icons.ttf").as_slice(), FontSettings::default()).expect("invalid icon font")
    })
}

fn glyph(c: &mut Canvas, ch: char, x: i32, y: i32, s: i32, ink: u8) {
    // One pixel less: an icon as high as the em square covers one more row when its baseline falls between two
    let size = (s - 1) as f32;
    let (m, bitmap) = font().rasterize(ch, size);
    let baseline = y + s - (size * DESCENT).round() as i32;
    let gx = (x + m.xmin).clamp(x, x + (s - m.width as i32).max(0));
    let gy = (baseline - m.height as i32 - m.ymin).clamp(y, y + (s - m.height as i32).max(0));
    for (i, a) in bitmap.iter().enumerate() {
        let (xx, yy) = (gx + (i % m.width) as i32, gy + (i / m.width) as i32);
        if *a == 0 || xx < 0 || yy < 0 || xx as usize >= c.w || yy as usize >= c.h {
            continue;
        }
        let (k, a) = (yy as usize * c.w + xx as usize, *a as u32);
        c.px[k] = ((c.px[k] as u32 * (255 - a) + ink as u32 * a) / 255) as u8;
    }
}

fn air_conditioner(c: &mut Canvas, x: i32, y: i32, s: i32, bg: u8, ink: u8) {
    let sf = s as f32;
    let (xf, yf) = (x as f32, y as f32);
    let t = (sf / 14.0).max(2.0);
    c.rounded_rect(x, y, s, (sf * 0.42) as i32, (sf * 0.12) as i32, bg, Some((t.round() as i32, ink)));
    c.line(xf + sf * 0.18, yf + sf * 0.27, xf + sf * 0.82, yf + sf * 0.27, t * 0.8, ink);
    for k in 0..3 {
        let ax = xf + sf * (0.22 + 0.28 * k as f32);
        c.line(ax, yf + sf * 0.58, ax + sf * 0.06, yf + sf * 0.92, t * 0.8, ink);
    }
}

/// Icon Home Assistant shows for an entity: its `icon` attribute, else the standard one of its device class and state
/// (`raw`, "" when unknown). `None` when HA has only a generic one (plain switches), or one this app does not have.
pub fn for_entity(domain: &str, raw: &str, attributes: Option<&Value>) -> Option<Icon> {
    let attribute = |a: &str| attributes.and_then(|v| v[a].as_str());
    attribute("icon").and_then(Icon::named).or_else(|| standard(domain, attribute("device_class").unwrap_or(""), raw).and_then(Icon::named))
}

/// Home Assistant's own table (`frontend/get_icons`, category `entity_component`), for the icons embedded here.
fn standard(domain: &str, class: &str, raw: &str) -> Option<&'static str> {
    let known = !matches!(raw, "" | "unavailable" | "unknown");
    // Icons that tell the state: none when the state is not known
    let by_state = |active: bool, yes: &'static str, no: &'static str| known.then_some(if active { yes } else { no });
    let on = raw == "on";
    let closed = raw == "closed";
    match (domain, class) {
        ("sensor", "battery") => Some(battery(raw)),
        ("sensor", "power" | "apparent_power" | "reactive_power") => Some("flash"),
        ("sensor", "energy" | "reactive_energy") => Some("lightning-bolt"),
        ("sensor", "temperature" | "temperature_delta") => Some("thermometer"),
        ("sensor", "humidity" | "moisture") => Some("water-percent"),
        ("sensor", "monetary") => Some("cash"),
        ("sensor", "pressure") => Some("gauge"),
        ("sensor", "signal_strength") => Some("wifi"),
        ("sensor", "illuminance") => Some("brightness-5"),
        ("sensor", "carbon_dioxide") => Some("molecule-co2"),
        ("sensor", "timestamp") => Some("clock"),
        ("sensor", "wind_speed") => Some("weather-windy"),
        ("sensor", "precipitation") => Some("weather-rainy"),
        ("sensor", "water") => Some("water"),
        ("sensor", "speed") => Some("speedometer"),
        ("sensor", "current") => Some("current-ac"),
        ("sensor", "voltage" | "frequency") => Some("sine-wave"),
        ("sensor", "gas") => Some("meter-gas"),
        ("binary_sensor", "battery") => by_state(on, "battery-outline", "battery"),
        ("binary_sensor", "battery_charging") => by_state(on, "battery-charging", "battery"),
        ("binary_sensor", "door") => by_state(on, "door-open", "door-closed"),
        ("binary_sensor", "garage_door") => by_state(on, "garage-open", "garage"),
        ("binary_sensor", "lock") => by_state(on, "lock-open-variant", "lock"),
        ("binary_sensor", "moisture") => by_state(on, "water", "water-off"),
        ("binary_sensor", "motion") => by_state(on, "motion-sensor", "motion-sensor-off"),
        ("binary_sensor", "occupancy" | "presence") => by_state(on, "home", "home-outline"),
        ("binary_sensor", "plug" | "power") => by_state(on, "power-plug", "power-plug-off"),
        ("binary_sensor", "smoke") => by_state(on, "smoke-detector-variant-alert", "smoke-detector-variant"),
        ("binary_sensor", "window") => by_state(on, "window-open-variant", "window-closed-variant"),
        ("cover", "door") => by_state(closed, "door-closed", "door-open"),
        ("cover", "garage") => by_state(closed, "garage", "garage-open"),
        ("cover", "gate") => by_state(closed, "gate", "gate-open"),
        ("cover", "window") => by_state(closed, "window-closed-variant", "window-open-variant"),
        ("switch", "outlet") => by_state(on, "power-plug", "power-plug-off"),
        ("light", _) => by_state(on, "lightbulb", "lightbulb-off"),
        ("fan", _) => by_state(on, "fan", "fan-off"),
        ("lock", _) => by_state(matches!(raw, "unlocked" | "open"), "lock-open-variant", "lock"),
        ("climate", _) => Some("thermostat"),
        ("vacuum", _) => Some("robot-vacuum"),
        ("script", _) => Some("script-text"),
        ("scene", _) => Some("palette"),
        _ => None,
    }
}

/// Battery filled to the level, in steps of 10 % rounded down as HA does.
fn battery(raw: &str) -> &'static str {
    const LEVELS: [&str; 11] = [
        "battery-alert",
        "battery-10",
        "battery-20",
        "battery-30",
        "battery-40",
        "battery-50",
        "battery-60",
        "battery-70",
        "battery-80",
        "battery-90",
        "battery",
    ];
    match raw.parse::<f64>() {
        Ok(v) if v.is_finite() => LEVELS[(v / 10.0).clamp(0.0, 10.0) as usize],
        _ => "battery-unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kindle_ui::canvas::{BLACK, WHITE};
    use serde_json::json;

    fn canvas() -> Canvas {
        Canvas { px: vec![WHITE; 100 * 100], w: 100, h: 100, rotate: false }
    }

    #[test]
    fn every_icon_draws_inside_its_square() {
        let names = NAMES.lines().map(|l| l.split(' ').next().unwrap());
        for name in names.chain(["ac"]) {
            let icon = Icon::named(name).unwrap_or_else(|| panic!("{name}: no code"));
            if let Icon::Glyph(ch) = icon {
                assert_ne!(font().lookup_glyph_index(ch), 0, "{name}: not in the font");
            }
            for s in [34, 61] {
                let mut c = canvas();
                icon.draw(&mut c, 20, 20, s, WHITE, BLACK);
                let inked = |i: &usize| c.px[*i] != WHITE;
                assert!((0..c.px.len()).filter(inked).count() > 20, "{name}: empty");
                let inside = |v: usize| (20..20 + s as usize).contains(&v);
                assert!((0..c.px.len()).filter(inked).all(|i| inside(i % 100) && inside(i / 100)), "{name}: outside at {s}");
            }
        }
    }

    #[test]
    fn names_take_the_prefix_of_home_assistant() {
        assert!(Icon::named("washing-machine").is_some());
        assert_eq!(Icon::named("mdi:washing-machine"), Icon::named("washing-machine"));
        assert_eq!((Icon::named("ac"), Icon::named("none")), (Some(Icon::Ac), Some(Icon::None)));
        assert_eq!((Icon::named("bogus"), Icon::named("")), (None, None));
    }

    #[test]
    fn standard_icons_are_all_embedded() {
        let domains = ["sensor", "binary_sensor", "cover", "switch", "light", "fan", "lock", "climate", "vacuum", "script", "scene"];
        let classes = "battery power energy temperature humidity monetary pressure signal_strength illuminance carbon_dioxide timestamp \
            wind_speed precipitation water speed current voltage gas battery_charging door garage_door garage gate lock moisture motion \
            occupancy plug smoke window outlet none";
        for domain in domains {
            for class in classes.split_whitespace() {
                for raw in ["on", "off", "open", "closed", "locked", "unlocked", "unavailable", "0", "55", "100"] {
                    if let Some(name) = standard(domain, class, raw) {
                        assert!(Icon::named(name).is_some(), "{name} is not embedded");
                    }
                }
            }
        }
    }

    #[test]
    fn the_icon_follows_home_assistant() {
        let icon = |domain: &str, raw: &str, a: Value| for_entity(domain, raw, Some(&a));
        // its own icon first, unless it is not embedded
        assert_eq!(icon("sensor", "1", json!({"icon": "mdi:gauge-full", "device_class": "pressure"})), Icon::named("gauge-full"));
        assert_eq!(icon("sensor", "1", json!({"icon": "mdi:zodiac-leo", "device_class": "pressure"})), Icon::named("gauge"));
        // then the device class and the state
        assert_eq!(icon("binary_sensor", "on", json!({"device_class": "motion"})), Icon::named("motion-sensor"));
        assert_eq!(icon("binary_sensor", "off", json!({"device_class": "motion"})), Icon::named("motion-sensor-off"));
        assert_eq!(icon("binary_sensor", "unavailable", json!({"device_class": "motion"})), None);
        // nothing for a plain switch: HA only has a generic toggle
        assert_eq!(for_entity("switch", "on", None), None);
    }

    #[test]
    fn battery_icons_show_the_level() {
        let level = |raw| battery(raw);
        assert_eq!(
            [level("0"), level("9.9"), level("33"), level("79"), level("100")],
            ["battery-alert", "battery-alert", "battery-30", "battery-70", "battery"]
        );
        assert_eq!([level("unavailable"), level("120"), level("-1")], ["battery-unknown", "battery", "battery-alert"]);
    }
}
