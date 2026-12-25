//! Minimal Home Assistant WebSocket client (no TLS, local network): authentication, entity subscription
//! (`subscribe_entities`), weather forecasts (`weather/subscribe_forecast`), service calls. Reconnects by itself.
//! `Ha::pause` replaces the live updates by one-off reads (`Ha::snapshot`), so the Wi-Fi can rest; `Ha::resume` ends it.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

/// Seconds between checks of the connection.
const CHECK: u64 = 30;

/// Longest wait between two requests of a refused forecast.
const RETRY_MAX: Duration = Duration::from_secs(600);

/// What the panel listens to, and the subscriptions open on the current connection.
struct Subscriptions {
    entities: Vec<String>,
    forecasts: Vec<(String, String)>,
    /// Paused: no live updates, `snapshot` reads these entities.
    paused: Option<Vec<String>>,
    open: Vec<u64>,
    /// Subscription id -> (entity, forecast type)
    forecast_ids: HashMap<u64, (String, String)>,
    refused: Refused,
}

/// Forecasts HA refused, to ask again: right after a restart, HA accepts connections before its weather entities exist.
#[derive(Default)]
struct Refused {
    forecasts: Vec<(String, String)>,
    /// Not before this instant (None = at the next check), then twice as long each time.
    after: Option<Instant>,
    wait: Duration,
}

/// Shared sender: the reader thread only reads, every write goes through here.
#[derive(Clone)]
pub struct Ha {
    stream: Arc<Mutex<Option<TcpStream>>>,
    id: Arc<AtomicU64>,
    subscriptions: Arc<Mutex<Subscriptions>>,
}

impl Ha {
    /// Sends a command; returns its id.
    fn send(&self, mut msg: Value) -> io::Result<u64> {
        let mut guard = self.stream.lock().unwrap();
        // Taken under the lock: HA refuses ids that do not increase
        let id = self.id.fetch_add(1, Ordering::SeqCst);
        msg["id"] = json!(id);
        match guard.as_mut() {
            Some(f) => write_frame(f, msg.to_string().as_bytes()).map(|_| id),
            None => Err(io::Error::new(io::ErrorKind::NotConnected, "HA disconnected")),
        }
    }

    /// Stops the live updates; from now on only `snapshot` brings states, those of `entities`.
    pub fn pause(&self, entities: Vec<String>) {
        let mut s = self.subscriptions.lock().unwrap();
        s.paused = Some(entities);
        s.forecast_ids.clear();
        s.refused = Refused::default();
        for id in std::mem::take(&mut s.open) {
            let _ = self.send(json!({"type": "unsubscribe_events", "subscription": id}));
        }
    }

    /// Live updates again; HA first sends every current state and forecast.
    pub fn resume(&self) {
        let mut s = self.subscriptions.lock().unwrap();
        if s.paused.take().is_some() {
            let _ = self.subscribe(&mut s);
        }
    }

    /// Reads the entities given to `pause` once.
    pub fn snapshot(&self) {
        let s = self.subscriptions.lock().unwrap();
        if let Some(entities) = &s.paused {
            let _ = self.read_once(entities);
        }
    }

    /// Closes the connection; the reader thread opens a new one, and says so (`Message::Connected`). For when the
    /// network goes away on purpose: a dead connection is otherwise noticed only after `patience`.
    pub fn reconnect(&self) {
        if let Some(f) = self.stream.lock().unwrap().take() {
            let _ = f.shutdown(Shutdown::Both);
        }
    }

    /// `subscribe_entities` starts with the current states: a subscription closed at once is a read of just these
    /// entities (`get_states` would send all of HA's).
    fn read_once(&self, entities: &[String]) -> io::Result<()> {
        // For HA an empty list means every entity
        if entities.is_empty() {
            return Ok(());
        }
        let id = self.send(json!({"type": "subscribe_entities", "entity_ids": entities}))?;
        self.send(json!({"type": "unsubscribe_events", "subscription": id})).map(drop)
    }

