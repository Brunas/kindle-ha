//! What the tile panel shows, read from `tiles.json` in the app folder (see `tiles.example.json`).
//!
//! The panel has one or more pages (arrows or a swipe to change page); a page is a grid of sections, each an
//! optionally titled group of tiles. A tile shows one entity: a reading
//! (sensor), or a control (toggle, button, lock, vacuum) chosen from the entity's domain unless `kind` says
//! otherwise. Entity IDs are Home Assistant entity IDs; names and labels are shown as written.

use crate::icons::Icon;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Default, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    #[default]
    Landscape,
    Portrait,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Sensor whose state is the local date and time without an offset, e.g. `sensor.date_time_iso` of the
    /// Time & Date integration ("2026-12-21T22:26:00"). The Kindle clock runs in UTC: the local offset is the
    /// difference, rounded to 15 minutes.
    pub local_time_sensor: Option<String>,
    /// Alternative: a sensor holding the local UTC offset in seconds.
    pub utc_offset_sensor: Option<String>,
    /// `weather.*` entity: sky condition in the header (and its temperature if `outside_temperature` is not set).
    pub weather: Option<String>,
    pub outside_temperature: Option<String>,
    /// Shown next to the sky when it differs from the outside temperature by 1° or more.
    pub feels_like: Option<String>,
    /// Screen orientation (default landscape). Portrait is 758 × 1024: the header and the navigation bar are
    /// narrower, and the grid ignores `columns` (designed for the wider landscape screen).
    pub orientation: Orientation,
    /// Grid columns of every page in landscape (default: chosen per page so the tiles fill the screen).
    pub columns: Option<usize>,
    /// Grid columns of every page in portrait (default: chosen per page).
    pub portrait_columns: Option<usize>,
    /// Seconds without a touch before the panel goes back to the first page (default 60, 0 = never).
    pub home_after_seconds: Option<u64>,
    /// Automatic scrolling: seconds each page stays before the next one (default 0 = never, minimum 5). A touch
    /// pauses it until `home_after_seconds` have passed without another; it rests on the first page at night
    /// (`light.night`).
    pub auto_scroll_seconds: Option<u64>,
    pub light: Option<Light>,
    /// Saves power during the night hours (`light.night`): a minute after the last touch, the panel stops listening to
    /// Home Assistant. The clock goes on, the tiles stay as they are and a "Zzz" in the header says so; battery, Wi-Fi
    /// and the power button are checked less often. A touch brings the live panel back (default false).
    pub night_rest: bool,
    /// With `night_rest`: reads the tiles again every this many minutes (default 0 = not until the panel is touched or
    /// the night ends).
    pub night_refresh_minutes: u64,
    /// Wi-Fi power saving only on battery: off while on external power, so other devices (SSH) reach the Kindle at
    /// once; its Wi-Fi chip ignores ARP requests while saving power (default false: the Kindle decides).
    pub wifi_power_save_on_battery_only: bool,
    /// Switches the Wi-Fi off and on when the night (`light.night`) starts, when it ends and after the Kindle is unplugged,
    /// a minute after the last touch; the panel is without Home Assistant for about a minute and a half. The Wi-Fi chip of a Paperwhite 1 can
    /// get stuck in a state that empties the battery faster; this frees it (default false).
    pub restart_wifi: bool,
    /// Stops the Kindle's 3G modem daemon (`wand`) while the panel runs and starts it again when the panel leaves
    /// (default false). Saves about 7 mA of the ~37 mA a Paperwhite 1 draws on battery. Ignored when the Kindle has
    /// no such daemon.
    pub stop_3g: bool,
    /// Labels for raw states, used wherever a state is shown as text ("complete" -> "Done").
    pub states: HashMap<String, String>,
    pub pages: Vec<Page>,
    /// Single-page shortcut: the sections of one untitled page, shown before `pages`.
    pub sections: Vec<Section>,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Page {
    /// Shown in the navigation bar.
    pub title: String,
    pub columns: Option<usize>,
    pub portrait_columns: Option<usize>,
    pub sections: Vec<Section>,
    /// Shortcut: one untitled section with these tiles, before `sections`.
    pub tiles: Vec<Tile>,
    /// `weather.*` entity: the page shows its forecast (next hours, then next days) instead of tiles.
    pub forecast: Option<String>,
    /// Weather warnings above the forecast: a `binary_sensor.*` that is on while there are some and lists them in its
    /// `alerts` attribute (`headline`, `description`, `severity`, `start`, `end`), as the Meteo.lt integration does.
    pub warnings: Option<String>,
    /// Hours of the hourly forecast (default 24).
    pub hours: Option<usize>,
    /// Days of the daily forecast (default 7).
    pub days: Option<usize>,
}

