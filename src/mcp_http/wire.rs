//! The HTTP side of the door: one request read from a connection within a time and within sizes, and one answer written.
//!
//! Only what the door needs of HTTP/1.1 is here: a request line, headers, a body that is given by `Content-Length` or in chunks, and an
//! answer that ends the connection (but for the one stream of events, which goes on until the door or the client ends it). A client that sends
//! anything else is told no, short and plain, or is cut. Nothing here knows what a tool is, or what the key is: that is the door's
//! (`door.rs`) and access's (`access.rs`).

use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::time::{Duration, Instant};

/// How much of a request's head (its line and its headers) is read: a head that is longer is no request that the door has a use for.
pub(super) const MOST_HEAD: usize = 16 << 10;

/// How many header lines a request may have.
pub(super) const MOST_HEADERS: usize = 64;

/// How long a line of a chunked body (the size of a chunk, a trailer) may be.
const MOST_LINE: usize = 1024;

/// How many trailer lines a chunked body may end with.
const MOST_TRAILERS: usize = 16;

/// How long the answer may take to be written: a client that does not read what it asked for is let go of.
const WRITE_WITHIN: Duration = Duration::from_secs(10);

/// How long, and how much, an answered connection is read from before it is closed. A socket that is closed with bytes in it that nobody read
/// is closed with a reset, and a reset can take the answer away from the client that was still sending (a body that was refused by its length
/// is the case): so the client is given the time to read the answer and to stop.
const LINGER: Duration = Duration::from_secs(1);
const LINGER_BYTES: usize = 3 << 20;

/// The head of a request: what it asks for and the headers it came with.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Head {
    pub(super) method: String,
    pub(super) target: String,
    /// The headers in the order they came, the names in lower case.
    pub(super) headers: Vec<(String, String)>,
}

/// What a request has of one header: it may have none, one, or more than one (which no header that the door reads may have).
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Has<'a> {
    No,
    One(&'a str),
    Many,
}

impl Head {
    /// The header `name` (in lower case) as the request has it.
    pub(super) fn header(&self, name: &str) -> Has<'_> {
        let mut found = self.headers.iter().filter(|(have, _)| have == name).map(|(_, value)| value.as_str());
        match (found.next(), found.next()) {
            (None, _) => Has::No,
            (Some(value), None) => Has::One(value),
            (Some(_), Some(_)) => Has::Many,
        }
    }
}

/// Why a request was not read: each of these has its own word to the client (`door.rs`), except the last, which has none.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Refused {
    /// All of it did not come within the time.
    Slow,
    /// The body is more than the door takes.
    TooBig,
    /// The head is more than the door reads.
    HeadTooBig,
    /// Not HTTP, or HTTP of a shape that the door does not take (a word, for a test and for nobody else).
    Bad(&'static str),
    /// The client went away before it was done.
    Gone,
}

/// A connection that is read from, with what was read ahead of what has been used.
struct Reader<'a> {
    stream: &'a mut TcpStream,
    buffer: Vec<u8>,
    used: usize,
    deadline: Instant,
}

impl Reader<'_> {
    /// Reads more from the connection, within the time that is left.
    fn more(&mut self) -> Result<(), Refused> {
        let left = self.deadline.checked_duration_since(Instant::now()).filter(|left| !left.is_zero()).ok_or(Refused::Slow)?;
        self.stream.set_read_timeout(Some(left)).map_err(|_| Refused::Gone)?;
        let mut piece = [0_u8; 4096];
        loop {
            match self.stream.read(&mut piece) {
                Ok(0) => return Err(Refused::Gone),
                Ok(count) => {
                    self.buffer.extend_from_slice(&piece[..count]);
                    return Ok(());
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Err(Refused::Slow),
                Err(_) => return Err(Refused::Gone),
            }
        }
    }

    /// What has been read and is not used yet.
    fn waiting(&self) -> &[u8] {
        &self.buffer[self.used..]
    }

    /// The next line, without its CRLF, no longer than `most` bytes, whatever the pieces it comes in: a line whose end has already been read is
    /// measured as it is (it came whole in one piece and was taken at any length before), and one whose end has not is allowed `most` bytes and
    /// the CR that may be waiting for its LF.
    fn line(&mut self, most: usize, too_long: Refused) -> Result<Vec<u8>, Refused> {
        loop {
            if let Some(at) = find(self.waiting(), b"\r\n") {
                if at > most {
                    return Err(too_long);
                }
                let line = self.waiting()[..at].to_vec();
                self.used += at + 2;
                return Ok(line);
            }
            if self.waiting().len() > most + 1 {
                return Err(too_long);
            }
            self.more()?;
        }
    }

    /// The next `count` bytes.
    fn bytes(&mut self, count: usize) -> Result<Vec<u8>, Refused> {
        while self.waiting().len() < count {
            self.more()?;
        }
        let taken = self.waiting()[..count].to_vec();
        self.used += count;
        Ok(taken)
    }
}

