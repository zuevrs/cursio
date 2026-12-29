//! A browser for agents. `cursio browser open example.com`, `cursio browser
//! snapshot`, `cursio browser click 3`: a Chromium that is run for them, with a
//! profile of its own (so that nothing of the user's own browser is in it, or
//! at risk), and driven over the Chrome DevTools Protocol on a pair of pipes
//! (not a port that anything on the computer could connect to).
//!
//! What an agent reads of a page is not its HTML but its accessibility tree,
//! as a few lines of text: what a person would see, with a number on each
//! thing that can be clicked or typed in. It is what the browser itself has
//! worked out of the page, so no script is run in the page to get it.
//!
//! The browser is run by a process of its own (`cursio browser --host`) that
//! stays until it is stopped, or has been left alone for a while; the commands
//! are one-off processes that tell it what to do over a socket that only this
//! user can use, so that an agent's commands may come from anywhere.
//!
//! A person can look at the same page: a window opens a view (`stream`, `viewer`), which is a
//! connection that stays, and gets pictures of the page and sends back what the person does in
//! them. The agent's commands go on working while it is open.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(unix)]
use std::os::fd::{FromRawFd, RawFd};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
#[cfg(unix)]
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config;
// Where the standard library has no Unix socket the same name is the loopback socket with a key (`os_socket`).
#[cfg(windows)]
use crate::os_socket::Stream as UnixStream;

pub mod annotate;
mod standing;
pub mod stream;
pub mod viewer;
mod win;
pub mod profile;

pub use standing::{Standing, place_of, standing};
#[allow(unused_imports)]
pub use standing::Found;
#[allow(unused_imports)]
pub use standing::{CHROME_PAGE, installed};
#[cfg(test)]
pub use standing::WINDOWS_BROWSER_PORTED;

// ---- the DevTools protocol on a pair of pipes ----------------------------------------

/// Something the browser says on its own: a page loaded, a dialog opened.
#[derive(Debug, Clone)]
pub struct Event {
    pub method: String,
    pub params: Value,
    pub session: Option<String>,
}

/// Messages are JSON, each ended by a zero byte. This cuts what is read into
/// them, whatever way it comes in pieces.
#[derive(Default)]
pub struct Splitter {
    pending: Vec<u8>,
}

impl Splitter {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut messages = Vec::new();
        for &byte in bytes {
            if byte == 0 {
                if !self.pending.is_empty() {
                    messages.push(std::mem::take(&mut self.pending));
                }
            } else {
                self.pending.push(byte);
            }
        }
        messages
    }
}

type Waiting = Arc<Mutex<HashMap<u64, mpsc::Sender<Result<Value, String>>>>>;
type Listeners = Arc<Mutex<Vec<(u64, mpsc::Sender<Event>)>>>;

/// The conversation with a browser: calls that are answered, and the news.
pub struct Cdp {
    out: Mutex<std::fs::File>,
    next: AtomicU64,
    waiting: Waiting,
    listeners: Listeners,
    /// Collected once on the reading thread, even with no view or several views.
    diagnostics: Arc<Mutex<viewer::Diagnostics>>,
    gone: Arc<AtomicBool>,
}

const CALL_WITHIN: Duration = Duration::from_secs(30);

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The lock of `mutex`, waited for until `within` is over: none when somebody still holds it by then.
fn lock_within<T>(mutex: &Mutex<T>, within: Duration) -> Option<std::sync::MutexGuard<'_, T>> {
    let until = Instant::now() + within;
    loop {
        match mutex.try_lock() {
            Ok(guard) => return Some(guard),
            Err(std::sync::TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => {}
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

impl Cdp {
    /// Starts reading from the browser. `to` is where it is written to, `from`
    /// where it is read.
    pub fn new(to: std::fs::File, from: std::fs::File) -> Arc<Cdp> {
        let cdp = Arc::new(Cdp {
            out: Mutex::new(to),
            next: AtomicU64::new(0),
            waiting: Arc::new(Mutex::new(HashMap::new())),
            listeners: Arc::new(Mutex::new(Vec::new())),
            diagnostics: Arc::default(),
            gone: Arc::new(AtomicBool::new(false)),
        });
        let waiting = cdp.waiting.clone();
        let listeners = cdp.listeners.clone();
        let diagnostics = cdp.diagnostics.clone();
        let gone = cdp.gone.clone();
        std::thread::spawn(move || {
            let mut from = from;
            let mut splitter = Splitter::default();
            let mut buffer = vec![0_u8; 1 << 16];
            loop {
                let got = match from.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(got) => got,
                };
                for message in splitter.feed(&buffer[..got]) {
                    let Ok(value) = serde_json::from_slice::<Value>(&message) else {
                        continue;
                    };
                    route(value, &waiting, &listeners, &diagnostics);
                }
            }
            gone.store(true, Ordering::SeqCst);
            // Whoever waits for an answer is told there will not be one.
            for (_, waiter) in lock(&waiting).drain() {
                let _ = waiter.send(Err("the browser ended".to_string()));
            }
            lock(&listeners).clear();
        });
        cdp
    }

    pub fn gone(&self) -> bool {
        self.gone.load(Ordering::SeqCst)
    }

    pub fn mark_gone(&self) {
        self.gone.store(true, Ordering::SeqCst);
        for (_, waiter) in lock(&self.waiting).drain() {
            let _ = waiter.send(Err("the browser ended".to_string()));
        }
        lock(&self.listeners).clear();
    }

    /// News, from now on.
    pub fn listen(&self) -> mpsc::Receiver<Event> {
        self.listen_id().1
    }

    /// News, from now on, with an id so the caller can stop listening without waiting for another event.
    pub fn listen_id(&self) -> (u64, mpsc::Receiver<Event>) {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = mpsc::channel();
        lock(&self.listeners).push((id, tx));
        (id, rx)
    }

    /// Removes a listener added by `listen_id`, closing its channel at once.
    pub fn unlisten(&self, id: u64) {
        lock(&self.listeners).retain(|(entry_id, _)| *entry_id != id);
    }

    #[cfg(test)]
    #[cfg(unix)]
    pub fn listener_count(&self) -> usize {
        lock(&self.listeners).len()
    }

    pub fn call(&self, session: Option<&str>, method: &str, params: Value) -> Result<Value, String> {
        self.call_within(session, method, params, CALL_WITHIN)
    }

    pub fn call_within(
        &self,
        session: Option<&str>,
        method: &str,
        params: Value,
        within: Duration,
    ) -> Result<Value, String> {
        if self.gone() {
            return Err("the browser ended".to_string());
        }
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = mpsc::channel();
        lock(&self.waiting).insert(id, tx);
        let mut message = json!({"id": id, "method": method, "params": params});
        if let Some(session) = session {
            message["sessionId"] = json!(session);
        }
        let mut bytes = serde_json::to_vec(&message).map_err(|error| error.to_string())?;
        bytes.push(0);
        if let Err(error) = lock(&self.out).write_all(&bytes) {
            lock(&self.waiting).remove(&id);
            return Err(format!("cannot talk to the browser: {}", crate::io_words::why(&error)));
        }
        match rx.recv_timeout(within) {
            Ok(answer) => answer,
            Err(RecvTimeoutError::Timeout) => {
                lock(&self.waiting).remove(&id);
                Err(format!("{method}: no answer in {} seconds", within.as_secs()))
            }
            Err(RecvTimeoutError::Disconnected) => Err("the browser ended".to_string()),
        }
    }
}

/// What a message from the browser is for.
fn route(mut value: Value, waiting: &Waiting, listeners: &Listeners, diagnostics: &Mutex<viewer::Diagnostics>) {
    if let Some(id) = value.get("id").and_then(Value::as_u64) {
        let answer = match value.get("error") {
            Some(error) => Err(error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("the browser refused")
                .to_string()),
            None => Ok(value.get("result").cloned().unwrap_or(Value::Null)),
        };
        if let Some(waiter) = lock(waiting).remove(&id) {
            let _ = waiter.send(answer);
        }
        return;
    }
    let Some(method) = value.get("method").and_then(Value::as_str) else {
        return;
    };
    let event = Event {
        method: method.to_string(),
        params: value.get_mut("params").map(Value::take).unwrap_or(Value::Null),
        session: value.get("sessionId").and_then(Value::as_str).map(str::to_string),
    };
    // Network events can carry cookies, headers and bodies. Never copy them into the listeners' queues.
    match event.method.as_str() {
        "Network.requestWillBeSent" | "Network.responseReceived" | "Network.loadingFailed" | "Network.loadingFinished"
        | "Log.entryAdded" | "Runtime.exceptionThrown" | "Runtime.consoleAPICalled" => {
            lock(diagnostics).observe(&event);
            return;
        }
        method if method.starts_with("Network.") => return,
        "Page.frameNavigated" | "Page.navigatedWithinDocument" | "Target.detachedFromTarget" | "Target.targetDestroyed" => {
            lock(diagnostics).observe(&event);
        }
        _ => {}
    }
    // Those who stopped listening are forgotten.
    lock(listeners).retain(|(_, listener)| listener.send(event.clone()).is_ok());
}

// ---- the browser ------------------------------------------------------------------------

/// Writes a screenshot either to the caller's chosen `out` path or into `default_dir` after checking that `default_dir` is a
/// directory owned by `uid` with mode `0700`. The file itself is created with `create_new` and mode `0600`. The default folder is
/// held to `kept_pictures::MOST_TEMP_BYTES`.
fn save_shot_to(out: Option<&str>, default_dir: &Path, uid: u32, stamp: u128, bytes: &[u8]) -> Result<PathBuf, String> {
    save_shot_within(out, default_dir, uid, stamp, bytes, crate::kept_pictures::MOST_TEMP_BYTES)
}

/// `save_shot_to` with the weight that the default folder may have as an argument. The folder is in the system's temporary files, which a
/// Windows does not clear by itself, so each shot that is made there takes the place of the one that was made longest ago once the folder
/// weighs more than `most` (a path that the caller chose with `out` is theirs, and is never taken away).
fn save_shot_within(out: Option<&str>, default_dir: &Path, uid: u32, stamp: u128, bytes: &[u8], most: u64) -> Result<PathBuf, String> {
    use crate::os_fs::{DirBuilderExt, OpenOptionsExt};

    if let Some(given) = out {
        let path = PathBuf::from(given);
        let removed = std::fs::remove_file(&path);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .map_err(|error| {
                // A file that is there and was not taken away (another program has it open) is said as that, not as being there already.
                let error = match removed {
                    Err(gone) if error.kind() == std::io::ErrorKind::AlreadyExists && gone.kind() != std::io::ErrorKind::NotFound && !path.is_dir() => gone,
                    _ => error,
                };
                format!("{}: {}", path.display(), crate::io_words::why(&error))
            })?;
        file.write_all(bytes).map_err(|error| format!("{}: {}", path.display(), crate::io_words::why(&error)))?;
        return Ok(path);
    }

    // Only for this user: what is on a page may be private, and `/tmp` is shared.
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(default_dir)
        .map_err(|error| format!("{}: {}", default_dir.display(), crate::io_words::why(&error)))?;
    let folder = std::fs::symlink_metadata(default_dir).map_err(|error| format!("{}: {}", default_dir.display(), crate::io_words::why(&error)))?;
    if !crate::os_fs::is_private_folder_of(&folder, uid) {
        return Err(format!("{}: the folder for browser pictures is not the user's alone", default_dir.display()));
    }
    for attempt in 0..1000_u32 {
        let name = if attempt == 0 {
            format!("shot-{stamp}.png")
        } else {
            format!("shot-{stamp}-{attempt}.png")
        };
        let path = default_dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
            Ok(mut file) => {
                file.write_all(bytes).map_err(|error| format!("{}: {}", path.display(), crate::io_words::why(&error)))?;
                drop(file);
                crate::kept_pictures::held_to(&path, default_dir, most);
                return Ok(path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("{}: {}", path.display(), crate::io_words::why(&error))),
        }
    }
    Err(format!("{}: could not make a fresh screenshot file", default_dir.display()))
}

/// Where a picture of a page is kept when no path was asked for: who the folder must belong to, the folder, and the time that
/// the name of the file is made of.
fn shot_place() -> (u32, PathBuf, u128) {
    let uid = crate::os_fs::effective_user();
    let dir = std::env::temp_dir().join(format!("cursio-browser-{uid}"));
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_millis()).unwrap_or(0);
    (uid, dir, stamp)
}

/// Keeps a picture that a window made of a part of the page (the Area button of the browser) where `cursio browser shot` keeps
/// its own: in a folder that is the user's alone, since what is on a page may be private. The path comes back.
pub fn keep_picture(png: &[u8]) -> Result<PathBuf, String> {
    let (uid, dir, stamp) = shot_place();
    save_shot_to(None, &dir, uid, stamp, png)
}

/// Makes a relative `-o` path absolute against `cwd` in the CLI client so the `--host` daemon writes where the caller asked, not
/// in the daemon's own working directory.
fn resolve_shot_out(out: Option<String>, cwd: Option<&Path>) -> Option<String> {
    let out = out?;
    let path = Path::new(&out);
    if path.is_absolute() {
        return Some(out);
    }
    match cwd {
        Some(cwd) => Some(cwd.join(path).to_string_lossy().into_owned()),
        None => Some(out),
    }
}

/// The Chromium apps of a Mac that the browser can run, as their `.app` folders are named, in the order they are looked for. This is
/// the one list of them: the card in Settings and the panel ask `standing` and `installed`, they keep none of their own.
const MAC_APPS: &[&str] = &[
    "Google Chrome",
    "Google Chrome Canary",
    "Chromium",
    "Google Chrome for Testing",
    "Brave Browser",
    "Microsoft Edge",
    "Arc",
    "Dia",
    "Vivaldi",
    "Thorium",
    "Helium",
];

/// The programs of other systems, as `PATH` is searched for them in this order, each with what a person calls it.
const PROGRAMS: &[(&str, &str)] = &[
    ("google-chrome", "Google Chrome"),
    ("google-chrome-stable", "Google Chrome"),
    ("chromium", "Chromium"),
    ("chromium-browser", "Chromium"),
    ("microsoft-edge", "Microsoft Edge"),
    ("brave-browser", "Brave"),
];

/// Where a Chromium may be, for the environment it is given (what the config's `browser_path`, `CURSIO_BROWSER`, `HOME` and `PATH` say,
/// whether this is a Mac, and what a Windows says of where a browser is, `None` anywhere else), in the order it is looked for, so that the
/// order can be tested without changing the environment of a process that other tests are running in. Whether there is one is `standing`'s
/// to say.
fn candidates_in(
    chosen: Option<&str>,
    named: Option<std::ffi::OsString>,
    home: Option<&Path>,
    path: Option<&std::ffi::OsStr>,
    mac: bool,
    windows: Option<&win::Places>,
) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    // A browser that a person named is the one place, whatever else is installed: the config's `browser_path` first, then `CURSIO_BROWSER`.
    if let Some(person) = standing::person_named(chosen, named, home) {
        paths.push(standing::program_of(&person, mac).unwrap_or(person));
        return paths;
    }
    // Windows has its own folders, its own names (with the ending) and a registry, and none of the names of the other systems: its order is told in `win`.
    if let Some(places) = windows {
        return win::candidates(places, path);
    }
    if mac {
        for app in MAC_APPS {
            let relative = format!("{app}.app/Contents/MacOS/{app}");
            paths.push(Path::new("/Applications").join(&relative));
            if let Some(home) = home {
                paths.push(home.join("Applications").join(&relative));
            }
        }
    }
    for (name, _) in PROGRAMS {
        if let Some(path) = path {
            for dir in crate::agents::path_dirs(path) {
                paths.push(dir.join(name));
            }
        }
    }
    // Last, what a tool downloaded for itself: a Mac that has no browser in its Applications and none by name may still have
    // the one that Puppeteer or Playwright fetched.
    if let Some(home) = home.filter(|_| mac) {
        paths.extend(downloaded_browsers(home));
    }
    paths
}

/// The Chromiums that Puppeteer and Playwright keep in `home`, newest first. They keep one folder for each version and one
/// for the platform in it (`chrome/mac_arm-131.0.6778.204/chrome-mac-arm64/...`), so a program is at
/// `<root>/<version>/<platform>/<program>`; a download that did not finish has no program there and is passed over.
fn downloaded_browsers(home: &Path) -> Vec<PathBuf> {
    const TESTING: &str = "Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing";
    let mut found = Vec::new();
    for (root, begins, program) in [
        (".cache/puppeteer/chrome", "", TESTING),
        (".cache/puppeteer/chrome-headless-shell", "", "chrome-headless-shell"),
        ("Library/Caches/ms-playwright", "chromium-", TESTING),
    ] {
        let root = home.join(root);
        for version in names_newest_first(&root).into_iter().filter(|name| name.starts_with(begins)) {
            for platform in names_newest_first(&root.join(&version)) {
                let program = root.join(&version).join(platform).join(program);
                if program.is_file() {
                    found.push(program);
                }
            }
        }
    }
    found
}

/// What is in the folder `dir`, newest version first. A version is the numbers in a name (`mac_arm-131.0.6778.204` is 131, 0,
/// 6778, 204): as words, 9 would come after 131.
fn names_newest_first(dir: &Path) -> Vec<String> {
    fn version(name: &str) -> Vec<u64> {
        name.split(|ch: char| !ch.is_ascii_digit()).filter(|run| !run.is_empty()).map(|run| run.parse().unwrap_or(u64::MAX)).collect()
    }
    let mut names: Vec<String> = match std::fs::read_dir(dir) {
        Ok(entries) => entries.flatten().filter_map(|entry| entry.file_name().into_string().ok()).collect(),
        Err(_) => Vec::new(),
    };
    names.sort_by(|a, b| version(b).cmp(&version(a)).then_with(|| b.cmp(a)));
    names
}

/// The browser of the agents that has no name of its own: what `cursio browser` runs when it is not told another.
pub const DEFAULT_PROFILE: &str = "default";

/// Whether the process that has the browser of `profile` answers.
pub fn running(profile: &str) -> bool {
    send(profile, &Cmd::Ping).is_ok()
}

/// Has the browser of `profile` running, starting it if it is not. It may take a while: not for the thread of a window.
pub fn start(profile: &str) -> Result<(), String> {
    ensure(profile, false, 30.0)
}

/// `start`, giving up when the browser has not answered within `within`: the test of the card in Settings waits a few seconds, a command of an
/// agent a minute. A browser that was started and did not answer in time is put away, so that a test that gave up leaves none behind it.
/// It is built where the card is, and not in a test: a test of a window never starts a browser.
#[cfg(not(test))]
pub fn start_within(profile: &str, within: Duration) -> Result<(), String> {
    ensure_within(profile, false, 30.0, within)
}

/// What the browser of `profile` says it is (`Chrome/131.0.6778.204`), asked of the process that has it: how a person is told that it works.
#[cfg(not(test))]
pub fn product(profile: &str) -> Result<String, String> {
    let answer = send(profile, &Cmd::Status).map_err(|error| format!("the browser did not answer: {}", crate::io_words::why(&error)))?;
    product_of(answer)
}

/// What a person is told by the answer of `status`: which browser it is; that it works, without saying which, when it is at work for an agent (`BUSY`); or why it does not.
fn product_of(answer: Answer) -> Result<String, String> {
    if answer.ok {
        Ok(product_in(&answer.text).to_string())
    } else if answer.text.starts_with(BUSY) {
        Ok(String::new())
    } else {
        Err(answer.text)
    }
}

/// The product at the head of the line that `status` gives: `Chrome/131.0.6778.204`, and then the profile, the process and the tabs.
fn product_in(status: &str) -> &str {
    status.split(" \u{b7} ").next().unwrap_or(status)
}

/// When an agent last opened a page in the browser of `profile`, as the host wrote it down: a window that is told so shows the
/// browser by itself. It is a file with nothing in it that is touched, which is a thing a window can look at often at no cost.
pub fn opened_at(profile: &str) -> Option<std::time::SystemTime> {
    std::fs::metadata(data_for(profile).join("opened")).and_then(|meta| meta.modified()).ok()
}

/// The folder that keeps the browser of a profile: below `browser`, and named by the name of the profile with the letters that a folder name cannot be trusted with changed to `_`. A name that
/// was changed has the first eight letters of the hash of the name as it was written after them, for `a b` and `a_b`, or two words of an alphabet that is not Latin, would be one folder with one
/// set of logins. A name that is safe already is its own folder, as it always was (the name of no profile is safe and empty).
fn data_for(profile: &str) -> PathBuf {
    let safe: String = profile
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '_' })
        .collect();
    let folder = if safe == profile && !safe.is_empty() { safe } else { format!("{safe}-{}", &crate::sha256::hex(profile.as_bytes())[..8]) };
    config::data_dir().join("browser").join(folder)
}

fn socket_for(profile: &str) -> PathBuf {
    data_for(profile).join("host.sock")
}

