//! Sends the canvas to the e-ink panel: rotated if landscape, downscaled if drawn for a bigger screen, written as
//! an uncompressed PNG in /tmp, then shown by FBInk.
//!
//! Only the rectangle that changed since the previous frame is sent, with a waveform picked from its content: on
//! the Kindle Touch, the time depends on the waveform, not on the area (A2 ~180 ms, DU ~330 ms, GL16 ~700 ms).
//!
//! Rules learned on the Kindle Touch, from photos of the panel (full story: `docs/eink-display.md`):
//! - wait for each update to finish (`-w`): two overlapping updates blend;
//! - A2 posterizes its whole rectangle: only on areas without gray (otherwise DU);
//! - DU does not clear gray: a page change in DU leaves ghosts of the previous images, and so does a single
//!   partial GL16. A page change needs a full flash, like the stock reader;
//! - A2 and DU have two levels: anti-aliased text comes out jagged and a transition can stop halfway. Every fast
//!   area is remembered and redone once in GL16 when the screen is idle: `idle()`, to be called by the app when
//!   nothing happens (every ~200 ms), as KOReader does;
//! - a flash must force GC16 (`-f -W GC16`): `-f` alone let the driver choose, and ghosts stayed. On a page
//!   change one flash is not enough: `show_page` flashes twice, and `show_page_clean` (the biggest changes) clears
//!   with INIT, the boot waveform, first.

use crate::canvas::Canvas;
use std::fs;
use std::io;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Waveform choice. `Auto`: gray (GL16) if what changed is mostly halftones (album art), otherwise fast black and
/// white (DU). `Fast`: A2 (DU if the area has gray), for immediate touch feedback. `Gray`: force GL16.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Waveform {
    Auto,
    Fast,
    Gray,
}

type Area = (usize, usize, usize, usize);

/// Last frame sent (portrait, panel size), so that only what changed is sent.
static PREVIOUS: Mutex<Option<Vec<u8>>> = Mutex::new(None);
/// Area sent in a fast waveform (A2/DU) and not yet redone in gray, with the time of the last update.
static DIRTY: Mutex<Option<(Area, Instant)>> = Mutex::new(None);
/// Width (portrait) of the last frame sent.
static WIDTH: Mutex<usize> = Mutex::new(0);
/// How long the screen must be idle before the dirty area is redone in gray.
const IDLE: Duration = Duration::from_millis(500);
/// Area handed to FBInk.
const AREA_FILE: &str = "/tmp/kindle-ui-area.png";
/// Full frame, written on flashes and in preview mode (a computer preview reads it).
pub const FRAME_FILE: &str = "/tmp/kindle-ui.png";

/// Known FBInk locations, depending on what the jailbreak installed; the `FBINK` env var overrides them.
const FBINKS: [&str; 4] = ["/var/local/kmc/bin/fbink", "/mnt/us/libkh/bin/fbink", "/mnt/us/koreader/fbink", "/usr/bin/fbink"];

fn fbink() -> String {
    std::env::var("FBINK")
        .ok()
        .or_else(|| FBINKS.iter().find(|c| std::path::Path::new(c).exists()).map(|c| c.to_string()))
        .unwrap_or_else(|| FBINKS[0].to_string())
}

