//! Recording on the Kindle Touch microphone, and turning the raw capture into a WAV the speaker can play.

use std::process::{Child, Command, Stdio};

/// Framework folder holding the static `arecord` and `amixer` builds.
const TOOLS: &str = kindle_ui::i18n::FRAMEWORK_DIR;
pub const RAW_FILE: &str = "/tmp/intercom.raw";
/// 48 kHz: squeezelite (the music app) already holds the codec at this rate, and 16 kHz was silently ignored.
pub const RATE: usize = 48000;

/// Microphone gains: maximum while recording, stock values afterwards (measured on the device).
fn mic_gains(loud: bool) {
    let amixer = format!("{}/amixer", TOOLS);
    let values: [(&str, &str); 3] = if loud {
        [("Capture", "63"), ("MIXINR PGA", "7"), ("Digital", "127")]
    } else {
        [("Capture", "47"), ("MIXINR PGA", "0"), ("Digital", "96")]
    };
    for (name, v) in values {
        let _ = Command::new(&amixer).args(["-q", "-D", "hw:0", "sset", name, v]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

/// Starts recording raw stereo 16-bit PCM to RAW_FILE.
pub fn start() -> Option<Child> {
    mic_gains(true);
    let r = Command::new(format!("{}/arecord", TOOLS))
        .args(["-q", "-D", "hw:0,0", "-f", "S16_LE", "-r", "48000", "-c", "2", "-t", "raw", RAW_FILE])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match r {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("intercom: arecord: {}", e);
            mic_gains(false);
            None
        }
    }
}

pub fn stop(c: &mut Child) {
    let _ = c.kill();
    let _ = c.wait();
    mic_gains(false);
}

/// Raw stereo capture -> mono WAV ready to play: the louder channel (the voice is on one channel only, left or
/// right depending on the run), without the click of the first 0.3 s, without DC offset, level raised (peak at
/// 90 %, gain 40 at most), 20 ms fades. Returns None when nothing audible was recorded. Returns (wav, seconds).
pub fn prepare(raw: &[u8]) -> Option<(Vec<u8>, u32)> {
    let n = raw.len() / 4;
    let skip = RATE * 3 / 10;
    if n < skip + RATE * 6 / 10 {
        return None;
    }
    let sample = |i: usize, ch: usize| i16::from_le_bytes([raw[i * 4 + ch * 2], raw[i * 4 + ch * 2 + 1]]) as f32;
    let energy = |ch: usize| (skip..n).map(|i| sample(i, ch).powi(2)).sum::<f32>() / (n - skip) as f32;
    let ch = if energy(0) >= energy(1) { 0 } else { 1 };
    // One-pole high-pass (~100 Hz): removes the DC offset and rumble
    let a = 1.0 - 2.0 * std::f32::consts::PI * 100.0 / RATE as f32;
    let (mut px, mut py) = (0f32, 0f32);
    let mut v: Vec<f32> = (skip..n)
        .map(|i| {
            let x = sample(i, ch);
            let y = a * (py + x - px);
            px = x;
            py = y;
            y
        })
        .collect();
    let peak = v.iter().fold(0f32, |m, x| m.max(x.abs()));
    eprintln!("intercom: channel {}, peak {:.0}, {:.1} s", ch, peak, v.len() as f32 / RATE as f32);
    if peak < 300.0 {
        return None;
    }
    let gain = (0.9 * 32767.0 / peak).min(40.0);
    let fade = RATE / 50;
    let l = v.len();
    for i in 0..fade.min(l / 2) {
        let k = i as f32 / fade as f32;
        v[i] *= k;
        v[l - 1 - i] *= k;
    }
    Some((wav_mono(&v, gain), ((l + RATE / 2) / RATE).max(1) as u32))
}

/// 16-bit mono WAV at RATE.
fn wav_mono(v: &[f32], gain: f32) -> Vec<u8> {
    let data = (v.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + v.len() * 2);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&1u16.to_le_bytes()); // mono
    w.extend_from_slice(&(RATE as u32).to_le_bytes());
    w.extend_from_slice(&(RATE as u32 * 2).to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data.to_le_bytes());
    for x in v {
        w.extend_from_slice(&((x * gain).clamp(-32767.0, 32767.0) as i16).to_le_bytes());
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stereo capture: a 440 Hz tone on one channel, silence on the other.
    fn capture(seconds: f32, voice_on_right: bool, amplitude: f32) -> Vec<u8> {
        let n = (RATE as f32 * seconds) as usize;
        let mut raw = Vec::with_capacity(n * 4);
        for i in 0..n {
            let s = ((i as f32 * 440.0 * 2.0 * std::f32::consts::PI / RATE as f32).sin() * amplitude) as i16;
            let (l, r) = if voice_on_right { (0, s) } else { (s, 0) };
            raw.extend_from_slice(&l.to_le_bytes());
            raw.extend_from_slice(&r.to_le_bytes());
        }
        raw
    }

    #[test]
    fn keeps_the_voice_whichever_channel_it_is_on() {
        for right in [false, true] {
            let (wav, secs) = prepare(&capture(2.0, right, 2000.0)).expect("audible");
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(secs, 2);
            let peak = wav[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs()).max().unwrap();
            assert!(peak > 25000, "level raised, got {}", peak);
        }
    }

    #[test]
    fn silence_or_too_short_gives_nothing() {
        assert!(prepare(&capture(2.0, true, 50.0)).is_none());
        assert!(prepare(&capture(0.5, true, 2000.0)).is_none());
    }
}
