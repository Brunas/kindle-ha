//! The Kindle in Home Assistant through MQTT discovery: a device with a battery level sensor and a charging
//! binary sensor, unavailable while the app is not running (last will). Enabled by an `mqtt` file in the app
//! folder (see `kindle_ui::mqtt::settings`), whose optional `id` and `name` keys name the device (default
//! `kindle_paperwhite`, "Kindle Paperwhite": entities `sensor.kindle_paperwhite_battery` and
//! `binary_sensor.kindle_paperwhite_charging`).

use kindle_ui::mqtt::{self, Mqtt};
use serde_json::json;

pub struct Report {
    mqtt: Mqtt,
    state_topic: String,
    last: Option<(u32, bool)>,
}

/// Topics of a device: (availability, state).
fn topics(id: &str) -> (String, String) {
    (format!("kindle-ha/{}/status", id), format!("kindle-ha/{}/state", id))
}

/// Keeps a device id usable in topics and entity IDs.
fn clean_id(id: &str) -> String {
    let s: String = id.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    if s.trim_matches('_').is_empty() {
        "kindle_paperwhite".into()
    } else {
        s
    }
}

/// Discovery messages (topic, retained payload) of the device's entities.
pub fn discovery(id: &str, name: &str, build: u32) -> Vec<(String, String)> {
    let (status, state) = topics(id);
    let device = json!({
        "identifiers": [id],
        "name": name,
        "manufacturer": "Amazon",
        "model": "Kindle",
        "sw_version": format!("tiles {}", build),
    });
    let common = |key: &str, label: &str| {
        json!({
            "name": label,
            "unique_id": format!("{}_{}", id, key),
            "state_topic": state,
            "availability_topic": status,
            "device": device,
        })
    };
    let mut battery = common("battery", "Battery");
    battery["device_class"] = json!("battery");
    battery["unit_of_measurement"] = json!("%");
    battery["state_class"] = json!("measurement");
    battery["value_template"] = json!("{{ value_json.battery }}");
    let mut charging = common("charging", "Charging");
    charging["device_class"] = json!("battery_charging");
    charging["value_template"] = json!("{{ 'ON' if value_json.charging else 'OFF' }}");
    vec![
        (format!("homeassistant/sensor/{}/battery/config", id), battery.to_string()),
        (format!("homeassistant/binary_sensor/{}/charging/config", id), charging.to_string()),
    ]
}

/// Starts reporting when the app folder has an `mqtt` file.
pub fn start(dir: &str, build: u32) -> Option<Report> {
    let s = mqtt::settings(dir)?;
    let id = clean_id(s.extra.get("id").map(String::as_str).unwrap_or("kindle_paperwhite"));
    let name = s.extra.get("name").cloned().unwrap_or_else(|| "Kindle Paperwhite".into());
    let (status, state_topic) = topics(&id);
    let m = mqtt::connect(s, format!("kindle-ha-{}", id), (status.clone(), "offline".into()));
    for (t, p) in discovery(&id, &name, build) {
        m.publish_retained(&t, &p);
    }
    m.publish_retained(&status, "online");
    eprintln!("tiles: reporting to HA over MQTT as {}", id);
    Some(Report { mqtt: m, state_topic, last: None })
}

impl Report {
    /// Rare MQTT pings while the panel rests at night.
    pub fn rest(&self, on: bool) {
        self.mqtt.rest(on);
    }

    /// Publishes the battery when it changed.
    pub fn battery(&mut self, b: Option<(u32, bool)>) {
        if let Some((level, charging)) = b.filter(|b| Some(*b) != self.last) {
            self.mqtt.publish_retained(&self.state_topic, &json!({"battery": level, "charging": charging}).to_string());
            self.last = b;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn discovery_describes_one_device_with_two_entities() {
        let d = discovery("kindle_paperwhite", "Kindle Paperwhite", 3);
        assert_eq!(d[0].0, "homeassistant/sensor/kindle_paperwhite/battery/config");
        assert_eq!(d[1].0, "homeassistant/binary_sensor/kindle_paperwhite/charging/config");
        let b: Value = serde_json::from_str(&d[0].1).unwrap();
        let c: Value = serde_json::from_str(&d[1].1).unwrap();
        assert_eq!(b["device"], c["device"]);
        assert_eq!(b["device_class"], "battery");
        assert_eq!(b["state_topic"], "kindle-ha/kindle_paperwhite/state");
        assert_eq!(c["availability_topic"], "kindle-ha/kindle_paperwhite/status");
        assert_ne!(b["unique_id"], c["unique_id"]);
    }

    #[test]
    fn ids_are_cleaned() {
        assert_eq!(clean_id("Hall Kindle"), "hall_kindle");
        assert_eq!(clean_id("  "), "kindle_paperwhite");
    }
}