/// Front light (Paperwhite): off after a while without a touch, short and dim at night. The first touch while
/// it is off only turns it on.
#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Light {
    /// Level when on, 0–24 (default: the level found at start).
    pub level: Option<u32>,
    /// Minutes without a touch before the light goes off (default: never).
    pub off_after_minutes: Option<u64>,
    /// Local night hours, "23:00-06:30": the light stays off, a touch turns it on dimly for a short while.
    pub night: Option<String>,
    /// Level of the light at night (default 4).
    pub night_level: Option<u32>,
    /// Seconds the light stays on after a touch at night (default 30).
    pub night_seconds: Option<u64>,
}

impl Light {
    /// Night hours as minutes of the day: (start, end).
    pub fn night_minutes(&self) -> Option<(u32, u32)> {
        let (a, b) = self.night.as_deref()?.split_once('-')?;
        let m = |s: &str| -> Option<u32> {
            let (h, mi) = s.trim().split_once(':')?;
            Some(h.parse::<u32>().ok()? * 60 + mi.parse::<u32>().ok()?)
        };
        Some((m(a)?, m(b)?))
    }

    /// Is `minute` (of the local day) inside the night hours? Night hours may cross midnight.
    pub fn is_night(&self, minute: u32) -> bool {
        match self.night_minutes() {
            Some((a, b)) if a <= b => minute >= a && minute < b,
            Some((a, b)) => minute >= a || minute < b,
            None => false,
        }
    }
}

#[derive(Deserialize, Default, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Section {
    /// Shown above the first tile (nothing if empty).
    pub title: String,
    /// Continue in the current row when it has columns left, instead of starting a new row.
    pub same_row: bool,
    pub tiles: Vec<Tile>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Display only.
    Sensor,
    /// On/off: `<domain>.turn_on` / `turn_off`. A `climate` entity is on in every mode but "off".
    Toggle,
    /// Runs something: `script.turn_on`, `scene.turn_on`, `button.press`… ("sent" for a few seconds).
    Button,
    /// `lock.unlock` (asks for a second tap by default) / `lock.lock`.
    Lock,
    /// `vacuum.start` / `vacuum.return_to_base`.
    Vacuum,
    /// A picture (`image`), with the name above and the `detail` below; `entity` is optional.
    Image,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Tile {
    pub name: String,
    pub entity: String,
    /// Binary 8-bit PGM file (relative to the app folder) for image tiles; setting it makes the tile an image.
    pub image: Option<String>,
    /// Number of grid columns the tile covers (default 1).
    pub span: Option<usize>,
    /// Icon at the top right of the tile, next to the name: a Material Design Icons name listed in
    /// `icons/icons.txt` ("washing-machine"), "ac", or "none". Default: the icon Home Assistant has for the entity
    /// (its own, or that of its device class and state).
    pub icon: Option<Icon>,
    /// Icons for raw states, before `icon`: `{ "on": "account", "off": "account-off" }`.
    pub icons: HashMap<String, Icon>,
    /// Default: from the domain (light, switch, input_boolean, fan → toggle; script, scene, button,
    /// input_button → button; lock; vacuum; anything else → sensor). `toggle` also works for `climate`.
    pub kind: Option<Kind>,
    /// Show the lowest reading of these sensors instead of `entity` (tyre pressures); missing ones are left out.
    pub lowest_of: Vec<String>,
    /// Show this attribute instead of the state (sensor tiles).
    pub attribute: Option<String>,
    /// Decimals of a numeric value (default: 0 from 100, 1 from 10, else 2, trailing zeros removed).
    pub decimals: Option<usize>,
    /// Multiplies a numeric value (0.18 EUR/kWh × 100 = 18 ct/kWh).
    pub scale: Option<f64>,
    /// Unit shown after the value (default: the entity's `unit_of_measurement`).
    pub unit: Option<String>,
    /// Bottom line: text with `{entity}` placeholders, `{entity:attribute}`, `{entity|decimals}`,
    /// `{entity|decimals*scale}`, `{entity|time}` (a timestamp, shown as the local time of day),
    /// `{entity:attribute|next|decimals*scale}` (an attribute that lists `[epoch, value]` pairs, such as prices: the
    /// next one). A part in square brackets disappears when one of its values is unavailable: `{sensor.charging}[ until {sensor.full_at|time}]`.
    pub detail: Option<String>,
    /// Warnings listed under the name while they are active ("trunk open"); none while `entity` is unavailable.
    pub alerts: Vec<Alert>,
    /// Numeric value below zero: shown without its sign, with this label on the bottom line ("importing").
    pub negative: Option<String>,
    /// Numeric value above zero: this label on the bottom line ("exporting").
    pub positive: Option<String>,
    /// Labels for this tile's raw states (before the global `states`).
    pub states: HashMap<String, String>,
    /// Raw states that turn a sensor tile black ("on" for a doorbell person sensor).
    pub highlight: Vec<String>,
    /// Ask for a second tap within a few seconds before acting (default: only to unlock a lock).
    pub confirm: Option<bool>,
    /// Service to call instead of the default, "domain.service".
    pub service: Option<String>,
}

