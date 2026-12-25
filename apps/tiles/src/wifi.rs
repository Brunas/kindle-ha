//! Wi-Fi of the Kindle: the signal for the header icon (level of `wlan0` in `/proc/net/wireless`), power saving only on
//! battery, and a restart when the night starts, when it ends and after unplugging.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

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

/// External power of the Kindle.
pub struct Charger {
    /// File that reads 1 while external power is connected; it may be missing otherwise.
    file: Option<String>,
}

impl Charger {
    pub fn new() -> Charger {
        let out = Command::new("kdb").args(["get", "system/driver/usb/SYS_CONNECTED"]).output();
        let path = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        Charger { file: (!path.is_empty()).then_some(path) }
    }

    pub fn connected(&self) -> bool {
        self.file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).is_some_and(|v| v.trim() == "1")
    }
}

/// Sets Wi-Fi power saving (`wifi_power_save_on_battery_only`: on without external power). While saving power, the
/// Kindle's Wi-Fi chip ignores ARP requests: other devices (SSH from a computer) cannot reach it until it talks to them
/// first. Only when the driver's state differs (a Wi-Fi reconnect resets it).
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

/// Without a touch for this long, the panel is not in use: its Wi-Fi can go away for a minute.
const UNUSED: Duration = Duration::from_secs(60);
/// The Wi-Fi stays off this long. The Kindle unloads the driver and, back on, loads the chip's firmware again.
const OFF: Duration = Duration::from_secs(60);
/// Longest wait for the network afterwards, in seconds.
const RECONNECT: u64 = 120;
/// The signal level is known a little after the connection.
const SETTLE: Duration = Duration::from_secs(5);

static SWITCHED_OFF: AtomicBool = AtomicBool::new(false);

fn switch(on: bool) {
    drop(Command::new("lipc-set-prop").args(["com.lab126.cmd", "wirelessEnable", if on { "1" } else { "0" }]).status());
}

fn connected() -> bool {
    let out = Command::new("lipc-get-prop").args(["com.lab126.wifid", "cmState"]).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim() == "CONNECTED").unwrap_or(false)
}

/// Wi-Fi back on when the panel leaves in the middle of a restart.
pub fn restore() {
    if SWITCHED_OFF.swap(false, Ordering::Relaxed) {
        switch(true);
    }
}

/// Restarts the Wi-Fi when the night starts, when it ends and after unplugging (`restart_wifi`). The Wi-Fi chip of a Paperwhite 1
/// can get into a state where it draws much more on battery (34 mA instead of 21 for the whole Kindle) although
/// `iwconfig` still says that it saves power (the driver only repeats the last request). A restart ends that; what
/// starts it is not known, but it was seen after a charge.
#[derive(Default)]
pub struct Restarts {
    /// Night or day, as last seen with the panel unused.
    night: Option<bool>,
    /// External power, as last seen, and whether it went away since the last restart.
    connected: bool,
    unplugged: bool,
    running: bool,
}

impl Restarts {
    /// Wi-Fi on: an earlier run may have been cut short in the middle of a restart.
    pub fn new() -> Restarts {
        switch(true);
        Restarts::default()
    }

    pub fn power(&mut self, connected: bool) {
        self.unplugged = !connected && (self.unplugged || self.connected);
        self.connected = connected;
    }

    /// Is it time for a restart, `idle` after the last touch? Then it counts as running until `done`.
    pub fn due(&mut self, night: bool, idle: Duration) -> bool {
        if self.running || idle < UNUSED {
            return false;
        }
        // At the start of the app the clock offset is not known yet: what is seen first is no change
        let changed = self.night.replace(night).is_some_and(|n| n != night);
        self.running = std::mem::take(&mut self.unplugged) || changed;
        self.running
    }

    pub fn running(&self) -> bool {
        self.running
    }

    pub fn done(&mut self) {
        self.running = false;
    }
}

/// Switches the Wi-Fi off and on in the background; `done` runs when the network is back, or did not come back in time.
pub fn restart(done: impl FnOnce() + Send + 'static) {
    eprintln!("tiles: wifi restart");
    std::thread::spawn(move || {
        SWITCHED_OFF.store(true, Ordering::Relaxed);
        switch(false);
        std::thread::sleep(OFF);
        restore();
        let waited = (0..RECONNECT).find(|_| {
            std::thread::sleep(Duration::from_secs(1));
            connected()
        });
        match waited {
            Some(s) => eprintln!("tiles: wifi back after {} s", s + 1),
            None => eprintln!("tiles: wifi not back after {} s", RECONNECT),
        }
        std::thread::sleep(SETTLE);
        done();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restarts_once_when_the_night_starts_and_once_when_it_ends() {
        let mut r = Restarts::default();
        let s = Duration::from_secs;
        // Starting is no change, whatever the time of day
        assert!(!r.due(false, s(59)) && !r.due(false, s(60)) && !r.due(false, s(600)));
        // In use: later
        assert!(!r.due(true, s(5)) && r.due(true, s(60)) && r.running());
        // The night ends before the restart does
        assert!(!r.due(false, s(600)));
        r.done();
        assert!(r.due(false, s(600)));
        r.done();
        assert!(!r.due(false, s(600)) && !r.running());
    }

    #[test]
    fn restarts_once_after_unplugging() {
        let mut r = Restarts::default();
        let s = Duration::from_secs;
        r.power(false);
        assert!(!r.due(false, s(60)));
        r.power(true);
        assert!(!r.due(false, s(60)));
        r.power(false);
        // Still in use, and seen without power again before the restart
        assert!(!r.due(false, s(5)));
        r.power(false);
        assert!(r.due(false, s(60)));
        r.done();
        r.power(false);
        assert!(!r.due(false, s(60)));
        // Plugged in again at once: nothing to do
        r.power(true);
        r.power(false);
        r.power(true);
        assert!(!r.due(false, s(60)));
    }

    #[test]
    fn external_power_is_a_file_that_may_be_missing() {
        let file = std::env::temp_dir().join(format!("tiles-charger-{}", std::process::id()));
        let c = Charger { file: Some(file.to_string_lossy().into_owned()) };
        assert!(!c.connected() && !Charger { file: None }.connected());
        std::fs::write(&file, "1\n").unwrap();
        assert!(c.connected());
        std::fs::write(&file, "0\n").unwrap();
        assert!(!c.connected());
        std::fs::remove_file(&file).unwrap();
    }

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
