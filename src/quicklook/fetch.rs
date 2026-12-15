//! The page or the file behind a web address, saved in a folder of its own so that Quick Look can show it (`quicklook`; the key and the menu's `Quick Look` line over an address).
//!
//! A person asks for these bytes: they point at an address on a Terminal's screen and press the key or choose the line, so one address is fetched for one ask, and never one that only
//! a program's output named (the key over plain text still shows the files of the screen and no address). The fetch is the system's own `curl`, as the window's other fetches are
//! (Cursio has no client of its own): http and https only, also after a redirect, `-q` first so that no `.curlrc` of the person's puts a login, a header or a cookie on the way, a
//! size and a time that are at most what a look needs, and `Cursio` as the name it gives. What comes is only ever drawn by the system's panel, in a process of its own; nothing here reads it.

use std::ffi::{OsStr, OsString};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// The most bytes that a look takes: a page, a picture or a document, not a disk image.
pub const MOST_BYTES: u64 = 25 * 1024 * 1024;

/// The longest that a fetch may last, in seconds.
pub const MOST_SECONDS: u64 = 30;

/// What a fetch came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetched {
    /// The page is saved in this file, named so that the panel knows what it is.
    File(PathBuf),
    /// The host said no with this number (`404`, `403`, `500` ...).
    Refused(u16),
    /// The page is bigger than `MOST_BYTES`.
    TooBig,
    /// The host did not finish in `MOST_SECONDS`.
    TooSlow,
    /// A press asked it to stop (`cancel`).
    Stopped,
    /// It did not come, and nothing more is known: no network, no host of that name, no `curl`, no folder to save in.
    Failed,
}

/// Whether a fetch is running now, and whether the one that runs was asked to stop.
static RUNNING: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);

/// Asks the fetch that is running to stop, and says whether there was one: the key pressed again while a page is coming stops it, as it puts away a panel that is up.
pub fn cancel() -> bool {
    let running = RUNNING.load(Ordering::SeqCst);
    if running {
        STOP.store(true, Ordering::SeqCst);
    }
    running
}

/// Marks a fetch as running for as long as it lives, whichever way the fetch ends.
struct Running;

impl Running {
    fn begin() -> Running {
        STOP.store(false, Ordering::SeqCst);
        RUNNING.store(true, Ordering::SeqCst);
        Running
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::SeqCst);
    }
}

/// The folder of the page that was saved last: the next fetch takes it away, so that no more than that one page stays (the panel of a page before has it open only while the person looks).
static LAST: Mutex<Option<PathBuf>> = Mutex::new(None);

/// A new folder for the page that is to be saved: made by `mkdir` with mode 0700 under a name that no other account can have made first (`atomic_file::fresh_private_folder`; a name of the
/// process number alone can be taken beforehand in a temporary folder that is shared, and the page would be saved where that account says), the folder of the page before taken away.
pub(crate) fn fresh_folder() -> Option<PathBuf> {
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(old) = last.take() {
        let _ = std::fs::remove_dir_all(old);
    }
    let made = crate::atomic_file::fresh_private_folder(&std::env::temp_dir(), "cursio-quick-look").ok()?;
    *last = Some(made.clone());
    Some(made)
}

/// The page behind `address`, saved so that the panel can show it. Blocks until it is there, fails or is stopped: it is run off the window's thread.
pub fn fetch(address: &str) -> Fetched {
    let _running = Running::begin();
    let Some(into) = fresh_folder() else { return Fetched::Failed };
    fetch_with(crate::agents::on_path("curl").as_os_str(), address, &into, &STOP)
}

/// `fetch` with the program, the folder (one that is there and is the fetch's alone) and the flag that stops it given, so that a test stands in for the program and no key pressed in another
/// test can stop it.
pub(crate) fn fetch_with(program: &OsStr, address: &str, into: &Path, stop: &AtomicBool) -> Fetched {
    if !crate::chat_offer::looks_like_url(address) || !into.is_dir() {
        return Fetched::Failed;
    }
    let got = run(program, address, into, stop);
    // Only a page that came is kept. What a fetch that did not come wrote before it ended (the part of a page, up to `MOST_BYTES`) goes now, and not when the next fetch takes the folder away.
    if !matches!(got, Fetched::File(_)) {
        let _ = std::fs::remove_dir_all(into);
    }
    got
}

fn run(program: &OsStr, address: &str, into: &Path, stop: &AtomicBool) -> Fetched {
    let raw = into.join("download");
    let started = crate::os_exec::command(program).args(words(&raw)).arg("--").arg(address).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = started else {
        return Fetched::Failed;
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if stop.load(Ordering::SeqCst) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_dir_all(into);
                return Fetched::Stopped;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(40)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Fetched::Failed;
            }
        }
    };
    let mut said = Vec::new();
    if let Some(out) = child.stdout.take() {
        let _ = out.take(1024).read_to_end(&mut said);
    }
    let said = String::from_utf8_lossy(&said);
    let mut lines = said.lines();
    let number: u16 = lines.next().and_then(|line| line.trim().parse().ok()).unwrap_or(0);
    let kind = lines.next().unwrap_or("").trim();
    match status.code() {
        Some(0) => {}
        // `--max-filesize` and `--max-time`: what curl says when the page is too big or slow.
        Some(63) => return Fetched::TooBig,
        Some(28) => return Fetched::TooSlow,
        _ if number >= 400 => return Fetched::Refused(number),
        _ => return Fetched::Failed,
    }
    let size = std::fs::metadata(&raw).map_or(0, |meta| meta.len());
    if size > MOST_BYTES {
        let _ = std::fs::remove_dir_all(into);
        return Fetched::TooBig;
    }
    if size == 0 {
        return Fetched::Failed;
    }
    let named = into.join(saved_name(address, kind));
    match crate::os_fs::rename_over(&raw, &named) {
        Ok(()) => Fetched::File(named),
        Err(_) => Fetched::Failed,
    }
}