/// A browser left running when its host died keeps the profile locked: `SingletonLock` is a link named `host-pid`. Chromium never
/// ends the process named in it, and neither does this unless that process was started for this very profile: process numbers are
/// reused within minutes, and a lock can be days old, so the number alone is not proof of anything.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
fn clean_stale_profile_lock(dir: &Path) {
    let lock_path = dir.join("SingletonLock");
    if let Ok(target) = std::fs::read_link(&lock_path)
        && let Some(text) = target.to_str()
        && let Some((_, pid_str)) = text.rsplit_once('-')
        && let Ok(pid) = pid_str.parse::<i32>()
        && pid > 1
        && was_started_for(pid, dir)
    {
        // Asks an orphaned browser that is known to hold this profile to end, and ends it if it does not.
        let _ = crate::os_process::terminate(pid);
        for _ in 0..20 {
            if !crate::os_process::is_alive(pid) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if crate::os_process::is_alive(pid) {
            let _ = crate::os_process::kill_hard(pid);
        }
    }
    for name in ["SingletonLock", "SingletonSocket", "SingletonCookie"] {
        let _ = std::fs::remove_file(dir.join(name));
    }
}

/// Whether the process `pid` runs with this profile folder as its `--user-data-dir`: the flag is one of its arguments, exactly as
/// `launch` gives it. A process whose arguments cannot be read (it is gone, or is another user's, or this process is confined)
/// is not taken for it.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
fn was_started_for(pid: i32, dir: &Path) -> bool {
    let flag = format!("--user-data-dir={}", dir.display());
    arguments_of(pid).is_some_and(|words| words.contains(&flag))
}

/// The program name and arguments of the process `pid`, as the kernel keeps them: asked of the kernel itself, not of `ps`, which a
/// confined process (the gate's sandbox, a sandboxed coding agent) is not allowed to run, and which cuts its lines at 80 columns.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
fn arguments_of(pid: i32) -> Option<Vec<String>> {
    #[cfg(target_os = "macos")]
    {
        let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
        let mut size: libc::size_t = 0;
        // SAFETY: asks the kernel how large the arguments of the process are, and then for them, into a buffer of that size.
        let bytes = unsafe {
            if libc::sysctl(mib.as_mut_ptr(), 3, std::ptr::null_mut(), &mut size, std::ptr::null_mut(), 0) != 0 || size < 8 {
                return None;
            }
            let mut bytes = vec![0u8; size];
            if libc::sysctl(mib.as_mut_ptr(), 3, bytes.as_mut_ptr().cast(), &mut size, std::ptr::null_mut(), 0) != 0 {
                return None;
            }
            bytes.truncate(size);
            bytes
        };
        // What it holds: the count of arguments (an int), the path of the program, padding of zeros, then the arguments, zero-ended.
        let count = i32::from_ne_bytes(bytes.get(..4)?.try_into().ok()?).max(0) as usize;
        let rest = &bytes[4..];
        let after_path = rest.iter().position(|byte| *byte == 0)?;
        let rest = &rest[after_path..];
        let start = rest.iter().position(|byte| *byte != 0)?;
        Some(rest[start..].split(|byte| *byte == 0).take(count).map(|word| String::from_utf8_lossy(word).into_owned()).collect())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let bytes = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        Some(bytes.split(|byte| *byte == 0).filter(|word| !word.is_empty()).map(|word| String::from_utf8_lossy(word).into_owned()).collect())
    }
}

/// Whether this process is already inside a macOS Seatbelt sandbox (e.g. a sandboxed coding agent): macOS forbids nested
/// `sandbox_init`, so Chromium's helpers would exit with EPERM unless `--no-sandbox` leaves confinement to the outer sandbox.
#[cfg(any(not(windows), test))]
#[cfg(unix)]
pub fn already_sandboxed() -> bool {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn sandbox_check(pid: libc::pid_t, operation: *const libc::c_char, kind: libc::c_int) -> libc::c_int;
        }
        // SAFETY: queries the kernel whether this PID has a Seatbelt profile attached.
        unsafe { sandbox_check(libc::getpid(), std::ptr::null(), 0) != 0 }
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// What the browser is told on every system: no first-run page, no question about the default browser, no sync, apps or background traffic that a
/// profile of the agents has no use for, the window that a page is laid out for, and the most it keeps of the pages it has loaded. A profile is never cleared, and the
/// browser's own rule for that cache is a share of the free disk, a few hundred megabytes: 50 MiB here.
const FLAGS: [&str; 7] = [
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-sync",
    "--disable-default-apps",
    "--disable-background-networking",
    "--window-size=1280,900",
    "--disk-cache-size=52428800",
];

/// Runs the browser, with pipes in place of a port: they are its file
/// descriptors 3 (what it is told) and 4 (what it says).
#[cfg(unix)]
fn launch(browser: &Path, profile: &str, headed: bool) -> std::io::Result<(Child, std::fs::File, std::fs::File)> {
    let dir = data_for(profile).join("profile");
    std::fs::create_dir_all(&dir)?;
    clean_stale_profile_lock(&dir);
    // What a browser keeps (logins, cookies) is for this user alone.
    let _ = crate::os_fs::set_private(&data_for(profile), crate::os_fs::Private::Folder);
    // What is written to it: it reads the one end, and we keep the other.
    let (read_at_browser, write_to_browser) = pipe()?;
    let (read_from_browser, write_at_browser) = pipe()?;
    let mut command = Command::new(browser);
    command
        .arg("--remote-debugging-pipe")
        .arg(format!("--user-data-dir={}", dir.display()))
        .args(FLAGS)
        .args([
            // The browser is not to ask for the user's keychain, or hold
            // passwords in it.
            "--use-mock-keychain",
            "--password-store=basic",
        ]);
    if already_sandboxed() {
        command.arg("--no-sandbox");
    }
    if !headed {
        command.arg("--headless=new");
    }
    command
        .arg("about:blank")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: only moves descriptors around, between the fork and the exec.
    unsafe {
        command.pre_exec(move || {
            if libc::dup2(read_at_browser, 3) < 0 || libc::dup2(write_at_browser, 4) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn();
    // SAFETY: closes the ends that are the browser's; it has its own copies.
    unsafe {
        libc::close(read_at_browser);
        libc::close(write_at_browser);
    }
    let child = child?;
    // SAFETY: these are descriptors made here, that nothing else owns.
    let to = unsafe { std::fs::File::from_raw_fd(write_to_browser) };
    let from = unsafe { std::fs::File::from_raw_fd(read_from_browser) };
    Ok((child, to, from))
}

/// Runs the browser on Windows, which has no descriptors 3 and 4 to give: the pipes are two handles that the browser inherits, and the flags tell it their
/// numbers (`win::start_with_pipes`). It has the profile folder of its own that a Unix browser has, and is hidden when it is not `headed` (it is run headless, which
/// has no window) and shown when it is. Nothing is cleaned up first as a Unix launch cleans a profile's lock: Windows ends a lock with the program that has it, and a
/// browser that was left by a host that ended is not left, being in a job that ended with the host (`win::hold`).
#[cfg(windows)]
fn launch(browser: &Path, profile: &str, headed: bool) -> std::io::Result<(Child, std::fs::File, std::fs::File)> {
    let dir = data_for(profile).join("profile");
    std::fs::create_dir_all(&dir)?;
    let started = win::start_with_pipes(&mut win::command_for(browser, &dir, headed))?;
    Ok((started.child, started.to, started.from))
}

/// A pipe whose ends are not 0, 1, 2, 3 or 4 (which the browser has its own
/// uses for), and are not kept by what is run.
#[cfg(unix)]
fn pipe() -> std::io::Result<(RawFd, RawFd)> {
    let mut ends = [0 as RawFd; 2];
    // SAFETY: fills in two descriptors.
    if unsafe { libc::pipe(ends.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let mut moved = [0 as RawFd; 2];
    for (at, end) in ends.iter().enumerate() {
        // SAFETY: duplicates a descriptor to one that is 10 or more, and
        // closes the one that was there.
        unsafe {
            moved[at] = libc::fcntl(*end, libc::F_DUPFD_CLOEXEC, 10);
            libc::close(*end);
        }
        if moved[at] < 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok((moved[0], moved[1]))
}

// ---- what a page looks like ------------------------------------------------------------

/// A page, in words: what is on it, a number on what can be used.
#[derive(Debug, PartialEq)]
pub struct Outline {
    pub text: String,
    /// What each number stands for: the browser's own number of the element.
    pub refs: Vec<i64>,
}

fn str_of<'a>(node: &'a Value, key: &str) -> Option<&'a str> {
    node.get(key)?.get("value")?.as_str()
}

fn property<'a>(node: &'a Value, name: &str) -> Option<&'a Value> {
    node.get("properties")?
        .as_array()?
        .iter()
        .find(|property| property.get("name").and_then(Value::as_str) == Some(name))?
        .get("value")?
        .get("value")
}

fn flag(node: &Value, name: &str) -> bool {
    match property(node, name) {
        Some(Value::Bool(on)) => *on,
        Some(Value::String(word)) => word == "true",
        _ => false,
    }
}

/// Words on one line, as one space apart as they were meant to be, with control characters turned into spaces so page text
/// cannot inject terminal escape sequences, and without the nine characters that turn a line round (`wire::is_turning`: they are not
/// control characters, and a page can use them to make what an agent is told read as another line than the one it is).
fn squash(text: &str) -> String {
    crate::wire::without_turning(text)
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Replaces control characters except `\n` and `\t` with `\u{FFFD}` so multiline output from a page cannot send terminal
/// control sequences when printed by the CLI.
fn scrub_terminal_text(text: &str) -> String {
    text.chars()
        .map(|ch| if ch.is_control() && !matches!(ch, '\n' | '\t') { '\u{FFFD}' } else { ch })
        .collect()
}

fn shorten(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let mut short = crate::graphemes::head(text, most.saturating_sub(1)).to_string();
    short.push('\u{2026}');
    short
}

/// The most of a page's address that is told. A browser takes an address of megabytes (a `data:` page, a query that a script grew), and the answers that
/// are bounded in everything else (`snapshot --max`, `text --max`) would carry it whole.
const MOST_ADDRESS: usize = 2000;

/// A page's address as it is told: on one line, and no longer than `MOST_ADDRESS`.
fn shown_address(url: &str) -> String {
    shorten(&squash(url), MOST_ADDRESS)
}

/// The most notes that are kept for the next answer. A page that raises a dialog or opens a file chooser in a loop makes one for each turn of it.
const MOST_NOTES: usize = 20;

/// The note that stands for the ones that were not kept.
const MORE_NOTES: &str = "more happened than is told here";

/// Keeps `note` for the next answer.
fn add_note(notes: &mut Vec<String>, note: String) {
    if notes.len() < MOST_NOTES {
        notes.push(note);
    } else if notes.len() == MOST_NOTES {
        notes.push(MORE_NOTES.to_string());
    }
}

/// The most that a picture of the whole page is, each way, in CSS pixels.
const MOST_SHOT: f64 = 16000.0;

/// What a picture of all of the page is cut to: the page's own size, as the browser says it, and None where it said none.
fn full_clip(metrics: &Value) -> Option<Value> {
    let size = metrics.get("cssContentSize").or_else(|| metrics.get("contentSize"))?;
    let width = size.get("width").and_then(Value::as_f64).unwrap_or(1280.0).min(MOST_SHOT);
    let height = size.get("height").and_then(Value::as_f64).unwrap_or(900.0).min(MOST_SHOT);
    Some(json!({"x": 0, "y": 0, "width": width, "height": height, "scale": 1}))
}

/// What `text` tells of a page: the words of it, cut to `max` characters, with the count of what was left out.
fn page_text(raw: &str, max: usize) -> String {
    // What a page says is told as it reads from the left: the characters that turn a line round are left out (CVE-2021-42574).
    let raw = crate::wire::without_turning(raw);
    let count = raw.chars().count();
    if count > max {
        let kept = crate::graphemes::head(&raw, max);
        return format!("{kept}\n\u{2026} ({} more characters; see them with --max)", count - kept.chars().count());
    }
    raw.into_owned()
}

/// What `wait` with nothing to wait for does, and says it did.
fn plain_wait(seconds: u64) -> (Duration, String) {
    let seconds = seconds.min(60);
    (Duration::from_secs(seconds), format!("waited {}", crate::figures::counted_en(seconds, "second", "seconds")))
}

/// What a `wait` that ran out says it was waiting for: the text that did not come, the text that did not go, or both, so that the one who
/// reads it knows which half of the call to look at. A half that came true is not blamed.
fn ran_out_words(text: Option<&str>, gone: Option<&str>, there: bool, away: bool, seconds: u64) -> String {
    let mut lacking = Vec::new();
    if let Some(text) = text.filter(|_| !there) {
        lacking.push(format!("\"{}\" did not appear", crate::graphemes::head(text, 60)));
    }
    if let Some(gone) = gone.filter(|_| !away) {
        lacking.push(format!("\"{}\" did not go away", crate::graphemes::head(gone, 60)));
    }
    if lacking.is_empty() {
        return format!("not there after {}", crate::figures::counted_en(seconds, "second", "seconds"));
    }
    format!("{} after {}", lacking.join(" and "), crate::figures::counted_en(seconds, "second", "seconds"))
}

/// The roles that something can be done with.
const USED: [&str; 24] = [
    "link",
    "button",
    "textbox",
    "searchbox",
    "combobox",
    "checkbox",
    "radio",
    "switch",
    "tab",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "slider",
    "spinbutton",
    "treeitem",
    "listbox",
    "DisclosureTriangle",
    "PopUpButton",
    "ComboBoxMenuButton",
    "ColorWell",
    "DateTime",
    "Date",
    "Time",
];

/// The roles that say where in the page something is.
const REGIONS: [&str; 11] = [
    "navigation",
    "main",
    "banner",
    "contentinfo",
    "form",
    "search",
    "region",
    "complementary",
    "dialog",
    "alertdialog",
    "table",
];

/// The deepest nesting of accessibility nodes `Walk` follows: a cycle in `childIds` or a pathological tree stops here.
const MOST_DEPTH: usize = 64;

struct Walk<'a> {
    nodes: HashMap<&'a str, &'a Value>,
    lines: Vec<String>,
    refs: Vec<i64>,
    /// Words that are being put together into a line.
    words: String,
    /// What a line that is about to be written is marked with.
    bullet: bool,
    /// The words in what is under here are said by what is above.
    quiet: bool,
    stack: usize,
    visits: usize,
}

impl<'a> Walk<'a> {
    fn flush(&mut self, depth: usize) {
        let said = squash(&self.words);
        self.words.clear();
        if said.is_empty() {
            return;
        }
        let mark = if std::mem::take(&mut self.bullet) { "- " } else { "" };
        self.lines.push(format!("{}{mark}{}", "  ".repeat(depth), shorten(&said, 400)));
    }

    fn children(&mut self, node: &'a Value, depth: usize) {
        if self.stack >= MOST_DEPTH {
            return;
        }
        self.stack += 1;
        let kids: Vec<&str> = node
            .get("childIds")
            .and_then(Value::as_array)
            .map(|kids| kids.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        for kid in kids {
            self.visit(kid, depth);
        }
        self.stack -= 1;
    }

    fn visit(&mut self, id: &str, depth: usize) {
        if self.visits >= self.nodes.len() {
            return;
        }
        let Some(&node) = self.nodes.get(id) else {
            return;
        };
        self.visits += 1;
        let role = str_of(node, "role").unwrap_or("");
        if node.get("ignored").and_then(Value::as_bool).unwrap_or(false) {
            return self.children(node, depth);
        }
        let name = squash(str_of(node, "name").unwrap_or(""));
        match role {
            "StaticText" | "text" => {
                if !self.quiet {
                    self.words.push_str(str_of(node, "name").unwrap_or(""));
                }
            }
            // What is in these is in what they belong to.
            "InlineTextBox" | "ListMarker" | "LabelText" | "LineBreak" => {}
            "RootWebArea" | "WebArea" => self.children(node, depth),
            "heading" => {
                self.flush(depth);
                if !name.is_empty() {
                    let level = property(node, "level").and_then(Value::as_i64).unwrap_or(1);
                    self.lines
                        .push(format!("{}heading{level} \"{}\"", "  ".repeat(depth), shorten(&name, 200)));
                }
                let was = std::mem::replace(&mut self.quiet, true);
                self.children(node, depth + 1);
                self.quiet = was;
            }
            "listitem" => {
                self.flush(depth);
                self.bullet = true;
                self.children(node, depth);
                self.flush(depth);
                self.bullet = false;
            }
            "list" | "paragraph" | "generic" | "group" | "none" | "presentation" | "section" | "cell"
            | "row" | "rowgroup" | "gridcell" | "columnheader" | "rowheader" | "article" | "figure"
            | "blockquote" | "caption" | "DescriptionList" | "term" | "definition" | "Section"
            | "LayoutTable" | "LayoutTableRow" | "LayoutTableCell" | "Pre" => {
                // Something focusable that is no more than a box is something
                // to be used: it has no other way of saying so.
                if role == "generic" && flag(node, "focusable") && !name.is_empty() {
                    return self.used(node, "clickable", &name, depth);
                }
                self.flush(depth);
                self.children(node, depth);
                self.flush(depth);
            }
            region if REGIONS.contains(&region) => {
                self.flush(depth);
                let title = if name.is_empty() { region.to_string() } else { format!("{region} \"{}\"", shorten(&name, 100)) };
                self.lines.push(format!("{}{title}", "  ".repeat(depth)));
                self.children(node, depth + 1);
                self.flush(depth + 1);
            }
            "image" | "img" => {
                self.flush(depth);
                if !name.is_empty() {
                    self.lines.push(format!("{}image \"{}\"", "  ".repeat(depth), shorten(&name, 120)));
                }
            }
            "Iframe" | "iframe" => {
                self.flush(depth);
                self.lines.push(format!("{}iframe (not shown)", "  ".repeat(depth)));
            }
            "separator" | "ScrollBar" | "scrollbar" => {}
            used if USED.contains(&used) => {
                // An option of a list that pops up is told with the list.
                if role == "option" && self.in_popup(node) {
                    return;
                }
                self.used(node, used, &name, depth);
                // The options of a list are things to use as well.
                if role == "listbox" {
                    self.children(node, depth + 1);
                }
            }
            other => {
                if flag(node, "focusable") && !name.is_empty() {
                    self.used(node, other, &name, depth);
                } else {
                    self.flush(depth);
                    self.children(node, depth);
                    self.flush(depth);
                }
            }
        }
    }

    fn in_popup(&self, node: &Value) -> bool {
        let mut at = node.get("parentId").and_then(Value::as_str);
        for _ in 0..=self.nodes.len() {
            let Some(id) = at else {
                return false;
            };
            let Some(parent) = self.nodes.get(id) else {
                return false;
            };
            if matches!(str_of(parent, "role"), Some("MenuListPopup" | "combobox")) {
                return true;
            }
            at = parent.get("parentId").and_then(Value::as_str);
        }
        false
    }

    /// A thing that can be used: a line with a number.
    fn used(&mut self, node: &'a Value, role: &str, name: &str, depth: usize) {
        self.flush(depth);
        let indent = "  ".repeat(depth);
        let number = node.get("backendDOMNodeId").and_then(Value::as_i64).map(|backend| {
            self.refs.push(backend);
            self.refs.len()
        });
        let mut line = match number {
            Some(number) => format!("{indent}[{number}] {role}"),
            None => format!("{indent}{role}"),
        };
        if !name.is_empty() {
            line.push_str(&format!(" \"{}\"", shorten(name, 160)));
        }
        let value = squash(str_of(node, "value").unwrap_or(""));
        if !value.is_empty() && !matches!(role, "link" | "button") {
            line.push_str(&format!(" = \"{}\"", shorten(&value, 160)));
        }
        match role {
            "checkbox" | "radio" | "switch" | "menuitemcheckbox" | "menuitemradio" => {
                let state = match property(node, "checked") {
                    Some(Value::String(word)) if word == "true" => "checked",
                    Some(Value::String(word)) if word == "mixed" => "mixed",
                    Some(Value::Bool(true)) => "checked",
                    _ => "unchecked",
                };
                line.push_str(&format!(" [{state}]"));
            }
            "tab" | "option" | "treeitem" if flag(node, "selected") => line.push_str(" [selected]"),
            "link" => {
                if let Some(url) = property(node, "url").and_then(Value::as_str) {
                    line.push_str(&format!(" \u{2192} {}", shorten(&squash(url), 200)));
                }
            }
            _ => {}
        }
        if role == "combobox" {
            let options = self.options_of(node);
            if !options.is_empty() {
                line.push_str(&format!(" ({})", options.join(" | ")));
            }
        }
        for (name, word) in [("disabled", "disabled"), ("required", "required"), ("readonly", "read-only")] {
            if flag(node, name) {
                line.push_str(&format!(" ({word})"));
            }
        }
        if property(node, "expanded").is_some() && flag(node, "expanded") {
            line.push_str(" (expanded)");
        }
        if matches!(property(node, "invalid"), Some(Value::String(word)) if word == "true") {
            line.push_str(" (invalid)");
        }
        self.lines.push(line);
    }

    /// The words of what a list that pops up offers.
    fn options_of(&self, node: &Value) -> Vec<String> {
        let mut found = Vec::new();
        let mut stack: Vec<&str> = node
            .get("childIds")
            .and_then(Value::as_array)
            .map(|kids| kids.iter().rev().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let mut steps = 0;
        while let Some(id) = stack.pop() {
            steps += 1;
            if steps > self.nodes.len() {
                break;
            }
            let Some(&kid) = self.nodes.get(id) else {
                continue;
            };
            if str_of(kid, "role") == Some("option") {
                let name = squash(str_of(kid, "name").unwrap_or(""));
                if !name.is_empty() {
                    found.push(shorten(&name, 60));
                }
            } else if let Some(kids) = kid.get("childIds").and_then(Value::as_array) {
                stack.extend(kids.iter().rev().filter_map(Value::as_str));
            }
        }
        found
    }
}

/// The page from the accessibility tree the browser made of it.
pub fn outline(nodes: &[Value], title: &str, url: &str, most: usize) -> Outline {
    let index: HashMap<&str, &Value> = nodes
        .iter()
        .filter_map(|node| Some((node.get("nodeId")?.as_str()?, node)))
        .collect();
    let root = nodes
        .iter()
        .find(|node| node.get("parentId").is_none())
        .and_then(|node| node.get("nodeId")?.as_str());
    let mut walk = Walk {
        nodes: index,
        lines: Vec::new(),
        refs: Vec::new(),
        words: String::new(),
        bullet: false,
        quiet: false,
        stack: 0,
        visits: 0,
    };
    if let Some(root) = root {
        walk.visit(root, 0);
        walk.flush(0);
    }
    let mut text = format!("page \"{}\" {}\n", shorten(&squash(title), 120), shown_address(url));
    for (kept, line) in walk.lines.iter().enumerate() {
        if text.len() + line.len() + 1 > most && kept > 0 {
            let more = walk.lines.len() - kept;
            text.push_str(&format!(
                "\u{2026} {more} more line{} (see them with --max)\n",
                if more == 1 { "" } else { "s" }
            ));
            break;
        }
        text.push_str(line);
        text.push('\n');
    }
    if walk.lines.is_empty() {
        text.push_str("(nothing to see on it)\n");
    }
    Outline { text, refs: walk.refs }
}

// ---- what is asked of it ----------------------------------------------------------------

/// What a command of `cursio browser` comes to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Cmd {
    /// Are you there? (Says nothing of what has happened, which only the
    /// next real command is to hear.)
    Ping,
    Status,
    Stop,
    Open { url: String },
    Snapshot { max: usize },
    Click { target: usize, double: bool },
    Type { target: usize, text: String, enter: bool, append: bool },
    Select { target: usize, value: String },
    Press { key: String },
    Scroll { to: String },
    Shot { out: Option<String>, full: bool },
    Text { max: usize },
    Eval { js: String },
    Tabs,
    Tab { index: usize },
    NewTab { url: Option<String> },
    CloseTab { index: Option<usize> },
    Back,
    Forward,
    Reload,
    Wait { text: Option<String>, gone: Option<String>, seconds: u64 },
    /// A window asks to be shown the page (a stream: see `stream`). `tab` is the one to show (from 1), the tab in use when it
    /// is not said; `width` and `height` are the size the page is laid out at, in CSS pixels.
    ViewStart { tab: Option<usize>, width: u32, height: u32, quality: u8 },
    /// The window has had enough.
    ViewStop,
    /// The window has the frame with this number.
    ViewFrameAck { seq: u64 },
    /// The panel changed its size: the page is laid out again at this one.
    ViewResize { width: u32, height: u32 },
    /// What a person does in the panel, done to the page. `kind` is `moved`, `pressed` or `released`, `button` `left`, `middle`,
    /// `right` or `none`, the point is in the page's pixels and the modifiers are the browser's own bits (Alt 1, Ctrl 2, Meta 4, Shift 8).
    InputMouse { kind: String, x: f64, y: f64, button: String, buttons: i64, clicks: i64, modifiers: i64 },
    InputWheel { x: f64, y: f64, dx: f64, dy: f64, modifiers: i64 },
    /// `kind` is `keyDown`, `keyUp`, `rawKeyDown` or `char`; `commands` are the editing commands a Mac's text field has for the key.
    InputKey { kind: String, key: String, code: String, vk: i64, text: Option<String>, modifiers: i64, commands: Vec<String>, repeat: bool },
    /// Text put in as if pasted (what no key of a US keyboard types).
    InputText { text: String },
    /// What the page has selected, asked for (to be put on the clipboard of the window), and deleted when it is `cut`.
    InputCopy { cut: bool },
    /// The person typed an address.
    Navigate { url: String },
    /// The person stopped a page that is loading.
    InputStop,
    /// The person reloaded the page and asked the server for it again, with nothing of it taken from the cache (Shift with the reload key, as every browser has it).
    HardReload,
    /// Inspects the DOM element at `(x, y)` CSS pixels and returns a summary for an agent.
    InspectAt { x: f64, y: f64 },
    /// Queries the bounding box and selector of the DOM element under the pointer at `(x, y)` CSS pixels during Inspect mode.
    InspectHover { x: f64, y: f64 },
    /// The person takes control of the browser: the agent's acting verbs wait until control is handed back.
    TakeOver,
    /// The person hands control of the browser back to the agent.
    HandBack,
    /// The files that the person chose in the system's picker for the chooser that `Header::FileChooser` offered, none when they cancelled.
    /// Only the window that was offered the chooser answers it, and once; a command of the agent is refused (`run_unchecked`).
    SetFiles { node: i64, paths: Vec<String> },
    /// The person pointed at `(x, y)` CSS pixels of the picture with the Annotate button: the element there is read as an `annotate::Annotation`
    /// and answered as `Header::Annotated`. Only the window of the person asks; a command of the agent is refused (`run_unchecked`).
    AnnotateAt { x: f64, y: f64 },
    /// The pointer is at `(x, y)` while the window picks an element: the outline of the element there is answered as `Header::AnnotateHover`.
    AnnotateHover { x: f64, y: f64 },
    /// The boxes of elements that were picked (by the numbers that `Header::Annotated` gave them), asked for again after the page moved and
    /// answered as `Header::AnnotateBoxes`.
    AnnotateBoxes { nodes: Vec<i64> },
}

/// How long a forgotten control lease lasts without any input from the person before control goes back to the agent.
pub const LEASE_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// What an agent is told when it tries to act on the browser while the person holds the control lease.
pub const PERSON_HAS_CONTROL: &str = "The person has taken control of this browser. Wait, or ask them to hand it back.";

/// What the strip records when an agent's acting command is refused because the person holds the lease.
pub const WAITED_LINE: &str = "waited: you have control";

/// What the strip records when a forgotten lease expires after thirty minutes of silence.
pub const LEASE_EXPIRED_LINE: &str = "Control went back to the agent";

/// Who holds control of the browser: the agent by default (`holder` is `None`), or a view of the person (`Some((view, last_input))`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lease {
    holder: Option<(u64, Instant)>,
    next_view: u64,
}

impl Lease {
    pub fn open_view(&mut self) -> u64 {
        self.next_view = self.next_view.wrapping_add(1).max(1);
        self.next_view
    }

    pub fn expire(&mut self, now: Instant) -> bool {
        if let Some((_, at)) = self.holder
            && now.saturating_duration_since(at) >= LEASE_TIMEOUT
        {
            self.holder = None;
            return true;
        }
        false
    }

    pub fn is_person(&self, now: Instant) -> bool {
        self.holder
            .is_some_and(|(_, at)| now.saturating_duration_since(at) < LEASE_TIMEOUT)
    }

    pub fn take_over(&mut self, view: u64, now: Instant) -> Result<bool, String> {
        self.expire(now);
        if let Some((holder, _)) = self.holder
            && holder != 0
            && view != 0
            && holder != view
        {
            return Err(PERSON_HAS_CONTROL.to_string());
        }
        let changed = self.holder.map(|(v, _)| v) != Some(view);
        self.holder = Some((view, now));
        Ok(changed)
    }

    pub fn hand_back(&mut self, view: u64, now: Instant) -> bool {
        self.expire(now);
        if let Some((holder, _)) = self.holder
            && (view == 0 || holder == 0 || holder == view)
        {
            self.holder = None;
            return true;
        }
        false
    }

    pub fn renew(&mut self, view: u64, now: Instant) -> bool {
        self.expire(now);
        if let Some((holder, ref mut at)) = self.holder
            && (view == 0 || holder == 0 || holder == view)
        {
            *at = now;
            return true;
        }
        false
    }

    pub fn close_view(&mut self, view: u64) -> bool {
        if self.holder.is_some_and(|(holder, _)| holder == view) {
            self.holder = None;
            return true;
        }
        false
    }

    pub fn check_agent(&mut self, cmd: &Cmd, now: Instant) -> Result<(), String> {
        if cmd.is_agent_action() && self.is_person(now) {
            return Err(PERSON_HAS_CONTROL.to_string());
        }
        Ok(())
    }
}

impl Cmd {
    /// Whether this command is one of the agent's acting verbs that must wait while the person holds control.
    pub fn is_agent_action(&self) -> bool {
        matches!(
            self,
            Cmd::Open { .. }
                | Cmd::Click { .. }
                | Cmd::Type { .. }
                | Cmd::Select { .. }
                | Cmd::Press { .. }
                | Cmd::Scroll { .. }
                | Cmd::Eval { .. }
                | Cmd::Tab { .. }
                | Cmd::NewTab { .. }
                | Cmd::CloseTab { .. }
                | Cmd::Back
                | Cmd::Forward
                | Cmd::Reload
        )
    }

    /// Whether this command is input from the person watching the browser, which renews a held control lease.
    pub fn is_person_input(&self) -> bool {
        matches!(
            self,
            Cmd::InputMouse { .. }
                | Cmd::InputWheel { .. }
                | Cmd::InputKey { .. }
                | Cmd::InputText { .. }
                | Cmd::InputCopy { .. }
                | Cmd::InputStop
                | Cmd::HardReload
                | Cmd::Navigate { .. }
                | Cmd::InspectAt { .. }
                | Cmd::InspectHover { .. }
                | Cmd::SetFiles { .. }
                | Cmd::AnnotateAt { .. }
                | Cmd::AnnotateHover { .. }
        )
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Answer {
    pub ok: bool,
    pub text: String,
}

/// What `address` says of a scheme that is no page, after the scheme's name. `refused_scheme` is the way back from it, for a window that says it in its own words.
const SCHEME_NOT_OPENED: &str = ": pages are not opened (http, https, file and data are)";

/// The scheme that `address` refused, when `said` is what it said of it.
pub fn refused_scheme(said: &str) -> Option<&str> {
    said.strip_suffix(SCHEME_NOT_OPENED)
}

/// Whether a typed line (already trimmed) is the path of a file of the computer and no address: a drive path (`C:\x`, `C:/x`, `C:`) or a share path (`\\host\share`). The letter of a drive is no scheme
/// and the host of a share is no host, so such a line is neither a page nor words to search for: it is a file, which the panel does not open (`stream::FILES_REFUSED`).
pub fn is_file_path(typed: &str) -> bool {
    let mut chars = typed.chars();
    let drive = matches!((chars.next(), chars.next(), chars.next()), (Some(letter), Some(':'), None | Some('\\' | '/')) if letter.is_ascii_alphabetic());
    drive || typed.starts_with("\\\\")
}

/// An address as a person would type it.
pub fn address(typed: &str) -> Result<String, String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err("which page?".to_string());
    }
    let lower = typed.to_lowercase();
    for scheme in ["http://", "https://", "file://", "about:", "data:"] {
        if lower.starts_with(scheme) {
            return Ok(typed.to_string());
        }
    }
    // A drive is not a scheme, and a share is not a host: both are files, as `file:` says.
    if is_file_path(typed) {
        return Err(stream::FILES_REFUSED.to_string());
    }
    if let Some((scheme, _)) = typed.split_once(':') {
        // `localhost:8080` and `example.com:3000` are not schemes.
        let is_scheme = scheme.chars().all(|ch| ch.is_ascii_alphanumeric() || "+-.".contains(ch))
            && !scheme.contains('.')
            && scheme != "localhost"
            && !typed[scheme.len() + 1..].starts_with(|ch: char| ch.is_ascii_digit());
        if is_scheme {
            return Err(format!("{scheme}{SCHEME_NOT_OPENED}"));
        }
    }
    if typed.contains(' ') {
        return Err(format!("`{typed}` is not an address"));
    }
    Ok(format!("{}://{typed}", if is_local(typed) { "http" } else { "https" }))
}

/// Whether a bare address names the computer itself or one on its own network, where a server that a person runs has no certificate to
/// show and `https` would only fail: `localhost`, a name under `.localhost` or `.local`, an address of the loopback, the private or the
/// link-local ranges (`127/8`, `10/8`, `172.16/12`, `192.168/16`, `169.254/16`, and `0.0.0.0`), `[::1]`, and any host with a port that has
/// no dot in it (`nas:8080`). Every other name, a public one with a port too, is a site and is asked for over `https`.
fn is_local(typed: &str) -> bool {
    // The host is what stands before the path, the query and the fragment, without a user in front of it.
    let authority = typed.split(['/', '?', '#']).next().unwrap_or(typed);
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host).to_lowercase();
    // An address in square brackets is IPv6, and only the loopback one is known here to be near.
    if let Some(inside) = authority.strip_prefix('[') {
        return inside.split(']').next() == Some("::1");
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => (host, !port.is_empty()),
        _ => (authority.as_str(), false),
    };
    if host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local") {
        return true;
    }
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        return ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified();
    }
    port && !host.is_empty() && !host.contains('.')
}