/// Where `needle` first is in `hay`.
fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|window| window == needle)
}

/// A request whose head has been read and whose body has not: the door looks at who is asking before it reads what is asked.
pub(super) struct Incoming<'a> {
    reader: Reader<'a>,
    pub(super) head: Head,
}

/// Reads the head of a request, until `deadline`.
pub(super) fn read_head(stream: &mut TcpStream, deadline: Instant) -> Result<Incoming<'_>, Refused> {
    let mut reader = Reader { stream, buffer: Vec::with_capacity(1024), used: 0, deadline };
    let end = loop {
        if let Some(at) = find(reader.waiting(), b"\r\n\r\n") {
            break at;
        }
        if reader.waiting().len() > MOST_HEAD {
            return Err(Refused::HeadTooBig);
        }
        reader.more()?;
    };
    if end > MOST_HEAD {
        return Err(Refused::HeadTooBig);
    }
    let head = parse_head(&reader.waiting()[..end])?;
    reader.used += end + 4;
    Ok(Incoming { reader, head })
}

/// Whether `byte` may be in the name of a header (RFC 9110's token).
fn is_token(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

/// The request line and the headers, as the text they are.
pub(super) fn parse_head(bytes: &[u8]) -> Result<Head, Refused> {
    let text = std::str::from_utf8(bytes).map_err(|_| Refused::Bad("the head is not text"))?;
    let mut lines = text.split("\r\n");
    let line = lines.next().unwrap_or_default();
    let mut parts = line.split(' ');
    let (Some(method), Some(target), Some(version), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err(Refused::Bad("the request line is not three words"));
    };
    if method.is_empty() || !method.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return Err(Refused::Bad("the method is not a method"));
    }
    if !target.starts_with('/') || target.len() > 2048 || target.bytes().any(|byte| byte <= b' ' || byte == 0x7f) {
        return Err(Refused::Bad("the target is not a path"));
    }
    if version != "HTTP/1.1" && version != "HTTP/1.0" {
        return Err(Refused::Bad("not HTTP/1"));
    }
    let mut headers = Vec::new();
    for line in lines {
        if headers.len() >= MOST_HEADERS {
            return Err(Refused::HeadTooBig);
        }
        let Some((name, value)) = line.split_once(':') else {
            return Err(Refused::Bad("a header has no colon"));
        };
        // A line that goes on from the one before (obs-fold) and a space before the colon are the shapes that make two programs read one
        // request as two: neither is taken.
        if name.is_empty() || !name.bytes().all(is_token) {
            return Err(Refused::Bad("a header's name is not a name"));
        }
        let value = value.trim_matches(|letter| letter == ' ' || letter == '\t');
        if value.bytes().any(|byte| (byte < b' ' && byte != b'\t') || byte == 0x7f) {
            return Err(Refused::Bad("a header's value has a control character"));
        }
        headers.push((name.to_ascii_lowercase(), value.to_string()));
    }
    Ok(Head { method: method.to_string(), target: target.to_string(), headers })
}

impl Incoming<'_> {
    /// Reads the body, at most `most` bytes of it: as long as `Content-Length` says, or in chunks. A request that says it twice, or in a way
    /// the door does not take, is refused whole.
    pub(super) fn body(mut self, most: usize) -> Result<Vec<u8>, Refused> {
        let length = match self.head.header("content-length") {
            Has::No => None,
            Has::One(value) => Some(length_of(value)?),
            Has::Many => return Err(Refused::Bad("Content-Length more than once")),
        };
        let coding = match self.head.header("transfer-encoding") {
            Has::No => None,
            Has::One(value) => Some(value),
            Has::Many => return Err(Refused::Bad("Transfer-Encoding more than once")),
        };
        match (length, coding) {
            (Some(_), Some(_)) => Err(Refused::Bad("both a length and a coding")),
            (Some(length), None) => {
                if length > most {
                    return Err(Refused::TooBig);
                }
                self.go_on(length > self.reader.waiting().len());
                self.reader.bytes(length)
            }
            (None, Some(coding)) if coding.eq_ignore_ascii_case("chunked") => {
                self.go_on(true);
                self.chunks(most)
            }
            (None, Some(_)) => Err(Refused::Bad("a coding other than chunked")),
            (None, None) => Ok(Vec::new()),
        }
    }

    /// Says `100 Continue` to a client that waits to be told to send its body, when there is a body still to come.
    fn go_on(&mut self, still_to_come: bool) {
        if still_to_come && matches!(self.head.header("expect"), Has::One(value) if value.eq_ignore_ascii_case("100-continue")) {
            let _ = self.reader.stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        }
    }

    /// The chunks of a body, put together.
    fn chunks(&mut self, most: usize) -> Result<Vec<u8>, Refused> {
        let mut body = Vec::new();
        loop {
            let line = self.reader.line(MOST_LINE, Refused::Bad("a chunk's size is too long"))?;
            let size = std::str::from_utf8(&line).map_err(|_| Refused::Bad("a chunk's size is not text"))?;
            let size = size.split(';').next().unwrap_or_default().trim();
            if size.is_empty() || size.len() > 8 || !size.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(Refused::Bad("a chunk's size is not a number"));
            }
            let size = usize::from_str_radix(size, 16).map_err(|_| Refused::Bad("a chunk's size is not a number"))?;
            if size == 0 {
                for _ in 0..=MOST_TRAILERS {
                    if self.reader.line(MOST_LINE, Refused::Bad("a trailer is too long"))?.is_empty() {
                        return Ok(body);
                    }
                }
                return Err(Refused::Bad("too many trailers"));
            }
            if body.len().saturating_add(size) > most {
                return Err(Refused::TooBig);
            }
            body.extend(self.reader.bytes(size)?);
            if !self.reader.bytes(2)?.eq(b"\r\n") {
                return Err(Refused::Bad("a chunk does not end where it says"));
            }
        }
    }
}

