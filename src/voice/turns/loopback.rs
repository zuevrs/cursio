//! A single JSON WebSocket to the local speech server. No resolver, proxy, redirects or account headers.
//! The upgrade, every partial frame and every reply share the turn's deadline.

use crate::codex_bridge::ws;
use serde_json::Value;
use std::io::{self, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Instant;

const MAX_HEAD: usize = 16 * 1024;
const MAX_MESSAGE: usize = 4 * 1024 * 1024;

struct Timed {
    stream: TcpStream,
    until: Instant,
}

impl Read for Timed {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.until.checked_duration_since(Instant::now()).ok_or(io::ErrorKind::TimedOut)?;
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(buf)
    }
}

impl Timed {
    fn write(&mut self, mut bytes: &[u8]) -> Option<()> {
        while !bytes.is_empty() {
            let left = self.until.checked_duration_since(Instant::now())?;
            self.stream.set_write_timeout(Some(left)).ok()?;
            let n = self.stream.write(bytes).ok()?;
            if n == 0 {
                return None;
            }
            bytes = &bytes[n..];
        }
        Some(())
    }
}

pub(super) struct Link(BufReader<Timed>);

fn accept(key: &str) -> String {
    let mut challenge = sha1_smol::Sha1::from(key.as_bytes());
    // RFC 6455 specifies the uppercase ASCII spelling of this UUID.
    const GUID: &[u8] = b"258eafa5-e914-47da-95ca-c5ab0dc85b11";
    challenge.update(&GUID.to_ascii_uppercase());
    crate::mcp::base64(&challenge.digest().bytes())
}

fn upgraded(head: &str, expected: &str) -> Option<()> {
    let mut lines = head.strip_suffix("\r\n\r\n")?.split("\r\n");
    let status = lines.next()?;
    if status != "HTTP/1.1 101" && !status.starts_with("HTTP/1.1 101 ") {
        return None;
    }
    let (mut upgrade, mut connection, mut accepted) = (false, false, false);
    for line in lines {
        let (name, value) = line.split_once(':')?;
        if name.is_empty() || name.bytes().any(|b| !b.is_ascii_graphic()) || value.contains(['\r', '\n']) {
            return None;
        }
        let value = value.trim_matches([' ', '\t']);
        match name.to_ascii_lowercase().as_str() {
            "upgrade" if !upgrade && value.eq_ignore_ascii_case("websocket") => upgrade = true,
            "connection" => connection |= value.split(',').any(|token| token.trim().eq_ignore_ascii_case("upgrade")),
            "sec-websocket-accept" if !accepted && value == expected => accepted = true,
            "upgrade" | "sec-websocket-accept" | "sec-websocket-extensions" | "sec-websocket-protocol" => return None,
            _ => {}
        }
    }
    (upgrade && connection && accepted).then_some(())
}

