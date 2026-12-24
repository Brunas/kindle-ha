//! What the panel knows (HA states, clock offset, touch feedback) and how each tile reads.

use crate::clock::{civil, epoch};
use crate::config::{parse_template, Config, Kind, Part, Tile};
use crate::icons::{self, Icon};
use crate::texts::Texts;
use kindle_ui::i18n::fill;
use serde_json::Value;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// A second tap must come within this delay to confirm.
pub const CONFIRM: Duration = Duration::from_secs(4);
/// A button tile stays black ("Sent") this long.
pub const SENT: Duration = Duration::from_secs(3);

/// What the finger is on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    /// Tile, by index in the current page's layout.
    Tile(usize),
    Prev,
    Next,
    /// The X button in the header: leaves the panel for the Kindle UI.
    Exit,
}

/// How a tile looks right now.
#[derive(Debug, Default, PartialEq)]
pub struct View {
    pub value: String,
    pub unit: String,
    pub detail: String,
    /// Active warnings, listed under the name.
    pub alerts: Vec<String>,
    /// Black tile: on, active, or something to notice.
    pub black: bool,
    /// A control (white bordered tile) rather than a reading (gray tile).
    pub control: bool,
    /// State unknown or unavailable: taps are ignored.
    pub disabled: bool,
    /// On/off indicator of toggles.
    pub switch: Option<bool>,
    pub icon: Option<Icon>,
}

pub struct State {
    pub cfg: Config,
    pub t: &'static Texts,
    pub values: HashMap<String, String>,
    pub attributes: HashMap<String, Value>,
    pub connected: bool,
    /// Local time minus UTC, in seconds.
    pub offset: i64,
    /// Battery level in %, charging.
    pub battery: Option<(u32, bool)>,
    /// Wi-Fi signal in dBm, `None` without a link.
    pub wifi: Option<i32>,
    /// Resting for the night: the tiles no longer follow HA.
    pub resting: bool,
    /// When the last state of a tile came (epoch).
    pub states_at: i64,
    /// When HA was lost (epoch).
    pub disconnected_at: Option<i64>,
    /// Page shown (index in `cfg.pages`).
    pub page: usize,
    /// What is under the finger, drawn inverted.
    pub pressed: Option<Target>,
    /// Tile of the current page waiting for its confirmation tap.
    pub armed: Option<(usize, Instant)>,
    /// Button tile that just sent its command.
    pub sent: Option<(usize, Instant)>,
    /// The X button was tapped once: a second tap within `CONFIRM` leaves the panel.
    pub exit_armed: Option<Instant>,
    /// Weather forecasts by (entity, "hourly" | "daily").
    pub forecasts: HashMap<(String, String), Vec<crate::forecast::Point>>,
}

fn missing(raw: &str) -> bool {
    matches!(raw, "" | "unavailable" | "unknown")
}

/// 405.55 -> "406", 21.66 -> "21.7", 0.626 -> "0.63", 2.0 -> "2"; `decimals` forces a precision.
pub fn number(v: f64, decimals: Option<usize>) -> String {
    let s = match decimals {
        Some(d) => format!("{:.*}", d, v),
        None => {
            let d = if v.fract() == 0.0 || v.abs() >= 100.0 {
                0
            } else if v.abs() >= 10.0 {
                1
            } else {
                2
            };
            let s = format!("{:.*}", d, v);
            if s.contains('.') {
                s.trim_end_matches('0').trim_end_matches('.').to_string()
            } else {
                s
            }
        }
    };
    if s.trim_start_matches('-').chars().all(|c| c == '0' || c == '.') {
        s.trim_start_matches('-').to_string()
    } else {
        s
    }
}

/// First value to start after `now` in a list of `[epoch, value]` pairs.
fn next_value(list: &Value, now: i64) -> Option<f64> {
    let pairs = list.as_array()?.iter().filter_map(|p| Some((p.get(0)?.as_i64()?, p.get(1)?.as_f64()?)));
    pairs.filter(|(start, _)| *start > now).min_by_key(|(start, _)| *start).map(|(_, v)| v)
}

