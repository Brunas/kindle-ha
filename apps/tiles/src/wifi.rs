//! Wi-Fi of the Kindle: the signal for the header icon (level of `wlan0` in `/proc/net/wireless`), and power
//! saving only on battery.

use std::process::Command;

/// Signal level in dBm, `None` without a Wi-Fi link.
pub fn read() -> Option<i32> {
    // Preview on a computer: "-51", or "off"
    if let Ok(v) = std::env::var("PREVIEW_WIFI") {
        return v.parse().ok();
    }
    std::fs::read_to_string("/proc/net/wireless").ok().as_deref().and_then(level)
}

/// Level of `wlan0` from the text of `/proc/net/wireless`. The Kindle's old driver reports dBm as an unsigned
/// byte ("205." = -51 dBm); 0 means no link.
fn level(proc: &str) -> Option<i32> {
    let fields = proc.lines().find_map(|l| l.trim_start().strip_prefix("wlan0:"))?;
    let raw: f64 = fields.split_whitespace().nth(2)?.trim_end_matches('.').parse().ok()?;
    let dbm = raw as i32;
    match dbm {
        0 => None,
        d if d > 0 => Some(d - 256),
        d => Some(d),
    }
}

/// Arcs to fill (0-3) for a level in dBm.
pub fn bars(dbm: i32) -> u32 {
    match dbm {
        d if d >= -60 => 3,
        d if d >= -70 => 2,
        d if d >= -80 => 1,
        _ => 0,
    }
}

/// Kindle's `iwconfig` (the SSH session PATH lacks /usr/sbin).
const IWCONFIG: &str = "/usr/sbin/iwconfig";

/// Wi-Fi power saving only on battery (`wifi_power_save_on_battery_only`). While saving power, the Kindle's Wi-Fi
/// chip ignores ARP requests: other devices (SSH from a computer) cannot reach it until it talks to them first.
pub struct PowerSave {
    /// File that reads 1 while external power is connected.
    connected: Option<String>,
}

impl PowerSave {
    pub fn new() -> PowerSave {
        let out = Command::new("kdb").args(["get", "system/driver/usb/SYS_CONNECTED"]).output();
        let path = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        PowerSave { connected: (!path.is_empty()).then_some(path) }
    }

    /// Power saving off on external power, on otherwise.
    pub fn update(&self) {
        let file = self.connected.as_ref().and_then(|f| std::fs::read_to_string(f).ok());
        set(file.map(|v| v.trim() != "1").unwrap_or(true));
    }
}

/// Sets Wi-Fi power saving, only when the driver's state differs (a Wi-Fi reconnect resets it).
pub fn set(on: bool) {
    let Ok(out) = Command::new(IWCONFIG).arg("wlan0").output() else { return };
    let current = match power_management(&String::from_utf8_lossy(&out.stdout)) {
        Some(c) => c,
        None => return,
    };
    if current != on {
        let mode = if on { "on" } else { "off" };
        eprintln!("tiles: wifi power save {}", mode);
        drop(Command::new(IWCONFIG).args(["wlan0", "power", mode]).status());
    }
}

/// "Power Management:on" in the output of `iwconfig wlan0`.
fn power_management(iwconfig: &str) -> Option<bool> {
    let rest = iwconfig.split("Power Management:").nth(1)?;
    match rest.split_whitespace().next()? {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    const KINDLE: &str = "Inter-| sta-|   Quality        |   Discarded packets               | Missed | WE
 face | tus | link level noise |  nwid  crypt   frag  retry   misc | beacon | 22
 wlan0: 0001   44   205   160        0      0      0      0      0       31
";

    #[test]
    fn reads_the_kindle_driver() {
        assert_eq!(level(KINDLE), Some(-51));
        assert_eq!(level(&KINDLE.replace("205 ", "-72.")), Some(-72));
        assert_eq!(level(&KINDLE.replace("   44   205", "    0     0")), None);
        assert_eq!(level(&KINDLE.replace("wlan0", "eth0")), None);
        assert_eq!(level(""), None);
    }

    #[test]
    fn bars_by_level() {
        assert_eq!([-45, -60, -65, -75, -85].map(bars), [3, 3, 2, 1, 0]);
    }

    #[test]
    fn reads_power_management() {
        let out = "          Retry:on   RTS thr=0 B\n          Power Management:off\n          Link Quality:44/94";
        assert_eq!(power_management(out), Some(false));
        assert_eq!(power_management(&out.replace(":off", ":on")), Some(true));
        assert_eq!(power_management("wlan0     No such device"), None);
    }
}