/// A key as it is told to the page.
#[derive(Debug, PartialEq)]
pub struct KeyPress {
    pub key: String,
    pub code: String,
    pub vk: i64,
    pub text: Option<String>,
    pub modifiers: i64,
}

/// `Enter`, `Control+a`, `Shift+Tab`, `ArrowDown`, `a`.
pub fn key_press(spec: &str) -> Option<KeyPress> {
    // A plus is the plus key when nothing comes after it: `+`, `Control++`.
    let (held, name) = if spec == "+" {
        ("", "+")
    } else if let Some(held) = spec.strip_suffix("++") {
        (held, "+")
    } else {
        spec.rsplit_once('+').unwrap_or(("", spec))
    };
    let mut modifiers = 0;
    for part in held.split('+').filter(|part| !part.is_empty()) {
        modifiers |= match part.to_lowercase().as_str() {
            "alt" | "option" => 1,
            "control" | "ctrl" => 2,
            "meta" | "cmd" | "command" => 4,
            "shift" => 8,
            _ => return None,
        };
    }
    let named = |key: &str, code: &str, vk: i64, text: Option<&str>| KeyPress {
        key: key.to_string(),
        code: code.to_string(),
        vk,
        text: text.map(str::to_string),
        modifiers,
    };
    let lower = name.to_lowercase();
    let key = match lower.as_str() {
        "enter" | "return" => named("Enter", "Enter", 13, Some("\r")),
        "tab" => named("Tab", "Tab", 9, None),
        "escape" | "esc" => named("Escape", "Escape", 27, None),
        "backspace" => named("Backspace", "Backspace", 8, None),
        "delete" | "del" => named("Delete", "Delete", 46, None),
        "arrowup" | "up" => named("ArrowUp", "ArrowUp", 38, None),
        "arrowdown" | "down" => named("ArrowDown", "ArrowDown", 40, None),
        "arrowleft" | "left" => named("ArrowLeft", "ArrowLeft", 37, None),
        "arrowright" | "right" => named("ArrowRight", "ArrowRight", 39, None),
        "home" => named("Home", "Home", 36, None),
        "end" => named("End", "End", 35, None),
        "pageup" => named("PageUp", "PageUp", 33, None),
        "pagedown" => named("PageDown", "PageDown", 34, None),
        "space" => named(" ", "Space", 32, Some(" ")),
        function if function.starts_with('f') && function[1..].parse::<i64>().is_ok_and(|n| (1..=12).contains(&n)) => {
            let n: i64 = function[1..].parse().ok()?;
            named(&format!("F{n}"), &format!("F{n}"), 111 + n, None)
        }
        _ => {
            let mut chars = name.chars();
            let ch = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            let (code, vk) = if ch.is_ascii_alphabetic() {
                (format!("Key{}", ch.to_ascii_uppercase()), ch.to_ascii_uppercase() as i64)
            } else if ch.is_ascii_digit() {
                (format!("Digit{ch}"), ch as i64)
            } else {
                (String::new(), 0)
            };
            // With Control, Alt or Meta held, a key is a shortcut, not a letter.
            let typed = (modifiers & 7 == 0).then(|| ch.to_string());
            KeyPress { key: ch.to_string(), code, vk, text: typed, modifiers }
        }
    };
    Some(key)
}

/// What a browser sends a picture as, made into the picture.
pub fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut bits = 0_u32;
    let mut have = 0;
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(value);
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
            bits &= (1 << have) - 1;
        }
    }
    Some(out)
}

// ---- the process that has the browser ---------------------------------------------------

struct Tab {
    target: String,
    session: String,
}

struct State {
    tab: Option<Tab>,
    /// What the numbers of the last look at the page stand for.
    refs: Vec<i64>,
    /// What each of them was called (the name it had, or its role), to say what the agent did to it.
    names: Vec<String>,
    /// The tabs there were when the last command began.
    seen: Vec<String>,
    /// Things that happened that the next answer says.
    notes: Vec<String>,
}

struct Host {
    cdp: Arc<Cdp>,
    state: Mutex<State>,
    /// The tabs in the order they were first seen: they are numbered by it,
    /// which the browser's own order (newest first) would not keep.
    order: Mutex<Vec<String>>,
    profile: String,
    pid: u32,
    headed: bool,
    product: String,
    /// One command of an agent at a time: what a person does in a panel is not held up by it, nor does it wait for them.
    turn: Mutex<()>,
    /// What the agent did, for a panel to say.
    log: Mutex<viewer::AgentLog>,
    /// How many windows look, and how many commands are being run: the browser is not left for being idle while either is not none.
    watching: std::sync::atomic::AtomicUsize,
    working: std::sync::atomic::AtomicUsize,
    /// Set when `stop` or idle shutdown was requested, so a viewer can tell a clean stop from a browser crash.
    stopping: std::sync::atomic::AtomicBool,
    /// When it was last used.
    used: Mutex<Instant>,
}

const LOAD_WITHIN: Duration = Duration::from_secs(30);
const SETTLE_WITHIN: Duration = Duration::from_secs(2);

/// Waits for a page to have loaded, and for what it fetches next to be done with, for a little: `quiet_within` after the last sign that it had loaded, and in all no longer
/// than `load_within` (a page that sets its address again and again gives a new sign each time). Whether it had.
fn settle_within(events: &mpsc::Receiver<Event>, session: &str, load_within: Duration, quiet_within: Duration) -> bool {
    let began = Instant::now();
    let mut loaded = false;
    let mut loaded_at = began;
    loop {
        let left = load_within.saturating_sub(began.elapsed());
        let waited = if loaded { quiet_within.saturating_sub(loaded_at.elapsed()).min(left) } else { left };
        if waited.is_zero() {
            return loaded;
        }
        match events.recv_timeout(waited) {
            Ok(event) if event.session.as_deref() == Some(session) => match event.method.as_str() {
                "Page.loadEventFired" | "Page.frameStoppedLoading" | "Page.navigatedWithinDocument" => {
                    loaded = true;
                    loaded_at = Instant::now();
                }
                "Page.lifecycleEvent"
                    if loaded
                        && matches!(event.params.get("name").and_then(Value::as_str), Some("networkIdle" | "networkAlmostIdle")) =>
                {
                    return true;
                }
                _ => {}
            },
            Ok(_) => {}
            Err(_) => return loaded,
        }
    }
}

impl Host {
    /// It was used just now.
    fn touch(&self) {
        *lock(&self.used) = Instant::now();
    }

    /// How long it has been left alone, which is never while a window looks or a command is going on.
    fn idle_for(&self) -> Duration {
        if self.watching.load(Ordering::SeqCst) > 0 || self.working.load(Ordering::SeqCst) > 0 {
            return Duration::ZERO;
        }
        lock(&self.used).elapsed()
    }

    // ---- tabs