/// A warning, active while one of its entities is in one of its states.
#[derive(Deserialize, Default, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Alert {
    pub entities: Vec<String>,
    pub text: String,
    /// Raw states that raise the warning (default: "on", "open" and "opening").
    pub states: Vec<String>,
}

impl Alert {
    pub fn raised_by(&self, raw: &str) -> bool {
        match self.states.is_empty() {
            true => matches!(raw, "on" | "open" | "opening"),
            false => self.states.iter().any(|s| s == raw),
        }
    }
}

impl Tile {
    /// Is a toggle with this raw state on?
    pub fn is_on(&self, raw: &str) -> bool {
        match self.domain() {
            "climate" => raw != "off",
            _ => raw == "on",
        }
    }

    pub fn domain(&self) -> &str {
        self.entity.split('.').next().unwrap_or("")
    }

    pub fn kind(&self) -> Kind {
        if self.kind.is_none() && self.image.is_some() {
            return Kind::Image;
        }
        self.kind.unwrap_or(match self.domain() {
            "light" | "switch" | "input_boolean" | "fan" => Kind::Toggle,
            "script" | "scene" | "button" | "input_button" => Kind::Button,
            "lock" => Kind::Lock,
            "vacuum" => Kind::Vacuum,
            _ => Kind::Sensor,
        })
    }
}

/// A piece of a `detail` template.
#[derive(Debug, PartialEq)]
pub enum Part {
    Text(String),
    Value {
        entity: String,
        attribute: Option<String>,
        decimals: Option<usize>,
        scale: Option<f64>,
    },
    /// Next value of an attribute that lists `[epoch, value]` pairs, such as prices by quarter of an hour.
    Next {
        entity: String,
        attribute: String,
        decimals: Option<usize>,
        scale: Option<f64>,
    },
    /// Local time of day of a timestamp.
    Time {
        entity: String,
        attribute: Option<String>,
    },
    /// Left out when one of its values is missing.
    Optional(Vec<Part>),
}

/// "{sensor.a|1} km" -> [Value(sensor.a, decimals 1), Text(" km")].
pub fn parse_template(t: &str) -> Vec<Part> {
    let mut parts = vec![];
    let mut rest = t;
    while let Some(i) = rest.find('[') {
        let Some(j) = rest[i..].find(']').map(|j| i + j) else { break };
        parts.extend(parse_values(&rest[..i]));
        parts.push(Part::Optional(parse_values(&rest[i + 1..j])));
        rest = &rest[j + 1..];
    }
    parts.extend(parse_values(rest));
    parts
}

