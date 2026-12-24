//! Touchscreen (evdev, grabbed) converted to canvas coordinates, and the hardware buttons.
//!
//! Axis setting: `TOUCH` env var, or the `touch` file in the app folder, may contain `swap`, `invert_x`,
//! `invert_y`. The first raw events are logged, to calibrate a new device.

use std::fs::{self, File};
use std::io::Read;
use std::os::unix::io::AsRawFd;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::screen::Screen;

pub struct Touch {
    pub x: i32,
    pub y: i32,
    pub duration_ms: u64,
    /// True: the finger just went down (only with `listen_with_down`); false: it was lifted.
    pub down: bool,
}

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const BTN_TOUCH: u16 = 0x14a;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_MT_POSITION_X: u16 = 0x35;
const ABS_MT_POSITION_Y: u16 = 0x36;
const ABS_MT_TRACKING_ID: u16 = 0x39;

// Generic Linux ioctl numbers: direction << 30 | size << 16 | 'E' << 8 | number
const fn ior(nr: u32, size: u32) -> u32 {
    (2 << 30) | (size << 16) | (0x45 << 8) | nr
}
const EVIOCGBIT_ABS: u32 = ior(0x20 + 3, 8);
const fn eviocgabs(axis: u32) -> u32 {
    ior(0x40 + axis, 24)
}
const fn eviocgbit(ev: u32, size: u32) -> u32 {
    ior(0x20 + ev, size)
}
const KEY_POWER: usize = 116;
/// Home button of the Kindle Touch ("whitney-button"; its power button is not a key).
const KEY_HOME: usize = 102;
const EVIOCGRAB: u32 = (1 << 30) | (4 << 16) | (0x45 << 8) | 0x90;
/// Kindle Touch power button state: 1 when released, 0 while pressed.
const POWER_SENSE: &str = "/sys/devices/system/yoshi_button/yoshi_button0/pbutton_sense";

/// Input device name (EVIOCGNAME).
fn name(f: &File) -> String {
    let mut b = [0u8; 64];
    let n = unsafe { libc::ioctl(f.as_raw_fd(), ior(0x06, 64) as _, b.as_mut_ptr()) };
    if n <= 0 {
        return "?".into();
    }
    String::from_utf8_lossy(&b[..(n as usize).min(64)]).trim_end_matches('\0').to_string()
}

fn axes(f: &File) -> u64 {
    let mut bits = [0u8; 8];
    unsafe { libc::ioctl(f.as_raw_fd(), EVIOCGBIT_ABS as _, bits.as_mut_ptr()) };
    u64::from_le_bytes(bits)
}

fn maximum(f: &File, axis: u16) -> i32 {
    let mut info = [0i32; 6]; // value, minimum, maximum, fuzz, flat, resolution
    unsafe { libc::ioctl(f.as_raw_fd(), eviocgabs(axis as u32) as _, info.as_mut_ptr()) };
    info[2]
}

/// Finds the touchscreen, grabs it and sends every completed touch (finger lifted).
pub fn listen(tx: Sender<Touch>, screen: Screen, setting: String) {
    listen_inner(tx, screen, setting, false)
}

/// Like `listen`, but also sends a message as soon as the finger goes down (`down` true), for visual feedback
/// without waiting for it to be lifted.
pub fn listen_with_down(tx: Sender<Touch>, screen: Screen, setting: String) {
    listen_inner(tx, screen, setting, true)
}