/// "no_power" -> "No power".
fn prettify(raw: &str) -> String {
    let s = raw.replace('_', " ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

impl State {
    pub fn new(cfg: Config, t: &'static Texts) -> State {
        State {
            cfg,
            t,
            values: HashMap::new(),
            attributes: HashMap::new(),
            connected: false,
            offset: 0,
            battery: None,
            wifi: None,
            resting: false,
            states_at: 0,
            disconnected_at: None,
            page: 0,
            pressed: None,
            armed: None,
            sent: None,
            exit_armed: None,
            forecasts: HashMap::new(),
        }
    }

    /// Takes a state from HA: keeps the value, and the clock offset when it comes from the time sensors.
    pub fn update(&mut self, id: &str, state: String, attrs: &Value) {
        if ![&self.cfg.local_time_sensor, &self.cfg.utc_offset_sensor].iter().any(|e| e.as_deref() == Some(id)) {
            self.states_at = epoch();
        }
        if !state.is_empty() {
            if self.cfg.local_time_sensor.as_deref() == Some(id) {
                if let Some(t) = crate::clock::iso_epoch(&state) {
                    self.offset = crate::clock::offset_from_local(t, epoch());
                }
            } else if self.cfg.utc_offset_sensor.as_deref() == Some(id) {
                if let Ok(v) = state.parse::<f64>() {
                    self.offset = v as i64;
                }
            }
            self.values.insert(id.to_string(), state);
        }
        if let Some(obj) = attrs.as_object() {
            let target = self.attributes.entry(id.to_string()).or_insert_with(|| Value::Object(Default::default()));
            if let Some(t) = target.as_object_mut() {
                for (k, v) in obj {
                    t.insert(k.clone(), v.clone());
                }
            }
        }
    }

    fn attr(&self, e: &str, a: &str) -> Option<&Value> {
        self.attributes.get(e).map(|v| &v[a]).filter(|v| !v.is_null())
    }

    /// State, or an attribute, as text.
    pub fn raw(&self, entity: &str, attribute: Option<&str>) -> String {
        match attribute {
            Some(a) => match self.attr(entity, a) {
                Some(Value::String(s)) => s.clone(),
                Some(v) => v.to_string(),
                None => String::new(),
            },
            None => self.values.get(entity).cloned().unwrap_or_default(),
        }
    }

    /// Text of a raw state: the tile's labels, the config's labels, the language's, else the raw state tidied.
    pub fn label(&self, tile: Option<&Tile>, raw: &str) -> String {
        tile.and_then(|t| t.states.get(raw))
            .or_else(|| self.cfg.states.get(raw))
            .cloned()
            .or_else(|| self.t.state(raw).map(String::from))
            .unwrap_or_else(|| prettify(raw))
    }

    /// Fills a `detail` template; text states use the tile's labels first.
    pub fn template(&self, tile: Option<&Tile>, template: &str) -> String {
        parse_template(template).iter().map(|p| self.part(tile, p).unwrap_or_else(|| "—".into())).collect()
    }

    /// Text of a piece of a template, `None` when its value is missing.
    fn part(&self, tile: Option<&Tile>, part: &Part) -> Option<String> {
        let known = |entity: &str, attribute: &Option<String>| Some(self.raw(entity, attribute.as_deref())).filter(|r| !missing(r));
        match part {
            Part::Text(s) => Some(s.clone()),
            Part::Value { entity, attribute, decimals, scale } => {
                let raw = known(entity, attribute)?;
                Some(match raw.parse::<f64>() {
                    Ok(v) => self.t.decimal(number(v * scale.unwrap_or(1.0), *decimals)),
                    Err(_) => self.label(tile, &raw),
                })
            }
            Part::Next { entity, attribute, decimals, scale } => {
                // Tiles that stay as they are at night do so as a whole
                let now = if self.resting { self.states_at } else { epoch() };
                let v = next_value(self.attr(entity, attribute)?, now)?;
                Some(self.t.decimal(number(v * scale.unwrap_or(1.0), *decimals)))
            }
            Part::Time { entity, attribute } => crate::clock::iso_epoch(&known(entity, attribute)?).map(|t| self.time_of(t)),
            Part::Optional(parts) => Some(parts.iter().map(|p| self.part(tile, p)).collect::<Option<String>>().unwrap_or_default()),
        }
    }

    /// Raw state a tile shows: its entity (or attribute), or the lowest of `lowest_of`.
    fn reading(&self, tile: &Tile) -> String {
        if tile.lowest_of.is_empty() {
            return self.raw(&tile.entity, tile.attribute.as_deref());
        }
        let values = tile.lowest_of.iter().filter_map(|e| self.raw(e, None).parse::<f64>().ok()).filter(|v| v.is_finite());
        values.reduce(f64::min).map(|v| v.to_string()).unwrap_or_default()
    }

    /// Icon of a tile: from the config (by state, then fixed), else the one HA has for the entity.
    fn icon(&self, tile: &Tile, raw: &str) -> Option<Icon> {
        let configured = tile.icons.get(raw).copied().or(tile.icon);
        let icon = configured.or_else(|| {
            let source = tile.lowest_of.first().unwrap_or(&tile.entity);
            let attributes = self.attributes.get(source);
            // An attribute (the elevation of the sun) is not what the device class describes
            match tile.attribute {
                Some(_) => attributes.and_then(|a| a["icon"].as_str()).and_then(Icon::named),
                None => icons::for_entity(source.split('.').next().unwrap_or(""), raw, attributes),
            }
        });
        icon.filter(|i| *i != Icon::None)
    }

    /// Active warnings of a tile ("trunk open", "window open").
    fn alerts(&self, tile: &Tile) -> Vec<String> {
        let active = tile.alerts.iter().filter(|a| a.entities.iter().any(|e| a.raised_by(&self.raw(e, None))));
        active.map(|a| a.text.clone()).collect()
    }

    fn active(&self, slot: Option<(usize, Instant)>, k: usize, d: Duration) -> bool {
        slot.map(|(i, when)| i == k && when.elapsed() < d).unwrap_or(false)
    }

    pub fn is_armed(&self, k: usize) -> bool {
        self.active(self.armed, k, CONFIRM)
    }

    pub fn is_exit_armed(&self) -> bool {
        self.exit_armed.map(|when| when.elapsed() < CONFIRM).unwrap_or(false)
    }

    /// How tile `tile`, at index `k` of the layout, looks now.
    pub fn view(&self, tile: &Tile, k: usize) -> View {
        let kind = tile.kind();
        let raw = self.reading(tile);
        let alerts = self.alerts(tile);
        let detail = tile.detail.as_deref().map(|d| self.template(Some(tile), d)).unwrap_or_default();
        if kind == Kind::Image {
            return View { detail, alerts, ..Default::default() };
        }
        let mut v = View { control: kind != Kind::Sensor, detail, alerts, icon: self.icon(tile, &raw), ..Default::default() };
        if missing(&raw) && kind != Kind::Button {
            v.value = "—".into();
            v.disabled = true;
            // A cover without data can read "open" (Tesla integrations after a restart of HA)
            v.alerts.clear();
            if v.control {
                v.detail = self.t.unavailable.into();
            }
            return v;
        }
        match kind {
            Kind::Sensor => {
                match raw.parse::<f64>() {
                    Ok(mut n) => {
                        n *= tile.scale.unwrap_or(1.0);
                        let sign = if n < 0.0 {
                            tile.negative.as_ref()
                        } else if n > 0.0 {
                            tile.positive.as_ref()
                        } else {
                            None
                        };
                        if n < 0.0 && tile.negative.is_some() {
                            n = -n;
                        }
                        v.value = self.t.decimal(number(n, tile.decimals));
                        v.unit = tile.unit.clone().unwrap_or_else(|| {
                            let source = tile.lowest_of.first().unwrap_or(&tile.entity);
                            let u = if tile.attribute.is_none() { self.attr(source, "unit_of_measurement") } else { None };
                            u.and_then(Value::as_str).unwrap_or("").to_string()
                        });
                        if let Some(s) = sign {
                            v.detail = if v.detail.is_empty() { s.clone() } else { format!("{} · {}", s, v.detail) };
                        }
                    }
                    Err(_) => v.value = self.label(Some(tile), &raw),
                }
                v.black = tile.highlight.contains(&raw);
            }
            Kind::Toggle => {
                let on = tile.is_on(&raw);
                // The mode of a climate entity ("heat_cool") says less than on or off
                v.value = self.label(Some(tile), if tile.domain() == "climate" && on { "on" } else { &raw });
                v.black = on;
                v.switch = Some(on);
            }
            Kind::Button => {
                if self.active(self.sent, k, SENT) {
                    v.black = true;
                    v.value = self.t.sent.into();
                } else if v.detail.is_empty() {
                    v.detail = self.t.tap_to_run.into();
                }
            }
            Kind::Lock => {
                v.value = self.label(Some(tile), &raw);
                v.black = raw != "locked";
            }
            Kind::Vacuum => {
                v.value = self.label(Some(tile), &raw);
                v.black = matches!(raw.as_str(), "cleaning" | "returning");
            }
            Kind::Image => {}
        }
        if self.is_armed(k) {
            v.detail = self.t.tap_again.into();
        }
        v
    }

    /// Instant -> local time of day ("9:30").
    pub fn time_of(&self, t: i64) -> String {
        let s = (t + self.offset).rem_euclid(86_400);
        format!("{}:{:02}", s / 3600, (s % 3600) / 60)
    }

    /// Local clock ("22:26") and date ("Monday 21 December").
    pub fn clock(&self) -> (String, String) {
        let now = epoch();
        let days = (now + self.offset).div_euclid(86_400);
        let (_, month, day) = civil(days);
        (self.time_of(now), self.t.date(days.rem_euclid(7) as usize, day, month))
    }

    /// Current condition of the header's weather entity ("rainy"), `None` when it is missing.
    pub fn sky(&self) -> Option<&str> {
        self.cfg.weather.as_ref().and_then(|w| self.values.get(w)).map(String::as_str).filter(|s| !missing(s))
    }

    /// Header weather: outside temperature ("6.6°"), and sky with the feels-like temperature.
    pub fn weather(&self) -> (Option<String>, String) {
        let num = |e: &Option<String>| e.as_deref().and_then(|e| self.values.get(e)).and_then(|s| s.parse::<f64>().ok());
        let w = self.cfg.weather.as_deref();
        let outside = num(&self.cfg.outside_temperature).or_else(|| w.and_then(|w| self.attr(w, "temperature")).and_then(Value::as_f64));
        let degrees = |v: f64| self.t.decimal(format!("{:.1}°", v));
        let mut detail: Vec<String> = vec![];
        if let Some(sky) = self.sky() {
            detail.push(self.label(None, sky));
        }
        if let (Some(f), Some(o)) = (num(&self.cfg.feels_like), outside) {
            if (f - o).abs() >= 1.0 {
                detail.push(fill(self.t.feels, &[("t", &degrees(f))]));
            }
        }
        (outside.map(degrees), detail.join(" · "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kindle_ui::i18n::Lang;
    use serde_json::json;

    fn state() -> State {
        let cfg = Config::parse(include_str!("../tiles.example.json")).unwrap();
        State::new(cfg, crate::texts::texts(Lang::En))
    }

    fn tile<'a>(s: &'a State, name: &str) -> &'a Tile {
        s.cfg.tiles().find(|t| t.name == name).unwrap()
    }

    #[test]
    fn numbers() {
        assert_eq!(number(405.554688, None), "406");
        assert_eq!(number(21.66, None), "21.7");
        assert_eq!(number(0.626, None), "0.63");
        assert_eq!(number(2.0, None), "2");
        assert_eq!(number(0.0, None), "0");
        assert_eq!(number(-0.001, Some(1)), "0.0");
        assert_eq!(number(18.437, Some(1)), "18.4");
    }

    #[test]
    fn grid_import_is_shown_without_sign() {
        let mut s = state();
        s.update("sensor.grid_power", "-0.626".into(), &json!({"unit_of_measurement": "kW"}));
        let v = s.view(tile(&s, "Grid"), 0);
        assert_eq!((v.value.as_str(), v.unit.as_str(), v.detail.as_str()), ("0.63", "kW", "importing"));
    }

    #[test]
    fn icons_come_from_the_config_then_from_home_assistant() {
        let mut s = state();
        let icon = |s: &State, name: &str| s.view(tile(s, name), 0).icon;
        assert_eq!(icon(&s, "Living room AC"), Some(Icon::Ac));
        assert_eq!(icon(&s, "Kettle"), Icon::named("kettle"));
        assert_eq!(icon(&s, "Sun elevation"), None);
        s.update("sun.sun", "above_horizon".into(), &json!({"icon": "mdi:brightness-5", "elevation": 12}));
        assert_eq!(icon(&s, "Sun elevation"), Icon::named("brightness-5"));
        // by state, from the config
        s.update("binary_sensor.doorbell_person", "on".into(), &Value::Null);
        assert_eq!(icon(&s, "Doorbell"), Icon::named("account"));
        s.update("binary_sensor.doorbell_person", "off".into(), &Value::Null);
        assert_eq!(icon(&s, "Doorbell"), Icon::named("account-off"));
        // from HA: the battery follows its level
        s.update("sensor.home_battery", "79".into(), &json!({"device_class": "battery"}));
        assert_eq!(icon(&s, "Battery"), Icon::named("battery-70"));
        s.update("sensor.home_battery", "12".into(), &Value::Null);
        assert_eq!(icon(&s, "Battery"), Icon::named("battery-10"));
        // several sensors: the icon of the first one
        s.update("sensor.car_tyre_fl", "2.9".into(), &json!({"icon": "mdi:gauge-full"}));
        let tyres = Tile { lowest_of: vec!["sensor.car_tyre_fl".into(), "sensor.car_tyre_fr".into()], ..Default::default() };
        assert_eq!(s.view(&tyres, 0).icon, Icon::named("gauge-full"));
        // "none" hides what HA has
        s.update("script.good_night", "off".into(), &Value::Null);
        assert_eq!(icon(&s, "Good night"), None);
    }

    #[test]
    fn price_is_scaled() {
        let mut s = state();
        s.update("sensor.price", "0.18437".into(), &json!({"unit_of_measurement": "EUR/kWh"}));
        s.update("sensor.price_next", "0.17085".into(), &Value::Null);
        let v = s.view(tile(&s, "Price"), 0);
        assert_eq!((v.value.as_str(), v.unit.as_str(), v.detail.as_str()), ("18.4", "ct/kWh", "next 17.1"));
    }

    #[test]
    fn toggles_locks_and_missing_states() {
        let mut s = state();
        s.update("switch.kettle", "on".into(), &Value::Null);
        let v = s.view(tile(&s, "Kettle"), 0);
        assert!(v.black && v.control && v.switch == Some(true) && v.value == "On");
        s.update("lock.car", "unlocked".into(), &Value::Null);
        assert!(s.view(tile(&s, "Car doors"), 0).black);
        let v = s.view(tile(&s, "Desk lamp"), 0);
        assert!(v.disabled && v.detail == "unavailable");
    }

    #[test]
    fn sky_is_left_out_when_the_weather_is_missing() {
        let mut s = state();
        let weather = s.cfg.weather.clone().unwrap();
        assert_eq!(s.sky(), None);
        s.update(&weather, "unavailable".into(), &Value::Null);
        assert_eq!(s.sky(), None);
        s.update(&weather, "snowy".into(), &Value::Null);
        assert_eq!((s.sky(), s.weather().1.as_str()), (Some("snowy"), "Snow"));
    }

    #[test]
    fn labels_and_templates() {
        let mut s = state();
        s.update("sensor.car_charging", "no_power".into(), &Value::Null);
        s.update("sensor.car_range", "405.554688".into(), &Value::Null);
        s.update("sensor.car_battery", "81".into(), &json!({"unit_of_measurement": "%"}));
        assert_eq!(s.view(tile(&s, "Charging"), 0).value, "No power");
        let v = s.view(tile(&s, "Car"), 0);
        assert_eq!((v.value.as_str(), v.unit.as_str(), v.detail.as_str()), ("81", "%", "406 km"));
        s.update("sensor.car_charging", "complete".into(), &Value::Null);
        assert_eq!(s.view(tile(&s, "Charging"), 0).value, "Done");
    }

    #[test]
    fn clock_offset_from_the_local_time_sensor() {
        let mut s = state();
        let now = epoch();
        let local = now + 7200;
        let (days, sec) = (local.div_euclid(86_400), local.rem_euclid(86_400));
        let (y, m, d) = civil(days);
        let iso = format!("{:04}-{:02}-{:02}T{:02}:{:02}:00", y, m, d, sec / 3600, (sec % 3600) / 60);
        s.update("sensor.date_time_iso", iso, &Value::Null);
        assert_eq!(s.offset, 7200);
    }

    #[test]
    fn lithuanian_labels_dates_and_decimals() {
        let mut s = state();
        s.t = crate::texts::texts(Lang::Lt);
        s.update("switch.kettle", "off".into(), &Value::Null);
        assert_eq!(s.view(tile(&s, "Kettle"), 0).value, "Išjungta");
        assert_eq!(s.t.date(4, 21, 12), "Pirmadienis, gruodžio 21 d.");
        s.update("sensor.living_room_temperature", "21.66".into(), &json!({"unit_of_measurement": "°C"}));
        assert_eq!(s.view(tile(&s, "Living room"), 0).value, "21,7");
    }

    #[test]
    fn detail_states_use_the_tile_labels() {
        let mut s = state();
        let t = Tile {
            entity: "sensor.kindle_battery".into(),
            detail: Some("{binary_sensor.kindle_charging}".into()),
            states: [("on".to_string(), "charging".to_string())].into(),
            ..Default::default()
        };
        s.update("sensor.kindle_battery", "52".into(), &json!({"unit_of_measurement": "%"}));
        s.update("binary_sensor.kindle_charging", "on".into(), &Value::Null);
        assert_eq!(s.view(&t, 0).detail, "charging");
        s.update("binary_sensor.kindle_charging", "off".into(), &Value::Null);
        assert_eq!(s.view(&t, 0).detail, "Off");
    }

    #[test]
    fn climate_toggles_are_on_in_every_mode() {
        let mut s = state();
        let t = Tile { entity: "climate.car".into(), kind: Some(Kind::Toggle), ..Default::default() };
        for (raw, on, text) in [("off", false, "Off"), ("heat_cool", true, "On"), ("cool", true, "On"), ("on", true, "On")] {
            s.update("climate.car", raw.into(), &Value::Null);
            let v = s.view(&t, 0);
            assert_eq!((v.switch, v.black, v.value.as_str()), (Some(on), on, text));
        }
        s.update("climate.car", "unavailable".into(), &Value::Null);
        assert!(s.view(&t, 0).disabled);
    }

    #[test]
    fn next_value_of_a_list_of_prices() {
        let list = json!([[900, 0.222], [1800, 0.201], [2700, 0.193]]);
        assert_eq!([899, 900, 1799, 2699, 2700].map(|t| next_value(&list, t)), [Some(0.222), Some(0.201), Some(0.201), Some(0.193), None]);
        assert_eq!(next_value(&json!("soon"), 0), None);

        let mut s = state();
        let t = "[next {sensor.plan:prices|next|1*100}]";
        assert_eq!(s.template(None, t), "");
        s.update("sensor.plan", "2 slots".into(), &json!({"prices": [[epoch() - 60, 0.3], [epoch() + 600, 0.2751]]}));
        assert_eq!(s.template(None, t), "next 27.5");
        s.states_at = epoch() - 90;
        assert_eq!(s.template(None, t), "next 27.5");
        s.resting = true;
        assert_eq!(s.template(None, t), "next 30.0");
        s.resting = false;
        s.update("sensor.plan", "1 slots".into(), &json!({"prices": [[epoch() - 60, 0.3]]}));
        assert_eq!(s.template(None, t), "");
    }

    #[test]
    fn optional_parts_need_all_their_values() {
        let mut s = state();
        s.offset = 7200;
        let t = "{sensor.c}[ until {sensor.t|time} · +{sensor.k|1} kWh] · {sensor.x}";
        s.update("sensor.c", "charging".into(), &Value::Null);
        s.update("sensor.k", "17.36".into(), &Value::Null);
        s.update("sensor.t", "unavailable".into(), &Value::Null);
        assert_eq!(s.template(None, t), format!("{} · —", s.label(None, "charging")));
        s.update("sensor.t", "2026-12-21T01:34:51+00:00".into(), &Value::Null);
        assert_eq!(s.template(None, t), format!("{} until 3:34 · +17.4 kWh · —", s.label(None, "charging")));
    }

    #[test]
    fn alerts_are_listed_while_active() {
        let mut s = state();
        s.cfg = Config::parse(
            r#"{"sections": [{"tiles": [{"name": "Car", "entity": "switch.sentry", "detail": "{lock.car}", "alerts": [
                {"entities": ["binary_sensor.door_1", "binary_sensor.door_2"], "text": "door open"},
                {"entities": ["cover.trunk"], "text": "trunk open"},
                {"entities": ["sensor.plug"], "states": ["out"], "text": "not plugged in"}]}]}]}"#,
        )
        .unwrap();
        for (e, v) in [("switch.sentry", "off"), ("lock.car", "locked"), ("binary_sensor.door_1", "off"), ("cover.trunk", "unknown")] {
            s.update(e, v.into(), &Value::Null);
        }
        let look = |s: &State| {
            let v = s.view(tile(s, "Car"), 0);
            (v.detail, v.alerts.join(", "))
        };
        let locked = |alerts: &str| ("Locked".to_string(), alerts.to_string());
        assert_eq!(look(&s), locked(""));
        s.update("binary_sensor.door_2", "on".into(), &Value::Null);
        assert_eq!(look(&s), locked("door open"));
        s.update("cover.trunk", "open".into(), &Value::Null);
        s.update("sensor.plug", "out".into(), &Value::Null);
        assert_eq!(look(&s), locked("door open, trunk open, not plugged in"));
        s.update("binary_sensor.door_2", "off".into(), &Value::Null);
        s.update("cover.trunk", "closed".into(), &Value::Null);
        assert_eq!(look(&s), locked("not plugged in"));
        // No data for the tile itself: its warnings mean nothing
        s.update("cover.trunk", "open".into(), &Value::Null);
        s.update("switch.sentry", "unknown".into(), &Value::Null);
        assert_eq!(look(&s), ("unavailable".to_string(), String::new()));
    }

    #[test]
    fn lowest_of_several_sensors() {
        let mut s = state();
        let t = Tile {
            lowest_of: vec!["sensor.a".into(), "sensor.b".into(), "sensor.c".into()],
            scale: Some(0.0689476),
            decimals: Some(1),
            unit: Some("bar".into()),
            ..Default::default()
        };
        assert_eq!(s.view(&t, 0).value, "—");
        s.update("sensor.a", "43.8".into(), &json!({"unit_of_measurement": "psi"}));
        s.update("sensor.b", "unavailable".into(), &Value::Null);
        s.update("sensor.c", "36.2".into(), &Value::Null);
        let v = s.view(&t, 0);
        assert_eq!((v.value.as_str(), v.unit.as_str()), ("2.5", "bar"));
        assert_eq!(s.view(&Tile { lowest_of: t.lowest_of.clone(), ..Default::default() }, 0).unit, "psi");
    }

    #[test]
    fn confirmation_replaces_the_detail() {
        let mut s = state();
        s.update("lock.car", "locked".into(), &Value::Null);
        s.armed = Some((3, Instant::now()));
        assert_eq!(s.view(tile(&s, "Car doors"), 3).detail, "tap again to confirm");
        assert_ne!(s.view(tile(&s, "Car doors"), 4).detail, "tap again to confirm");
    }
}