fn parse_values(t: &str) -> Vec<Part> {
    let mut parts = vec![];
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        let Some(j) = rest[i..].find('}').map(|j| i + j) else { break };
        if i > 0 {
            parts.push(Part::Text(rest[..i].to_string()));
        }
        let inner = &rest[i + 1..j];
        let (spec, format) = inner.split_once('|').unwrap_or((inner, ""));
        let (entity, attribute) = match spec.split_once(':') {
            Some((e, a)) => (e, Some(a.trim().to_string())),
            None => (spec, None),
        };
        let entity = entity.trim().to_string();
        let (keyword, number) = format.split_once('|').unwrap_or((format, ""));
        let numeric = |f: &str| {
            let (decimals, scale) = f.split_once('*').unwrap_or((f, ""));
            (decimals.trim().parse().ok(), scale.trim().parse().ok())
        };
        parts.push(match (keyword.trim(), attribute) {
            ("time", attribute) => Part::Time { entity, attribute },
            ("next", Some(attribute)) => {
                let (decimals, scale) = numeric(number);
                Part::Next { entity, attribute, decimals, scale }
            }
            (_, attribute) => {
                let (decimals, scale) = numeric(format);
                Part::Value { entity, attribute, decimals, scale }
            }
        });
        rest = &rest[j + 1..];
    }
    if !rest.is_empty() {
        parts.push(Part::Text(rest.to_string()));
    }
    parts
}

/// Entities a template needs.
fn template_entities(parts: Vec<Part>) -> Vec<String> {
    parts
        .into_iter()
        .flat_map(|p| match p {
            Part::Text(_) => vec![],
            Part::Value { entity, .. } | Part::Next { entity, .. } | Part::Time { entity, .. } => vec![entity],
            Part::Optional(parts) => template_entities(parts),
        })
        .collect()
}

