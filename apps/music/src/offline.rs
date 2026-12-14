//! Offline playback: an album stored on the Kindle, played without Music Assistant (no server, no Internet).
//!
//! In `albums/list`: `local://<folder>|local|Title|Artist|cover`. The tracks are the `.opus` files of
//! `<app dir>/local/<folder>/`, in name order, with an optional `titles` file (one line per track, same order).
//! Each track: `play-opus file gain | aplay` (static decoder from `tools/play-opus`, ~21 % of the Kindle Touch CPU).
//! The volume is a gain read by the decoder from /tmp (aplay has no volume).
//! squeezelite keeps the sound output even when paused: it is stopped during offline playback and restarted
//! afterwards with the script `before.sh` wrote (`/tmp/music-squeezelite.sh`). Not from its command line in /proc:
//! squeezelite splits its own arguments in place (`-m 02:4b:…` becomes `-m 02 4b …`) and the restart failed.

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const GAIN_FILE: &str = "/tmp/music-gain";
const RESTART_SCRIPT: &str = "/tmp/music-squeezelite.sh";
const SQUEEZELITE_PID: &str = "/tmp/music-squeezelite.pid";

pub struct Offline {
    /// Index (in the album list) of the album loaded here, playing or paused.
    pub album: Option<usize>,
    /// "" (nothing), "playing" or "paused", like Home Assistant.
    pub state: &'static str,
    /// 0 to 1, by steps of 0.1 (like the other players).
    pub volume: f64,
    /// Start (or resume) of the sound, to restore the headphone volume 1.5 s later (see headphones.rs).
    pub started: Option<Instant>,
    decoder_path: String,
    tracks: Vec<(String, String)>,
    index: usize,
    decoder: Option<Child>,
    output: Option<Child>,
    /// Was squeezelite stopped for us?
    squeezelite_stopped: bool,
}

impl Offline {
    pub fn new(app_dir: &str) -> Offline {
        Offline {
            album: None,
            state: "",
            volume: 0.7,
            started: None,
            decoder_path: format!("{}/play-opus", app_dir),
            tracks: vec![],
            index: 0,
            decoder: None,
            output: None,
            squeezelite_stopped: false,
        }
    }

    /// Is the sound output ours (squeezelite stopped)?
    pub fn active(&self) -> bool {
        self.squeezelite_stopped || self.decoder.is_some()
    }

    pub fn title(&self) -> Option<String> {
        self.tracks.get(self.index).map(|(_, t)| t.clone())
    }

