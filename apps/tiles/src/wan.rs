//! The Kindle's 3G modem daemon (`wand`) keeps drawing power although only Wi-Fi is used.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

static STOPPED: AtomicBool = AtomicBool::new(false);

/// Runs an upstart command on `wand`; `None` when upstart or the job does not exist (Wi-Fi-only Kindles,
/// other firmware, a computer).
fn upstart(action: &str) -> Option<String> {
    let out = Command::new(format!("/sbin/{action}")).arg("wand").output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Stops the 3G daemon until `restore()` or the next boot. Does nothing unless the job exists and is running.
pub fn stop() {
    if upstart("status").is_some_and(|s| s.contains("running")) && upstart("stop").is_some() {
        STOPPED.store(true, Ordering::Relaxed);
    }
}

/// Starts the daemon again, only if `stop()` stopped it.
pub fn restore() {
    if STOPPED.swap(false, Ordering::Relaxed) {
        upstart("start");
    }
}
