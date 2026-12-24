//! Minimal MQTT 3.1.1 publisher (no TLS, local network, QoS 0): retained messages, a last will, keep-alive pings,
//! reconnection. Enough for a Kindle to appear in Home Assistant through MQTT discovery.

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Fixed when connecting, so it has to cover the slowest pings (`PING_RARELY`). The broker reports a device that
/// vanished without closing its connection after 1.5 times this delay.
const KEEP_ALIVE: u16 = 300;
const PING_EVERY: u64 = 30;
const PING_RARELY: u64 = 240;
const RETRY: Duration = Duration::from_secs(30);
const TIMEOUT: Duration = Duration::from_secs(10);

/// Broker and device settings.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Settings {
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub password: Option<String>,
    /// Free keys for the app (`id`, `name`…).
    pub extra: BTreeMap<String, String>,
}

/// The `mqtt` file of the app folder (or the `MQTT` env var), `key=value` lines: `host` (`host` or `host:port`,
/// default: Home Assistant's host, port 1883), `user`, `password`, and keys for the app. None without the file.
pub fn settings(dir: &str) -> Option<Settings> {
    let text = std::env::var("MQTT").ok().or_else(|| std::fs::read_to_string(format!("{}/mqtt", dir)).ok())?;
    Some(parse_settings(&text, &crate::ha::address().0))
}

pub fn parse_settings(text: &str, default_host: &str) -> Settings {
    let mut s = Settings { host: default_host.to_string(), port: 1883, ..Default::default() };
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let Some((k, v)) = line.split_once('=') else { continue };
        let v = v.trim().to_string();
        match k.trim() {
            "host" => match v.rsplit_once(':') {
                Some((h, p)) => {
                    s.host = h.to_string();
                    s.port = p.parse().unwrap_or(1883);
                }
                None => s.host = v,
            },
            "user" => s.user = Some(v),
            "password" => s.password = Some(v),
            k => {
                s.extra.insert(k.to_string(), v);
            }
        }
    }
    s
}

/// Publishes through the connection thread. Retained messages are kept and sent again after a reconnection.
#[derive(Clone)]
pub struct Mqtt {
    tx: Sender<(String, String)>,
    /// Seconds between pings.
    ping: Arc<AtomicU64>,
}

impl Mqtt {
    pub fn publish_retained(&self, topic: &str, payload: &str) {
        let _ = self.tx.send((topic.to_string(), payload.to_string()));
    }

    /// Rare pings (every 4 min instead of 30 s), to let the Wi-Fi rest.
    pub fn rest(&self, on: bool) {
        self.ping.store(if on { PING_RARELY } else { PING_EVERY }, Ordering::SeqCst);
    }
}

