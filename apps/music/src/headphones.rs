//! Kindle Touch headphones (WM8962 codec), from Amazon's driver (GPL sources of firmware 5.3.2.1,
//! `sound/soc/codecs/wm8962.c`) and tests on the device: plugging headphones in mutes the speaker, but the
//! headphone volume stays at 0, because when a stream starts the driver looks for headphones too early (detection
//! not ready yet) and resets that volume to 0. The ALSA mixer does not help; one write to the driver's diagnostic
//! node (headphones L/R at 0x170, speaker L/R at 0) brings the sound back. Do it ONCE after each plug-in or stream
//! start, never in a loop (a script writing every second froze the Kindle twice).

use std::sync::mpsc::Sender;
use std::time::Duration;

const JACK: &str = "/sys/devices/system/wm8962_headset/wm8962_headset0/wm8962_headset";
const DIAG_VOLUME: &str = "/sys/devices/system/wm8962_codec_diags_volume/wm8962_codec_diags_volume0/wm8962_codec_diags_volume";

pub fn plugged() -> bool {
    std::fs::read_to_string(JACK).map(|v| v.trim() == "1").unwrap_or(false)
}

/// Restores the headphone volume (one write).
pub fn restore_volume() {
    match std::fs::write(DIAG_VOLUME, "170 170 0 0") {
        Ok(_) => eprintln!("music: headphones: volume written"),
        Err(e) => eprintln!("music: headphones: cannot write ({})", e),
    }
}

/// Watches the jack in a thread: sends true (plugged) / false (unplugged).
pub fn watch(tx: Sender<bool>) {
    if std::fs::metadata(JACK).is_err() || std::fs::metadata(DIAG_VOLUME).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let mut before = plugged();
        eprintln!("music: headphones {}", if before { "plugged" } else { "absent" });
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let now = plugged();
            if now != before {
                eprintln!("music: headphones {}", if now { "plugged" } else { "unplugged" });
                let _ = tx.send(now);
            }
            before = now;
        }
    });
}