    fn subscribe(&self, s: &mut Subscriptions) -> io::Result<()> {
        s.open.push(self.send(json!({"type": "subscribe_entities", "entity_ids": s.entities}))?);
        self.subscribe_forecasts(s, s.forecasts.clone())
    }

    fn subscribe_forecasts(&self, s: &mut Subscriptions, forecasts: Vec<(String, String)>) -> io::Result<()> {
        for (entity, kind) in forecasts {
            let id = self.send(json!({"type": "weather/subscribe_forecast", "entity_id": entity, "forecast_type": kind}))?;
            s.open.push(id);
            s.forecast_ids.insert(id, (entity, kind));
        }
        Ok(())
    }

    /// HA refused command `id`: a forecast is asked again later (`retry`).
    fn refused(&self, id: Option<u64>) {
        let mut s = self.subscriptions.lock().unwrap();
        if let Some((id, forecast)) = id.and_then(|id| s.forecast_ids.remove(&id).map(|f| (id, f))) {
            s.open.retain(|o| *o != id);
            s.refused.forecasts.push(forecast);
        }
    }

    /// Asks again for the forecasts HA refused, less and less often.
    fn retry(&self) {
        let mut s = self.subscriptions.lock().unwrap();
        if s.refused.forecasts.is_empty() || s.refused.after.is_some_and(|t| Instant::now() < t) {
            return;
        }
        s.refused.wait = (s.refused.wait * 2).clamp(Duration::from_secs(CHECK), RETRY_MAX);
        s.refused.after = Some(Instant::now() + s.refused.wait);
        let forecasts = std::mem::take(&mut s.refused.forecasts);
        // A failure means that the connection is lost: the next one asks for everything
        let _ = self.subscribe_forecasts(&mut s, forecasts);
    }

    /// First requests of a new connection.
    fn start(&self) -> io::Result<()> {
        let mut s = self.subscriptions.lock().unwrap();
        match s.paused.clone() {
            Some(entities) => self.read_once(&entities),
            None => self.subscribe(&mut s),
        }
    }

    /// Forgets the subscriptions of a lost connection.
    fn disconnected(&self) {
        *self.stream.lock().unwrap() = None;
        let mut s = self.subscriptions.lock().unwrap();
        s.open.clear();
        s.forecast_ids.clear();
        s.refused = Refused::default();
    }

