//! Minimal Home Assistant WebSocket client (no TLS, local network): authentication, entity subscription
//! (`subscribe_entities`), weather forecasts (`weather/subscribe_forecast`), service calls. Reconnects by itself.

use serde_json::{json, Value};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// App folder on the device (where `ha_host` lives), set by `connect`.
static APP_DIR: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Home Assistant address: `HA_HOST` env var (`host` or `host:port`), else the `ha_host` file in the app folder.
/// Default port 8123 (standard HA install).
pub fn address() -> (String, u16) {
    let raw = std::env::var("HA_HOST")
        .ok()
        .or_else(|| APP_DIR.get().and_then(|d| std::fs::read_to_string(format!("{}/ha_host", d)).ok()))
        .unwrap_or_else(|| "homeassistant.local".into());
    let raw = raw.trim();
    match raw.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse().unwrap_or(8123)),
        None => (raw.to_string(), 8123),
    }
}

pub enum Message {
    Connected(bool),
    /// Entity, state (empty if only attributes changed), attributes (Null if unchanged),
    /// last state change (seconds since the epoch).
    State(String, String, Value, Option<f64>),
    /// Weather entity, forecast type ("daily", "hourly"), forecast list (Null if the entity has none).
    Forecast(String, String, Value),
}

/// Shared sender: the reader thread only reads, every write goes through here.
#[derive(Clone)]
pub struct Ha {
    stream: Arc<Mutex<Option<TcpStream>>>,
    id: Arc<AtomicU64>,
}

impl Ha {
    /// Sends a command; returns its id.
    fn send(&self, mut msg: Value) -> io::Result<u64> {
        let id = self.id.fetch_add(1, Ordering::SeqCst);
        msg["id"] = json!(id);
        let mut guard = self.stream.lock().unwrap();
        match guard.as_mut() {
            Some(f) => write_frame(f, msg.to_string().as_bytes()).map(|_| id),
            None => Err(io::Error::new(io::ErrorKind::NotConnected, "HA disconnected")),
        }
    }

    pub fn service(&self, domain: &str, service: &str, entity: &str) {
        self.service_data(domain, service, entity, json!({}));
    }

    pub fn service_data(&self, domain: &str, service: &str, entity: &str, data: Value) {
        let m =
            json!({"type": "call_service", "domain": domain, "service": service, "target": {"entity_id": entity}, "service_data": data});
        if let Err(e) = self.send(m) {
            eprintln!("ui: service {}.{}: {}", domain, service, e);
        }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn write_frame(f: &mut TcpStream, payload: &[u8]) -> io::Result<()> {
    let mut t = vec![0x81u8];
    let n = payload.len();
    if n < 126 {
        t.push(0x80 | n as u8);
    } else if n < 65536 {
        t.push(0x80 | 126);
        t.extend_from_slice(&(n as u16).to_be_bytes());
    } else {
        t.push(0x80 | 127);
        t.extend_from_slice(&(n as u64).to_be_bytes());
    }
    let mask = [0x4b, 0x69, 0x6e, 0x64];
    t.extend_from_slice(&mask);
    t.extend(payload.iter().enumerate().map(|(i, o)| o ^ mask[i % 4]));
    f.write_all(&t)
}

/// Reads one complete text message (handles fragmentation, answers server pings).
fn read_message(r: &mut impl Read, f: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut message = Vec::new();
    loop {
        let mut head = [0u8; 2];
        r.read_exact(&mut head)?;
        let (fin, op) = (head[0] & 0x80 != 0, head[0] & 0x0f);
        let mut n = (head[1] & 0x7f) as u64;
        if n == 126 {
            let mut b = [0u8; 2];
            r.read_exact(&mut b)?;
            n = u16::from_be_bytes(b) as u64;
        } else if n == 127 {
            let mut b = [0u8; 8];
            r.read_exact(&mut b)?;
            n = u64::from_be_bytes(b);
        }
        let mut payload = vec![0u8; n as usize];
        r.read_exact(&mut payload)?;
        match op {
            0x8 => return Err(io::Error::new(io::ErrorKind::ConnectionAborted, "closed by HA")),
            0x9 => {
                // ping -> pong (masked)
                let mut t = vec![0x8A, 0x80 | payload.len() as u8, 0, 0, 0, 0];
                t.extend_from_slice(&payload);
                f.write_all(&t)?;
            }
            0x0 | 0x1 => {
                message.extend_from_slice(&payload);
                if fin {
                    return Ok(message);
                }
            }
            _ => {}
        }
    }
}

fn session(
    token: &str,
    entities: &[&str],
    forecasts: &[(String, String)],
    tx: &Sender<Message>,
    ha: &Ha,
    last: &Arc<AtomicU64>,
) -> io::Result<()> {
    let (host, port) = address();
    let mut f = TcpStream::connect((host.as_str(), port))?;
    f.set_nodelay(true)?;
    write!(
        f,
        "GET /api/websocket HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: S2luZGxlRWNyYW5IQV9fXw==\r\nSec-WebSocket-Version: 13\r\n\r\n",
        host
    )?;
    let mut r = BufReader::new(f.try_clone()?);
    let mut line = String::new();
    r.read_line(&mut line)?;
    if !line.contains(" 101 ") {
        return Err(io::Error::other(format!("handshake refused: {}", line.trim())));
    }
    loop {
        line.clear();
        r.read_line(&mut line)?;
        if line == "\r\n" || line.is_empty() {
            break;
        }
    }

    let mut w = f.try_clone()?;
    read_message(&mut r, &mut w)?; // auth_required
    write_frame(&mut w, json!({"type": "auth", "access_token": token}).to_string().as_bytes())?;
    let reply: Value = serde_json::from_slice(&read_message(&mut r, &mut w)?).unwrap_or(Value::Null);
    if reply["type"] != "auth_ok" {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "HA authentication refused"));
    }
    *ha.stream.lock().unwrap() = Some(f.try_clone()?);
    ha.send(json!({"type": "subscribe_entities", "entity_ids": entities}))?;
    // Subscription id -> (entity, forecast type)
    let mut subscriptions = std::collections::HashMap::new();
    for (entity, kind) in forecasts {
        let id = ha.send(json!({"type": "weather/subscribe_forecast", "entity_id": entity, "forecast_type": kind}))?;
        subscriptions.insert(id, (entity.clone(), kind.clone()));
    }
    let _ = tx.send(Message::Connected(true));
    last.store(now(), Ordering::SeqCst);

