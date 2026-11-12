//! A server of the test's own that stands for GitHub's page of a release (build238): it answers `HEAD` and `GET` for the files it was given, on this computer's own
//! address (`127.0.0.1`, a port that the system chose), and `404` for any other path. The real `curl` can ask it, which no script that stands in for `curl` can
//! say it did, and nothing leaves the computer: the thread of the server is the test's own and ends when the value is dropped.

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

/// A server of files, each by the whole path that is asked for (`/OWNER/NAME/releases/download/TAG/FILE`).
pub struct ReleaseServer {
    port: u16,
    stop: Arc<AtomicBool>,
    asked: Arc<Mutex<Vec<String>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ReleaseServer {
    /// Starts a server with these files, each as its path and its bytes.
    pub fn start(files: Vec<(String, Vec<u8>)>) -> ReleaseServer {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a port of this computer's own address");
        let port = listener.local_addr().expect("the address it has").port();
        listener.set_nonblocking(true).expect("a listener that does not wait");
        let stop = Arc::new(AtomicBool::new(false));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (stopped, told) = (stop.clone(), asked.clone());
        let thread = std::thread::spawn(move || {
            while !stopped.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => answer(stream, &files, &told),
                    Err(error) if error.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
                    Err(_) => break,
                }
            }
        });
        ReleaseServer { port, stop, asked, thread: Some(thread) }
    }

    /// The address that the files are asked from, the way `Tools::stand_in` takes it: `http://127.0.0.1:PORT`.
    pub fn origin(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Each request that came, as its method and its path (`GET /a/b`), in the order it came.
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().map(|asked| asked.clone()).unwrap_or_default()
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

/// Reads one request, writes down what it asked for and answers it: the file with its length (and its bytes for a `GET`), or `404`.
fn answer(mut stream: TcpStream, files: &[(String, Vec<u8>)], asked: &Mutex<Vec<String>>) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut head = Vec::new();
    let mut piece = [0u8; 1024];
    while !head.windows(4).any(|window| window == b"\r\n\r\n") && head.len() < MOST_HEAD {
        match stream.read(&mut piece) {
            Ok(0) | Err(_) => break,
            Ok(count) => head.extend_from_slice(&piece[..count]),
        }
    }
    let text = String::from_utf8_lossy(&head);
    let mut line = text.lines().next().unwrap_or("").split_whitespace();
    let (method, path) = (line.next().unwrap_or(""), line.next().unwrap_or(""));
    if let Ok(mut asked) = asked.lock() {
        asked.push(format!("{method} {path}"));
    }
    let found = files.iter().find(|(name, _)| name == path).map(|(_, bytes)| bytes);
    let reply = match found {
        Some(bytes) => {
            let mut reply = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).into_bytes();
            if method == "GET" {
                reply.extend_from_slice(bytes);
            }
            reply
        }
        None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
    };
    let _ = stream.write_all(&reply);
    let _ = stream.flush();
}