impl Config {
    /// Reads `tiles.json` (or `TILES_CONFIG`); a missing or invalid file is reported and gives an empty panel.
    pub fn load(dir: &str) -> Config {
        let path = std::env::var("TILES_CONFIG").unwrap_or_else(|_| format!("{}/tiles.json", dir));
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|s| Config::parse(&s)) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("tiles: {}: {}", path, e);
                Config::default()
            }
        }
    }

    /// Parses a config and folds the shortcuts in: top-level `sections` become the first page, a page's `tiles`
    /// its first section. Afterwards only `pages` and their `sections` hold tiles.
    pub fn parse(s: &str) -> Result<Config, String> {
        let mut c: Config = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if !c.sections.is_empty() {
            let sections = std::mem::take(&mut c.sections);
            c.pages.insert(0, Page { sections, ..Default::default() });
        }
        for p in &mut c.pages {
            if !p.tiles.is_empty() {
                let tiles = std::mem::take(&mut p.tiles);
                p.sections.insert(0, Section { tiles, ..Default::default() });
            }
        }
        c.pages.retain(|p| p.forecast.is_some() || p.sections.iter().any(|s| !s.tiles.is_empty()));
        Ok(c)
    }

    #[cfg(test)]
    pub fn tiles(&self) -> impl Iterator<Item = &Tile> {
        self.pages.iter().flat_map(|p| &p.sections).flat_map(|s| &s.tiles)
    }

    /// Forecasts the pages need: (weather entity, "hourly" | "daily").
    pub fn forecasts(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = vec![];
        for e in self.pages.iter().filter_map(|p| p.forecast.clone()) {
            for kind in ["hourly", "daily"] {
                v.push((e.clone(), kind.to_string()));
            }
        }
        v.sort();
        v.dedup();
        v
    }

    /// Every entity the panel needs, for the HA subscription.
    pub fn entities(&self) -> Vec<String> {
        self.entities_of(&self.pages)
    }

    /// Entities shown while page `page` is on the screen: the header's and its own.
    pub fn page_entities(&self, page: usize) -> Vec<String> {
        self.entities_of(self.pages.get(page).map(std::slice::from_ref).unwrap_or_default())
    }

    /// Entities the clock needs.
    pub fn clock_entities(&self) -> Vec<String> {
        [&self.local_time_sensor, &self.utc_offset_sensor].into_iter().flatten().cloned().collect()
    }

    fn entities_of(&self, pages: &[Page]) -> Vec<String> {
        let mut v: Vec<String> = pages.iter().flat_map(|p| [&p.forecast, &p.warnings]).flatten().cloned().collect();
        for e in [&self.local_time_sensor, &self.utc_offset_sensor, &self.weather, &self.outside_temperature, &self.feels_like] {
            v.extend(e.iter().cloned());
        }
        for t in pages.iter().flat_map(|p| &p.sections).flat_map(|s| &s.tiles) {
            v.push(t.entity.clone());
            v.extend(t.lowest_of.iter().cloned());
            v.extend(t.alerts.iter().flat_map(|a| &a.entities).cloned());
            v.extend(t.detail.as_deref().map(parse_template).map(template_entities).unwrap_or_default());
        }
        v.retain(|e| e.contains('.'));
        v.sort();
        v.dedup();
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_config_parses() {
        let c = Config::parse(include_str!("../tiles.example.json")).expect("tiles.example.json must parse");
        assert!(c.pages.len() > 1);
        assert!(c.entities().contains(&"sensor.car_range".to_string()));
    }

    #[test]
    fn empty_config_is_valid() {
        let c = Config::parse("{}").unwrap();
        assert!(c.pages.is_empty() && c.entities().is_empty());
    }

    #[test]
    fn shortcuts_become_pages_and_sections() {
        let c = Config::parse(
            r#"{"sections": [{"title": "A", "tiles": [{"name": "a", "entity": "sensor.a"}]}],
                "pages": [{"title": "P", "tiles": [{"name": "p", "entity": "sensor.p"}]}, {"title": "Empty"}]}"#,
        )
        .unwrap();
        assert_eq!(c.pages.len(), 2);
        assert_eq!((c.pages[0].title.as_str(), c.pages[0].sections[0].title.as_str()), ("", "A"));
        assert_eq!((c.pages[1].title.as_str(), c.pages[1].sections[0].tiles[0].name.as_str()), ("P", "p"));
        assert_eq!(c.tiles().count(), 2);
    }

    #[test]
    fn orientation_defaults_to_landscape() {
        assert_eq!(Config::parse(r#"{"pages": []}"#).unwrap().orientation, Orientation::Landscape);
        assert_eq!(Config::parse(r#"{"orientation": "portrait", "pages": []}"#).unwrap().orientation, Orientation::Portrait);
        assert!(Config::parse(r#"{"orientation": "sideways", "pages": []}"#).is_err());
    }

    #[test]
    fn stop_3g_defaults_to_off() {
        assert!(!Config::parse(r#"{"pages": []}"#).unwrap().stop_3g);
        assert!(Config::parse(r#"{"stop_3g": true, "pages": []}"#).unwrap().stop_3g);
    }

    #[test]
    fn restart_wifi_defaults_to_off() {
        assert!(!Config::parse(r#"{"pages": []}"#).unwrap().restart_wifi);
        assert!(Config::parse(r#"{"restart_wifi": true, "pages": []}"#).unwrap().restart_wifi);
    }

    #[test]
    fn a_page_needs_the_header_and_its_own_entities() {
        let c = Config::parse(
            r#"{"weather": "weather.home", "pages": [
                {"title": "A", "tiles": [{"name": "a", "entity": "sensor.a", "detail": "{sensor.b}"}]},
                {"title": "B", "tiles": [{"name": "c", "entity": "sensor.c"}]}, {"title": "F", "forecast": "weather.other", "warnings": "binary_sensor.w"}]}"#,
        )
        .unwrap();
        assert_eq!(c.page_entities(0), ["sensor.a", "sensor.b", "weather.home"]);
        assert_eq!(c.page_entities(1), ["sensor.c", "weather.home"]);
        assert_eq!(c.page_entities(2), ["binary_sensor.w", "weather.home", "weather.other"]);
        assert_eq!(c.page_entities(9), ["weather.home"]);
        assert_eq!(c.entities(), ["binary_sensor.w", "sensor.a", "sensor.b", "sensor.c", "weather.home", "weather.other"]);
    }

    #[test]
    fn forecast_pages_and_light() {
        let c = Config::parse(
            r#"{"light": {"off_after_minutes": 5, "night": "23:00-06:30"},
                "pages": [{"title": "Orai", "forecast": "weather.home"}, {"title": "Orai 2", "forecast": "weather.home"}]}"#,
        )
        .unwrap();
        assert_eq!(c.pages.len(), 2);
        assert_eq!(
            c.forecasts(),
            vec![("weather.home".to_string(), "daily".to_string()), ("weather.home".to_string(), "hourly".to_string())]
        );
        assert!(c.entities().contains(&"weather.home".to_string()));
        let l = c.light.unwrap();
        assert_eq!(l.night_minutes(), Some((23 * 60, 6 * 60 + 30)));
        assert!(l.is_night(23 * 60) && l.is_night(2 * 60) && !l.is_night(6 * 60 + 30) && !l.is_night(12 * 60));
        let day = Light { night: Some("01:00-05:00".into()), ..Default::default() };
        assert!(day.is_night(60) && !day.is_night(23 * 60));
        assert!(!Light::default().is_night(0));
    }

    #[test]
    fn kind_follows_the_domain() {
        let t = |e: &str| Tile { entity: e.into(), ..Default::default() };
        assert_eq!(t("light.desk").kind(), Kind::Toggle);
        assert_eq!(t("script.leave").kind(), Kind::Button);
        assert_eq!(t("lock.car").kind(), Kind::Lock);
        assert_eq!(t("vacuum.robot").kind(), Kind::Vacuum);
        assert_eq!(t("sensor.power").kind(), Kind::Sensor);
        assert_eq!(Tile { kind: Some(Kind::Sensor), ..t("switch.x") }.kind(), Kind::Sensor);
        assert_eq!(Tile { image: Some("car.pgm".into()), ..t("") }.kind(), Kind::Image);
    }

    #[test]
    fn templates() {
        let v = |e: &str, a: Option<&str>, d: Option<usize>, s: Option<f64>| Part::Value {
            entity: e.into(),
            attribute: a.map(String::from),
            decimals: d,
            scale: s,
        };
        assert_eq!(parse_template("{sensor.a|0} km"), vec![v("sensor.a", None, Some(0), None), Part::Text(" km".into())]);
        assert_eq!(
            parse_template("next {sensor.p|1*100} · {weather.w:humidity}"),
            vec![
                Part::Text("next ".into()),
                v("sensor.p", None, Some(1), Some(100.0)),
                Part::Text(" · ".into()),
                v("weather.w", Some("humidity"), None, None)
            ]
        );
        assert_eq!(parse_template("no braces {"), vec![Part::Text("no braces {".into())]);
        assert_eq!(parse_template("[a"), vec![Part::Text("[a".into())]);
        assert_eq!(
            parse_template("{sensor.c}[ until {sensor.t|time}] · x"),
            vec![
                v("sensor.c", None, None, None),
                Part::Optional(vec![Part::Text(" until ".into()), Part::Time { entity: "sensor.t".into(), attribute: None }]),
                Part::Text(" · x".into())
            ]
        );
    }

    #[test]
    fn every_entity_of_a_tile_is_subscribed() {
        let c = Config::parse(
            r#"{"sections": [{"tiles": [
                {"name": "a", "entity": "switch.a", "detail": "{sensor.b}[ {sensor.c|time}]", "alerts": [{"entities": ["cover.d", "cover.e"], "text": "open"}]},
                {"name": "t", "lowest_of": ["sensor.f", "sensor.g"]}]}]}"#,
        )
        .unwrap();
        assert_eq!(c.entities(), ["cover.d", "cover.e", "sensor.b", "sensor.c", "sensor.f", "sensor.g", "switch.a"]);
    }
}