    fn pages(&self) -> Result<Vec<Value>, String> {
        let targets = self.cdp.call(None, "Target.getTargets", json!({}))?;
        let mut found: Vec<Value> = targets
            .get("targetInfos")
            .and_then(Value::as_array)
            .map(|targets| {
                targets
                    .iter()
                    .filter(|target| target.get("type").and_then(Value::as_str) == Some("page"))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let id_of = |page: &Value| page.get("targetId").and_then(Value::as_str).unwrap_or("").to_string();
        let mut order = lock(&self.order);
        order.retain(|id| found.iter().any(|page| id_of(page) == *id));
        for page in &found {
            let id = id_of(page);
            if !order.contains(&id) {
                order.push(id);
            }
        }
        found.sort_by_key(|page| order.iter().position(|id| *id == id_of(page)).unwrap_or(usize::MAX));
        Ok(found)
    }

    fn attach(&self, target: &str) -> Result<Tab, String> {
        let attached = self
            .cdp
            .call(None, "Target.attachToTarget", json!({"targetId": target, "flatten": true}))?;
        let session = attached
            .get("sessionId")
            .and_then(Value::as_str)
            .ok_or("the browser gave no session")?
            .to_string();
        // Switching back attaches another session to the same target. Keep a single observer for its lifetime.
        let observe = lock(&self.cdp.diagnostics).attach(target, &session);
        for (method, params) in [
            ("Page.enable", json!({})),
            ("Page.setLifecycleEventsEnabled", json!({"enabled": true})),
            ("DOM.enable", json!({})),
            ("Accessibility.enable", json!({})),
            ("Runtime.enable", json!({})),
            ("Log.enable", json!({})),
        ] {
            if let Err(error) = self.cdp.call(Some(&session), method, params) {
                if observe {
                    lock(&self.cdp.diagnostics).detach(&session);
                }
                return Err(error);
            }
        }
        if observe {
            let _ = self.cdp.call(Some(&session), "Network.enable", json!({"maxPostDataSize": 0}));
        }
        let _ = self.cdp.call(Some(&session), "Page.setInterceptFileChooserDialog", json!({"enabled": true}));
        Ok(Tab { target: target.to_string(), session })
    }

    /// The tab that is being used: the first there is if none has been. The lock of `state` is not held while the browser is asked anything: a call that is never answered (it is given up on
    /// after its time, and a tab takes several) would keep everything else that needs `state` from it for as long.
    fn tab(&self) -> Result<(String, String), String> {
        let used = lock(&self.state).tab.as_ref().map(|tab| (tab.target.clone(), tab.session.clone()));
        if let Some((target, session)) = used {
            // A tab that was closed by its page is not one any more.
            let alive = self.cdp.call_within(Some(&session), "Runtime.evaluate", json!({"expression": "1"}), Duration::from_secs(5)).is_ok();
            if alive {
                return Ok((target, session));
            }
            let mut state = lock(&self.state);
            // Unless the tab that is used was changed meanwhile: that is a tab that somebody chose since.
            if state.tab.as_ref().is_some_and(|tab| tab.session == session) {
                state.tab = None;
            }
        }
        let pages = self.pages()?;
        let target = match pages.first().and_then(|page| page.get("targetId")?.as_str()) {
            Some(target) => target.to_string(),
            None => self
                .cdp
                .call(None, "Target.createTarget", json!({"url": "about:blank"}))?
                .get("targetId")
                .and_then(Value::as_str)
                .ok_or("the browser opened no tab")?
                .to_string(),
        };
        let tab = self.attach(&target)?;
        let found = (tab.target.clone(), tab.session.clone());
        let mut state = lock(&self.state);
        if let Some(chosen) = &state.tab {
            // Another thread chose a tab while this one was asking the browser: that is the tab that is used, and the session that this one made is let go of.
            let chosen = (chosen.target.clone(), chosen.session.clone());
            drop(state);
            let _ = self.cdp.call(None, "Target.detachFromTarget", json!({"sessionId": found.1}));
            return Ok(chosen);
        }
        if !state.seen.iter().any(|seen| seen == &tab.target) {
            state.seen.push(tab.target.clone());
        }
        state.tab = Some(tab);
        state.refs.clear();
        Ok(found)
    }

    /// A page that the current one opened is the one that is used from now.
    fn follow_new_tabs(&self) {
        let Ok(pages) = self.pages() else { return };
        let (current, seen) = {
            let state = lock(&self.state);
            (state.tab.as_ref().map(|tab| tab.target.clone()), state.seen.clone())
        };
        let ids: Vec<String> = pages
            .iter()
            .filter_map(|page| page.get("targetId")?.as_str().map(str::to_string))
            .collect();
        let fresh = pages
            .iter()
            .find(|page| {
                let id = page.get("targetId").and_then(Value::as_str).unwrap_or("");
                !seen.iter().any(|seen_id| seen_id == id)
                    && page.get("openerId").and_then(Value::as_str).is_some()
                    && page.get("openerId").and_then(Value::as_str) == current.as_deref()
            })
            .or_else(|| {
                pages.iter().find(|page| {
                    let id = page.get("targetId").and_then(Value::as_str).unwrap_or("");
                    !seen.iter().any(|seen_id| seen_id == id)
                })
            });
        let attached = fresh.and_then(|page| {
            let id = page.get("targetId").and_then(Value::as_str).unwrap_or("").to_string();
            let tab = self.attach(&id).ok()?;
            let title = page.get("title").and_then(Value::as_str).unwrap_or("").to_string();
            let url = page.get("url").and_then(Value::as_str).unwrap_or("").to_string();
            Some((tab, title, url))
        });
        let mut state = lock(&self.state);
        if let Some((tab, title, url)) = attached {
            add_note(
                &mut state.notes,
                format!("a new tab opened, and is the one used now: \"{}\" {}", shorten(&squash(&title), 80), shown_address(&url)),
            );
            state.tab = Some(tab);
            state.refs.clear();
        }
        state.seen = ids;
    }

    fn info(&self, target: &str) -> (String, String) {
        let info = self
            .cdp
            .call(None, "Target.getTargetInfo", json!({"targetId": target}))
            .ok()
            .and_then(|info| info.get("targetInfo").cloned())
            .unwrap_or(Value::Null);
        let field = |name: &str| info.get(name).and_then(Value::as_str).unwrap_or("").to_string();
        (field("title"), field("url"))
    }

    /// Waits for a page to have loaded, and for what it fetches next to be
    /// done with, for a little.
    fn settle(&self, events: &mpsc::Receiver<Event>, session: &str) -> bool {
        settle_within(events, session, LOAD_WITHIN, SETTLE_WITHIN)
    }

    fn navigated(&self, target: &str) -> String {
        let (title, url) = self.info(target);
        format!("\"{}\" {}", shorten(&squash(&title), 120), shown_address(&url))
    }

    // ---- the commands

    pub(super) fn open_view(&self) -> u64 {
        lock(&self.log).lease.open_view()
    }

    pub(super) fn close_view_lease(&self, view: u64) -> bool {
        lock(&self.log).close_view(view)
    }

    fn run(&self, cmd: Cmd) -> Result<String, String> {
        self.run_at(cmd, Instant::now())
    }

    fn run_at(&self, cmd: Cmd, now: Instant) -> Result<String, String> {
        self.run_from_at(None, cmd, now)
    }

    pub(super) fn run_from_at(&self, view: Option<u64>, cmd: Cmd, now: Instant) -> Result<String, String> {
        let view_id = view.unwrap_or(0);
        match &cmd {
            Cmd::TakeOver => {
                lock(&self.log).take_over(view_id, now)?;
                return Ok("you have control".to_string());
            }
            Cmd::HandBack => {
                lock(&self.log).hand_back(view_id, now);
                return Ok("control handed back".to_string());
            }
            _ if cmd.is_person_input()
                || (view.is_some()
                    && matches!(
                        cmd,
                        Cmd::Tab { .. }
                            | Cmd::NewTab { .. }
                            | Cmd::CloseTab { .. }
                            | Cmd::Back
                            | Cmd::Forward
                            | Cmd::Reload
                    )) =>
            {
                lock(&self.log).renew_lease(view_id, now);
            }
            _ => {
                lock(&self.log).check_agent(&cmd, now)?;
            }
        }
        self.run_unchecked(cmd)
    }

    pub(super) fn run_unchecked(&self, cmd: Cmd) -> Result<String, String> {
        if cmd == Cmd::Ping {
            return Ok("here".to_string());
        }
        // A new tab that a click opened is told of before anything else.
        if !matches!(
            cmd,
            Cmd::Status
                | Cmd::Stop
                | Cmd::Tabs
                | Cmd::Tab { .. }
                | Cmd::NewTab { .. }
                | Cmd::CloseTab { .. }
                | Cmd::ViewStart { .. }
                | Cmd::ViewStop
                | Cmd::ViewFrameAck { .. }
                | Cmd::ViewResize { .. }
                | Cmd::InputMouse { .. }
                | Cmd::InputWheel { .. }
                | Cmd::InputKey { .. }
                | Cmd::InputText { .. }
                | Cmd::InputCopy { .. }
                | Cmd::InputStop
                | Cmd::HardReload
                | Cmd::Navigate { .. }
                | Cmd::InspectAt { .. }
                | Cmd::InspectHover { .. }
                | Cmd::TakeOver
                | Cmd::HandBack
                | Cmd::SetFiles { .. }
                | Cmd::AnnotateAt { .. }
                | Cmd::AnnotateHover { .. }
                | Cmd::AnnotateBoxes { .. }
        ) {
            let _ = self.tab();
            self.follow_new_tabs();
        }
        let answer = match cmd {
            Cmd::Ping => Ok(String::new()),
            Cmd::Status => self.status(),
            Cmd::Stop => Ok("stopped".to_string()),
            Cmd::Open { url } => self.open(&url),
            Cmd::Snapshot { max } => self.snapshot(max),
            Cmd::Click { target, double } => self.click(target, double),
            Cmd::Type { target, text, enter, append } => self.type_in(target, &text, enter, append),
            Cmd::Select { target, value } => self.select(target, &value),
            Cmd::Press { key } => self.press(&key),
            Cmd::Scroll { to } => self.scroll(&to),
            Cmd::Shot { out, full } => self.shot(out, full),
            Cmd::Text { max } => self.text(max),
            Cmd::Eval { js } => self.eval(&js),
            Cmd::Tabs => self.tabs(),
            Cmd::Tab { index } => self.use_tab(index),
            Cmd::NewTab { url } => self.new_tab(url),
            Cmd::CloseTab { index } => self.close_tab(index),
            Cmd::Back => self.history(-1),
            Cmd::Forward => self.history(1),
            Cmd::Reload => self.reload(),
            Cmd::Wait { text, gone, seconds } => self.wait(text, gone, seconds),
            Cmd::ViewStart { .. } | Cmd::ViewStop | Cmd::ViewFrameAck { .. } | Cmd::ViewResize { .. } => {
                Err("a view is opened by a window, and not by a command".to_string())
            }
            Cmd::TakeOver => Ok("taken over".to_string()),
            Cmd::HandBack => Ok("handed back".to_string()),
            Cmd::SetFiles { .. } => Err("files are given to a page by the window of the person who chose them, and never by a command".to_string()),
            Cmd::AnnotateAt { .. } | Cmd::AnnotateHover { .. } | Cmd::AnnotateBoxes { .. } => {
                Err("an element is picked by the person, in the window of the browser, and never by a command".to_string())
            }
            input @ (Cmd::InputMouse { .. }
            | Cmd::InputWheel { .. }
            | Cmd::InputKey { .. }
            | Cmd::InputText { .. }
            | Cmd::InputCopy { .. }
            | Cmd::InputStop
            | Cmd::HardReload
            | Cmd::Navigate { .. }
            | Cmd::InspectAt { .. }
            | Cmd::InspectHover { .. }) => self.input(input),
        };
        let notes: Vec<String> = std::mem::take(&mut lock(&self.state).notes);
        match answer {
            Ok(mut text) => {
                for note in notes {
                    text.push_str(&format!("\nnote: {note}"));
                }
                Ok(text)
            }
            Err(error) => {
                let mut text = error;
                for note in notes {
                    text.push_str(&format!("\nnote: {note}"));
                }
                Err(text)
            }
        }
    }

    fn status(&self) -> Result<String, String> {
        let pages = self.pages()?;
        Ok(format!(
            "{} \u{b7} profile {} \u{b7} pid {} \u{b7} {} \u{b7} {} tab{}",
            self.product,
            self.profile,
            self.pid,
            if self.headed { "with a window" } else { "no window" },
            pages.len(),
            if pages.len() == 1 { "" } else { "s" }
        ))
    }

    fn open(&self, url: &str) -> Result<String, String> {
        let url = address(url)?;
        let (target, session) = self.tab()?;
        let events = self.cdp.listen();
        let went = self.cdp.call(Some(&session), "Page.navigate", json!({"url": url}))?;
        if let Some(error) = went.get("errorText").and_then(Value::as_str).filter(|error| !error.is_empty()) {
            return Err(format!("{url} did not open: {error}"));
        }
        let done = self.settle(&events, &session);
        lock(&self.state).refs.clear();
        let shown = self.navigated(&target);
        Ok(if done { format!("opened {shown}") } else { format!("opened {shown} (it was still loading after {} seconds)", LOAD_WITHIN.as_secs()) })
    }

    fn snapshot(&self, max: usize) -> Result<String, String> {
        let (target, session) = self.tab()?;
        let tree = self.cdp.call(Some(&session), "Accessibility.getFullAXTree", json!({}))?;
        let nodes = tree.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
        let (title, url) = self.info(&target);
        let outline = outline(&nodes, &title, &url, max);
        {
            let mut state = lock(&self.state);
            state.names = viewer::names_of(&outline.text);
            state.refs = outline.refs;
        }
        Ok(outline.text.trim_end().to_string())
    }

    fn element(&self, number: usize) -> Result<i64, String> {
        let state = lock(&self.state);
        number
            .checked_sub(1)
            .and_then(|at| state.refs.get(at).copied())
            .ok_or_else(|| {
                if state.refs.is_empty() {
                    "nothing is numbered yet: look at the page first (`cursio browser snapshot`)".to_string()
                } else {
                    format!("no [{number}] on the page: the numbers go up to {}", state.refs.len())
                }
            })
    }

    fn stale(error: String) -> String {
        if error.contains("No node") || error.contains("Could not find node") || error.contains("not found") {
            "that is not on the page any more: look at it again (`cursio browser snapshot`)".to_string()
        } else {
            error
        }
    }

    /// Where the middle of an element is, brought into view.
    fn centre(&self, session: &str, backend: i64) -> Result<(f64, f64), String> {
        let _ = self.cdp.call(Some(session), "DOM.scrollIntoViewIfNeeded", json!({"backendNodeId": backend}));
        let quads = self
            .cdp
            .call(Some(session), "DOM.getContentQuads", json!({"backendNodeId": backend}))
            .map_err(Self::stale)?;
        let quad = quads
            .get("quads")
            .and_then(Value::as_array)
            .and_then(|quads| quads.iter().find(|quad| quad.as_array().is_some_and(|points| points.len() >= 8)))
            .and_then(Value::as_array)
            .ok_or("that has no place on the page (it may be hidden)")?;
        let points: Vec<f64> = quad.iter().filter_map(Value::as_f64).collect();
        let x = points.iter().step_by(2).sum::<f64>() / 4.0;
        let y = points.iter().skip(1).step_by(2).sum::<f64>() / 4.0;
        Ok((x, y))
    }

    fn mouse(&self, session: &str, kind: &str, x: f64, y: f64, count: i64) -> Result<(), String> {
        self.cdp
            .call(
                Some(session),
                "Input.dispatchMouseEvent",
                json!({"type": kind, "x": x, "y": y, "button": "left", "buttons": if kind == "mousePressed" { 1 } else { 0 }, "clickCount": count}),
            )
            .map(|_| ())
    }

    fn click(&self, number: usize, double: bool) -> Result<String, String> {
        let backend = self.element(number)?;
        let (_, session) = self.tab()?;
        let (x, y) = self.centre(&session, backend)?;
        lock(&self.log).clicked(x, y);
        let events = self.cdp.listen();
        self.mouse(&session, "mouseMoved", x, y, 0)?;
        for count in if double { vec![1, 2] } else { vec![1] } {
            self.mouse(&session, "mousePressed", x, y, count)?;
            self.mouse(&session, "mouseReleased", x, y, count)?;
        }
        // A click may be a link that goes to another page.
        let began = Instant::now();
        let mut navigating = false;
        while began.elapsed() < Duration::from_millis(600) {
            match events.recv_timeout(Duration::from_millis(100)) {
                Ok(event) if event.session.as_deref() == Some(&session) && event.method == "Page.frameStartedLoading" => {
                    navigating = true;
                    break;
                }
                _ => {}
            }
        }
        if navigating {
            self.settle(&events, &session);
            lock(&self.state).refs.clear();
            let (target, _) = self.tab()?;
            return Ok(format!("clicked [{number}], and the page changed: {}", self.navigated(&target)));
        }
        Ok(format!("clicked [{number}]"))
    }

    fn press_key(&self, session: &str, press: &KeyPress) -> Result<(), String> {
        let mut down = json!({
            "type": if press.text.is_some() { "keyDown" } else { "rawKeyDown" },
            "key": press.key, "code": press.code,
            "windowsVirtualKeyCode": press.vk, "nativeVirtualKeyCode": press.vk,
            "modifiers": press.modifiers,
        });
        if let Some(text) = &press.text {
            down["text"] = json!(text);
            down["unmodifiedText"] = json!(text);
        }
        self.cdp.call(Some(session), "Input.dispatchKeyEvent", down)?;
        self.cdp.call(
            Some(session),
            "Input.dispatchKeyEvent",
            json!({"type": "keyUp", "key": press.key, "code": press.code,
                   "windowsVirtualKeyCode": press.vk, "nativeVirtualKeyCode": press.vk, "modifiers": press.modifiers}),
        )?;
        Ok(())
    }

    fn type_in(&self, number: usize, text: &str, enter: bool, append: bool) -> Result<String, String> {
        let backend = self.element(number)?;
        let (_, session) = self.tab()?;
        self.cdp
            .call(Some(&session), "DOM.focus", json!({"backendNodeId": backend}))
            .map_err(Self::stale)?;
        if !append {
            // Whatever is in it is selected, and what is typed replaces it.
            self.cdp.call(
                Some(&session),
                "Input.dispatchKeyEvent",
                json!({"type": "rawKeyDown", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65,
                       "modifiers": if cfg!(target_os = "macos") { 4 } else { 2 }, "commands": ["selectAll"]}),
            )?;
            self.cdp.call(
                Some(&session),
                "Input.dispatchKeyEvent",
                json!({"type": "keyUp", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65}),
            )?;
        }
        if text.is_empty() && !append {
            self.press_key(&session, &key_press("Delete").ok_or("no such key")?)?;
        } else if !text.is_empty() {
            self.cdp.call(Some(&session), "Input.insertText", json!({"text": text}))?;
        }
        if enter {
            let press = key_press("Enter").ok_or("no such key")?;
            let events = self.cdp.listen();
            self.press_key(&session, &press)?;
            let began = Instant::now();
            while began.elapsed() < Duration::from_millis(600) {
                if let Ok(event) = events.recv_timeout(Duration::from_millis(100))
                    && event.session.as_deref() == Some(&session) && event.method == "Page.frameStartedLoading" {
                        self.settle(&events, &session);
                        lock(&self.state).refs.clear();
                        break;
                    }
            }
        }
        let typed = text.chars().count();
        Ok(format!("typed {typed} character{} in [{number}]{}", if typed == 1 { "" } else { "s" }, if enter { ", and pressed Enter" } else { "" }))
    }

    fn select(&self, number: usize, value: &str) -> Result<String, String> {
        let backend = self.element(number)?;
        let (_, session) = self.tab()?;
        let node = self
            .cdp
            .call(Some(&session), "DOM.resolveNode", json!({"backendNodeId": backend}))
            .map_err(Self::stale)?;
        let object = node
            .get("object")
            .and_then(|object| object.get("objectId"))
            .and_then(Value::as_str)
            .ok_or("that is not on the page any more")?
            .to_string();
        // The option that is called that, or has that value, is the one chosen.
        let done = self.cdp.call(
            Some(&session),
            "Runtime.callFunctionOn",
            json!({
                "objectId": object,
                "returnByValue": true,
                "arguments": [{"value": value}],
                "functionDeclaration": "function(wanted) { \
                    if (!this.options) return 'that is not a list to choose from'; \
                    const want = wanted.trim().toLowerCase(); \
                    for (const option of this.options) { \
                        if (option.value.toLowerCase() === want || option.text.trim().toLowerCase() === want) { \
                            this.value = option.value; \
                            this.dispatchEvent(new Event('input', {bubbles: true})); \
                            this.dispatchEvent(new Event('change', {bubbles: true})); \
                            return 'ok: ' + option.text.trim(); \
                        } } \
                    return 'no such choice: ' + Array.from(this.options).map(o => o.text.trim()).join(' | '); }",
            }),
        )?;
        let said = done
            .get("result")
            .and_then(|result| result.get("value"))
            .and_then(Value::as_str)
            .unwrap_or("");
        match said.strip_prefix("ok: ") {
            Some(chosen) => Ok(format!("chose \"{chosen}\" in [{number}]")),
            None => Err(said.to_string()),
        }
    }

    fn press(&self, key: &str) -> Result<String, String> {
        let press = key_press(key).ok_or_else(|| format!("`{key}` is not a key (Enter, Tab, Escape, ArrowDown, Control+a, a, ...)"))?;
        let (_, session) = self.tab()?;
        self.press_key(&session, &press)?;
        Ok(format!("pressed {key}"))
    }

    fn scroll(&self, to: &str) -> Result<String, String> {
        let (_, session) = self.tab()?;
        match to {
            "down" | "up" => {
                let delta = if to == "down" { 600 } else { -600 };
                self.cdp.call(
                    Some(&session),
                    "Input.dispatchMouseEvent",
                    json!({"type": "mouseWheel", "x": 400, "y": 300, "deltaX": 0, "deltaY": delta}),
                )?;
            }
            "top" | "bottom" => {
                let at = if to == "top" { "0" } else { "document.documentElement.scrollHeight" };
                self.cdp.call(Some(&session), "Runtime.evaluate", json!({"expression": format!("window.scrollTo(0, {at})")}))?;
            }
            other => return Err(format!("scroll up, down, top or bottom, not {other}")),
        }
        Ok(format!("scrolled {to}"))
    }

    fn shot(&self, out: Option<String>, full: bool) -> Result<String, String> {
        let (_, session) = self.tab()?;
        let mut params = json!({"format": "png"});
        if full {
            let metrics = self.cdp.call(Some(&session), "Page.getLayoutMetrics", json!({}))?;
            if let Some(clip) = full_clip(&metrics) {
                params["captureBeyondViewport"] = json!(true);
                params["clip"] = clip;
            }
        }
        let shot = self.cdp.call_within(Some(&session), "Page.captureScreenshot", params, Duration::from_secs(60))?;
        let data = shot.get("data").and_then(Value::as_str).ok_or("the browser sent no picture")?;
        let bytes = unbase64(data).ok_or("the picture was garbled")?;
        let (uid, default_dir, stamp) = shot_place();
        let path = save_shot_to(out.as_deref(), &default_dir, uid, stamp, &bytes)?;
        Ok(format!("{} ({} KB)", path.display(), bytes.len().div_ceil(1024)))
    }

    fn evaluate(&self, session: &str, expression: &str) -> Result<Value, String> {
        let result = self.cdp.call(
            Some(session),
            "Runtime.evaluate",
            json!({"expression": expression, "returnByValue": true, "awaitPromise": true, "userGesture": true}),
        )?;
        if let Some(problem) = result.get("exceptionDetails") {
            let words = problem
                .get("exception")
                .and_then(|exception| exception.get("description"))
                .and_then(Value::as_str)
                .or_else(|| problem.get("text").and_then(Value::as_str))
                .unwrap_or("it failed");
            return Err(words.lines().next().unwrap_or(words).to_string());
        }
        Ok(result.get("result").and_then(|result| result.get("value")).cloned().unwrap_or(Value::Null))
    }

    fn text(&self, max: usize) -> Result<String, String> {
        let (_, session) = self.tab()?;
        let value = self.evaluate(&session, "document.body ? document.body.innerText : ''")?;
        Ok(page_text(value.as_str().unwrap_or(""), max))
    }

    fn eval(&self, js: &str) -> Result<String, String> {
        let (_, session) = self.tab()?;
        let value = self.evaluate(&session, js)?;
        Ok(match value {
            Value::String(text) => text,
            Value::Null => "null".to_string(),
            other => other.to_string(),
        })
    }

    fn tabs(&self) -> Result<String, String> {
        let _ = self.tab();
        let pages = self.pages()?;
        let current = lock(&self.state).tab.as_ref().map(|tab| tab.target.clone());
        let mut lines = Vec::new();
        for (at, page) in pages.iter().enumerate() {
            let id = page.get("targetId").and_then(Value::as_str).unwrap_or("");
            let title = page.get("title").and_then(Value::as_str).unwrap_or("");
            let url = page.get("url").and_then(Value::as_str).unwrap_or("");
            lines.push(format!(
                "{} {}  \"{}\" {}",
                if current.as_deref() == Some(id) { "*" } else { " " },
                at + 1,
                shorten(&squash(title), 80),
                shown_address(url)
            ));
        }
        Ok(lines.join("\n"))
    }

    fn nth_page(&self, index: usize) -> Result<String, String> {
        let pages = self.pages()?;
        index
            .checked_sub(1)
            .and_then(|at| pages.get(at))
            .and_then(|page| page.get("targetId")?.as_str().map(str::to_string))
            .ok_or_else(|| format!("no tab {index}: there are {}", pages.len()))
    }

    fn use_tab(&self, index: usize) -> Result<String, String> {
        let target = self.nth_page(index)?;
        let _ = self.cdp.call(None, "Target.activateTarget", json!({"targetId": target}));
        let tab = self.attach(&target)?;
        let shown = self.navigated(&target);
        let mut state = lock(&self.state);
        state.tab = Some(tab);
        state.refs.clear();
        Ok(format!("using tab {index}: {shown}"))
    }

    fn new_tab(&self, url: Option<String>) -> Result<String, String> {
        let url = match url {
            Some(url) => address(&url)?,
            None => "about:blank".to_string(),
        };
        let created = self.cdp.call(None, "Target.createTarget", json!({"url": "about:blank"}))?;
        let target = created
            .get("targetId")
            .and_then(Value::as_str)
            .ok_or("the browser opened no tab")?
            .to_string();
        let tab = self.attach(&target)?;
        let session = tab.session.clone();
        {
            let mut state = lock(&self.state);
            if !state.seen.iter().any(|seen| seen == &tab.target) {
                state.seen.push(tab.target.clone());
            }
            state.tab = Some(tab);
            state.refs.clear();
        }
        if url != "about:blank" {
            let events = self.cdp.listen();
            self.cdp.call(Some(&session), "Page.navigate", json!({"url": url}))?;
            self.settle(&events, &session);
        }
        Ok(format!("a new tab, and it is the one used now: {}", self.navigated(&target)))
    }

    /// When the tab in use is `closing`, which is about to be closed, the use moves to the first other tab of `pages` BEFORE the close: there is then no moment in which the tab
    /// in use is none, or one that is going. A browser goes on listing a page for a while after it was told to close it, and the session that it gives for that page is gone at
    /// once; whatever looked for the tab in use in that while (the pump of a view does at every turn, and an error of its look ends the view with a failed card) was given that
    /// page, and was told so. When the other tab cannot be had the use is left as it is, and `close_tab` clears it after the close, as it did.
    fn move_off(&self, closing: &str, pages: &[Value]) {
        let in_use = |state: &State| state.tab.as_ref().is_some_and(|tab| tab.target == closing);
        if !in_use(&lock(&self.state)) {
            return;
        }
        let other = pages.iter().filter_map(|page| page.get("targetId")?.as_str()).find(|id| *id != closing);
        let Some(Ok(tab)) = other.map(|id| self.attach(id)) else { return };
        let mut state = lock(&self.state);
        // Not if the use moved while the other tab was being had: that is a tab chosen since.
        if in_use(&state) {
            if !state.seen.contains(&tab.target) {
                state.seen.push(tab.target.clone());
            }
            state.tab = Some(tab);
            state.refs.clear();
        }
    }

    fn close_tab(&self, index: Option<usize>) -> Result<String, String> {
        let target = match index {
            Some(index) => self.nth_page(index)?,
            None => self.tab()?.0,
        };
        let pages = self.pages()?;
        if pages.len() <= 1 {
            // A browser with no tab at all is one that may end: the last tab is
            // emptied, not closed.
            let (_, session) = self.tab()?;
            let events = self.cdp.listen();
            self.cdp.call(Some(&session), "Page.navigate", json!({"url": "about:blank"}))?;
            self.settle(&events, &session);
            lock(&self.state).refs.clear();
            return Ok("it is the last tab, so it is emptied, not closed; 1 tab left".to_string());
        }
        self.move_off(&target, &pages);
        self.cdp.call(None, "Target.closeTarget", json!({"targetId": target}))?;
        {
            let mut state = lock(&self.state);
            if state.tab.as_ref().is_some_and(|tab| tab.target == target) {
                state.tab = None;
                state.refs.clear();
            }
        }
        // It is gone when the browser stops listing it.
        let until = Instant::now() + Duration::from_secs(3);
        let mut left = self.pages()?;
        while left.iter().any(|page| page.get("targetId").and_then(Value::as_str) == Some(target.as_str())) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
            left = self.pages()?;
        }
        Ok(format!("closed; {} tab{} left", left.len(), if left.len() == 1 { "" } else { "s" }))
    }

    fn history(&self, step: i64) -> Result<String, String> {
        let (target, session) = self.tab()?;
        let history = self.cdp.call(Some(&session), "Page.getNavigationHistory", json!({}))?;
        let at = history.get("currentIndex").and_then(Value::as_i64).unwrap_or(0) + step;
        let entry = history
            .get("entries")
            .and_then(Value::as_array)
            .and_then(|entries| usize::try_from(at).ok().and_then(|at| entries.get(at)))
            .and_then(|entry| entry.get("id").and_then(Value::as_i64))
            .ok_or(if step < 0 { "there is no page before this one" } else { "there is no page after this one" })?;
        let events = self.cdp.listen();
        self.cdp.call(Some(&session), "Page.navigateToHistoryEntry", json!({"entryId": entry}))?;
        self.settle(&events, &session);
        lock(&self.state).refs.clear();
        Ok(format!("{}: {}", if step < 0 { "back" } else { "forward" }, self.navigated(&target)))
    }

    fn reload(&self) -> Result<String, String> {
        let (target, session) = self.tab()?;
        let events = self.cdp.listen();
        self.cdp.call(Some(&session), "Page.reload", json!({}))?;
        self.settle(&events, &session);
        lock(&self.state).refs.clear();
        Ok(format!("reloaded {}", self.navigated(&target)))
    }

    fn wait(&self, text: Option<String>, gone: Option<String>, seconds: u64) -> Result<String, String> {
        let (_, session) = self.tab()?;
        if text.is_none() && gone.is_none() {
            let (sleep, said) = plain_wait(seconds);
            std::thread::sleep(sleep);
            return Ok(said);
        }
        let within = Duration::from_secs(seconds.clamp(1, 120));
        let began = Instant::now();
        loop {
            let page = self.evaluate(&session, "document.body ? document.body.innerText : ''")?;
            let page = page.as_str().unwrap_or("");
            let there = text.as_deref().is_none_or(|wanted| page.contains(wanted));
            let away = gone.as_deref().is_none_or(|unwanted| !page.contains(unwanted));
            if there && away {
                return Ok(format!("done after {:.1} seconds", began.elapsed().as_secs_f32()));
            }
            if began.elapsed() >= within {
                return Err(ran_out_words(text.as_deref(), gone.as_deref(), there, away, within.as_secs()));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

// ---- serving ----------------------------------------------------------------------------

/// How often a host that nobody speaks to looks at its browser and at the time that is left of its idle time. A browser that ended by itself is
/// seen within this, and nothing else is waited for by the clock: a command, a window and a `stop` come as a knock on the socket.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// How long the host sleeps before it looks again: `LOOK_EVERY`, but not past the end of its idle time.
fn sleep_for(idle: Duration, idle_for: Duration) -> Duration {
    idle.saturating_sub(idle_for).clamp(Duration::from_millis(1), LOOK_EVERY)
}

/// Waits until somebody knocks on the host's socket or `within` is over, and says whether somebody did. The system wakes the host for a knock, so
/// a host that is left alone is not woken fifty times a second by a clock to find that nobody came (as it was, for as long as its idle time).
#[cfg(unix)]
fn wait_for_a_knock(listener: &std::os::unix::net::UnixListener, within: Duration) -> bool {
    use std::os::fd::AsRawFd;
    let mut asked = libc::pollfd { fd: listener.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    let millis = within.as_millis().min(libc::c_int::MAX as u128) as libc::c_int;
    // SAFETY: one descriptor that this process holds, and a count of one.
    unsafe { libc::poll(&mut asked, 1, millis) > 0 }
}

/// A socket of the loopback kind has no descriptor to wait on, so on Windows the host looks again after a short sleep, as it always did.
#[cfg(windows)]
fn wait_for_a_knock<Listener>(_: &Listener, within: Duration) -> bool {
    std::thread::sleep(within.min(Duration::from_millis(40)));
    false
}

/// Knocks on the host's own socket for nothing, so that a host asleep in `wait_for_a_knock` wakes and sees what was just said to it.
fn knock_at(socket: &Path) {
    let _ = UnixStream::connect(socket);
}

/// Runs the browser, and answers the commands that are sent to it, until it
/// is told to stop, has not been used for `idle`, or the browser ends.
fn serve(profile: &str, headed: bool, idle: Duration) -> Result<(), String> {
    let standing = standing();
    let browser = standing.program().ok_or_else(|| standing.problem().unwrap_or_else(|| standing.sentence()))?;
    let (mut child, to, from) = launch(&browser, profile, headed).map_err(|error| format!("{}: {}", browser.display(), crate::io_words::why(&error)))?;
    // What ends the browser and all that it started with this host, however the host goes (a Unix host cleans up after a browser that was left; here none can
    // be: the system ends the job when the host is gone, and this does when `serve` returns).
    #[cfg(windows)]
    let _held = win::hold(&child);
    let cdp = Cdp::new(to, from);
    let version = cdp.call_within(None, "Browser.getVersion", json!({}), Duration::from_secs(30));
    let version = match version {
        Ok(version) => version,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("the browser did not start: {error}"));
        }
    };
    let product = version.get("product").and_then(Value::as_str).unwrap_or("a browser").to_string();
    // A page is not to put files on the computer or block on permission prompts.
    let _ = cdp.call(None, "Browser.setDownloadBehavior", json!({"behavior": "deny", "eventsEnabled": true}));
    let _ = cdp.call(None, "Target.setDiscoverTargets", json!({"discover": true}));
    let _ = cdp.call(None, "Browser.resetPermissions", json!({}));
    for name in ["notifications", "geolocation", "midi", "audioCapture", "videoCapture"] {
        let _ = cdp.call(
            None,
            "Browser.setPermission",
            json!({"permission": {"name": name}, "setting": "denied"}),
        );
    }
    let host = Arc::new(Host {
        cdp: cdp.clone(),
        state: Mutex::new(State { tab: None, refs: Vec::new(), names: Vec::new(), seen: Vec::new(), notes: Vec::new() }),
        order: Mutex::new(Vec::new()),
        profile: profile.to_string(),
        pid: child.id(),
        headed,
        product,
        turn: Mutex::new(()),
        log: Mutex::new(viewer::AgentLog::default()),
        watching: std::sync::atomic::AtomicUsize::new(0),
        working: std::sync::atomic::AtomicUsize::new(0),
        stopping: std::sync::atomic::AtomicBool::new(false),
        used: Mutex::new(Instant::now()),
    });
    // A dialog stops a page until it is answered: they are answered here, and
    // the next thing the agent hears says so.
    let news = cdp.listen();
    let watcher = host.clone();
    std::thread::spawn(move || {
        for event in news {
            if event.method == "Page.fileChooserOpened" {
                // The person's own press behind it is answered by their window (`Host::chooser_opened`): nothing is dismissed or noted here.
                if watcher.watching.load(Ordering::SeqCst) > 0
                    && lock(&watcher.log).whose_chooser(None, Instant::now()) == viewer::chooser::Whose::Person
                {
                    continue;
                }
                let _ = watcher
                    .cdp
                    .call(event.session.as_deref(), "Page.handleFileChooser", json!({"action": "cancel"}));
                add_note(&mut lock(&watcher.state).notes, "a file chooser opened, and was dismissed".to_string());
                continue;
            }
            if event.method != "Page.javascriptDialogOpening" {
                continue;
            }
            let kind = event.params.get("type").and_then(Value::as_str).unwrap_or("alert").to_string();
            let said = event.params.get("message").and_then(Value::as_str).unwrap_or("").to_string();
            let accept = matches!(kind.as_str(), "alert" | "beforeunload");
            let _ = watcher
                .cdp
                .call(event.session.as_deref(), "Page.handleJavaScriptDialog", json!({"accept": accept}));
            let what = match kind.as_str() {
                "alert" => "an alert".to_string(),
                "beforeunload" => "a leave-this-page".to_string(),
                other => format!("a {other}"),
            };
            add_note(
                &mut lock(&watcher.state).notes,
                format!("{what} dialog said \"{}\", and was {}", shorten(&squash(&said), 120), if accept { "accepted" } else { "dismissed" }),
            );
        }
    });
    host.tab()?;
    if let Ok(pages) = host.pages() {
        lock(&host.state).seen = pages
            .iter()
            .filter_map(|page| page.get("targetId")?.as_str().map(str::to_string))
            .collect();
    }

    let path = socket_for(profile);
    let listener = crate::peer::bind_private(&path).map_err(|error| format!("{}: {}", path.display(), crate::io_words::why(&error)))?;
    listener.set_nonblocking(true).map_err(|error| format!("{}: {}", path.display(), crate::io_words::why(&error)))?;

    host.touch();
    // Whoever said `stop` is answered when it is done, not before: what
    // comes after it may be a start that must not find this one half gone.
    let mut stopper = None;
    let (stopping, stoppers) = mpsc::channel::<UnixStream>();
    loop {
        if host.idle_for() > idle {
            host.stopping.store(true, Ordering::SeqCst);
            break;
        }
        if cdp.gone() || child.try_wait().ok().flatten().is_some() {
            cdp.mark_gone();
            break;
        }
        if let Ok(stream) = stoppers.try_recv() {
            host.stopping.store(true, Ordering::SeqCst);
            stopper = Some(stream);
            break;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                // Only a program of this user's: what is told here is done in a browser that is logged in to the sites of the person.
                if !crate::peer::same_user(&stream) {
                    continue;
                }
                // Each on a thread of its own: a view stays as long as its window does, and a wait of the agent is not to hold up
                // what a person does.
                host.touch();
                let (host, stopping) = (host.clone(), stopping.clone());
                std::thread::spawn(move || handle(&host, stream, &stopping));
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                // Nobody is knocking: sleep until somebody does, or until it is time to look at the browser and the idle time again.
                wait_for_a_knock(&listener, sleep_for(idle, host.idle_for()));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }

    // Nobody is let in from here on.
    drop(listener);
    let _ = std::fs::remove_file(&path);
    if !cdp.gone() {
        let _ = cdp.call_within(None, "Browser.close", json!({}), Duration::from_secs(3));
    }
    let view_until = Instant::now() + Duration::from_millis(500);
    while Instant::now() < view_until && host.watching.load(Ordering::SeqCst) > 0 {
        std::thread::sleep(Duration::from_millis(10));
    }
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until && child.try_wait().ok().flatten().is_none() {
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    if let Some(mut stopper) = stopper {
        let _ = write_answer(&mut stopper, &Answer { ok: true, text: "stopped".to_string() });
    }
    Ok(())
}

/// One command from one client, on a thread of its own. A `stop` is not answered here: the stream is given back, to be answered
/// when it is done. A command of an agent waits its turn (one at a time, as they always were), and is written down for the panel;
/// a view is a stream that goes on until its window does.
fn handle(host: &Arc<Host>, mut stream: UnixStream, stopping: &mpsc::Sender<UnixStream>) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    // One line, read a byte at a time: what follows it on a view is not a line, and is not for this to take.
    let line = stream::read_line(&mut stream, MOST_COMMAND);
    let answer = match line.as_ref().map(|line| serde_json::from_str::<Cmd>(line.trim())) {
        Ok(Ok(Cmd::Stop)) => {
            host.stopping.store(true, Ordering::SeqCst);
            let _ = stopping.send(stream);
            // The host may be asleep until its next look: wake it, so that a stop does not wait for that.
            knock_at(&socket_for(&host.profile));
            return;
        }
        Ok(Ok(Cmd::ViewStart { tab, width, height, quality })) => {
            if host.watching.load(Ordering::SeqCst) > 0 {
                Answer { ok: false, text: "another window is looking at this browser".to_string() }
            } else {
                let said = Answer { ok: true, text: format!("showing {}", host.product) };
                if write_answer(&mut stream, &said).is_err() {
                    return;
                }
                let _ = stream.set_read_timeout(None);
                host.view(stream, tab, (width, height), quality);
                return;
            }
        }
        Ok(Ok(cmd)) => answer_within(host, cmd, TURN_WITHIN),
        Ok(Err(error)) => Answer { ok: false, text: format!("not understood: {error}") },
        Err(_) => Answer { ok: false, text: "nothing was said".to_string() },
    };
    let _ = write_answer(&mut stream, &answer);
}

/// How long a `status` waits for the command of an agent that is being run (the host does one at a time) before it says that the browser is busy.
const TURN_WITHIN: Duration = Duration::from_secs(2);

/// What a `ping` answers, and what a `status` that was not given its turn begins with, while a command of an agent is being run: the browser is there, and is at work.
const BUSY: &str = "busy";

/// What the host says to a command of the socket. A command of an agent waits for its turn as long as it takes, one at a time. A `ping` and a `status` are not a turn of an agent's: the
/// one says at once that the browser is there, and `busy` when a command is being run, and the other waits for the turn for `within` and says that the browser is busy when it was not free
/// by then, so that a window that asks how the browser is does not wait for as long as a `wait` of an agent lasts.
fn answer_within(host: &Host, cmd: Cmd, within: Duration) -> Answer {
    if cmd == Cmd::Ping {
        let busy = matches!(host.turn.try_lock(), Err(std::sync::TryLockError::WouldBlock));
        host.touch();
        return Answer { ok: true, text: if busy { BUSY } else { "here" }.to_string() };
    }
    let turn = if cmd == Cmd::Status { lock_within(&host.turn, within) } else { Some(lock(&host.turn)) };
    let Some(_turn) = turn else {
        return Answer { ok: false, text: format!("{BUSY}: a command of an agent is being run; ask again when it is done") };
    };
    host.working.fetch_add(1, Ordering::SeqCst);
    let (ok, text) = match host.run_as_agent(cmd) {
        Ok(text) => (true, text),
        Err(text) => (false, text),
    };
    host.working.fetch_sub(1, Ordering::SeqCst);
    host.touch();
    Answer { ok, text }
}

fn write_answer(stream: &mut UnixStream, answer: &Answer) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(answer).map_err(std::io::Error::other)?;
    line.push(b'\n');
    stream.write_all(&line)
}

// ---- the command line ---------------------------------------------------------------------

pub const USAGE: &str = "\
usage: cursio browser COMMAND [options]
       a Chromium of its own (nothing of your own browser is in it), run for
       agents: what they read of a page is a few lines of text with a number on
       everything that can be used

  open URL                 go to a page, and show it in the window when one is
                           open: BROWSER='cursio browser open' makes the tools
                           that open a link (login flows, dev servers) use it
  snapshot [--max N]       what is on the page, with numbers: [3] button \"Send\"
  click N [--double]       click what [N] is
  type N TEXT [--enter] [--append]
                           put text in [N] (replacing what is there), and
                           press Enter with --enter
  select N CHOICE          choose from a list
  press KEY                Enter, Tab, Escape, ArrowDown, Control+a, a, ...
  scroll up|down|top|bottom
  text [--max N]           the words of the page
  shot [-o FILE] [--full]  a picture of the page (its path is printed)
  eval JAVASCRIPT          run it in the page, and print what it gives
  wait [--text T] [--gone T] [--timeout S]
                           until the page says T (or no longer says it)
  tabs | tab N | newtab [URL] | closetab [N]
  back | forward | reload
  start [--headed]         begin now (the other commands begin it if needed);
                           --headed shows the window, to log in to a site by
                           hand once: the profile keeps it for the agents
  status | stop

  --profile NAME           another browser, with its own logins (default: default)
  The browser is found in the usual places; `browser_path` in the config (Settings, Tools, Browser) or CURSIO_BROWSER=/path says which.
  It ends by itself when it has not been used for 30 minutes (--idle MINUTES).
";

#[derive(Debug, PartialEq)]
pub enum Job {
    /// The process that has the browser.
    Host,
    Start,
    Run(Cmd),
}

#[derive(Debug, PartialEq)]
pub struct Plan {
    pub profile: String,
    pub headed: bool,
    /// Minutes.
    pub idle: f64,
    pub job: Job,
}

/// The address that `open` was given. A program that runs `$BROWSER` may hand over switches of its own with the link
/// (`--new-window`, `-new-tab`): a word that begins with a dash is not part of an address, so it is left out.
fn address_of(args: &[String]) -> Option<String> {
    let words: Vec<&str> = args.iter().map(String::as_str).filter(|word| !word.starts_with('-')).collect();
    let joined = words.join(" ");
    (!joined.trim().is_empty()).then_some(joined)
}

/// A number as it is written on the page: `3` or `[3]`.
fn number(word: &str) -> Result<usize, String> {
    word.trim_matches(|ch| ch == '[' || ch == ']')
        .parse::<usize>()
        .ok()
        .filter(|number| *number > 0)
        .ok_or_else(|| format!("`{word}` is not a number from the page (`cursio browser snapshot` has them)"))
}

pub fn plan(args: &[String]) -> Result<Plan, String> {
    let mut profile = "default".to_string();
    let mut headed = false;
    let mut idle = 30.0;
    let mut max = None;
    let mut out = None;
    let mut full = false;
    let mut enter = false;
    let mut append = false;
    let mut double = false;
    let mut text = None;
    let mut gone = None;
    let mut timeout = None;
    let mut host = false;
    let mut words: Vec<String> = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = |name: &str| rest.next().cloned().ok_or_else(|| format!("{name} wants a value"));
        match arg.as_str() {
            "--" => {
                words.extend(rest.by_ref().cloned());
                break;
            }
            "--host" => host = true,
            // No name would make the folder of every profile this one's (`data_for` joins the name onto it).
            "--profile" | "-p" => {
                profile = value("--profile")?;
                if profile.trim().is_empty() {
                    return Err("--profile wants a name".to_string());
                }
            }
            "--headed" => headed = true,
            "--idle" => {
                idle = value("--idle")?
                    .parse::<f64>()
                    .ok()
                    // The host turns these minutes into a `Duration`, which panics on a number that no clock can count (`1e30`).
                    .filter(|minutes| minutes.is_finite() && *minutes > 0.0 && Duration::try_from_secs_f64(minutes * 60.0).is_ok())
                    .ok_or_else(|| "--idle wants minutes".to_string())?
            }
            "--max" => max = Some(value("--max")?.parse::<usize>().map_err(|_| "--max wants a number".to_string())?),
            "-o" | "--out" => out = Some(value("-o")?),
            "--full" => full = true,
            "--enter" => enter = true,
            "--append" => append = true,
            "--double" => double = true,
            "--text" => text = Some(value("--text")?),
            "--gone" => gone = Some(value("--gone")?),
            "--timeout" => timeout = Some(value("--timeout")?.parse::<u64>().map_err(|_| "--timeout wants seconds".to_string())?),
            "-h" | "--help" => return Err(String::new()),
            // The words of a text or a script may begin with a dash after the
            // first of them; before it, a dash is an option that is not known.
            flag if flag.starts_with("--") && words.is_empty() => return Err(format!("no option {flag}")),
            _ => words.push(arg.clone()),
        }
    }
    let job = if host {
        Job::Host
    } else {
        let (verb, args) = words.split_first().ok_or("which command?")?;
        let joined = args.join(" ");
        let need = |what: &str| -> Result<String, String> {
            if joined.trim().is_empty() { Err(format!("{verb} wants {what}")) } else { Ok(joined.clone()) }
        };
        match verb.as_str() {
            "start" => Job::Start,
            "status" => Job::Run(Cmd::Status),
            "stop" => Job::Run(Cmd::Stop),
            "open" | "go" | "goto" => Job::Run(Cmd::Open { url: address_of(args).ok_or_else(|| format!("{verb} wants an address"))? }),
            "snapshot" | "look" => Job::Run(Cmd::Snapshot { max: max.unwrap_or(12_000) }),
            "click" => {
                let target = number(args.first().ok_or("click wants a number from the page")?)?;
                Job::Run(Cmd::Click { target, double })
            }
            "type" | "fill" => {
                // The text may be nothing at all, which clears the field; but it
                // has to be said so.
                let (target, text) = match args.split_first() {
                    Some((target, text)) if !text.is_empty() => (target, text),
                    _ => return Err("type wants a number from the page, and the text (\"\" clears the field)".to_string()),
                };
                Job::Run(Cmd::Type { target: number(target)?, text: text.join(" "), enter, append })
            }
            "select" | "choose" => {
                let (target, value) = args.split_first().ok_or("select wants a number from the page, and a choice")?;
                if value.is_empty() {
                    return Err("select wants a choice".to_string());
                }
                Job::Run(Cmd::Select { target: number(target)?, value: value.join(" ") })
            }
            "press" | "key" => Job::Run(Cmd::Press { key: need("a key")? }),
            "scroll" => Job::Run(Cmd::Scroll { to: need("up, down, top or bottom")? }),
            "shot" | "screenshot" => Job::Run(Cmd::Shot {
                out: resolve_shot_out(out, std::env::current_dir().ok().as_deref()),
                full,
            }),
            "text" => Job::Run(Cmd::Text { max: max.unwrap_or(20_000) }),
            "eval" | "js" => Job::Run(Cmd::Eval { js: need("JavaScript")? }),
            "tabs" => Job::Run(Cmd::Tabs),
            "tab" => Job::Run(Cmd::Tab {
                index: args.first().and_then(|word| word.parse().ok()).filter(|n| *n > 0).ok_or("tab wants the number of a tab (`tabs` lists them)")?,
            }),
            "newtab" => Job::Run(Cmd::NewTab { url: (!joined.trim().is_empty()).then_some(joined) }),
            "closetab" => Job::Run(Cmd::CloseTab {
                index: match args.first() {
                    Some(word) => Some(word.parse().ok().filter(|n| *n > 0).ok_or("closetab wants the number of a tab")?),
                    None => None,
                },
            }),
            "back" => Job::Run(Cmd::Back),
            "forward" => Job::Run(Cmd::Forward),
            "reload" => Job::Run(Cmd::Reload),
            "wait" => {
                let plain = args.first().and_then(|word| word.parse::<u64>().ok());
                let seconds = timeout.or(plain).unwrap_or(10);
                if plain.is_none() && text.is_none() && gone.is_none() {
                    return Err("wait wants --text, --gone, or a number of seconds".to_string());
                }
                Job::Run(Cmd::Wait { text, gone, seconds })
            }
            other => return Err(format!("no command {other}")),
        }
    };
    Ok(Plan { profile, headed, idle, job })
}

fn say(answer: Answer) -> i32 {
    let text = scrub_terminal_text(&answer.text);
    if answer.ok {
        println!("{text}");
        0
    } else {
        eprintln!("cursio: browser: {text}");
        1
    }
}

/// Asks the process that has the browser to do something.
fn send(profile: &str, cmd: &Cmd) -> std::io::Result<Answer> {
    let line = command_line(cmd)?;
    let mut stream = UnixStream::connect(socket_for(profile))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    // A wait may take as long as it was asked to.
    stream.set_read_timeout(Some(Duration::from_secs(200)))?;
    stream.write_all(&line)?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply)?;
    answer_of(&reply)
}

/// The most that one command may be, in bytes: the host reads one line, and stops at this.
const MOST_COMMAND: usize = 1 << 20;

/// A command as the one line that goes over the socket.
fn command_line(cmd: &Cmd) -> std::io::Result<Vec<u8>> {
    let mut line = serde_json::to_vec(cmd).map_err(std::io::Error::other)?;
    if line.len() > MOST_COMMAND {
        return Err(std::io::Error::other(format!("the command is too long: the most that the browser reads is {MOST_COMMAND} bytes")));
    }
    line.push(b'\n');
    Ok(line)
}

/// What the host said, from the line it wrote. A host that ended before it said anything (the browser was closed, or died) wrote no line.
fn answer_of(reply: &str) -> std::io::Result<Answer> {
    if reply.trim().is_empty() {
        return Err(std::io::Error::other("the browser ended before it answered"));
    }
    serde_json::from_str(reply).map_err(|error| std::io::Error::other(format!("a garbled answer: {error}")))
}

/// The command that runs the process that has the browser. It stays in `folder`, the profile's own: a process that stands in a folder keeps Windows from taking that folder
/// away, and the host outlives the command, so the folder that the command was run in (an agent's checkout, which it may then archive) must not be the one.
fn host_command(exe: PathBuf, profile: &str, idle: f64, headed: bool, folder: &Path) -> std::process::Command {
    let mut command = crate::os_exec::command(exe);
    command.current_dir(folder);
    command.args(["browser", "--host", "--profile", profile, "--idle", &idle.to_string()]);
    if headed {
        command.arg("--headed");
    }
    command
}

/// How long a command waits for the browser to answer, once it was started: the longest an agent is left with nothing said.
const START_WITHIN: Duration = Duration::from_secs(60);

/// Has the browser running, starting it if it is not.
fn ensure(profile: &str, headed: bool, idle: f64) -> Result<(), String> {
    ensure_within(profile, headed, idle, START_WITHIN)
}

/// `ensure`, giving up after `within`.
fn ensure_within(profile: &str, headed: bool, idle: f64, within: Duration) -> Result<(), String> {
    if send(profile, &Cmd::Ping).is_ok() {
        return Ok(());
    }
    if let Some(problem) = standing().problem() {
        return Err(problem);
    }
    start_once(profile, within, |dir, log_file| {
        let log = dir.join("host.log");
        let exe = std::env::current_exe().map_err(|error| crate::io_words::cannot("find", "this program", &error))?;
        let mut command = host_command(exe, profile, idle, headed, dir);
        command
            .stdin(Stdio::null())
            .stdout(log_file.try_clone().map_err(|error| format!("{}: {}", log.display(), crate::io_words::why(&error)))?)
            .stderr(log_file);
        // SAFETY: only starts a session of its own, so that the browser outlives
        // whatever it was started from.
        #[cfg(unix)]
        unsafe {
            command.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        // Windows has no session to start: the host there is detached by creation flags, and holds nothing of what started it. The standard handles of
        // `cursio browser open` are not handed on to it (`spawn_detached`), for a command that an agent runs reads what the command says until the last holder
        // of its pipe has gone, and a host that stays would be that holder for as long as it lives.
        #[cfg(windows)]
        let host = crate::os_process::spawn_detached(&mut command).map_err(|error| crate::io_words::not_started("the browser", &error))?;
        #[cfg(not(windows))]
        let host = command.spawn().map_err(|error| crate::io_words::not_started("the browser", &error))?;
        Ok(host)
    })
}

/// The start of the host of `profile`, once nothing answered: `spawn` makes the process, given the profile's folder and the file for what it says, and this waits until `within` for the
/// host to answer, and says what the process printed when it ended before it did. Only one start of a profile is at it at a time (`StartClaim`): a start that comes while another is at it waits
/// for it for as long as it was given, and finds the host up when it comes, where two of them made a host each, and the second took away the socket of the first.
fn start_once(profile: &str, within: Duration, spawn: impl FnOnce(&Path, std::fs::File) -> Result<Child, String>) -> Result<(), String> {
    let dir = data_for(profile);
    std::fs::create_dir_all(&dir).map_err(|error| format!("{}: {}", dir.display(), crate::io_words::why_at(&dir, &error)))?;
    let _claim = match claim_start(profile, &dir, within)? {
        Claim::Held(claim) => claim,
        Claim::Up => return Ok(()),
        Claim::Late => return Err("the browser did not start: another start of it did not end in time".to_string()),
    };
    // The start that held the claim before may have made the host in the moment between the first ask of this one and the claim.
    if send(profile, &Cmd::Ping).is_ok() {
        return Ok(());
    }
    let _ = std::fs::remove_file(socket_for(profile));
    let log = dir.join("host.log");
    let log_file = std::fs::File::create(&log).map_err(|error| format!("{}: {}", log.display(), crate::io_words::why_at(&log, &error)))?;
    let mut host = spawn(&dir, log_file)?;
    let until = Instant::now() + within;
    while Instant::now() < until {
        if send(profile, &Cmd::Ping).is_ok() {
            return Ok(());
        }
        if let Ok(Some(_)) = host.try_wait() {
            let said = std::fs::read_to_string(&log).unwrap_or_default();
            let said = said.trim();
            return Err(if said.is_empty() { "the browser did not start".to_string() } else { said.to_string() });
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = host.kill();
    let _ = host.wait();
    Err(if within >= START_WITHIN { "the browser did not start in a minute".to_string() } else { format!("the browser did not start in {} seconds", within.as_secs()) })
}

/// What waiting for the claim on a start came to.
enum Claim {
    /// This start holds it. A place that has no locks gives none (`None`), and the start goes on as it did, with no claim.
    Held(Option<StartClaim>),
    /// The browser answered while the claim was waited for: another start made it, and there is nothing left to do.
    Up,
    /// The claim was not free by the time that the start was given.
    Late,
}

/// The claim on the start of a profile's host: a lock on `start.lock` in the profile's own folder, held until it is dropped. The system lets go of it when the process ends, however it ends,
/// so that a start that was killed leaves nobody waiting for ever.
struct StartClaim(std::fs::File);

impl Drop for StartClaim {
    fn drop(&mut self) {
        crate::os_socket::unlock(&self.0);
    }
}

/// The claim on the start of `profile`, waited for until `within` is over. Whoever holds it is at the start, so while it is waited for the host is asked for, and a host that answers ends the wait.
fn claim_start(profile: &str, dir: &Path, within: Duration) -> Result<Claim, String> {
    let path = dir.join("start.lock");
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|error| format!("{}: {}", path.display(), crate::io_words::why_at(&path, &error)))?;
    let until = Instant::now() + within;
    loop {
        match crate::os_socket::try_lock(&file) {
            crate::os_socket::Lock::Taken => return Ok(Claim::Held(Some(StartClaim(file)))),
            crate::os_socket::Lock::Unknown => return Ok(Claim::Held(None)),
            crate::os_socket::Lock::Busy => {}
        }
        if send(profile, &Cmd::Ping).is_ok() {
            return Ok(Claim::Up);
        }
        if Instant::now() >= until {
            return Ok(Claim::Late);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// `cursio browser`.
pub fn command(args: &[String]) -> i32 {
    let plan = match plan(args) {
        Ok(plan) => plan,
        Err(message) if message.is_empty() => {
            print!("{USAGE}");
            return 0;
        }
        Err(message) => {
            eprintln!("cursio: browser: {message}\n\n{USAGE}");
            return 2;
        }
    };
    match plan.job {
        Job::Host => match serve(&plan.profile, plan.headed, Duration::from_secs_f64(plan.idle * 60.0)) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("cursio: browser: {error}");
                1
            }
        },
        Job::Start => match ensure(&plan.profile, plan.headed, plan.idle) {
            Ok(()) => match send(&plan.profile, &Cmd::Status) {
                Ok(answer) => say(answer),
                Err(error) => {
                    eprintln!("cursio: browser: {}", crate::io_words::why(&error));
                    1
                }
            },
            Err(error) => {
                eprintln!("cursio: browser: {error}");
                1
            }
        },
        Job::Run(Cmd::Stop) => match send(&plan.profile, &Cmd::Stop) {
            Ok(answer) => say(answer),
            Err(_) => {
                println!("not running");
                0
            }
        },
        Job::Run(Cmd::Status) => match send(&plan.profile, &Cmd::Status) {
            Ok(answer) => say(answer),
            Err(_) => {
                println!("not running (any command starts it)");
                0
            }
        },
        Job::Run(cmd) => {
            if let Err(error) = ensure(&plan.profile, plan.headed, plan.idle) {
                eprintln!("cursio: browser: {error}");
                return 1;
            }
            match send(&plan.profile, &cmd) {
                Ok(answer) => say(answer),
                Err(error) => {
                    eprintln!("cursio: browser: {}", crate::io_words::why(&error));
                    1
                }
            }
        }
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod idle_tests;
#[cfg(test)]
mod knock_tests;
#[cfg(test)]
mod address_tests;
#[cfg(test)]
mod win_tests;
#[cfg(test)]
mod standing_tests;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
#[path = "../browser_bounds_tests.rs"]
mod bounds_tests;
#[cfg(test)]
mod profile_folder_tests;
#[cfg(test)]
mod cache_flag_tests;
#[cfg(test)]
mod tests {
    use super::*;

    // ---- the pipes

    #[test]
    fn messages_are_cut_at_the_zero_bytes_whatever_the_pieces() {
        let mut splitter = Splitter::default();
        assert!(splitter.feed(b"{\"id\":1").is_empty());
        let got = splitter.feed(b"}\0{\"id\":2}\0{\"id");
        assert_eq!(got, vec![b"{\"id\":1}".to_vec(), b"{\"id\":2}".to_vec()]);
        let got = splitter.feed(b"\":3}\0\0");
        assert_eq!(got, vec![b"{\"id\":3}".to_vec()], "empty messages are nothing");
    }

    #[cfg(unix)]
    #[test]
    fn a_stale_lock_never_ends_a_process_that_is_not_the_browser_of_that_profile() {
        use std::process::Command;
        // A long name, as the real folder of a profile is: its flag is far past the 80 columns that `ps` cuts a line at.
        let dir = Path::new("/tmp/cursio-browser-profile-that-does-not-exist-with-a-name-long-enough-to-run-past-eighty-columns");
        // This test's own process has nothing to do with the profile, and a process number that is not in use is no process at all.
        assert!(!was_started_for(std::process::id() as i32, dir), "an unrelated process is left alone");
        assert!(!was_started_for(i32::MAX - 1, dir), "a number nobody has is not a browser");
        // A process that does carry the profile's `--user-data-dir` is the one the lock is about. It waits for a line on its input, which
        // stays open, and has a command after the wait so that the shell does not turn itself into another program and lose its words.
        let mut child = Command::new("sh")
            .args(["-c", "read line; true", "browser"])
            .arg(format!("--user-data-dir={}", dir.display()))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("a shell");
        // The kernel gives a program's arguments a moment after the program has begun (on Linux a read of `/proc/PID/cmdline` right after the
        // spawn can find it empty, more often on a busy machine): wait for them, and only then ask the question that has to say no.
        let began = std::time::Instant::now();
        let mut found = was_started_for(child.id() as i32, dir);
        while !found && began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(10)) {
            std::thread::sleep(std::time::Duration::from_millis(10));
            found = was_started_for(child.id() as i32, dir);
        }
        let other = was_started_for(child.id() as i32, Path::new("/tmp/cursio-browser-profile-of-someone-else"));
        let _ = child.kill();
        let _ = child.wait();
        assert!(found, "the process started for the profile is found by its folder");
        assert!(!other, "the folder of another profile does not match it");
    }

    /// A browser that is not one: it answers what it is asked on a pair of pipes.
    #[cfg(unix)]
    pub(super) fn pretend_browser(
        answer: impl Fn(&Value) -> Vec<Value> + Send + 'static,
    ) -> (Arc<Cdp>, std::thread::JoinHandle<()>) {
        let (read_at_it, write_to_it) = pipe().expect("a pipe");
        let (read_from_it, write_at_it) = pipe().expect("a pipe");
        // SAFETY: descriptors made here, that nothing else owns.
        let (to, from, it_reads, it_writes) = unsafe {
            (
                std::fs::File::from_raw_fd(write_to_it),
                std::fs::File::from_raw_fd(read_from_it),
                std::fs::File::from_raw_fd(read_at_it),
                std::fs::File::from_raw_fd(write_at_it),
            )
        };
        let cdp = Cdp::new(to, from);
        let thread = std::thread::spawn(move || {
            let mut it_reads = it_reads;
            let mut it_writes = it_writes;
            let mut splitter = Splitter::default();
            let mut buffer = [0_u8; 4096];
            while let Ok(got) = it_reads.read(&mut buffer) {
                if got == 0 {
                    break;
                }
                for message in splitter.feed(&buffer[..got]) {
                    let asked: Value = serde_json::from_slice(&message).expect("json");
                    for reply in answer(&asked) {
                        if reply.is_null() {
                            return;
                        }
                        let mut bytes = serde_json::to_vec(&reply).expect("json");
                        bytes.push(0);
                        if it_writes.write_all(&bytes).is_err() {
                            return;
                        }
                    }
                }
            }
        });
        (cdp, thread)
    }

    #[cfg(unix)]
    #[test]
    fn a_call_is_answered_with_what_the_browser_says_or_what_it_refuses() {
        let (cdp, _thread) = pretend_browser(|asked| {
            let id = asked["id"].clone();
            match asked["method"].as_str() {
                Some("Browser.getVersion") => vec![json!({"id": id, "result": {"product": "Pretend/1"}})],
                Some("Page.navigate") => vec![
                    // News comes before the answer, as it does.
                    json!({"method": "Page.loadEventFired", "params": {"timestamp": 1}, "sessionId": asked["sessionId"]}),
                    json!({"id": id, "result": {"frameId": "f"}}),
                ],
                _ => vec![json!({"id": id, "error": {"code": -32601, "message": "no such method"}})],
            }
        });
        let news = cdp.listen();
        let version = cdp.call(None, "Browser.getVersion", json!({})).expect("answered");
        assert_eq!(version["product"], "Pretend/1");
        let went = cdp.call(Some("S1"), "Page.navigate", json!({"url": "about:blank"})).expect("answered");
        assert_eq!(went["frameId"], "f");
        let event = news.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2))).expect("news");
        assert_eq!(event.method, "Page.loadEventFired");
        assert_eq!(event.session.as_deref(), Some("S1"));
        let refused = cdp.call(None, "Nothing.at.all", json!({}));
        assert_eq!(refused, Err("no such method".to_string()));
    }

    #[cfg(unix)]
    #[test]
    fn a_browser_that_does_not_answer_is_given_up_on() {
        let (cdp, thread) = pretend_browser(|_| Vec::new());
        let slow = cdp.call_within(None, "Browser.getVersion", json!({}), Duration::from_millis(200));
        assert!(slow.is_err_and(|error| error.contains("no answer")));
        assert!(!cdp.gone(), "a slow browser is not one that has ended");
        // It is the pipe to it closing that ends it.
        drop(cdp);
        thread.join().expect("the pretend browser ended with the pipe");
    }

    #[cfg(unix)]
    #[test]
    fn a_browser_that_ends_in_the_middle_of_a_call_is_known_to_have() {
        // `null` is the pretend browser going away.
        let (cdp, thread) = pretend_browser(|_| vec![Value::Null]);
        let said = cdp.call_within(None, "Page.enable", json!({}), Duration::from_secs(20));
        assert_eq!(said, Err("the browser ended".to_string()));
        thread.join().expect("it ended");
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(2));
        while !cdp.gone() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(cdp.gone());
        let after = cdp.call(None, "Page.enable", json!({}));
        assert_eq!(after, Err("the browser ended".to_string()));
    }

    // ---- what a page looks like

    fn n(id: &str, role: &str, name: &str, kids: &[&str]) -> Value {
        json!({
            "nodeId": id,
            "ignored": false,
            "role": {"type": "role", "value": role},
            "name": {"type": "computedString", "value": name},
            "childIds": kids,
            "backendDOMNodeId": 100 + id.parse::<i64>().unwrap_or(0),
        })
    }

    fn with(mut node: Value, name: &str, value: Value) -> Value {
        let kind = if value.is_boolean() { "booleanOrUndefined" } else { "string" };
        let property = json!({"name": name, "value": {"type": kind, "value": value}});
        match node.get_mut("properties").and_then(Value::as_array_mut) {
            Some(properties) => properties.push(property),
            None => node["properties"] = json!([property]),
        }
        node
    }

    fn valued(mut node: Value, value: &str) -> Value {
        node["value"] = json!({"type": "string", "value": value});
        node
    }

    fn ignored(mut node: Value) -> Value {
        node["ignored"] = json!(true);
        node
    }

    /// A tree as the browser sends it: each node knows its parent.
    fn tree(mut nodes: Vec<Value>) -> Vec<Value> {
        let kids: Vec<(String, Vec<String>)> = nodes
            .iter()
            .map(|node| {
                (
                    node["nodeId"].as_str().unwrap_or("").to_string(),
                    node["childIds"]
                        .as_array()
                        .map(|kids| kids.iter().filter_map(Value::as_str).map(str::to_string).collect())
                        .unwrap_or_default(),
                )
            })
            .collect();
        for (parent, kids) in kids {
            for kid in kids {
                if let Some(node) = nodes.iter_mut().find(|node| node["nodeId"] == kid.as_str()) {
                    node["parentId"] = json!(parent);
                }
            }
        }
        nodes
    }

    #[test]
    fn a_page_is_a_few_lines_with_a_number_on_what_can_be_used() {
        let nodes = tree(vec![
            n("1", "RootWebArea", "Test page", &["2", "3", "4", "7", "9", "11"]),
            n("2", "heading", "Welcome", &["20"]),
            n("20", "StaticText", "Welcome", &[]),
            n("3", "paragraph", "", &["21", "5", "22"]),
            n("21", "StaticText", "Read the ", &[]),
            with(n("5", "link", "docs", &["23"]), "url", json!("https://example.com/docs")),
            n("23", "StaticText", "docs", &[]),
            n("22", "StaticText", " first.", &[]),
            n("4", "form", "Sign up", &["6", "8", "12", "10"]),
            valued(n("6", "textbox", "Your name", &[]), "Ada"),
            with(n("8", "checkbox", "Subscribe", &[]), "checked", json!("true")),
            with(n("12", "button", "Send", &[]), "disabled", json!(true)),
            n("10", "LabelText", "Your name", &["24"]),
            n("24", "StaticText", "Your name", &[]),
            n("7", "list", "", &["13", "14"]),
            n("13", "listitem", "", &["15", "25"]),
            n("15", "ListMarker", "\u{2022} ", &[]),
            n("25", "StaticText", "one", &[]),
            n("14", "listitem", "", &["16", "26"]),
            n("16", "ListMarker", "\u{2022} ", &[]),
            n("26", "StaticText", "two", &[]),
            n("9", "image", "A cat", &[]),
            n("11", "Iframe", "", &[]),
        ]);
        let page = outline(&nodes, "Test page", "http://localhost/", 10_000);
        assert_eq!(
            page.text,
            "page \"Test page\" http://localhost/\n\
             heading1 \"Welcome\"\n\
             Read the\n\
             [1] link \"docs\" \u{2192} https://example.com/docs\n\
             first.\n\
             form \"Sign up\"\n\
             \x20 [2] textbox \"Your name\" = \"Ada\"\n\
             \x20 [3] checkbox \"Subscribe\" [checked]\n\
             \x20 [4] button \"Send\" (disabled)\n\
             - one\n\
             - two\n\
             image \"A cat\"\n\
             iframe (not shown)\n"
        );
        assert_eq!(page.refs, vec![105, 106, 108, 112], "each number is the browser's own for the element");
    }

    #[test]
    fn a_list_to_choose_from_says_what_is_in_it_and_a_box_nobody_named_is_left_out() {
        let nodes = tree(vec![
            n("1", "RootWebArea", "", &["2", "3", "4", "5"]),
            valued(n("2", "combobox", "Country", &["6"]), "France"),
            n("6", "MenuListPopup", "", &["7", "8"]),
            with(n("7", "option", "Germany", &[]), "selected", json!(false)),
            with(n("8", "option", "France", &[]), "selected", json!(true)),
            n("3", "generic", "", &["9"]),
            n("9", "StaticText", "just words", &[]),
            with(n("4", "generic", "Open the menu", &[]), "focusable", json!(true)),
            ignored(n("5", "none", "", &["10"])),
            with(n("10", "tab", "Settings", &[]), "selected", json!(true)),
        ]);
        let page = outline(&nodes, "", "about:blank", 10_000);
        assert_eq!(
            page.text,
            "page \"\" about:blank\n\
             [1] combobox \"Country\" = \"France\" (Germany | France)\n\
             just words\n\
             [2] clickable \"Open the menu\"\n\
             [3] tab \"Settings\" [selected]\n"
        );
    }

    #[test]
    fn a_page_with_nothing_on_it_says_so_and_a_long_one_is_cut_with_a_count() {
        let empty = tree(vec![n("1", "RootWebArea", "", &[])]);
        assert_eq!(outline(&empty, "", "about:blank", 1000).text, "page \"\" about:blank\n(nothing to see on it)\n");

        let mut nodes = vec![n("1", "RootWebArea", "Long", &[])];
        let mut kids = Vec::new();
        for at in 0..50 {
            let id = format!("{}", at + 2);
            nodes.push(n(&id, "button", &format!("Button {at}"), &[]));
            kids.push(id);
        }
        nodes[0]["childIds"] = json!(kids);
        let page = outline(&tree(nodes), "Long", "http://x/", 300);
        let lines: Vec<&str> = page.text.lines().collect();
        assert!(lines.len() < 15, "{}", page.text);
        assert!(lines.last().is_some_and(|last| last.contains("more lines")), "{}", page.text);
        assert!(page.text.len() < 400);
        assert_eq!(page.refs.len(), 50, "everything that is not shown can still be told about by number");
    }

    #[test]
    fn what_a_heading_says_is_said_once() {
        let nodes = tree(vec![
            n("1", "RootWebArea", "", &["2", "3"]),
            with(n("2", "heading", "Chapter 2", &["4", "5"]), "level", json!(2)),
            n("4", "StaticText", "Chapter ", &[]),
            n("5", "StaticText", "2", &[]),
            n("3", "StaticText", "After.", &[]),
        ]);
        let page = outline(&nodes, "T", "u", 1000);
        assert_eq!(page.text, "page \"T\" u\nheading2 \"Chapter 2\"\nAfter.\n");
    }

    #[test]
    fn a_cyclic_or_deep_accessibility_tree_ends() {
        let cyc_a = n("1", "RootWebArea", "", &["2", "3"]);
        let mut cyc_b = n("2", "combobox", "Pick", &["1"]);
        cyc_b["parentId"] = json!("3");
        let mut cyc_c = n("3", "option", "One", &["2"]);
        cyc_c["parentId"] = json!("2");
        let page = outline(&[cyc_a, cyc_b, cyc_c], "Cycle", "about:blank", 1000);
        assert!(page.text.contains("combobox \"Pick\""), "{}", page.text);
    }

    // ---- what is asked

    #[test]
    fn an_address_is_what_a_person_would_type() {
        assert_eq!(address("example.com"), Ok("https://example.com".to_string()));
        assert_eq!(address("  https://example.com/a?b=1 "), Ok("https://example.com/a?b=1".to_string()));
        assert_eq!(address("localhost:8080/x"), Ok("http://localhost:8080/x".to_string()));
        assert_eq!(address("127.0.0.1:9000"), Ok("http://127.0.0.1:9000".to_string()));
        assert_eq!(address("example.com:3000"), Ok("https://example.com:3000".to_string()));
        assert_eq!(address("file:///tmp/a.html"), Ok("file:///tmp/a.html".to_string()));
        assert_eq!(address("about:blank"), Ok("about:blank".to_string()));
        assert!(address("javascript:alert(1)").is_err_and(|error| error.contains("javascript")));
        assert!(address("chrome://settings").is_err());
        assert!(address("view-source:https://example.com").is_err());
        assert!(address("").is_err());
        assert!(address("two words").is_err());
    }

    #[test]
    fn keys_are_told_as_a_page_expects_them() {
        let enter = key_press("Enter").expect("enter");
        assert_eq!((enter.key.as_str(), enter.vk, enter.text.as_deref(), enter.modifiers), ("Enter", 13, Some("\r"), 0));
        let tab = key_press("shift+tab").expect("shift tab");
        assert_eq!((tab.key.as_str(), tab.modifiers, tab.text), ("Tab", 8, None));
        let all = key_press("Control+a").expect("select all");
        assert_eq!((all.code.as_str(), all.modifiers, all.text), ("KeyA", 2, None), "a shortcut types nothing");
        let letter = key_press("q").expect("a letter");
        assert_eq!((letter.key.as_str(), letter.text.as_deref(), letter.vk), ("q", Some("q"), 81));
        let digit = key_press("7").expect("a digit");
        assert_eq!((digit.code.as_str(), digit.vk), ("Digit7", 55));
        assert_eq!(key_press("ArrowDown").map(|key| key.vk), Some(40));
        assert_eq!(key_press("down").map(|key| key.key), Some("ArrowDown".to_string()));
        assert_eq!(key_press("F5").map(|key| key.vk), Some(116));
        assert_eq!(key_press("Meta+Shift+z").map(|key| key.modifiers), Some(12));
        assert_eq!(key_press("Control++").map(|key| (key.key, key.modifiers)), Some(("+".to_string(), 2)));
        assert_eq!(key_press("+").map(|key| key.key), Some("+".to_string()));
        assert!(key_press("Hyper+a").is_none());
        assert!(key_press("Enterr").is_none());
        assert!(key_press("").is_none());
    }

    #[test]
    fn a_picture_comes_out_of_the_text_it_was_sent_as() {
        assert_eq!(unbase64("aGVsbG8="), Some(b"hello".to_vec()));
        assert_eq!(unbase64("aGVsbG8"), Some(b"hello".to_vec()));
        assert_eq!(unbase64("aGVs\nbG8="), Some(b"hello".to_vec()));
        assert_eq!(unbase64("iVBORw0KGgo="), Some(vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]));
        assert_eq!(unbase64(""), Some(Vec::new()));
        assert_eq!(unbase64("a$b"), None);
    }

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn the_command_line_comes_to_the_commands() {
        let run = |line: &str| plan(&words(line)).map(|plan| plan.job);
        assert_eq!(run("open example.com"), Ok(Job::Run(Cmd::Open { url: "example.com".to_string() })));
        assert_eq!(run("snapshot"), Ok(Job::Run(Cmd::Snapshot { max: 12_000 })));
        assert_eq!(run("snapshot --max 500"), Ok(Job::Run(Cmd::Snapshot { max: 500 })));
        assert_eq!(run("click [3]"), Ok(Job::Run(Cmd::Click { target: 3, double: false })));
        assert_eq!(run("click 3 --double"), Ok(Job::Run(Cmd::Click { target: 3, double: true })));
        assert_eq!(
            run("type 2 hello there --enter"),
            Ok(Job::Run(Cmd::Type { target: 2, text: "hello there".to_string(), enter: true, append: false }))
        );
        assert_eq!(
            run("type 2 -- --not-an-option"),
            Ok(Job::Run(Cmd::Type { target: 2, text: "--not-an-option".to_string(), enter: false, append: false }))
        );
        assert_eq!(
            run("type 5 -- \"\""),
            Ok(Job::Run(Cmd::Type { target: 5, text: "\"\"".to_string(), enter: false, append: false })),
            "(the shell makes an empty word of it; here it is two quote marks)"
        );
        assert_eq!(run("select 4 New York"), Ok(Job::Run(Cmd::Select { target: 4, value: "New York".to_string() })));
        assert_eq!(run("press Control+a"), Ok(Job::Run(Cmd::Press { key: "Control+a".to_string() })));
        // A whole path of the system that runs the test: with no drive a path is not whole on Windows, and is made whole by the folder it is run in.
        let shot = crate::testkit::whole("/tmp/a.png");
        assert_eq!(run(&format!("shot -o {shot} --full")), Ok(Job::Run(Cmd::Shot { out: Some(shot.clone()), full: true })));
        assert_eq!(run("eval document.title"), Ok(Job::Run(Cmd::Eval { js: "document.title".to_string() })));
        assert_eq!(run("eval 1 + 2"), Ok(Job::Run(Cmd::Eval { js: "1 + 2".to_string() })));
        assert_eq!(run("tab 2"), Ok(Job::Run(Cmd::Tab { index: 2 })));
        assert_eq!(run("newtab"), Ok(Job::Run(Cmd::NewTab { url: None })));
        assert_eq!(run("newtab example.com"), Ok(Job::Run(Cmd::NewTab { url: Some("example.com".to_string()) })));
        assert_eq!(run("closetab"), Ok(Job::Run(Cmd::CloseTab { index: None })));
        assert_eq!(run("closetab 2"), Ok(Job::Run(Cmd::CloseTab { index: Some(2) })));
        assert_eq!(
            run("wait --text Done --timeout 5"),
            Ok(Job::Run(Cmd::Wait { text: Some("Done".to_string()), gone: None, seconds: 5 }))
        );
        assert_eq!(run("wait 3"), Ok(Job::Run(Cmd::Wait { text: None, gone: None, seconds: 3 })));
        assert_eq!(run("stop"), Ok(Job::Run(Cmd::Stop)));
        assert_eq!(run("start --headed"), Ok(Job::Start));
        let named = plan(&words("--profile work status")).expect("a plan");
        assert_eq!(named.profile, "work");
        assert_eq!(named.job, Job::Run(Cmd::Status));
        assert!(plan(&words("--host --profile x --idle 5")).is_ok_and(|plan| plan.job == Job::Host && plan.idle == 5.0));
        assert!(plan(&words("--host --idle 0.1")).is_ok_and(|plan| plan.idle == 0.1));
        assert!(plan(&words("--host --idle 0")).is_err());
        assert!(plan(&words("--host --idle soon")).is_err());
    }

    #[test]
    fn a_link_that_a_program_hands_over_as_browser_comes_without_the_switches_it_adds() {
        let run = |line: &str| plan(&words(line)).map(|plan| plan.job);
        let open = |url: &str| Ok(Job::Run(Cmd::Open { url: url.to_string() }));
        assert_eq!(run("open --new-window https://example.com/a?b=1&c=2"), open("https://example.com/a?b=1&c=2"));
        assert_eq!(run("open -new-tab http://localhost:5173/"), open("http://localhost:5173/"));
        assert_eq!(run("open https://example.com/ --incognito"), open("https://example.com/"));
        assert_eq!(run("goto example.com"), open("example.com"));
        assert_eq!(run("go file:///tmp/a.html"), open("file:///tmp/a.html"));
        assert_eq!(run("open --new-window"), Err("open wants an address".to_string()));
        assert_eq!(run("open -x"), Err("open wants an address".to_string()));
        assert!(USAGE.contains("BROWSER='cursio browser open'"), "the usage says how to make it the browser of the tools");
    }

    #[test]
    fn what_cannot_be_done_is_said_before_anything_is() {
        for line in [
            "",
            "open",
            "click",
            "click abc",
            "click 0",
            "type 2",
            "type",
            "select 2",
            "tab",
            "tab x",
            "wait",
            "frobnicate",
            "snapshot --max",
            "snapshot --max many",
            "--nothing open x.com",
        ] {
            assert!(plan(&words(line)).is_err(), "`{line}` should not be a command");
        }
        assert_eq!(plan(&words("--help")), Err(String::new()));
    }

    #[test]
    fn a_command_goes_over_the_socket_as_one_line_and_comes_back_the_same() {
        let cmd = Cmd::Type { target: 3, text: "a \"quoted\"\nline".to_string(), enter: true, append: false };
        let line = serde_json::to_string(&cmd).expect("json");
        assert!(!line.contains('\n'));
        assert_eq!(serde_json::from_str::<Cmd>(&line).expect("back"), cmd);
        assert!(serde_json::from_str::<Cmd>(r#"{"cmd":"launch_missiles"}"#).is_err());
    }

    #[test]
    fn profiles_cannot_leave_their_place() {
        let path = data_for("../../etc");
        // Mended to the new fact (b3130): a name that was changed has the hash of the name after its safe letters, so that it is no other name's folder. The pin said the safe letters alone.
        assert!(path.parent().is_some_and(|parent| parent.ends_with("browser")), "{}", path.display());
        assert!(path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("______etc-")), "{}", path.display());
        assert_eq!(socket_for("a b"), data_for("a b").join("host.sock"));
        assert!(socket_for("a_b").ends_with("browser/a_b/host.sock"), "a name that is safe keeps its folder");
    }

    #[cfg(unix)]
    #[test]
    fn shot_resolves_relative_paths_against_caller_cwd_and_checks_default_folder_owner_and_mode() {
        #[cfg(unix)]
        use std::os::unix::fs::{MetadataExt, PermissionsExt};

        assert_eq!(
            resolve_shot_out(Some("sub/page.png".to_string()), Some(Path::new("/work/here"))),
            Some("/work/here/sub/page.png".to_string())
        );
        assert_eq!(
            resolve_shot_out(Some("/tmp/page.png".to_string()), Some(Path::new("/work/here"))),
            Some("/tmp/page.png".to_string())
        );
        let planned = plan(&words("shot -o relative-shot.png")).expect("planned");
        let Job::Run(Cmd::Shot { out: Some(resolved), full: false }) = planned.job else { panic!("expected Cmd::Shot") };
        assert!(Path::new(&resolved).is_absolute() && resolved.ends_with("relative-shot.png"), "{resolved}");

        let root = std::env::temp_dir().join(format!("cursio-browser-shot-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("cursio-browser-u");
        let uid = unsafe { libc::geteuid() };

        // Fresh default folder is created 0700 and file is created 0600 with create_new.
        let saved = save_shot_to(None, &dir, uid, 42, b"png-bytes").expect("saved");
        assert_eq!(std::fs::metadata(&dir).expect("dir").mode() & 0o777, 0o700);
        assert_eq!(std::fs::metadata(&saved).expect("file").mode() & 0o777, 0o600);
        assert_eq!(std::fs::read(&saved).expect("read"), b"png-bytes");

        // A second shot in the same millisecond does not clobber the first: create_new picks the next name.
        let second = save_shot_to(None, &dir, uid, 42, b"second-bytes").expect("second");
        assert_ne!(saved, second);
        assert_eq!(std::fs::read(&saved).expect("first intact"), b"png-bytes");

        // Wrong owner is refused.
        assert!(save_shot_to(None, &dir, uid.wrapping_add(1), 43, b"no").is_err());

        // Wrong mode (group/other accessible) is refused.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        assert!(save_shot_to(None, &dir, uid, 44, b"no").is_err());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_shots_that_are_kept_among_the_temporary_files_stay_within_a_cap_and_a_path_that_was_asked_for_is_never_taken() {
        // A Windows does not clear its temporary folder by itself, so every shot stayed there: three hundred shots of a kilobyte come here in a blink, far faster
        // than a week of use brings them, to a folder that may hold ten.
        let place = crate::testkit::scratch::Scratch::new("browser-shots-cap");
        let dir = place.path().join("cursio-browser-u");
        let uid = crate::os_fs::effective_user();
        let shot = vec![7u8; 1_000];
        let mut last = PathBuf::new();
        for stamp in 0..300_u128 {
            last = save_shot_within(None, &dir, uid, stamp, &shot, 10_000).expect("saved");
        }
        let sizes: Vec<u64> = std::fs::read_dir(&dir).expect("folder").map(|entry| entry.expect("entry").metadata().expect("metadata").len()).collect();
        assert!(sizes.iter().sum::<u64>() <= 10_000, "{} shots of {} bytes are in a folder that may hold 10000", sizes.len(), sizes.iter().sum::<u64>());
        assert!(last.is_file(), "the shot that was made last is the one that stays");

        // A path that was asked for with `-o` is the person's: it is written where it was said, whatever the folder weighs, and nothing takes it away.
        let mine = place.path().join("mine.png");
        save_shot_within(Some(mine.to_str().expect("a path of words")), &dir, uid, 9_999, &shot, 10_000).expect("saved");
        save_shot_within(None, &dir, uid, 10_000, &shot, 10_000).expect("saved");
        assert_eq!(std::fs::read(&mine).expect("kept"), shot);
    }

    #[test]
    fn control_characters_in_titles_urls_and_page_text_do_not_reach_the_terminal() {
        assert_eq!(squash("Hello \x1b[31mred\x07\tworld\nnext"), "Hello [31mred world next");
        let page = outline(
            &[
                json!({"nodeId": "1", "role": {"value": "RootWebArea"}, "childIds": ["2"]}),
                json!({
                    "nodeId": "2",
                    "parentId": "1",
                    "backendDOMNodeId": 10,
                    "role": {"value": "link"},
                    "name": {"value": "Click \x1b[2Jhere\x07"},
                    "properties": [{"name": "url", "value": {"value": "https://example.com/a\nb\x1b[31m"}}]
                }),
            ],
            "Title \x1b[31mRed\x07",
            "https://example.com/path\nwith\x1bnewline",
            12_000,
        );
        assert!(
            !page.text.chars().any(|ch| ch.is_control() && ch != '\n'),
            "snapshot outline must not contain non-newline control characters: {:?}",
            page.text
        );
        assert!(page.text.starts_with("page \"Title [31mRed\" https://example.com/path with newline\n"), "{}", page.text);
        assert!(page.text.contains("[1] link \"Click [2Jhere\" \u{2192} https://example.com/a b [31m\n"), "{}", page.text);

        let scrubbed = scrub_terminal_text("line 1\x1b[31m\x07\nline 2\tok");
        assert_eq!(scrubbed, "line 1\u{FFFD}[31m\u{FFFD}\nline 2\tok");
    }

    // ---- where a browser is looked for

    /// A home that has the caches of Puppeteer and Playwright: a program (an empty file) at each of `programs`, under it.
    fn home_with(name: &str, programs: &[&str]) -> PathBuf {
        let home = std::env::temp_dir().join(format!("cursio-browser-home-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        for program in programs {
            let file = home.join(program);
            std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
            std::fs::write(&file, "").expect("written");
        }
        home
    }

    const TESTING: &str = "Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing";

    #[test]
    fn the_browsers_that_puppeteer_and_playwright_downloaded_are_found_newest_first() {
        let puppeteer = ".cache/puppeteer/chrome";
        let shell = ".cache/puppeteer/chrome-headless-shell";
        let playwright = "Library/Caches/ms-playwright";
        let programs = [
            // 9 is older than 131 though it sorts after it as a word.
            format!("{puppeteer}/mac_arm-9.0.1/chrome-mac-arm64/{TESTING}"),
            format!("{puppeteer}/mac_arm-131.0.6778.204/chrome-mac-arm64/{TESTING}"),
            format!("{shell}/mac_arm-131.0.6778.204/chrome-headless-shell-mac-arm64/chrome-headless-shell"),
            format!("{playwright}/chromium-999/chrome-mac/{TESTING}"),
            format!("{playwright}/chromium-1155/chrome-mac/{TESTING}"),
            // Not Chromium to run: another tool's download, Playwright's headless shell, a download that did not finish.
            format!("{playwright}/ffmpeg-1011/ffmpeg-mac"),
            format!("{playwright}/chromium_headless_shell-1155/chrome-mac/headless_shell"),
            format!("{puppeteer}/mac_arm-140.0.1/chrome-mac-arm64/Readme"),
        ];
        let home = home_with("found", &programs.iter().map(String::as_str).collect::<Vec<_>>());
        let found: Vec<String> =
            downloaded_browsers(&home).iter().map(|path| path.strip_prefix(&home).expect("under home").to_string_lossy().replace('\\', "/")).collect();
        let _ = std::fs::remove_dir_all(&home);
        assert_eq!(
            found,
            [
                format!("{puppeteer}/mac_arm-131.0.6778.204/chrome-mac-arm64/{TESTING}"),
                format!("{puppeteer}/mac_arm-9.0.1/chrome-mac-arm64/{TESTING}"),
                format!("{shell}/mac_arm-131.0.6778.204/chrome-headless-shell-mac-arm64/chrome-headless-shell"),
                format!("{playwright}/chromium-1155/chrome-mac/{TESTING}"),
                format!("{playwright}/chromium-999/chrome-mac/{TESTING}"),
            ]
        );
    }

    #[test]
    fn a_home_with_no_downloads_has_no_browsers_and_a_plain_file_is_not_a_version() {
        let home = home_with("none", &[".cache/puppeteer/chrome/.DS_Store", "Library/Caches/ms-playwright/chromium-1155"]);
        assert!(downloaded_browsers(&home).is_empty(), "files where folders should be, and no programs");
        let _ = std::fs::remove_dir_all(&home);
        assert!(downloaded_browsers(&home).is_empty(), "a home with no caches at all");
    }

    #[test]
    fn what_is_downloaded_is_looked_for_last_and_on_a_mac_only_and_a_named_browser_is_the_only_one() {
        let home = home_with("order", &[&format!(".cache/puppeteer/chrome/mac_arm-131.0.1/chrome-mac-arm64/{TESTING}")]);
        // The list of a PATH is cut at a colon on a Unix and at a semicolon on Windows: the system joins it, and the folders are whole for the system
        // (a folder with no drive is no folder from the root on Windows, and is left out of a PATH).
        let whole = crate::testkit::whole;
        let path = std::env::join_paths([whole("/opt/a"), whole("/opt/b")]).expect("a list of two folders");
        let downloaded = home.join(format!(".cache/puppeteer/chrome/mac_arm-131.0.1/chrome-mac-arm64/{TESTING}"));
        let all = candidates_in(None, None, Some(&home), Some(&path), true, None);
        // The apps are first, then what is on the PATH, and then what was downloaded; each once.
        let at = |wanted: &Path| all.iter().position(|path| path == wanted);
        let (app, user_app, named, last) = (
            at(Path::new("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")),
            at(&home.join("Applications/Google Chrome.app/Contents/MacOS/Google Chrome")),
            at(Path::new(&whole("/opt/b/brave-browser"))),
            at(&downloaded),
        );
        assert!(app.is_some() && user_app.is_some() && named.is_some() && last.is_some(), "{all:?}");
        assert!(app < named && user_app < named && named < last, "{all:?}");
        assert_eq!(last, Some(all.len() - 1), "nothing comes after what was downloaded: {all:?}");
        // Not a Mac: no app, and no folder of a Mac's cache is looked at.
        let elsewhere = candidates_in(None, None, Some(&home), Some(&path), false, None);
        assert!(!elsewhere.contains(&downloaded) && elsewhere.iter().all(|path| !path.starts_with("/Applications")), "{elsewhere:?}");
        assert_eq!(elsewhere.len(), 6 * 2, "the six names in each of the two folders of the PATH");
        // One that was named is the one, and nothing is looked for besides it (an empty name is no name).
        let named = std::ffi::OsString::from("/mine/chromium");
        assert_eq!(candidates_in(None, Some(named.clone()), Some(&home), Some(&path), true, None), [PathBuf::from("/mine/chromium")]);
        assert_eq!(candidates_in(None, Some(std::ffi::OsString::new()), Some(&home), Some(&path), true, None), all);
        // MENDED (build259): `candidates_in` has a new first argument, the browser that the config's `browser_path` names. It is the one
        // place that is looked at, before what `CURSIO_BROWSER` names; blanks are none.
        assert_eq!(candidates_in(Some("/chosen/chrome"), Some(named), Some(&home), Some(&path), true, None), [PathBuf::from("/chosen/chrome")]);
        assert_eq!(candidates_in(Some("  "), None, Some(&home), Some(&path), true, None), all);
        let _ = std::fs::remove_dir_all(&home);
    }

    // ---- the control lease

    #[cfg(unix)]
    fn lease_test_host() -> Arc<Host> {
        let (cdp, _thread) = pretend_browser(|asked| {
            let id = asked["id"].clone();
            match asked["method"].as_str() {
                Some("Target.getTargets") => vec![json!({
                    "id": id,
                    "result": {
                        "targetInfos": [
                            {"targetId": "T1", "type": "page", "title": "Sign in", "url": "https://example.com/login"},
                            {"targetId": "T2", "type": "page", "title": "Second", "url": "https://example.com/two"}
                        ]
                    }
                })],
                Some("Target.attachToTarget") => vec![json!({"id": id, "result": {"sessionId": "S1"}})],
                Some("Target.createTarget") => vec![json!({"id": id, "result": {"targetId": "T3"}})],
                Some("Accessibility.getFullAXTree") => vec![json!({
                    "id": id,
                    "result": {
                        "nodes": tree(vec![
                            n("1", "RootWebArea", "Sign in", &["2"]),
                            n("2", "button", "Continue", &[]),
                        ])
                    }
                })],
                Some("DOM.getContentQuads") => vec![json!({
                    "id": id,
                    "result": {"quads": [[10.0, 20.0, 50.0, 20.0, 50.0, 40.0, 10.0, 40.0]]}
                })],
                Some("Page.getNavigationHistory") => vec![json!({
                    "id": id,
                    "result": {
                        "currentIndex": 1,
                        "entries": [
                            {"id": 1, "url": "https://example.com/"},
                            {"id": 2, "url": "https://example.com/login"},
                            {"id": 3, "url": "https://example.com/next"}
                        ]
                    }
                })],
                Some("Page.captureScreenshot") => vec![json!({
                    "id": id,
                    "result": {"data": "iVBORw0KGgo="}
                })],
                Some("Runtime.evaluate") => vec![json!({
                    "id": id,
                    "result": {"result": {"type": "string", "value": "Sign in — Continue"}}
                })],
                _ => vec![json!({"id": id, "result": {}})],
            }
        });
        Arc::new(Host {
            cdp,
            state: Mutex::new(State {
                tab: Some(Tab { target: "T1".into(), session: "S1".into() }),
                refs: vec![102],
                names: vec!["Continue".into()],
                seen: vec!["T1".into(), "T2".into()],
                notes: Vec::new(),
            }),
            order: Mutex::new(vec!["T1".into(), "T2".into()]),
            profile: "test".to_string(),
            pid: 0,
            headed: false,
            product: "Pretend/1".to_string(),
            turn: Mutex::new(()),
            log: Mutex::new(viewer::AgentLog::default()),
            watching: std::sync::atomic::AtomicUsize::new(0),
            working: std::sync::atomic::AtomicUsize::new(0),
            stopping: AtomicBool::new(false),
            used: Mutex::new(Instant::now()),
        })
    }

    #[cfg(unix)]
    #[test]
    fn the_control_lease_is_the_agents_by_default_blocks_acting_verbs_renews_on_input_expires_at_thirty_minutes_and_ends_with_the_view_that_took_it() {
        let host = lease_test_host();
        let began = Instant::now();
        let at = |mins: u64| began + Duration::from_secs(mins * 60);

        // 1. Default is the agent's: acting verbs work.
        assert_eq!(
            lock(&host.log).header(at(0)),
            stream::Header::Agent { busy: false, lines: Vec::new(), ring: None, taken_over: false }
        );
        assert!(host.run_at(Cmd::Click { target: 1, double: false }, at(0)).is_ok());

        // 2. TakeOver from view 1 gives control to the person.
        assert!(host.run_from_at(Some(1), Cmd::TakeOver, at(0)).is_ok());
        assert!(matches!(lock(&host.log).header(at(0)), stream::Header::Agent { taken_over: true, .. }));

        // Acting verbs are refused with the exact words.
        let acting = [
            Cmd::Click { target: 1, double: false },
            Cmd::Type { target: 1, text: "secret".into(), enter: false, append: false },
            Cmd::Eval { js: "1 + 1".into() },
            Cmd::Open { url: "https://example.com".into() },
            Cmd::Back,
            Cmd::Forward,
            Cmd::Reload,
            Cmd::Select { target: 1, value: "a".into() },
            Cmd::Press { key: "Enter".into() },
            Cmd::Scroll { to: "down".into() },
            Cmd::Tab { index: 1 },
            Cmd::NewTab { url: None },
            Cmd::CloseTab { index: None },
        ];
        for cmd in acting {
            assert_eq!(
                host.run_at(cmd.clone(), at(1)),
                Err(PERSON_HAS_CONTROL.to_string()),
                "expected {cmd:?} to be refused while the person has control"
            );
        }

        // Reading verbs and Stop go on while the person holds the lease.
        let out_shot = std::env::temp_dir().join(format!("cursio-lease-shot-{}.png", std::process::id()));
        let reading = [
            Cmd::Snapshot { max: 4000 },
            Cmd::Shot { out: Some(out_shot.display().to_string()), full: false },
            Cmd::Text { max: 4000 },
            Cmd::Tabs,
            Cmd::Wait { text: Some("Continue".into()), gone: None, seconds: 1 },
            Cmd::Status,
            Cmd::Ping,
            Cmd::Stop,
        ];
        for cmd in reading {
            assert!(
                host.run_at(cmd.clone(), at(1)).is_ok(),
                "expected reading/stop verb {cmd:?} to succeed while the person has control"
            );
        }
        let _ = std::fs::remove_file(&out_shot);

        // 3. InputMouse renews the lease: a silence of 29 minutes after renewal does not end it, and one of 30 minutes does.
        let mouse = Cmd::InputMouse {
            kind: "pressed".into(),
            x: 15.0,
            y: 25.0,
            button: "left".into(),
            buttons: 1,
            clicks: 1,
            modifiers: 0,
        };
        assert!(host.run_from_at(Some(1), mouse, at(10)).is_ok());
        // At 10 + 29 = 39 minutes (29 minutes of silence since InputMouse): still the person's.
        assert_eq!(
            host.run_at(Cmd::Click { target: 1, double: false }, at(39)),
            Err(PERSON_HAS_CONTROL.to_string())
        );
        // At 10 + 30 = 40 minutes (30 minutes of silence since InputMouse): lease expires, strip says "Control went back to the agent", Click works.
        assert!(host.run_at(Cmd::Click { target: 1, double: false }, at(40)).is_ok());
        let stream::Header::Agent { lines, taken_over, .. } = lock(&host.log).header(at(40)) else { panic!("agent header") };
        assert!(!taken_over);
        assert!(
            lines.iter().any(|l| l.text == LEASE_EXPIRED_LINE),
            "expected expiry notice in strip lines, got {lines:?}"
        );

        // 4. HandBack ends the lease immediately.
        assert!(host.run_from_at(Some(1), Cmd::TakeOver, at(41)).is_ok());
        assert_eq!(host.run_at(Cmd::Click { target: 1, double: false }, at(41)), Err(PERSON_HAS_CONTROL.to_string()));
        assert!(host.run_from_at(Some(1), Cmd::HandBack, at(41)).is_ok());
        assert!(host.run_at(Cmd::Click { target: 1, double: false }, at(41)).is_ok());

        // 5. TakeOver from a second view while the first holds it is refused; another view ending does not end it; the holder view ending does.
        assert!(host.run_from_at(Some(1), Cmd::TakeOver, at(42)).is_ok());
        assert!(host.run_from_at(Some(2), Cmd::TakeOver, at(42)).is_err(), "second view TakeOver must be refused while view 1 holds the lease");
        host.close_view_lease(2);
        assert_eq!(
            host.run_at(Cmd::Click { target: 1, double: false }, at(42)),
            Err(PERSON_HAS_CONTROL.to_string()),
            "another view ending must not end view 1's lease"
        );
        host.close_view_lease(1);
        assert!(
            host.run_at(Cmd::Click { target: 1, double: false }, at(42)).is_ok(),
            "the view that took the lease ending must end the lease"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_refused_click_surfaces_in_the_mcp_tool_output_and_records_waited_in_the_strip() {
        struct HostRunner(Arc<Host>);
        impl crate::mcp::Runner for HostRunner {
            fn run(&self, call: &crate::mcp::Call, _cancel: &crate::mcp::Cancel) -> crate::mcp::Outcome {
                let args: Vec<String> = call.argv.iter().skip(1).cloned().collect();
                let planned = plan(&args).expect("valid browser plan");
                let Job::Run(cmd) = planned.job else { panic!("expected Job::Run") };
                match self.0.run_as_agent(cmd) {
                    Ok(out) => crate::mcp::Outcome { code: 0, out, err: String::new(), end: crate::mcp::End::Done },
                    Err(err) => crate::mcp::Outcome {
                        code: 1,
                        out: String::new(),
                        err: format!("cursio browser: {err}\n"),
                        end: crate::mcp::End::Done,
                    },
                }
            }
        }

        let host = lease_test_host();
        assert!(host.run_at(Cmd::TakeOver, Instant::now()).is_ok());

        let server = crate::mcp::Server::new(&crate::mcp::Options::default(), Box::new(HostRunner(host.clone())));
        let reply = server
            .answer(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 7,
                    "method": "tools/call",
                    "params": { "name": "browser_click", "arguments": { "ref": 1 } }
                }),
                &crate::mcp::Cancel::default(),
            )
            .expect("an mcp reply");
        assert_eq!(reply["result"]["isError"], json!(true));
        assert_eq!(reply["result"]["content"][0]["text"], json!(PERSON_HAS_CONTROL));

        let stream::Header::Agent { lines, taken_over, .. } = lock(&host.log).header(Instant::now()) else { panic!("agent header") };
        assert!(taken_over);
        assert_eq!(lines.last().map(|l| l.text.as_str()), Some(WAITED_LINE));
    }
}

/// What the browser says it is, read from its status line (build259: the card's `Test` tells a person `Works: Chrome 131`).
#[cfg(test)]
mod product_tests {
    use super::*;

    #[test]
    fn the_product_is_the_head_of_the_status_line() {
        assert_eq!(product_in("Chrome/131.0.6778.204 \u{b7} profile default \u{b7} pid 41 \u{b7} no window \u{b7} 2 tabs"), "Chrome/131.0.6778.204");
        assert_eq!(product_in("Chrome/131.0.6778.204"), "Chrome/131.0.6778.204", "a line with no more is the product");
        assert_eq!(product_in(""), "");
    }
}