fn listen_inner(tx: Sender<Touch>, screen: Screen, setting: String, report_down: bool) {
    std::thread::spawn(move || {
        let mut found: Option<(File, bool)> = None;
        let mut path = String::new();
        if let Ok(d) = fs::read_dir("/dev/input") {
            for e in d.flatten() {
                if !e.file_name().to_string_lossy().starts_with("event") {
                    continue;
                }
                if let Ok(f) = File::open(e.path()) {
                    let a = axes(&f);
                    eprintln!("ui: input {}: {} (axes {:#x})", e.path().display(), name(&f), a);
                    if a & (1 << ABS_MT_POSITION_X) != 0 {
                        path = e.path().display().to_string();
                        found = Some((f, true));
                        break;
                    }
                    if found.is_none() && a & (1 << ABS_X) != 0 {
                        path = e.path().display().to_string();
                        found = Some((f, false));
                    }
                }
            }
        }
        let Some((mut f, mt)) = found else {
            eprintln!("ui: no touchscreen");
            return;
        };
        let xmax = maximum(&f, if mt { ABS_MT_POSITION_X } else { ABS_X }).max(1);
        let ymax = maximum(&f, if mt { ABS_MT_POSITION_Y } else { ABS_Y }).max(1);
        let grab = unsafe { libc::ioctl(f.as_raw_fd(), EVIOCGRAB as _, 1 as libc::c_int) };
        eprintln!(
            "ui: touchscreen {} ({}), grab {}",
            path,
            name(&f),
            if grab == 0 { "ok".to_string() } else { format!("refused ({})", std::io::Error::last_os_error()) }
        );
        eprintln!("ui: touch range {} × {}", xmax, ymax);

        let mut logged = 0;
        let (mut x, mut y, mut start): (i32, i32, Option<Instant>) = (0, 0, None);
        let mut down_pending = false;
        // Raw coordinates -> canvas coordinates
        let convert = |x: i32, y: i32| -> (i32, i32) {
            let (mut rx, mut ry, mut xm, mut ym) = (x, y, xmax, ymax);
            if setting.contains("swap") {
                std::mem::swap(&mut rx, &mut ry);
                std::mem::swap(&mut xm, &mut ym);
            }
            // Coordinates on the portrait panel
            let (pw, ph) = if screen.rotate { (screen.h, screen.w) } else { (screen.w, screen.h) };
            let mut px = rx * pw as i32 / (xm + 1);
            let mut py = ry * ph as i32 / (ym + 1);
            if setting.contains("invert_x") {
                px = pw as i32 - 1 - px;
            }
            if setting.contains("invert_y") {
                py = ph as i32 - 1 - py;
            }
            // Landscape canvas rotated by 90°: back to its own frame
            if screen.rotate {
                (py, pw as i32 - 1 - px)
            } else {
                (px, py)
            }
        };
        let mut ev = [0u8; 16]; // 32-bit kernel: sec, usec, type, code, value
        let mut raw = 0;
        while f.read_exact(&mut ev).is_ok() {
            if raw < 30 {
                raw += 1;
                eprintln!("ui: raw event {:?}", &ev[8..16]);
            }
            let kind = u16::from_le_bytes([ev[8], ev[9]]);
            let code = u16::from_le_bytes([ev[10], ev[11]]);
            let value = i32::from_le_bytes([ev[12], ev[13], ev[14], ev[15]]);
            let lifted = match (kind, code) {
                (EV_ABS, ABS_MT_POSITION_X) | (EV_ABS, ABS_X) => {
                    x = value;
                    false
                }
                (EV_ABS, ABS_MT_POSITION_Y) | (EV_ABS, ABS_Y) => {
                    y = value;
                    false
                }
                (EV_ABS, ABS_MT_TRACKING_ID) | (EV_KEY, BTN_TOUCH) => {
                    let pressed = if code == BTN_TOUCH { value != 0 } else { value >= 0 };
                    if pressed && start.is_none() {
                        start = Some(Instant::now());
                        down_pending = report_down;
                        false
                    } else {
                        !pressed && start.is_some()
                    }
                }
                // End of frame: the position of the finger that just went down is known
                (EV_SYN, 0) if down_pending => {
                    down_pending = false;
                    let (cx, cy) = convert(x, y);
                    let _ = tx.send(Touch { x: cx, y: cy, duration_ms: 0, down: true });
                    false
                }
                _ => false,
            };
            if lifted {
                let duration_ms = start.take().map(|d| d.elapsed().as_millis() as u64).unwrap_or(0);
                down_pending = false;
                let (cx, cy) = convert(x, y);
                if logged < 5 {
                    logged += 1;
                    eprintln!("ui: raw touch {} {} -> {} {} ({} ms)", x, y, cx, cy, duration_ms);
                }
                let _ = tx.send(Touch { x: cx, y: cy, duration_ms, down: false });
            }
        }
    });
}

/// Watches the power button (Paperwhite) or the Home button (Kindle Touch), without grabbing it: powerd must
/// still be able to wake the device. One message per press.
pub fn home_button(tx: Sender<()>) {
    std::thread::spawn(move || {
        let Ok(d) = fs::read_dir("/dev/input") else { return };
        for e in d.flatten() {
            let Ok(mut f) = File::open(e.path()) else { continue };
            let mut bits = [0u8; 96];
            unsafe { libc::ioctl(f.as_raw_fd(), eviocgbit(EV_KEY as u32, 96) as _, bits.as_mut_ptr()) };
            let has = |k: usize| bits[k / 8] & (1 << (k % 8)) != 0;
            if !has(KEY_POWER) && !has(KEY_HOME) {
                continue;
            }
            eprintln!("ui: {} button on {}", if has(KEY_POWER) { "power" } else { "Home" }, e.path().display());
            let mut ev = [0u8; 16];
            while f.read_exact(&mut ev).is_ok() {
                let kind = u16::from_le_bytes([ev[8], ev[9]]);
                let code = u16::from_le_bytes([ev[10], ev[11]]);
                let value = i32::from_le_bytes([ev[12], ev[13], ev[14], ev[15]]);
                if kind == EV_KEY && (code as usize == KEY_POWER || code as usize == KEY_HOME) && value == 1 {
                    let _ = tx.send(());
                }
            }
            return;
        }
        eprintln!("ui: neither power nor Home button");
    });
}

/// Kindle Touch power button: not a key, but its state can be polled in `pbutton_sense`. One message per press,
/// polled every 100 ms. `/dev/yoshibutton` is read by powerd: leave it alone.
pub fn power_button(tx: Sender<()>) {
    power_button_every(tx, Arc::new(AtomicU64::new(100)));
}

/// `power_button`, polled every `ms` milliseconds; the app may change it. A press shorter than that can be missed.
pub fn power_button_every(tx: Sender<()>, ms: Arc<AtomicU64>) {
    std::thread::spawn(move || {
        if fs::metadata(POWER_SENSE).is_err() {
            eprintln!("ui: no readable power button");
            return;
        }
        eprintln!("ui: power button polled in pbutton_sense");
        let mut was_released = true;
        loop {
            let released = fs::read_to_string(POWER_SENSE).map(|v| v.trim() != "0").unwrap_or(true);
            if was_released && !released {
                let _ = tx.send(());
            }
            was_released = released;
            std::thread::sleep(Duration::from_millis(ms.load(Ordering::Relaxed)));
        }
    });
}

/// Like `power_button`, but reports the press (`true`) and the release (`false`): push-to-talk.
/// Polled every 50 ms.
pub fn power_button_hold(tx: Sender<bool>) {
    std::thread::spawn(move || {
        if fs::metadata(POWER_SENSE).is_err() {
            eprintln!("ui: no readable power button");
            return;
        }
        eprintln!("ui: power button polled in pbutton_sense (press and release)");
        let mut pressed = false;
        loop {
            let p = fs::read_to_string(POWER_SENSE).map(|v| v.trim() == "0").unwrap_or(false);
            if p != pressed {
                pressed = p;
                if tx.send(p).is_err() {
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });
}