    fn read_tracks(folder: &str) -> Vec<(String, String)> {
        let mut files: Vec<String> = std::fs::read_dir(folder)
            .map(|d| {
                d.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".opus")).collect()
            })
            .unwrap_or_default();
        files.sort();
        let titles: Vec<String> =
            std::fs::read_to_string(format!("{}/titles", folder)).unwrap_or_default().lines().map(|l| l.trim().to_string()).collect();
        files
            .into_iter()
            .enumerate()
            .map(|(i, n)| {
                let t = titles.get(i).filter(|t| !t.is_empty()).cloned().unwrap_or_else(|| n.trim_end_matches(".opus").to_string());
                (format!("{}/{}", folder, n), t)
            })
            .collect()
    }

    /// Plays album `album` (folder of its tracks) from the start.
    pub fn play(&mut self, album: usize, folder: &str) -> bool {
        self.kill();
        self.tracks = Self::read_tracks(folder);
        if self.tracks.is_empty() {
            eprintln!("music: offline: no track in {}", folder);
            return false;
        }
        self.free_output();
        self.album = Some(album);
        self.index = 0;
        self.start_track();
        true
    }

    /// Stops squeezelite (found by name in /proc).
    fn free_output(&mut self) {
        if self.squeezelite_stopped {
            return;
        }
        let Ok(d) = std::fs::read_dir("/proc") else { return };
        for e in d.filter_map(|e| e.ok()) {
            let pid = e.file_name().to_string_lossy().to_string();
            if !pid.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let Ok(cmd) = std::fs::read(format!("/proc/{}/cmdline", pid)) else { continue };
            let first = cmd.split(|&b| b == 0).next().map(|a| String::from_utf8_lossy(a).to_string()).unwrap_or_default();
            if first.ends_with("/squeezelite") {
                let _ = Command::new("kill").arg(&pid).status();
                eprintln!("music: offline: squeezelite ({}) stopped", pid);
                self.squeezelite_stopped = true;
                std::thread::sleep(Duration::from_millis(500));
                return;
            }
        }
    }

    fn write_gain(&self) {
        // 3 dB per step: 10/10 = full volume, 7/10 ≈ -9 dB, 0 = mute
        let g = if self.volume <= 0.001 { 0.0 } else { 10f64.powf((self.volume * 10.0 - 10.0) * 3.0 / 20.0) };
        let _ = std::fs::write(GAIN_FILE, format!("{:.4}\n", g));
    }

    fn start_track(&mut self) {
        self.write_gain();
        let (path, title) = self.tracks[self.index].clone();
        let dec = Command::new(&self.decoder_path)
            .arg(&path)
            .arg(GAIN_FILE)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut dec) = dec else {
            eprintln!("music: offline: decoder not found ({})", self.decoder_path);
            self.state = "";
            return;
        };
        let out = Command::new("aplay")
            .args(["-q", "-D", "default", "-t", "raw", "-f", "S16_LE", "-r", "48000", "-c", "2"])
            .stdin(dec.stdout.take().map(Stdio::from).unwrap_or(Stdio::null()))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match out {
            Ok(o) => {
                eprintln!("music: offline: track {} \"{}\"", self.index + 1, title);
                self.decoder = Some(dec);
                self.output = Some(o);
                self.state = "playing";
                self.started = Some(Instant::now());
            }
            Err(e) => {
                eprintln!("music: offline: aplay ({})", e);
                let _ = dec.kill();
                let _ = dec.wait();
                self.state = "";
            }
        }
    }

    fn kill(&mut self) {
        // A paused (SIGSTOP) process ignores SIGTERM until continued: continue it first
        self.signal("-CONT");
        for mut c in [self.decoder.take(), self.output.take()].into_iter().flatten() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    fn signal(&self, sig: &str) {
        for c in [&self.decoder, &self.output].into_iter().flatten() {
            let _ = Command::new("kill").arg(sig).arg(c.id().to_string()).status();
        }
    }

    pub fn toggle_pause(&mut self) {
        match self.state {
            "playing" => {
                self.signal("-STOP");
                self.state = "paused";
            }
            "paused" => {
                self.signal("-CONT");
                self.state = "playing";
                self.started = Some(Instant::now());
            }
            _ => {}
        }
    }

    pub fn pause(&mut self) {
        if self.state == "playing" {
            self.toggle_pause();
        }
    }

    /// Next (+1) or previous (-1) track. After the last one: end of the album.
    pub fn skip(&mut self, dir: i32) {
        if self.album.is_none() || self.tracks.is_empty() {
            return;
        }
        let i = self.index as i32 + dir;
        if i >= self.tracks.len() as i32 {
            self.stop();
            return;
        }
        self.kill();
        self.index = i.max(0) as usize;
        self.start_track();
    }

    pub fn set_volume(&mut self, v: f64) {
        self.volume = v;
        self.write_gain();
    }

    /// Call often: moves to the next track when the current one ends. True if something changed.
    pub fn poll(&mut self) -> bool {
        if self.state != "playing" {
            return false;
        }
        let ended = self.output.as_mut().map(|o| matches!(o.try_wait(), Ok(Some(_)))).unwrap_or(false);
        if ended {
            self.skip(1);
        }
        ended
    }

    /// End of offline playback: the Kindle becomes a Music Assistant player again.
    pub fn stop(&mut self) {
        self.kill();
        self.state = "";
        self.album = None;
        self.tracks.clear();
        if std::mem::take(&mut self.squeezelite_stopped) {
            // The script starts squeezelite in the background and exits: no zombie
            match Command::new("sh").arg(RESTART_SCRIPT).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status() {
                Ok(_) => eprintln!(
                    "music: offline: squeezelite restarted ({})",
                    std::fs::read_to_string(SQUEEZELITE_PID).unwrap_or_default().trim()
                ),
                Err(e) => eprintln!("music: offline: cannot restart squeezelite ({})", e),
            }
        }
    }
}

impl Drop for Offline {
    /// Leaving the app: cut the sound (after.sh stops squeezelite).
    fn drop(&mut self) {
        self.kill();
    }
}