/// Connects in the background; `will` (topic, payload) is published by the broker if the connection drops.
pub fn connect(s: Settings, client_id: String, will: (String, String)) -> Mqtt {
    let (tx, rx) = channel();
    let ping = Arc::new(AtomicU64::new(PING_EVERY));
    let every = ping.clone();
    std::thread::spawn(move || {
        let mut retained = BTreeMap::new();
        loop {
            match session(&s, &client_id, &will, &rx, &mut retained, &every) {
                Ok(()) => return, // the app dropped every Mqtt handle
                Err(e) => eprintln!("mqtt: {}:{}: {}", s.host, s.port, e),
            }
            // Keep what the app publishes meanwhile, for the next connection
            let until = Instant::now() + RETRY;
            loop {
                match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok((t, p)) => drop(retained.insert(t, p)),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    });
    Mqtt { tx, ping }
}

fn session(
    s: &Settings,
    client_id: &str,
    will: &(String, String),
    rx: &Receiver<(String, String)>,
    retained: &mut BTreeMap<String, String>,
    ping: &AtomicU64,
) -> io::Result<()> {
    let addr = (s.host.as_str(), s.port).to_socket_addrs()?.next().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no address"))?;
    let mut stream = TcpStream::connect_timeout(&addr, TIMEOUT)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    stream.write_all(&connect_packet(client_id, will, s.user.as_deref(), s.password.as_deref()))?;
    let mut ack = [0u8; 4];
    stream.read_exact(&mut ack)?;
    if ack[0] != 0x20 || ack[3] != 0 {
        let why = match ack[3] {
            4 => "bad user name or password",
            5 => "not authorized",
            _ => "connection refused",
        };
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, why));
    }
    eprintln!("mqtt: connected to {}:{}", s.host, s.port);
    for (t, p) in retained.iter() {
        stream.write_all(&publish_packet(t, p, true))?;
    }
    loop {
        match rx.recv_timeout(Duration::from_secs(ping.load(Ordering::SeqCst))) {
            Ok((t, p)) => {
                stream.write_all(&publish_packet(&t, &p, true))?;
                retained.insert(t, p);
            }
            Err(RecvTimeoutError::Timeout) => {
                // QoS 0 publishing only: the broker sends nothing but this answer
                stream.write_all(&[0xC0, 0])?;
                let mut resp = [0u8; 2];
                stream.read_exact(&mut resp)?;
                if resp != [0xD0, 0] {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected packet"));
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

fn put_str(b: &mut Vec<u8>, s: &str) {
    b.extend_from_slice(&(s.len() as u16).to_be_bytes());
    b.extend_from_slice(s.as_bytes());
}

/// Fixed header: packet type and flags, then the remaining length (7 bits per byte, high bit = more).
fn packet(first: u8, body: Vec<u8>) -> Vec<u8> {
    let mut out = vec![first];
    let mut n = body.len();
    loop {
        let mut byte = (n % 128) as u8;
        n /= 128;
        if n > 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if n == 0 {
            break;
        }
    }
    out.extend(body);
    out
}

fn connect_packet(client_id: &str, will: &(String, String), user: Option<&str>, password: Option<&str>) -> Vec<u8> {
    let mut b = vec![];
    put_str(&mut b, "MQTT");
    b.push(4); // protocol level 3.1.1
               // clean session, will (QoS 0, retained), user name, password
    let mut flags = 0x02 | 0x04 | 0x20;
    if user.is_some() {
        flags |= 0x80;
    }
    if password.is_some() {
        flags |= 0x40;
    }
    b.push(flags);
    b.extend_from_slice(&KEEP_ALIVE.to_be_bytes());
    put_str(&mut b, client_id);
    put_str(&mut b, &will.0);
    put_str(&mut b, &will.1);
    if let Some(u) = user {
        put_str(&mut b, u);
    }
    if let Some(p) = password {
        put_str(&mut b, p);
    }
    packet(0x10, b)
}

fn publish_packet(topic: &str, payload: &str, retain: bool) -> Vec<u8> {
    let mut b = vec![];
    put_str(&mut b, topic);
    b.extend_from_slice(payload.as_bytes());
    packet(0x30 | retain as u8, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaining_length_uses_seven_bits_per_byte() {
        assert_eq!(packet(0x30, vec![0; 127])[..2], [0x30, 127]);
        assert_eq!(packet(0x30, vec![0; 128])[..3], [0x30, 0x80, 0x01]);
        assert_eq!(packet(0x30, vec![0; 16_384])[..4], [0x30, 0x80, 0x80, 0x01]);
    }

    #[test]
    fn packets() {
        assert_eq!(publish_packet("a/b", "on", true), [0x31, 7, 0, 3, b'a', b'/', b'b', b'o', b'n']);
        let c = connect_packet("k", &("s".into(), "x".into()), Some("u"), Some("p"));
        assert_eq!(c, [0x10, 25, 0, 4, b'M', b'Q', b'T', b'T', 4, 0xE6, 1, 44, 0, 1, b'k', 0, 1, b's', 0, 1, b'x', 0, 1, b'u', 0, 1, b'p']);
    }

    #[test]
    fn rare_pings_stay_within_the_keep_alive() {
        assert!(PING_RARELY + TIMEOUT.as_secs() < KEEP_ALIVE as u64);
    }

    #[test]
    fn settings_file() {
        let s = parse_settings("# broker\nhost=10.0.0.2:1884\nuser=kindle\npassword=a=b\nid=hall\n", "ha.lan");
        assert_eq!((s.host.as_str(), s.port, s.user.as_deref(), s.password.as_deref()), ("10.0.0.2", 1884, Some("kindle"), Some("a=b")));
        assert_eq!(s.extra.get("id").map(String::as_str), Some("hall"));
        let d = parse_settings("user=x", "192.168.1.5");
        assert_eq!((d.host.as_str(), d.port, d.password), ("192.168.1.5", 1883, None));
    }
}