/// Preview mode: `PREVIEW` is set, or there is no FBInk (running on a computer).
fn preview() -> bool {
    std::env::var("PREVIEW").is_ok() || !std::path::Path::new(&fbink()).exists()
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &o in bytes {
        c ^= o as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    png.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = png.len();
    png.extend_from_slice(kind);
    png.extend_from_slice(data);
    let crc = crc32(&png[start..]);
    png.extend_from_slice(&crc.to_be_bytes());
}

/// 8-bit gray PNG, zlib stream in "stored" blocks (no compression): simple and dependency-free.
pub fn png_gray(w: usize, h: usize, px: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(h * (w + 1));
    for y in 0..h {
        raw.push(0); // filter "none"
        raw.extend_from_slice(&px[y * w..(y + 1) * w]);
    }
    let mut z = vec![0x78, 0x01];
    for (i, block) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(last as u8);
        z.extend_from_slice(&(block.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &o in &raw {
        a = (a + o as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());

    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]); // 8 bits, gray, no interlace
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &z);
    chunk(&mut png, b"IEND", &[]);
    png
}

/// Portrait size (width, height) of the physical panel: the detected profile (`KINDLE_SCREEN` or framebuffer).
fn panel_size() -> (usize, usize) {
    static SIZE: std::sync::OnceLock<(usize, usize)> = std::sync::OnceLock::new();
    *SIZE.get_or_init(|| {
        let s = crate::screen::Screen::detect(false);
        (s.w, s.h)
    })
}

/// Area-average downscale of a gray image (fractional pixel weights, one pass per axis).
pub fn downscale(w: usize, h: usize, px: &[u8], nw: usize, nh: usize) -> Vec<u8> {
    // Weight of each source pixel for each target pixel
    let weights = |n: usize, nn: usize| -> Vec<Vec<(usize, f32)>> {
        let s = n as f32 / nn as f32;
        (0..nn)
            .map(|i| {
                let (a, b) = (i as f32 * s, (i + 1) as f32 * s);
                let mut v = vec![];
                let mut k = a.floor() as usize;
                while (k as f32) < b && k < n {
                    let wk = (b.min(k as f32 + 1.0) - a.max(k as f32)).max(0.0);
                    if wk > 0.0 {
                        v.push((k, wk / s));
                    }
                    k += 1;
                }
                v
            })
            .collect()
    };
    let (wx, wy) = (weights(w, nw), weights(h, nh));
    let mut rows = vec![0f32; nw * h];
    for y in 0..h {
        for (x, ws) in wx.iter().enumerate() {
            rows[y * nw + x] = ws.iter().map(|&(k, wk)| px[y * w + k] as f32 * wk).sum();
        }
    }
    let mut out = vec![0u8; nw * nh];
    for (y, ws) in wy.iter().enumerate() {
        for x in 0..nw {
            out[y * nw + x] = ws.iter().map(|&(k, wk)| rows[k * nw + x] * wk).sum::<f32>().round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// The frame as the panel receives it: rotated to portrait if needed, and downscaled if the app draws for a bigger
/// screen (the Paperwhite home panel on a Kindle Touch: 0.78, nearly the dpi ratio 167/212, so text keeps its
/// physical size).
fn portrait(c: &Canvas) -> (usize, usize, Vec<u8>) {
    let (w, h, px) = rotated(c);
    let (pw, ph) = panel_size();
    if w > pw || h > ph {
        (pw, ph, downscale(w, h, &px, pw, ph))
    } else {
        (w, h, px)
    }
}

fn rotated(c: &Canvas) -> (usize, usize, Vec<u8>) {
    if !c.rotate {
        return (c.w, c.h, c.px.clone());
    }
    // Portrait (px, py) <- landscape (lx = py, ly = h - 1 - px)
    let (pw, ph) = (c.h, c.w);
    let mut out = vec![0u8; pw * ph];
    for py in 0..ph {
        for px in 0..pw {
            out[py * pw + px] = c.px[(c.h - 1 - px) * c.w + py];
        }
    }
    (pw, ph, out)
}

/// Rectangle (x, y, w, h) holding every changed pixel, and the share of halftones among them.
fn difference(a: &[u8], b: &[u8], w: usize, h: usize) -> Option<(Area, f32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    let (mut n, mut gray) = (0usize, 0usize);
    for y in 0..h {
        let (ra, rb) = (&a[y * w..(y + 1) * w], &b[y * w..(y + 1) * w]);
        if ra == rb {
            continue;
        }
        for x in 0..w {
            if ra[x] != rb[x] {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
                n += 1;
                if (48..=208).contains(&rb[x]) {
                    gray += 1;
                }
            }
        }
    }
    if n == 0 {
        return None;
    }
    Some(((x0, y0, x1 - x0 + 1, y1 - y0 + 1), gray as f32 / n as f32))
}

/// Page change: two full flashes of the same frame. On the Kindle Touch, one flash from the album grid to another
/// page left a trace of the grid; the second one, from the page to itself, wears it off.
pub fn show_page(c: &Canvas) -> io::Result<()> {
    show(c, true)?;
    show(c, true)
}

/// Biggest changes (a grid of covers to one album): a full clear with the INIT waveform (the boot one, ~1.3 s),
/// then one GC16 flash of the page. As clean as three flashes on photos, in 2.1 s instead of 2.4 s.
pub fn show_page_clean(c: &Canvas) -> io::Result<()> {
    if !preview() {
        Command::new(fbink()).args(["-q", "-w", "-c", "-f", "-W", "INIT"]).status()?;
    }
    show(c, true)
}

/// Shows the canvas. `flash` = full refresh (clears ink ghosts).
pub fn show(c: &Canvas, flash: bool) -> io::Result<()> {
    show_with(c, flash, Waveform::Auto)
}

/// Shows the canvas, sending only what changed, with the requested waveform. Nothing changed and no flash: nothing
/// is sent.
pub fn show_with(c: &Canvas, flash: bool, wf: Waveform) -> io::Result<()> {
    let (w, h, px) = portrait(c);
    let mut prev = PREVIOUS.lock().unwrap_or_else(|e| e.into_inner());
    let (area, gray_share) = match prev.as_ref() {
        Some(p) if !flash && p.len() == px.len() => match difference(p, &px, w, h) {
            Some(d) => d,
            None => return Ok(()),
        },
        _ => ((0, 0, w, h), 1.0),
    };
    *prev = Some(px.clone());
    drop(prev);
    if let Ok(mut lw) = WIDTH.lock() {
        *lw = w;
    }
    if flash || preview() {
        fs::write(FRAME_FILE, png_gray(w, h, &px))?;
    }
    let (x0, y0, aw, ah) = area;
    let mut part = Vec::with_capacity(aw * ah);
    for y in y0..y0 + ah {
        part.extend_from_slice(&px[y * w + x0..y * w + x0 + aw]);
    }
    fs::write(AREA_FILE, png_gray(aw, ah, &part))?;
    // A2 turns its whole rectangle black and white (a cover inside would be posterized): only without gray
    let no_gray = || part.iter().filter(|&&v| (48..=208).contains(&v)).count() * 100 <= part.len();
    let mode = if flash {
        ""
    } else {
        match wf {
            Waveform::Fast => {
                if no_gray() {
                    "A2"
                } else {
                    "DU"
                }
            }
            Waveform::Gray => "GL16",
            Waveform::Auto => {
                if gray_share > 0.25 {
                    "GL16"
                } else {
                    "DU"
                }
            }
        }
    };
    // Area to redo in gray later (fast waveform), or already clean (flash, or GL16 covering it)
    {
        let mut dirty = DIRTY.lock().unwrap_or_else(|e| e.into_inner());
        let covers = |(sx, sy, sw, sh): Area| sx >= x0 && sy >= y0 && sx + sw <= x0 + aw && sy + sh <= y0 + ah;
        if flash || (mode == "GL16" && dirty.map(|(z, _)| covers(z)).unwrap_or(false)) {
            *dirty = None;
        } else if mode == "A2" || mode == "DU" {
            let z = match *dirty {
                Some(((sx, sy, sw, sh), _)) => {
                    let (ax, ay) = (sx.min(x0), sy.min(y0));
                    (ax, ay, (sx + sw).max(x0 + aw) - ax, (sy + sh).max(y0 + ah) - ay)
                }
                None => area,
            };
            *dirty = Some((z, Instant::now()));
        }
    }
    send(x0, y0, mode)
}

/// Hands AREA_FILE to FBInk at (x, y), with this waveform ("" = full flash).
fn send(x0: usize, y0: usize, mode: &str) -> io::Result<()> {
    if preview() {
        return Ok(());
    }
    let mut cmd = Command::new(fbink());
    // -w: wait for the end of the update; two overlapping updates blend on the Kindle Touch
    cmd.arg("-q").arg("-w");
    // Flash: GC16 forced. `-f` alone (driver's choice) left ghosts of the previous page on the Kindle Touch.
    if mode.is_empty() {
        cmd.arg("-f").arg("-W").arg("GC16");
    } else {
        cmd.arg("-W").arg(mode);
    }
    cmd.arg("-g").arg(format!("file={},x={},y={}", AREA_FILE, x0, y0));
    cmd.status()?;
    Ok(())
}

/// Call when the app has nothing to do (every ~200 ms): if an area was sent in a fast waveform and the screen has
/// been idle for IDLE, redo it once in gray (GL16, ~0.7 s) so text edges are smooth again and transitions finish.
/// Returns true if something was sent.
pub fn idle() -> io::Result<bool> {
    let area = {
        let mut dirty = DIRTY.lock().unwrap_or_else(|e| e.into_inner());
        match *dirty {
            Some((z, when)) if when.elapsed() >= IDLE => {
                *dirty = None;
                z
            }
            _ => return Ok(false),
        }
    };
    let prev = PREVIOUS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(px) = prev.as_ref() else { return Ok(false) };
    let (x0, y0, aw, ah) = area;
    let w = WIDTH.lock().map(|l| *l).unwrap_or(0);
    if w == 0 || (y0 + ah) * w > px.len() {
        return Ok(false);
    }
    let mut part = Vec::with_capacity(aw * ah);
    for y in y0..y0 + ah {
        part.extend_from_slice(&px[y * w + x0..y * w + x0 + aw]);
    }
    drop(prev);
    fs::write(AREA_FILE, png_gray(aw, ah, &part))?;
    send(x0, y0, "GL16")?;
    Ok(true)
}
