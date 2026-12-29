//! A server of the test's own that stands for GitHub: its page of a release, its feed of the releases and the files of a release. It answers `HEAD` and `GET` for the paths it was given, on this
//! computer's own address (`127.0.0.1`, a port that the system chose), and `404` for any other path. The real `curl` can ask it, which no script that stands in for `curl` can say it did, and nothing leaves
//! the computer: the thread of the server is the test's own and ends when the value is dropped.
//!
//! A path is given the way it answers (`Served`), and a path can be given several, one for each `GET` in turn (the last one goes on for ever): a file that drops its connection the first time and comes whole the
//! second is `[Served::Drops {..}, Served::Whole(..)]`. A request for a range (`curl -C -`, which a download that goes on from its `.part` makes) is answered with the rest of the bytes, as GitHub's file host does.

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What a request may be at the most before its blank line: a head of a few lines, never a page.
const MOST_HEAD: usize = 16 * 1024;

/// The `curl` that the system carries (`curl.exe` of Windows 10 and later, `/usr/bin/curl` of a Mac), by its own place and not by a name that a folder of the PATH could
/// answer: the program that asks this server in a test is the one that a person's computer has.
pub fn system_curl() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32").join("curl.exe")
    } else {
        PathBuf::from("/usr/bin/curl")
    }
}