    /// Seconds of silence before a ping, and before the connection is given up. Paused: rarer, HA's own pings (every
    /// 55 s) already show that the connection is alive.
    fn patience(&self) -> (u64, u64) {
        match self.subscriptions.lock().unwrap().paused {
            Some(_) => (120, 360),
            None => (CHECK, 90),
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

/// Reads one complete text message (handles fragmentation, answers server pings); `last` = when HA was last heard.
fn read_message(r: &mut impl Read, f: &mut TcpStream, last: &AtomicU64) -> io::Result<Vec<u8>> {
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
        last.store(now(), Ordering::SeqCst);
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

fn session(token: &str, tx: &Sender<Message>, ha: &Ha, last: &AtomicU64) -> io::Result<()> {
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
    read_message(&mut r, &mut w, last)?; // auth_required
    write_frame(&mut w, json!({"type": "auth", "access_token": token}).to_string().as_bytes())?;
    let reply: Value = serde_json::from_slice(&read_message(&mut r, &mut w, last)?).unwrap_or(Value::Null);
    if reply["type"] != "auth_ok" {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "HA authentication refused"));
    }
    *ha.stream.lock().unwrap() = Some(f.try_clone()?);
    ha.start()?;
    let _ = tx.send(Message::Connected(true));

    loop {
        let raw = read_message(&mut r, &mut w, last)?;
        let m: Value = match serde_json::from_slice(&raw) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if m["type"] == "result" && m["success"] == false {
            eprintln!("ui: HA command {} failed: {}", m["id"], m["error"]["message"]);
            ha.refused(m["id"].as_u64());
        }
        if m["type"] != "event" {
            continue;
        }
        let ev = &m["event"];
        if let Some(forecast) = ev.get("forecast") {
            let source = m["id"].as_u64().and_then(|id| ha.subscriptions.lock().unwrap().forecast_ids.get(&id).cloned());
            if let Some((entity, kind)) = source {
                let _ = tx.send(Message::Forecast(entity, kind, forecast.clone()));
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

/// Connects to HA in a background thread, with automatic reconnection and a ping after 30 s of silence.
/// `app_dir` is where `ha_host` is read from.
pub fn connect(app_dir: &str, token: String, entities: Vec<String>, tx: Sender<Message>) -> Ha {
    connect_with_forecasts(app_dir, token, entities, vec![], tx)
}

/// `connect`, plus weather forecasts: (weather entity, "daily" | "hourly" | "twice_daily"), delivered as
/// `Message::Forecast` at once and whenever HA updates them. A forecast HA refuses is asked again.
pub fn connect_with_forecasts(
    app_dir: &str,
    token: String,
    entities: Vec<String>,
    forecasts: Vec<(String, String)>,
    tx: Sender<Message>,
) -> Ha {
    let _ = APP_DIR.set(app_dir.to_string());
    let subscriptions =
        Subscriptions { entities, forecasts, paused: None, open: vec![], forecast_ids: HashMap::new(), refused: Refused::default() };
    let ha = Ha { stream: Arc::new(Mutex::new(None)), id: Arc::new(AtomicU64::new(1)), subscriptions: Arc::new(Mutex::new(subscriptions)) };
    let last = Arc::new(AtomicU64::new(now()));

    let (h, l) = (ha.clone(), last.clone());
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(CHECK));
        let silence = now().saturating_sub(l.load(Ordering::SeqCst));
        let (ping_after, give_up_after) = h.patience();
        if silence > give_up_after {
            // Nothing received (not even pongs)
            h.reconnect();
        } else if silence >= ping_after {
            let _ = h.send(json!({"type": "ping"}));
        }
        h.retry();
    });

    let h = ha.clone();
    std::thread::spawn(move || loop {
        if let Err(e) = session(&token, &tx, &h, &last) {
            eprintln!("ui: HA: {}", e);
        }
        h.disconnected();
        let _ = tx.send(Message::Connected(false));
        std::thread::sleep(Duration::from_secs(5));
    });
    ha
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::mpsc::channel;

    /// Reads a short masked frame, as the client sends them.
    fn receive(f: &mut TcpStream) -> Value {
        let mut head = [0u8; 2];
        f.read_exact(&mut head).unwrap();
        let mut n = (head[1] & 0x7f) as usize;
        if n == 126 {
            let mut b = [0u8; 2];
            f.read_exact(&mut b).unwrap();
            n = u16::from_be_bytes(b) as usize;
        }
        let mut b = vec![0u8; 4 + n];
        f.read_exact(&mut b).unwrap();
        let text: Vec<u8> = b[4..].iter().enumerate().map(|(i, o)| o ^ b[i % 4]).collect();
        serde_json::from_slice(&text).unwrap()
    }

    fn reply(f: &mut TcpStream, m: Value) {
        let text = m.to_string();
        assert!(text.len() < 126);
        f.write_all(&[0x81, text.len() as u8]).unwrap();
        f.write_all(text.as_bytes()).unwrap();
    }

    fn accept(server: &TcpListener) -> TcpStream {
        let (mut f, _) = server.accept().unwrap();
        f.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut request = vec![];
        while !request.ends_with(b"\r\n\r\n") {
            let mut b = [0u8; 1];
            f.read_exact(&mut b).unwrap();
            request.push(b[0]);
        }
        f.write_all(b"HTTP/1.1 101 Switching Protocols\r\n\r\n").unwrap();
        reply(&mut f, json!({"type": "auth_required"}));
        assert_eq!(receive(&mut f)["access_token"], "secret");
        reply(&mut f, json!({"type": "auth_ok"}));
        f
    }

    #[test]
    fn refused_forecasts_are_asked_again_and_pausing_leaves_single_reads() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        std::env::set_var("HA_HOST", server.local_addr().unwrap().to_string());
        let (tx, rx) = channel();
        let forecasts = vec![("weather.home".to_string(), "daily".to_string())];
        let ha = connect_with_forecasts("/tmp", "secret".into(), vec!["sensor.a".into(), "sensor.b".into()], forecasts, tx);
        let mut f = accept(&server);
        let (states, forecast) = (receive(&mut f), receive(&mut f));
        assert_eq!((&states["type"], &states["entity_ids"]), (&json!("subscribe_entities"), &json!(["sensor.a", "sensor.b"])));
        assert_eq!(forecast["type"], "weather/subscribe_forecast");
        assert!(matches!(rx.recv().unwrap(), Message::Connected(true)));

        // HA has just restarted: its weather entity does not exist yet
        let refuse = |f: &mut TcpStream, id: &Value| {
            reply(f, json!({"id": id, "type": "result", "success": false, "error": {"message": "not found"}}));
            while ha.subscriptions.lock().unwrap().refused.forecasts.is_empty() {
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        refuse(&mut f, &forecast["id"]);
        ha.retry();
        let again = receive(&mut f);
        assert_eq!((&again["type"], &again["entity_id"]), (&json!("weather/subscribe_forecast"), &json!("weather.home")));
        // Refused again: not before the wait is over, and longer the next time
        refuse(&mut f, &again["id"]);
        ha.retry();
        assert_eq!(ha.subscriptions.lock().unwrap().refused.forecasts.len(), 1);
        ha.subscriptions.lock().unwrap().refused.after = Some(Instant::now());
        ha.retry();
        let forecast = receive(&mut f);
        assert_eq!(forecast["type"], "weather/subscribe_forecast");
        assert_eq!(ha.subscriptions.lock().unwrap().refused.wait, Duration::from_secs(2 * CHECK));
        reply(&mut f, json!({"id": forecast["id"], "type": "event", "event": {"forecast": [1]}}));
        assert!(matches!(rx.recv().unwrap(), Message::Forecast(e, k, _) if e == "weather.home" && k == "daily"));

        ha.pause(vec!["sensor.a".into()]);
        for open in [&states, &forecast] {
            let m = receive(&mut f);
            assert_eq!((&m["type"], &m["subscription"]), (&json!("unsubscribe_events"), &open["id"]));
        }
        assert_eq!(ha.patience(), (120, 360));
        let read_once = |f: &mut TcpStream| {
            let (read, close) = (receive(f), receive(f));
            assert_eq!(read["entity_ids"], json!(["sensor.a"]));
            assert_eq!((&close["type"], &close["subscription"]), (&json!("unsubscribe_events"), &read["id"]));
            read["id"].clone()
        };
        ha.snapshot();
        let id = read_once(&mut f);
        reply(&mut f, json!({"id": id, "type": "event", "event": {"a": {"sensor.a": {"s": "5", "a": {}}}}}));
        assert!(matches!(rx.recv().unwrap(), Message::State(e, s, _, _) if e == "sensor.a" && s == "5"));

        // Connection lost while paused: the next one stays quiet too
        drop(f);
        assert!(matches!(rx.recv().unwrap(), Message::Connected(false)));
        let mut f = accept(&server);
        read_once(&mut f);

        ha.resume();
        assert_eq!(receive(&mut f)["entity_ids"], json!(["sensor.a", "sensor.b"]));
        assert_eq!(receive(&mut f)["type"], "weather/subscribe_forecast");
        // Not paused: nothing to read, nothing to resume
        ha.snapshot();
        ha.resume();
        ha.service("light", "turn_on", "light.a");
        assert_eq!(receive(&mut f)["type"], "call_service");

        ha.reconnect();
        assert!(matches!(rx.recv().unwrap(), Message::Connected(true)));
        assert!(matches!(rx.recv().unwrap(), Message::Connected(false)));
        let mut f = accept(&server);
        assert_eq!(receive(&mut f)["entity_ids"], json!(["sensor.a", "sensor.b"]));
        assert_eq!(receive(&mut f)["type"], "weather/subscribe_forecast");
    }
}
