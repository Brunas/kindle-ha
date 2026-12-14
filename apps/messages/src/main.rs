//! messages — audio messages between two Kindles (prototype: mockup only). Hold to talk, tap to listen.
//!
//! `MOCKUP=/path.png messages` draws four states side by side (idle, new message, talking, sent). The recording
//! and playback parts exist in `apps/intercom`; what is missing is the transport between two devices.

use kindle_ui::canvas::{Canvas, Fonts, Weight, BLACK, GRAY, GRAY_LIGHT, GRAY_TEXT, WHITE};
use kindle_ui::display;
use kindle_ui::screen::{Model, Screen};
use kindle_ui::widgets::{self as w, icons};

const BUILD: u32 = 1;
const FRIEND: &str = "Sam";

struct Message {
    mine: bool,
    time: &'static str,
    seconds: u32,
    heard: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle,
    New,
    Talking(u32),
    Sent,
}

fn draw(c: &mut Canvas, f: &mut Fonts, s: &Screen, msgs: &[Message], state: State) {
    c.clear(WHITE);
    let (margin, width) = (w::margin(s), c.w as i32 - 2 * w::margin(s));
    w::header(c, f, s, FRIEND, "Messages");
    // State band: one at a time
    let yb = s.u(110);
    match state {
        State::New => {
            let (cx, cy) = w::band(c, f, s, yb, &format!("New message from {}", FRIEND), "Tap here to listen");
            icons::play(c, cx, cy, s.uf(16.0), WHITE);
        }
        State::Talking(sec) => {
            let (cx, cy) = w::band(c, f, s, yb, "Listening…", &format!("0:{:02} of 0:30 · release to send", sec));
            icons::mic(c, cx, cy, s.uf(18.0), WHITE);
            c.rect(margin, yb + s.u(80), width, s.u(8), GRAY);
            c.rect(margin, yb + s.u(80), width * sec as i32 / 30, s.u(8), BLACK);
        }
        State::Sent => w::band_quiet(c, f, s, yb, &format!("Message sent to {}", FRIEND)),
        State::Idle => w::band_quiet(c, f, s, yb, "No new message"),
    }
    // Last messages, newest first
    let mut y = s.u(222);
    c.text(f, Weight::Regular, s.uf(16.0), margin, y, "Last messages", GRAY_TEXT);
    y += s.u(16);
    let bh = w::button_height(s);
    for m in msgs.iter().take(5) {
        let unheard = !m.mine && !m.heard;
        c.rect(margin, y, width, bh, if m.mine { GRAY } else { WHITE });
        if !m.mine {
            c.frame(margin, y, width, bh, 2, BLACK);
        }
        icons::play(c, (margin + s.u(36)) as f32, (y + bh / 2) as f32, s.uf(14.0), BLACK);
        c.text(f, Weight::SemiBold, s.uf(20.0), margin + s.u(72), y + s.u(36), if m.mine { "You" } else { FRIEND }, BLACK);
        c.text(f, Weight::Regular, s.uf(15.0), margin + s.u(72), y + s.u(60), &format!("{} · {} s", m.time, m.seconds), GRAY_TEXT);
        if unheard {
            c.disc((margin + width - s.u(30)) as f32, (y + bh / 2) as f32, s.uf(9.0), BLACK);
        } else if !m.mine {
            c.text_right(f, Weight::Regular, s.uf(14.0), margin + width - s.u(18), y + bh / 2 + s.u(6), "heard", GRAY_TEXT);
        }
        y += bh + s.u(10);
    }
    // The big button
    let hp = s.u(170);
    let yp = c.h as i32 - s.u(46) - hp;
    let talking = matches!(state, State::Talking(_));
    c.rect(margin, yp, width, hp, if talking { WHITE } else { BLACK });
    c.frame(margin, yp, width, hp, if talking { 6 } else { 2 }, BLACK);
    let ink = if talking { BLACK } else { WHITE };
    icons::mic(c, (c.w / 2) as f32, (yp + s.u(58)) as f32, s.uf(30.0), ink);
    let (title, sub) = if talking {
        ("Release to send", "slide off the button to cancel".to_string())
    } else {
        ("Hold to talk", format!("to {}, 30 seconds max", FRIEND))
    };
    c.text_center(f, Weight::SemiBold, s.uf(26.0), c.w as i32 / 2, yp + s.u(124), title, ink);
    c.text_center(f, Weight::Regular, s.uf(15.0), c.w as i32 / 2, yp + s.u(152), &sub, if talking { GRAY_TEXT } else { GRAY_LIGHT });
    w::footer(c, f, s, &format!("build {} · Home button to quit", BUILD));
}

fn main() {
    let s = Screen::new(Model::Touch, false);
    let mut f = Fonts::load();
    let base = |new: bool| -> Vec<Message> {
        let mut v = vec![
            Message { mine: true, time: "4:42 pm", seconds: 8, heard: true },
            Message { mine: false, time: "4:40 pm", seconds: 12, heard: true },
            Message { mine: true, time: "8:05 am", seconds: 21, heard: true },
            Message { mine: false, time: "yesterday", seconds: 5, heard: true },
        ];
        if new {
            v.insert(0, Message { mine: false, time: "5:03 pm", seconds: 15, heard: false });
        }
        v
    };
    let states = [(State::Idle, false), (State::New, true), (State::Talking(9), false), (State::Sent, false)];
    let path = std::env::var("MOCKUP").unwrap_or_else(|_| "/tmp/mockup-messages.png".into());
    let gap = 40;
    let (bw, bh) = (s.w * states.len() + gap * (states.len() + 1), s.h + 2 * gap);
    let mut board = vec![0x99u8; bw * bh];
    for (i, (state, new)) in states.iter().enumerate() {
        let mut c = Canvas::new(&s);
        let mut msgs = base(*new);
        if *state == State::Sent {
            msgs.insert(0, Message { mine: true, time: "5:05 pm", seconds: 9, heard: true });
        }
        draw(&mut c, &mut f, &s, &msgs, *state);
        let x0 = gap + i * (s.w + gap);
        for y in 0..s.h {
            board[(gap + y) * bw + x0..(gap + y) * bw + x0 + s.w].copy_from_slice(&c.px[y * s.w..(y + 1) * s.w]);
        }
    }
    std::fs::write(&path, display::png_gray(bw, bh, &board)).expect("cannot write the mockup");
    eprintln!("mockup -> {}", path);
}
