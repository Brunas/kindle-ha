//! A tiny HTTP server: the speaker fetches the message from the Kindle itself (no upload anywhere).

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::Duration;

pub const PORT: u16 = 8099;
pub const MESSAGES_DIR: &str = "/tmp/intercom";

/// Opens PORT in the Kindle firewall (idempotent).
pub fn open_firewall() {
    let p = PORT.to_string();
    let rule = |args: &[&str]| {
        Command::new("iptables").args(args).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
    };
    if !rule(&["-C", "INPUT", "-p", "tcp", "--dport", &p, "-j", "ACCEPT"]) {
        rule(&["-A", "INPUT", "-p", "tcp", "--dport", &p, "-j", "ACCEPT"]);
    }
    if !rule(&["-C", "OUTPUT", "-p", "tcp", "--sport", &p, "-j", "ACCEPT"]) {
        rule(&["-A", "OUTPUT", "-p", "tcp", "--sport", &p, "-j", "ACCEPT"]);
    }
}

/// `Range: bytes=a-b` -> inclusive (start, end) within `total` bytes, or None for the whole file.
fn parse_range(header: Option<&str>, total: usize) -> Option<(usize, usize)> {
    let (a, z) = header?.split_once('-')?;
    let a: usize = a.trim().parse().ok()?;
    let z: usize = z.trim().parse().unwrap_or(total.saturating_sub(1));
    (a < total).then(|| (a, z.min(total - 1)))
}

/// Only plain file names from MESSAGES_DIR.
fn safe_name(n: &str) -> bool {
    !n.is_empty() && !n.starts_with('.') && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
}

/// Serves MESSAGES_DIR; reports each file fetched with GET (the speaker took the message).
pub fn serve(tx: Sender<String>) {
    std::thread::spawn(move || {
        let listener = match std::net::TcpListener::bind(("0.0.0.0", PORT)) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("intercom: port {}: {}", PORT, e);
                return;
            }
        };
        for stream in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let mut s = stream;
                let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
                let mut req = Vec::new();
                let mut b = [0u8; 1024];
                while !req.windows(4).any(|w| w == b"\r\n\r\n") && req.len() < 16384 {
                    match s.read(&mut b) {
                        Ok(0) | Err(_) => break,
                        Ok(k) => req.extend_from_slice(&b[..k]),
                    }
                }
                let req = String::from_utf8_lossy(&req).to_string();
                let mut lines = req.lines();
                let first: Vec<&str> = lines.next().unwrap_or("").split_whitespace().collect();
                let (method, path) = (first.first().copied().unwrap_or(""), first.get(1).copied().unwrap_or("/"));
                let name = path.trim_start_matches('/').to_string();
                let range = lines.find_map(|l| l.to_ascii_lowercase().strip_prefix("range: bytes=").map(str::to_string));
                eprintln!("intercom: {} {} {}", method, path, range.as_deref().unwrap_or(""));
                let data = if safe_name(&name) { std::fs::read(format!("{}/{}", MESSAGES_DIR, name)).ok() } else { None };
                let Some(data) = data else {
                    let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    return;
                };
                let total = data.len();
                let (a, z) = parse_range(range.as_deref(), total).unwrap_or((0, total.saturating_sub(1)));
                let head = if a > 0 || z + 1 < total {
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Type: audio/wav\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        a, z, total, z + 1 - a
                    )
                } else {
                    format!("HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", total)
                };
                let _ = s.write_all(head.as_bytes());
                if method != "HEAD" && total > 0 {
                    let _ = s.write_all(&data[a..=z]);
                    let _ = tx.send(name);
                }
            });
        }
    });
}

/// The Kindle's address as seen from Home Assistant (the route to HA tells which interface is used).
pub fn my_address(ha_host: &str) -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect((ha_host, 80)).ok()?;
    Some(s.local_addr().ok()?.ip().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(parse_range(None, 100), None);
        assert_eq!(parse_range(Some("10-"), 100), Some((10, 99)));
        assert_eq!(parse_range(Some("0-1"), 100), Some((0, 1)));
        assert_eq!(parse_range(Some("50-500"), 100), Some((50, 99)));
        assert_eq!(parse_range(Some("200-"), 100), None);
    }

    #[test]
    fn only_plain_names() {
        assert!(safe_name("msg-12-3.wav"));
        assert!(!safe_name("../token"));
        assert!(!safe_name(".hidden"));
        assert!(!safe_name(""));
    }
}