impl Link {
    pub(super) fn connect(port: u16, model: &str, until: Instant) -> Option<Self> {
        if model.is_empty() || model.len() > 256 || model.chars().any(char::is_control) {
            return None;
        }
        let mut query = String::new();
        for b in model.bytes() {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                query.push(char::from(b));
            } else {
                query.push_str(&format!("%{b:02X}"));
            }
        }
        let mut nonce = [0; 16];
        crate::os_fs::random_bytes(&mut nonce)?;
        let key = crate::mcp::base64(&nonce);
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let stream = TcpStream::connect_timeout(&addr, until.checked_duration_since(Instant::now())?).ok()?;
        stream.set_nodelay(true).ok()?;
        let mut link = Self(BufReader::new(Timed { stream, until }));
        let get = format!("GET /v1/realtime?model={query} HTTP/1.1\r\nHost: {addr}\r\nUser-Agent: Cursio\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n");
        link.0.get_mut().write(get.as_bytes())?;
        // Keep bytes that followed the upgrade in the same packet for the first event.
        let mut head = Vec::new();
        while head.len() < MAX_HEAD {
            head.push(link.take::<1>()?[0]);
            if head.ends_with(b"\r\n\r\n") {
                upgraded(std::str::from_utf8(&head).ok()?, &accept(&key))?;
                return Some(link);
            }
        }
        None
    }

    pub(super) fn deadline(&mut self, until: Instant) {
        self.0.get_mut().until = until;
    }

    pub(super) fn socket(&self) -> Option<TcpStream> {
        self.0.get_ref().stream.try_clone().ok()
    }

    fn frame(&mut self, opcode: u8, data: &[u8]) -> Option<()> {
        let mut mask = [0; 4];
        crate::os_fs::random_bytes(&mut mask)?;
        self.0.get_mut().write(&ws::encode(opcode, data, mask))
    }

    pub(super) fn send(&mut self, value: &Value) -> Option<()> {
        let data = serde_json::to_vec(value).ok()?;
        if data.len() > MAX_MESSAGE {
            return None;
        }
        self.frame(ws::TEXT, &data)
    }

    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let mut bytes = [0; N];
        self.0.read_exact(&mut bytes).ok()?;
        Some(bytes)
    }

    pub(super) fn read(&mut self) -> Option<Value> {
        let mut data = Vec::new();
        let mut expected = ws::TEXT;
        loop {
            if Instant::now() >= self.0.get_ref().until {
                return None;
            }
            let [tag, size] = self.take()?;
            let (last, op) = (tag & 128 != 0, tag & 15);
            // No extensions were negotiated, and server frames must never be masked.
            if tag & 0x70 != 0 || size >= 128 {
                return None;
            }
            if op >= 8 {
                if !last || size > 125 {
                    return None;
                }
                let mut payload = [0; 125];
                let body = &mut payload[..usize::from(size)];
                self.0.read_exact(body).ok()?;
                match op {
                    9 => self.frame(ws::PONG, body)?,
                    ws::PONG => {}
                    ws::CLOSE => {
                        let _ = self.frame(ws::CLOSE, &[]);
                        return None;
                    }
                    _ => return None,
                }
                continue;
            }
            if op != expected {
                return None;
            }
            let length = match size {
                126 => Some(u64::from(u16::from_be_bytes(self.take()?))).filter(|n| *n >= 126)?,
                127 => Some(u64::from_be_bytes(self.take()?)).filter(|n| *n >= 65536)?,
                _ => u64::from(size),
            };
            let start = data.len();
            if length > (MAX_MESSAGE - start) as u64 {
                return None;
            }
            data.resize(start + length as usize, 0);
            self.0.read_exact(&mut data[start..]).ok()?;
            if last {
                return serde_json::from_slice(&data).ok();
            }
            expected = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Shutdown, TcpListener};
    use std::time::Duration;

    fn peer() -> (TcpListener, u16) {
        let local = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = local.local_addr().unwrap().port();
        (local, port)
    }

    fn server(local: TcpListener, extra: &[u8]) -> TcpStream {
        let (mut stream, addr) = local.accept().unwrap();
        assert_eq!(addr.ip(), Ipv4Addr::LOCALHOST);
        stream.set_read_timeout(Some(crate::testkit::slack_for(Duration::from_secs(3)))).unwrap();
        let mut bytes = Vec::new();
        while !bytes.ends_with(b"\r\n\r\n") {
            let mut next = [0];
            stream.read_exact(&mut next).unwrap();
            bytes.push(next[0]);
            assert!(bytes.len() <= MAX_HEAD);
        }
        let head = String::from_utf8(bytes).unwrap();
        assert!(head.starts_with("GET /v1/realtime?model=a%2Fb%26x HTTP/1.1\r\nHost: 127.0.0.1:"));
        assert!(head.lines().any(|line| line == "User-Agent: Cursio"));
        assert!(!head.to_ascii_lowercase().contains("authorization"));
        let key = head.lines().find_map(|line| line.strip_prefix("Sec-WebSocket-Key: ")).unwrap();
        let mut response = format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: WebSocket\r\nConnection: keep-alive, Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", accept(key)).into_bytes();
        response.extend_from_slice(extra);
        stream.write_all(&response).unwrap();
        stream
    }

    #[test]
    fn only_a_matching_upgrade_is_accepted() {
        let proof = accept("dGhlIHNhbXBsZSBub25jZQ==");
        assert_eq!(proof, "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        let head = format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {proof}\r\n\r\n");
        assert!(upgraded(&head, &proof).is_some());
        assert!(upgraded(&head, "wrong").is_none());
        for bad in [head.replace("101", "302"), head.replace("Connection:", "Other:"), head.replace("Upgrade:", "Other:"),
                    head.replace(&proof, &format!("{proof}\r\nSec-WebSocket-Accept: {proof}")), head.replace(&proof, &format!("{proof}\r\nSec-WebSocket-Extensions: deflate"))] {
            assert!(upgraded(&bad, &proof).is_none());
        }
    }

    #[test]
    fn a_ping_between_parts_of_an_event_gets_a_masked_reply_before_the_next_request() {
        let (local, port) = peer();
        let task = std::thread::spawn(move || {
            let mut stream = server(local, b"\x01\x05{\"a\":\x89\x01p\x80\x021}");
            for (op, payload) in [(ws::PONG, b"p".to_vec()), (ws::TEXT, serde_json::to_vec(&"x".repeat(256)).unwrap())] {
                let mut bytes = Vec::new();
                loop {
                    let mut byte = [0];
                    stream.read_exact(&mut byte).unwrap();
                    bytes.push(byte[0]);
                    if let Some((fin, kind, body, _)) = ws::frame(&bytes).unwrap() {
                        assert!(fin && bytes[1] & 128 != 0);
                        assert_eq!((kind, body), (op, payload));
                        break;
                    }
                }
            }
        });
        let mut link = Link::connect(port, "a/b&x", Instant::now() + crate::testkit::slack_for(Duration::from_secs(3))).unwrap();
        assert_eq!(link.read(), Some(serde_json::json!({"a": 1})));
        link.send(&Value::String("x".repeat(256))).unwrap();
        task.join().unwrap();
    }

    #[test]
    fn the_turn_deadline_ends_a_partial_event_even_when_the_server_keeps_the_socket_open() {
        let (local, port) = peer();
        let task = std::thread::spawn(move || server(local, b"\x81\x03{"));
        let mut link = Link::connect(port, "a/b&x", Instant::now() + crate::testkit::slack_for(Duration::from_secs(3))).unwrap();
        let _held = task.join().unwrap();
        link.0.get_mut().until = Instant::now() + crate::testkit::slack_for(Duration::from_millis(50));
        assert!(link.read().is_none());
    }

    #[test]
    fn a_clone_can_end_an_unfinished_read_and_bad_frames_do_not_become_events() {
        for bytes in [b"\x81\x01".as_slice(), b"\x81\x7f\x00\x00\x00\x00\x00\x40\x00\x01", b"\x80\x011", b"\xc1\x011", b"\x81\x81\0\0\0\x001", b"\x81\x7e\0\x011"] {
            let (local, port) = peer();
            let task = std::thread::spawn(move || server(local, bytes));
            let mut link = Link::connect(port, "a/b&x", Instant::now() + crate::testkit::slack_for(Duration::from_secs(5))).unwrap();
            let _held = task.join().unwrap();
            if bytes.len() == 2 {
                let cancel = link.socket().unwrap();
                cancel.shutdown(Shutdown::Both).unwrap();
            }
            assert!(link.read().is_none());
            assert!(Instant::now() < link.0.get_ref().until);
        }
    }
}