/// The words of the command line before the address, which `fetch_with` ends with `--` and the address, so that nothing in it is read as an option and no shell reads it. `-q` is the first
/// word, as it is the switch that turns the person's own `.curlrc` off only there; no word gives a login, a header or a cookie, and `--fail` makes a page that was refused leave nothing to show.
fn words(to: &Path) -> Vec<OsString> {
    let (seconds, bytes) = (MOST_SECONDS.to_string(), MOST_BYTES.to_string());
    Words::default()
        .args(["-q", "--silent", "--fail", "--globoff", "--location"])
        .args(["--max-redirs", "5", "--connect-timeout", "10"])
        .arg("--max-time")
        .arg(seconds)
        .arg("--max-filesize")
        .arg(bytes)
        .args(["--proto", "=http,https", "--proto-redir", "=http,https"])
        .args(["--user-agent", "Cursio"])
        .args(["--write-out", "%{http_code}\\n%{content_type}"])
        .arg("--output")
        .arg(to)
        .0
}

/// The words of a command line, put one after another.
#[derive(Default)]
struct Words(Vec<OsString>);

impl Words {
    fn arg(mut self, word: impl AsRef<OsStr>) -> Words {
        self.0.push(word.as_ref().to_os_string());
        self
    }

    fn args<const N: usize>(mut self, words: [&str; N]) -> Words {
        self.0.extend(words.map(OsString::from));
        self
    }
}

/// The name that the saved page has. The panel tells what a file is by the end of its name, and an address often has none (`https://example.com/docs`), so the end is the one that
/// goes with the kind that the host said (`kind`, the answer's `Content-Type`) where it is one that the panel draws, else the one that the address ends with, and else `txt`. The first
/// part is the last part of the address's path, or its host where there is none, cut to letters, digits, `-` and `_` and to forty of them.
pub fn saved_name(address: &str, kind: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let path = path.split(['?', '#']).next().unwrap_or("");
    let last = path.rsplit('/').find(|part| !part.is_empty()).unwrap_or("");
    let (stem, ends) = match last.rsplit_once('.') {
        Some((stem, ends)) if !stem.is_empty() && (1..=5).contains(&ends.len()) && ends.chars().all(|ch| ch.is_ascii_alphanumeric()) => (stem, Some(ends.to_ascii_lowercase())),
        _ => (last, None),
    };
    let host = host.rsplit('@').next().unwrap_or(host).split(':').next().unwrap_or(host);
    let first = plain(if stem.is_empty() { host } else { stem });
    let ends = end_of_kind(kind).map(str::to_string).or(ends).unwrap_or_else(|| "txt".to_string());
    format!("{first}.{ends}")
}

/// `text` as the first part of a name: anything that is not a letter, a digit, `-` or `_` is a `-`, runs of them are one, none stands at either end, and no more than forty chars; `page`
/// where nothing is left.
fn plain(text: &str) -> String {
    let mut name = String::new();
    for ch in text.chars() {
        let ch = if ch.is_ascii_alphanumeric() || ch == '_' { ch } else { '-' };
        if ch == '-' && (name.is_empty() || name.ends_with('-')) {
            continue;
        }
        name.push(ch);
    }
    let name = name.trim_end_matches('-');
    let name = name.get(..name.len().min(40)).unwrap_or(name).trim_end_matches('-');
    if name.is_empty() { "page".to_string() } else { name.to_string() }
}

/// The end of a name for a kind that a host says (`text/html; charset=utf-8`), for the kinds that the panel draws and a person looks at: a page, a document, a picture, a table, a
/// recording. None for a kind that says nothing of what the bytes are (`application/octet-stream`).
fn end_of_kind(kind: &str) -> Option<&'static str> {
    let kind = kind.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    Some(match kind.as_str() {
        "text/html" | "application/xhtml+xml" => "html",
        "application/pdf" => "pdf",
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        "image/tiff" => "tiff",
        "image/bmp" => "bmp",
        "image/heic" => "heic",
        "application/json" => "json",
        "text/markdown" => "md",
        "text/csv" => "csv",
        "text/xml" | "application/xml" => "xml",
        "video/mp4" => "mp4",
        "video/quicktime" => "mov",
        "audio/mpeg" => "mp3",
        "audio/mp4" | "audio/aac" => "m4a",
        "audio/wav" | "audio/x-wav" => "wav",
        other if other.starts_with("text/") => "txt",
        _ => return None,
    })
}