/// How the server answers one `GET` of a path. A `HEAD` is told what the same `GET` would say, without the body.
#[derive(Clone, Debug)]
pub enum Served {
    /// The bytes, with their true length. A request for a range gets the rest of them.
    Whole(Vec<u8>),
    /// A status and no body, with these headers (a `404`, a `403` that has the headers of a rate limit, a `500`).
    Status(u16, Vec<(&'static str, String)>),
    /// A page with the status `200` that is not what was asked for: the sign-in page of a network, or no body at all.
    Page(Vec<u8>),
    /// A redirect to this place (a path of this server, or an address).
    Redirect(String),
    /// A head that says `says` bytes of a body that is `body`: a number larger than the body is a body that is cut short, a smaller one a body that has more than it said.
    Lies { says: usize, body: Vec<u8> },
    /// The head of all of `body`, the first `after` bytes, and then the connection ends with the rest owed.
    Drops { body: Vec<u8>, after: usize },
    /// The head of all of `body`, the first `after` bytes, nothing for `stall`, and then the rest.
    Stalls { body: Vec<u8>, after: usize, stall: Duration },
    /// The connection ends with nothing said.
    Closes,
}

/// What the server knows of its paths and of the requests that came.
struct Inside {
    /// Each path with the ways it answers, in turn, and how many `GET`s it has had.
    plans: Vec<(String, Vec<Served>, usize)>,
    /// Each request, as its method and its path (`GET /a/b`), in the order it came.
    asked: Vec<String>,
    /// The requests that asked for a range: the path and the first byte that was asked for.
    ranges: Vec<(String, u64)>,
    /// Whether a `HEAD` uses up a way as a `GET` does (`serving_every_request`).
    heads_count: bool,
}

/// A server of files, each by the whole path that is asked for (`/OWNER/NAME/releases/download/TAG/FILE`).
pub struct ReleaseServer {
    port: u16,
    stop: Arc<AtomicBool>,
    inside: Arc<Mutex<Inside>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ReleaseServer {
    /// Starts a server with these files, each as its path and its bytes.
    pub fn start(files: Vec<(String, Vec<u8>)>) -> ReleaseServer {
        ReleaseServer::serving(files.into_iter().map(|(path, bytes)| (path, vec![Served::Whole(bytes)])).collect())
    }

    /// Starts a server whose paths each answer as `Served` says, one way for each `GET` in turn.
    pub fn serving(plans: Vec<(String, Vec<Served>)>) -> ReleaseServer {
        ReleaseServer::build(plans, false)
    }

    /// `serving`, but a `HEAD` uses up a way as a `GET` does: the look at the page of the newest release is a `HEAD`, and a network that is down at its first ask and up at its second is told that way.
    pub fn serving_every_request(plans: Vec<(String, Vec<Served>)>) -> ReleaseServer {
        ReleaseServer::build(plans, true)
    }

    fn build(plans: Vec<(String, Vec<Served>)>, heads_count: bool) -> ReleaseServer {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a port of this computer's own address");
        let port = listener.local_addr().expect("the address it has").port();
        listener.set_nonblocking(true).expect("a listener that does not wait");
        let stop = Arc::new(AtomicBool::new(false));
        let inside = Arc::new(Mutex::new(Inside { plans: plans.into_iter().map(|(path, ways)| (path, ways, 0)).collect(), asked: Vec::new(), ranges: Vec::new(), heads_count }));
        let (stopped, told) = (stop.clone(), inside.clone());
        let thread = std::thread::spawn(move || {
            while !stopped.load(Ordering::SeqCst) {
                match listener.accept() {
                    // A way of answering that waits (`Stalls`) must not hold up the next request: each connection has a thread of its own.
                    Ok((stream, _)) => {
                        let told = told.clone();
                        std::thread::spawn(move || answer(stream, &told));
                    }
                    Err(error) if error.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
                    Err(_) => break,
                }
            }
        });
        ReleaseServer { port, stop, inside, thread: Some(thread) }
    }

    /// The address that the files are asked from, the way `Tools::stand_in` takes it: `http://127.0.0.1:PORT`.
    pub fn origin(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Each request that came, as its method and its path (`GET /a/b`), in the order it came.
    pub fn asked(&self) -> Vec<String> {
        self.inside.lock().map(|inside| inside.asked.clone()).unwrap_or_default()
    }

    /// The requests that asked to go on from a byte (a download that takes up its `.part`): the path and the first byte asked for.
    pub fn ranges(&self) -> Vec<(String, u64)> {
        self.inside.lock().map(|inside| inside.ranges.clone()).unwrap_or_default()
    }
}

impl Drop for ReleaseServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The words of a status line.
fn reason(code: u16) -> &'static str {
    match code {
        200 => "OK",
        206 => "Partial Content",
        302 => "Found",
        403 => "Forbidden",
        404 => "Not Found",
        416 => "Range Not Satisfiable",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Status",
    }
}

/// A head: the status line, the headers and the blank line, with the end of the connection said.
fn head(code: u16, headers: &[(&str, String)]) -> Vec<u8> {
    let mut text = format!("HTTP/1.1 {code} {}\r\n", reason(code));
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str("Connection: close\r\n\r\n");
    text.into_bytes()
}

/// The head and the part of `body` that a request is answered with: all of it, or from the byte that `from` names (`206`, with the range that it is). A byte past the end is `416`.
fn ranged(body: &[u8], from: Option<u64>) -> (Vec<u8>, &[u8]) {
    match from {
        None => (head(200, &[("Content-Length", body.len().to_string())]), body),
        Some(start) if (start as usize) < body.len() => {
            let rest = &body[start as usize..];
            (head(206, &[("Content-Length", rest.len().to_string()), ("Content-Range", format!("bytes {start}-{}/{}", body.len() - 1, body.len()))]), rest)
        }
        Some(_) => (head(416, &[("Content-Length", "0".to_string())]), &[]),
    }
}

/// Reads one request, writes down what it asked for and answers it as its path says.
fn answer(mut stream: TcpStream, inside: &Mutex<Inside>) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut request = Vec::new();
    let mut piece = [0u8; 1024];
    while !request.windows(4).any(|window| window == b"\r\n\r\n") && request.len() < MOST_HEAD {
        match stream.read(&mut piece) {
            Ok(0) | Err(_) => break,
            Ok(count) => request.extend_from_slice(&piece[..count]),
        }
    }
    let text = String::from_utf8_lossy(&request);
    let mut lines = text.lines();
    let mut first = lines.next().unwrap_or("").split_whitespace();
    let (method, path) = (first.next().unwrap_or("").to_string(), first.next().unwrap_or("").to_string());
    let from = lines
        .find_map(|line| line.split_once(':').filter(|(name, _)| name.trim().eq_ignore_ascii_case("range")).map(|(_, value)| value.trim().to_string()))
        .and_then(|range| range.strip_prefix("bytes=").and_then(|rest| rest.split('-').next().and_then(|start| start.parse::<u64>().ok())));
    let served = {
        let Ok(mut inside) = inside.lock() else { return };
        inside.asked.push(format!("{method} {path}"));
        if let Some(start) = from {
            inside.ranges.push((path.clone(), start));
        }
        let counts_heads = inside.heads_count;
        let found = inside.plans.iter_mut().find(|(name, _, _)| *name == path);
        found.and_then(|(_, ways, gets)| {
            let served = ways.get((*gets).min(ways.len().saturating_sub(1))).cloned();
            // A `HEAD` is told what the next `GET` will say and does not use it up, unless the server counts every request.
            if method == "GET" || counts_heads {
                *gets += 1;
            }
            served
        })
    };
    let head_only = method == "HEAD";
    let Some(served) = served else {
        let _ = stream.write_all(&head(404, &[("Content-Length", "0".to_string())]));
        return;
    };
    match served {
        Served::Closes => {}
        Served::Status(code, headers) => {
            let mut headers = headers;
            headers.push(("Content-Length", "0".to_string()));
            let _ = stream.write_all(&head(code, &headers));
        }
        Served::Redirect(to) => {
            let _ = stream.write_all(&head(302, &[("Location", to), ("Content-Length", "0".to_string())]));
        }
        Served::Page(body) => {
            let mut reply = head(200, &[("Content-Type", "text/html".to_string()), ("Content-Length", body.len().to_string())]);
            if !head_only {
                reply.extend_from_slice(&body);
            }
            let _ = stream.write_all(&reply);
        }
        Served::Whole(body) => {
            let (mut reply, rest) = ranged(&body, from);
            if !head_only {
                reply.extend_from_slice(rest);
            }
            let _ = stream.write_all(&reply);
        }
        Served::Lies { says, body } => {
            let mut reply = head(200, &[("Content-Length", says.to_string())]);
            if !head_only {
                reply.extend_from_slice(&body);
            }
            let _ = stream.write_all(&reply);
        }
        Served::Drops { body, after } => {
            let (mut reply, rest) = ranged(&body, from);
            if !head_only {
                reply.extend_from_slice(&rest[..after.min(rest.len())]);
            }
            let _ = stream.write_all(&reply);
        }
        Served::Stalls { body, after, stall } => {
            let (mut reply, rest) = ranged(&body, from);
            let cut = if head_only { 0 } else { after.min(rest.len()) };
            reply.extend_from_slice(&rest[..cut]);
            let _ = stream.write_all(&reply);
            let _ = stream.flush();
            if !head_only {
                std::thread::sleep(stall);
                let _ = stream.write_all(&rest[cut..]);
            }
        }
    }
    let _ = stream.flush();
}