    loop {
        let raw = read_message(&mut r, &mut w)?;
        last.store(now(), Ordering::SeqCst);
        let m: Value = match serde_json::from_slice(&raw) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if m["type"] == "result" && m["success"] == false {
            eprintln!("ui: HA command {} failed: {}", m["id"], m["error"]["message"]);
        }
        if m["type"] != "event" {
            continue;
        }
        let ev = &m["event"];
        if let Some(forecast) = ev.get("forecast") {
            if let Some((entity, kind)) = m["id"].as_u64().and_then(|id| subscriptions.get(&id)) {
                let _ = tx.send(Message::Forecast(entity.clone(), kind.clone(), forecast.clone()));
            }
            continue;
        }
        // "a" = full state added, "c" = changes ("+" = new values)
        if let Some(a) = ev["a"].as_object() {
            for (id, e) in a {
                let _ = tx.send(Message::State(id.clone(), e["s"].as_str().unwrap_or("").to_string(), e["a"].clone(), e["lc"].as_f64()));
            }
        }
        if let Some(c) = ev["c"].as_object() {
            for (id, e) in c {
                let plus = &e["+"];
                if let Some(s) = plus["s"].as_str() {
                    let _ = tx.send(Message::State(id.clone(), s.to_string(), plus["a"].clone(), plus["lc"].as_f64()));
                } else if !plus["a"].is_null() {
                    let _ = tx.send(Message::State(id.clone(), String::new(), plus["a"].clone(), None));
                }
            }
        }
    }
}

/// Connects to HA in a background thread, with automatic reconnection and a ping every 30 s.
/// `app_dir` is where `ha_host` is read from.
pub fn connect(app_dir: &str, token: String, entities: Vec<String>, tx: Sender<Message>) -> Ha {
    connect_with_forecasts(app_dir, token, entities, vec![], tx)
}

/// `connect`, plus weather forecasts: (weather entity, "daily" | "hourly" | "twice_daily"), delivered as
/// `Message::Forecast` at once and whenever HA updates them.
pub fn connect_with_forecasts(
    app_dir: &str,
    token: String,
    entities: Vec<String>,
    forecasts: Vec<(String, String)>,
    tx: Sender<Message>,
) -> Ha {
    let _ = APP_DIR.set(app_dir.to_string());
    let ha = Ha { stream: Arc::new(Mutex::new(None)), id: Arc::new(AtomicU64::new(1)) };
    let last = Arc::new(AtomicU64::new(now()));

    let (h, l) = (ha.clone(), last.clone());
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(30));
        let silent = now().saturating_sub(l.load(Ordering::SeqCst)) > 90;
        if silent {
            // Nothing received (not even pongs): close to force a reconnection
            if let Some(f) = h.stream.lock().unwrap().take() {
                let _ = f.shutdown(Shutdown::Both);
            }
        } else {
            let _ = h.send(json!({"type": "ping"}));
        }
    });

    let h = ha.clone();
    std::thread::spawn(move || {
        let ids: Vec<&str> = entities.iter().map(String::as_str).collect();
        loop {
            if let Err(e) = session(&token, &ids, &forecasts, &tx, &h, &last) {
                eprintln!("ui: HA: {}", e);
            }
            *h.stream.lock().unwrap() = None;
            let _ = tx.send(Message::Connected(false));
            std::thread::sleep(Duration::from_secs(5));
        }
    });
    ha
}
