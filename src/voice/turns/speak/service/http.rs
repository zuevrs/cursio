//! One HTTP transaction on a literal IPv4 loopback address. No resolver, proxy,
//! credentials, redirects, retries or read-until-close audio.
use super::{Connection, Duration, Instant, TcpStream};
use std::cell::Cell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Mutex;

#[derive(Debug)]
pub(super) enum ResponseError {
    Rejected,
    InvalidAudio,
}

const MAX_PCM: usize = 24_000 * 2 * 60;
const MAX_METADATA: usize = 16 * 1024;

pub(super) fn post(port: u16, body: String, until: Instant, socket: &Mutex<Connection>) -> Option<Result<Vec<u8>, ResponseError>> {
    if socket.lock().ok()?.stopped || Instant::now() >= until { return None; }
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(1)).ok()?;
    {
        let mut connection = socket.lock().ok()?;
        if connection.stopped || Instant::now() >= until { return None; }
        connection.stream = Some(stream.try_clone().ok()?);
    }
    let request = format!(
        "POST /v1/audio/speech HTTP/1.1\r\nHost: {addr}\r\nUser-Agent: Cursio\r\nConnection: close\r\nContent-Type: application/json\r\nAccept: audio/pcm, application/octet-stream\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
    stream.write_all(request.as_bytes()).ok()?;
    if socket.lock().ok()?.stopped || Instant::now() >= until { return None; }
    stream.write_all(body.as_bytes()).ok()?;
    let started = Cell::new(false);
    let result = decode(BufReader::new(Timed { stream, until, started: &started }), &started);
    socket.lock().ok()?.stream.take();
    Some(result)
}

struct Timed<'a> {
    stream: TcpStream,
    until: Instant,
    started: &'a Cell<bool>,
}

impl Read for Timed<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.until.checked_duration_since(Instant::now()).ok_or(std::io::ErrorKind::TimedOut)?;
        // Some engines flush headers before cold synthesis. Only shorten
        // the idle timeout once the first audio bytes have actually arrived.
        let timeout = if self.started.get() { left.min(Duration::from_secs(5)) } else { left };
        self.stream.set_read_timeout(Some(timeout))?;
        self.stream.read(buf)
    }
}

fn line(reader: &mut impl BufRead, budget: &mut usize) -> Option<String> {
    let mut bytes = Vec::new();
    let n = reader.take(*budget as u64).read_until(b'\n', &mut bytes).ok()?;
    *budget -= n;
    let value = bytes.strip_suffix(b"\r\n")?;
    if !value.iter().all(|b| b.is_ascii_graphic() || matches!(b, b' ' | b'\t')) { return None; }
    String::from_utf8(value.to_vec()).ok()
}

#[cfg(test)]
pub(super) fn recording(reader: impl BufRead) -> Result<Vec<u8>, ResponseError> {
    decode(reader, &Cell::new(false))
}

fn decode(mut reader: impl BufRead, started: &Cell<bool>) -> Result<Vec<u8>, ResponseError> {
    let mut budget = MAX_METADATA;
    let status = line(&mut reader, &mut budget).ok_or(ResponseError::InvalidAudio)?;
    let mut parts = status.split(' ');
    if !matches!(parts.next(), Some("HTTP/1.1" | "HTTP/1.0")) { return Err(ResponseError::InvalidAudio); }
    if parts.next() != Some("200") { return Err(ResponseError::Rejected); }
    samples(reader, budget, started).ok_or(ResponseError::InvalidAudio)
}

fn samples(mut reader: impl BufRead, mut budget: usize, started: &Cell<bool>) -> Option<Vec<u8>> {
    let mut length = None;
    let mut chunked = false;
    let mut audio = false;
    loop {
        let header = line(&mut reader, &mut budget)?;
        if header.is_empty() { break; }
        let (key, value) = header.split_once(':')?;
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') { return None; }
        let value = value.trim();
        match key.to_ascii_lowercase().as_str() {
            "content-length" if length.is_none() && value.bytes().all(|b| b.is_ascii_digit()) => {
                length = Some(value.parse::<usize>().ok()?);
            }
            "transfer-encoding" if !chunked && value.eq_ignore_ascii_case("chunked") => chunked = true,
            "content-type" if !audio => {
                audio = matches!(value.to_ascii_lowercase().as_str(), "audio/pcm" | "application/octet-stream" | "audio/raw");
                if !audio { return None; }
            }
            "content-type" | "transfer-encoding" | "content-length" | "content-encoding" | "content-range" => return None,
            _ => {}
        }
    }
    if !audio || chunked == length.is_some() { return None; }
    // 24 kHz mono signed little-endian PCM. Reject ambiguous framing, a partial
    // sample and silent or container responses before creating an audio queue.
    let mut pcm = Vec::new();
    loop {
        let size = if let Some(size) = length {
            size
        } else {
            let digits = line(&mut reader, &mut budget)?;
            if !digits.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
            let size = usize::from_str_radix(&digits, 16).ok()?;
            if size == 0 {
                if !line(&mut reader, &mut budget)?.is_empty() { return None; }
                break;
            }
            size
        };
        if size > MAX_PCM - pcm.len() || (!chunked && size % 2 != 0) { return None; }
        let start = pcm.len();
        pcm.resize(start + size, 0);
        if start == 0 {
            if reader.fill_buf().ok()?.is_empty() { return None; }
            started.set(true);
        }
        reader.read_exact(&mut pcm[start..]).ok()?;
        if !chunked { break; }
        if !line(&mut reader, &mut budget)?.is_empty() { return None; }
    }
    if pcm.len() % 2 != 0 || !pcm.iter().any(|&b| b != 0) || container(&pcm) {
        return None;
    }
    Some(pcm)
}

// Both local providers promise headerless PCM. Check before playback even
// when a server labels a compressed stream as application/octet-stream.
pub(in crate::voice::turns::speak) fn container(bytes: &[u8]) -> bool {
    matches!(bytes.get(..4), Some(b"RIFF" | b"RF64" | b"OggS" | b"fLaC" | b"FORM" | b"caff" | b".snd"))
        || bytes.starts_with(b"ID3")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_do_not_start_the_idle_budget_and_invalid_lengths_never_wait_for_body() {
        let head = "HTTP/1.1 200 OK\r\nContent-Type: audio/pcm\r\n";
        for (framing, body, started, unread) in [
            ("Content-Length: 3", "abc", false, "abc"),
            ("Content-Length: 16", "", false, ""),
            ("Content-Length: 16", "abc", true, ""),
            ("Transfer-Encoding: chunked", "f\r\n", false, ""),
            ("Transfer-Encoding: chunked", "2\r\nxy\r\n", true, ""),
        ] {
            let wire = format!("{head}{framing}\r\n\r\n{body}");
            let active = Cell::new(false);
            let mut reader = wire.as_bytes();
            assert!(decode(&mut reader, &active).is_err());
            assert_eq!(active.get(), started);
            assert_eq!(reader, unread.as_bytes());
        }
    }
}