/// What `Content-Length` says: digits and nothing else, so that a sign, a space or a second number is no length.
fn length_of(value: &str) -> Result<usize, Refused> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Refused::Bad("Content-Length is not a number"));
    }
    // More digits than a size has is a size beyond any limit.
    value.parse::<usize>().map_err(|_| Refused::TooBig)
}

/// The words of a status.
fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        413 => "Content Too Large",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    }
}

/// Writes one answer and ends the connection: a client that wants another request makes another connection.
pub(super) fn respond(stream: &mut TcpStream, status: u16, content_type: Option<&str>, more: &[(&str, &str)], body: &[u8]) {
    respond_then(stream, status, content_type, more, body, |_| {});
}

pub(super) fn respond_then(stream: &mut TcpStream, status: u16, content_type: Option<&str>, more: &[(&str, &str)], body: &[u8], sent: impl FnOnce(bool)) {
    let mut head = format!("HTTP/1.1 {status} {}\r\nConnection: close\r\nCache-Control: no-store\r\nContent-Length: {}\r\n", reason(status), body.len());
    if let Some(content_type) = content_type {
        head.push_str(&format!("Content-Type: {content_type}\r\n"));
    }
    for (name, value) in more {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    let _ = stream.set_write_timeout(Some(WRITE_WITHIN));
    let written = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body)).and_then(|()| stream.flush());
    sent(written.is_ok());
    let _ = stream.shutdown(Shutdown::Write);
    let_go(stream);
}

/// Begins the one answer that goes on until the door or the client ends it, the stream of events that the protocol lets a client open with a GET: the head of `text/event-stream`, with no length
/// (it ends when the connection does), and a comment after it that says nothing but that the stream is open. Whether it was written.
pub(super) fn open_stream(stream: &mut TcpStream) -> bool {
    let _ = stream.set_write_timeout(Some(WRITE_WITHIN));
    say(stream, "HTTP/1.1 200 OK\r\nConnection: close\r\nCache-Control: no-store\r\nContent-Type: text/event-stream\r\n\r\n: open\n\n")
}

/// One event of an open stream, `data` being the JSON-RPC message that it carries. Whether it was written.
pub(super) fn event(stream: &mut TcpStream, data: &str) -> bool {
    say(stream, &format!("event: message\ndata: {data}\n\n"))
}

/// A comment of an open stream, which a client reads as nothing. A write to a client that is gone fails, so this is how the door finds out that nobody reads the stream any more.
pub(super) fn comment(stream: &mut TcpStream, words: &str) -> bool {
    say(stream, &format!(": {words}\n\n"))
}

/// Ends an open stream: the connection is closed, and nothing that the client may still send is read.
pub(super) fn end_stream(stream: &mut TcpStream) {
    let _ = stream.shutdown(Shutdown::Both);
}

/// Writes `text` whole and flushes it. Whether it was.
fn say(stream: &mut TcpStream, text: &str) -> bool {
    stream.write_all(text.as_bytes()).and_then(|()| stream.flush()).is_ok()
}

/// Reads what the client is still sending, and throws it away, until it ends its side, or `LINGER` or `LINGER_BYTES` is used up; then closes.
fn let_go(stream: &mut TcpStream) {
    let ends = Instant::now() + LINGER;
    let (mut left, mut sink) = (LINGER_BYTES, [0u8; 8192]);
    while let Some(wait) = ends.checked_duration_since(Instant::now()).filter(|wait| !wait.is_zero()) {
        let _ = stream.set_read_timeout(Some(wait));
        match stream.read(&mut sink) {
            Ok(0) | Err(_) => break,
            Ok(count) => {
                left = left.saturating_sub(count);
                if left == 0 {
                    break;
                }
            }
        }
    }
    let _ = stream.shutdown(Shutdown::Both);
}
