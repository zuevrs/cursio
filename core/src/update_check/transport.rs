//! The one way that every request of the updater goes out: the look for the newest version, the feeds of the releases and of the agents, the `.sha256`, the signed list and the file.
//!
//! `curl` is the only client, and every request is made of the same words (`words`): `-q` first so that a `.curlrc` is not read, https only for the address and for any redirect, no
//! redirect followed, a limit of fifteen seconds to connect and forty-five in all for a small request (a big file is not cut by the clock but by a stall: less than a kilobyte a
//! second for thirty seconds ends it), the user agent `Cursio`, and, where the computer says that GitHub is reached through a proxy (`route`), that proxy.
//!
//! A proxy is read ONCE for a check, not for each request (`route_for` keeps what was read for a few minutes; a press of `Check for Updates` or `Update` reads it again): the variables of
//! the window's own environment, then the login shell's (a window that was opened from the Dock has no shell around it, so the person's own shell is asked: three seconds at most, and
//! off the thread that draws, as every request here is), then the system's network settings (`scutil --proxy`). What is read is only the six variables of a proxy, and nothing else of
//! a shell's environment is asked or kept. A proxy that has a user name or a password is handed to curl in its config on standard input (`-K -`), never in the words of
//! its command line, which every program of this computer can read, and it is never written in a log or a window: they have `host:port` and nothing else.
//!
//! A request that failed on the road is made again twice, after two seconds and after six (`retry`), except one that a person watches (`Request::within`), whose run that used up its time
//! is not made again (`again_in_a_hurry`); what a failed request says goes to the log as ONE line
//! (`update: STEP HOST ROUTE exit CODE SECONDSs`) in `window.log`, where the sentence of the window leaves the code out. What reads the answer is the caller's: this module starts curl,
//! reads what it writes, and says how it ended.

use super::retry;
use super::route::{self, Route, Said};
use super::{USER_AGENT, now};
use std::ffi::{OsStr, OsString};
use std::io::{Read as _, Write as _};
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex, PoisonError, TryLockError};
use std::time::{Duration, Instant};

/// How long curl may spend to make the connection (to the proxy and through it, where there is one).
pub const CONNECT_SECONDS: &str = "15";

/// The most a small request takes in all, in seconds.
pub const SMALL_SECONDS: &str = "45";

/// A file that moves less than this many bytes a second for `STALL_SECONDS` is stalled, and curl ends it with exit 28 (it has no time limit of its own).
pub const STALL_BYTES: &str = "1024";
pub const STALL_SECONDS: &str = "30";
/// What a test's own server (`Request::local`) that stalls is waited for: that a file goes on after a stall is what a test shows, not how long a person waits.
const LOCAL_STALL_SECONDS: &str = "3";

/// The steps that a line of the log names.
pub const LOOK: &str = "look";
pub const DOWNLOAD: &str = "download";
pub const FEED: &str = "feed";
pub const KNOWN_BAD: &str = "known-bad";

/// What a request asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask<'a> {
    /// The head of the answer only: a redirect is read and not followed.
    Head,
    /// A page whose body is read from curl's output.
    Page,
    /// A small file (a sum, a signature, a list) of at most `cap` bytes, put at `to`.
    Small { cap: u64, to: &'a Path },
    /// The big file, of at most `cap` bytes, put at `to` (`resume` goes on from what `to` holds).
    Big { cap: u64, to: &'a Path, resume: bool },
}

/// One request: where, what it asks, and which step of the update it belongs to (for the log).
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub url: &'a str,
    pub ask: Ask<'a>,
    pub step: &'static str,
    /// A test's own server on this computer, in plain http: no proxy, and not https.
    pub local: bool,
    /// How many seconds in all a person who watches this one request will wait for it, where that is less than `SMALL_SECONDS` (`within`).
    pub patience: Option<u32>,
}

impl<'a> Request<'a> {
    pub fn new(url: &'a str, ask: Ask<'a>, step: &'static str) -> Request<'a> {
        Request { url, ask, step, local: false, patience: None }
    }

    pub fn local(self, local: bool) -> Request<'a> {
        Request { local, ..self }
    }

    /// The request of a person who is looking at a spinner for it: `seconds` in all, and not the forty-five of a small request. A big file has no time in all, so it takes none.
    pub fn within(self, seconds: u32) -> Request<'a> {
        Request { patience: Some(seconds), ..self }
    }
}

fn add(words: &mut Vec<OsString>, each: &[&str]) {
    words.extend(each.iter().map(OsString::from));
}

/// The words of the program's command line before the address, the same for every request but where the kind of it needs another. `proxied` puts `-K -` before the `--`: curl reads its config from
/// standard input, where `spawn` writes the proxy (and a head, which a proxy's own answer would come before, is told to leave that one out).
pub fn words(request: &Request, proxied: bool) -> Vec<OsString> {
    let mut words = Vec::new();
    add(&mut words, &["-q", "--silent", if matches!(request.ask, Ask::Head) { "--head" } else { "--fail" }]);
    if request.local {
        add(&mut words, &["--proto", "=http", "--proto-redir", "=http", "--noproxy", "*"]);
    } else {
        add(&mut words, &["--proto", "=https", "--proto-redir", "=https"]);
    }
    add(&mut words, &["--max-redirs", "0", "--connect-timeout", CONNECT_SECONDS]);
    match request.ask {
        Ask::Big { .. } => add(&mut words, &["--speed-limit", STALL_BYTES, "--speed-time", if request.local { LOCAL_STALL_SECONDS } else { STALL_SECONDS }]),
        _ => {
            add(&mut words, &["--max-time"]);
            words.push(request.patience.map_or_else(|| SMALL_SECONDS.to_string(), |seconds| seconds.to_string()).into());
        }
    }
    if let Ask::Small { cap, .. } | Ask::Big { cap, .. } = request.ask {
        add(&mut words, &["--max-filesize"]);
        words.push(cap.to_string().into());
    }
    if matches!(request.ask, Ask::Big { resume: true, .. }) {
        add(&mut words, &["-C", "-"]);
    }
    add(&mut words, &["--user-agent", USER_AGENT]);
    if let Ask::Small { to, .. } | Ask::Big { to, .. } = request.ask {
        add(&mut words, &["-o"]);
        words.push(to.as_os_str().to_os_string());
    }
    if proxied {
        if matches!(request.ask, Ask::Head) {
            // A proxy that opens a tunnel answers first with a head of its own (`200 Connection established`), and curl prints it before the head of GitHub's.
            add(&mut words, &["--suppress-connect-headers"]);
        }
        add(&mut words, &["-K", "-"]);
    }
    add(&mut words, &["--"]);
    words
}

/// What curl reads on its standard input when a proxy is used: its config, with the proxy in it. The address cannot hold a quote, a backslash or a line end (`Proxy::parse` has none of them).
fn config(proxy: &route::Proxy) -> String {
    format!("proxy = \"{}\"\n", proxy.url())
}

/// Starts curl for `request` by `route`; its output goes where `stdout` says, and its errors nowhere.
pub fn spawn(program: &OsStr, request: &Request, route: &Route, stdout: Stdio) -> std::io::Result<Child> {
    let proxy = route.proxy();
    let mut command = crate::os_exec::command(program);
    command.args(words(request, proxy.is_some())).arg(request.url).stdin(if proxy.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(stdout).stderr(Stdio::null());
    let mut child = command.spawn()?;
    if let (Some(proxy), Some(mut stdin)) = (proxy, child.stdin.take()) {
        // A curl that ended before it read the config says so in its exit; the write that it did not take is not a failure of ours.
        let _ = stdin.write_all(config(proxy).as_bytes());
    }
    Ok(child)
}

/// Why one run of curl did not give an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The program could not be started: the system's own words.
    NotStarted(String),
    /// It wrote more than a head is. Only the tests make it: the reads that were cut tell `now::TOO_MUCH` themselves.
    #[cfg(any(test, test_support))]
    TooMuch,
    /// The system could not wait for it: its own words.
    Wait(String),
    /// It ended with this code (none: a signal ended it).
    Exit(Option<i32>),
}

impl Stop {
    /// Whether a new try may mend it: a failure of the road (`retry::ROAD`).
    pub fn worth_asking_again(&self) -> bool {
        matches!(self, Stop::Exit(code) if retry::worth_asking_again(*code))
    }

    /// The code that curl ended with, where it did.
    pub fn code(&self) -> Option<i32> {
        match self {
            Stop::Exit(code) => *code,
            _ => None,
        }
    }

    /// What it says, to go after a colon: what the road was and how it went (`now::trouble`).
    pub fn words(&self, route: &Route) -> String {
        match self {
            Stop::NotStarted(words) | Stop::Wait(words) => words.clone(),
            #[cfg(any(test, test_support))]
            Stop::TooMuch => now::TOO_MUCH.to_string(),
            Stop::Exit(code) => now::trouble(*code, route),
        }
    }

    /// `words` for the look that a person asks for, which ends in what to do next (`now::look_trouble`).
    pub fn look_words(&self, route: &Route) -> String {
        match self {
            Stop::Exit(code) => now::look_trouble(*code, route),
            other => other.words(route),
        }
    }
}

/// What was read of curl's output.
#[derive(Debug, PartialEq, Eq)]
pub struct Read {
    pub bytes: Vec<u8>,
    /// There was more than `most`: curl was ended, and `bytes` is the first `most` of it.
    pub cut: bool,
}

/// Asks, and reads at most `most` bytes of the answer. Curl that ends in an error is `Stop::Exit`, unless more than `most` came and it was ended for that (`cut`). A failure is told to the log.
pub fn read(program: &OsStr, request: &Request, route: &Route, most: u64) -> Result<Read, Stop> {
    let began = Instant::now();
    let mut child = spawn(program, request, route, Stdio::piped()).map_err(|error| Stop::NotStarted(crate::io_words::not_started("curl", &error)))?;
    let mut bytes = Vec::new();
    if let Some(out) = child.stdout.take() {
        let _ = out.take(most + 1).read_to_end(&mut bytes);
    }
    let cut = bytes.len() as u64 > most;
    if cut {
        bytes.truncate(most as usize);
        let _ = child.kill();
    }
    match child.wait() {
        Ok(status) if status.success() || cut => Ok(Read { bytes, cut }),
        Ok(status) => Err(failed(request, route, status.code(), began)),
        Err(error) => Err(Stop::Wait(crate::io_words::why(&error))),
    }
}

/// Asks for a file that curl puts where the request says, and waits for it. A failure is told to the log.
pub fn fetch(program: &OsStr, request: &Request, route: &Route) -> Result<(), Stop> {
    let began = Instant::now();
    let mut child = spawn(program, request, route, Stdio::null()).map_err(|error| Stop::NotStarted(crate::io_words::not_started("curl", &error)))?;
    match child.wait() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(failed(request, route, status.code(), began)),
        Err(error) => Err(Stop::Wait(crate::io_words::why(&error))),
    }
}

fn failed(request: &Request, route: &Route, code: Option<i32>, began: Instant) -> Stop {
    if super::own_run() {
        crate::window_log::note(&failed_line(request.step, route::host_of(request.url), route, code, began.elapsed()));
    }
    Stop::Exit(code)
}

/// The line of the log for a request that failed: the step, the host, the route (`direct`, or `via` and `host:port` of the proxy, never more of it) and how curl ended, and for how long.
pub fn failed_line(step: &str, host: &str, route: &Route, code: Option<i32>, took: Duration) -> String {
    let route = match route {
        Route::Direct => "direct".to_string(),
        Route::Via(proxy) => format!("via {}", proxy.shown()),
    };
    let code = code.map_or_else(|| "signal".to_string(), |code| code.to_string());
    format!("update: {step} {host} {route} exit {code} {}s", took.as_secs())
}

/// The pauses between the tries of a request: two seconds and six; a test's are a thousandth of that, so that a stand-in that fails does not make a test wait.
fn pauses() -> &'static [Duration] {
    const QUICK: [Duration; 2] = [Duration::from_millis(1), Duration::from_millis(1)];
    if cfg!(any(test, test_support)) { &QUICK } else { &retry::PAUSES }
}

/// Whether a failure of one run is one that a new try may mend.
pub fn again(stop: &Stop) -> bool {
    stop.worth_asking_again()
}

/// `again` for a request that a person watches (`Request::within`): a run that used up its time (curl's exit 28) is not made again, for the next would take as long and the person would wait for
/// both. A failure that came at once (no connection, a link that dropped) still is: the two pauses are all that it costs.
pub fn again_in_a_hurry(stop: &Stop) -> bool {
    stop.worth_asking_again() && stop.code() != Some(retry::TIMED_OUT)
}

/// Asks with `once`, and again after each of the pauses for a failure that `again` says is worth it (`retry::asked`).
pub fn asked<T, E>(again: &dyn Fn(&E) -> bool, once: &mut dyn FnMut() -> Result<T, E>) -> Result<T, E> {
    retry::asked(pauses(), &mut std::thread::sleep, again, once)
}

/// Asks for a file that may be gone on from where it stopped (`retry::taken_up`): `size` is how many bytes of it are there, `once(resume)` is a try.
pub fn taken_up<T, E>(size: &mut dyn FnMut() -> u64, again: &dyn Fn(&E) -> bool, once: &mut dyn FnMut(bool) -> Result<T, E>) -> Result<T, E> {
    retry::taken_up(pauses(), &mut std::thread::sleep, size, again, once)
}

// ---- the route -------------------------------------------------------------------------------------------------------------

/// How long what was read of the computer's proxy is kept: a check, a download and its tries are well inside it, and a network that changed under a window that has run for days is read again.
const KEPT: Duration = Duration::from_secs(5 * 60);

/// How long the login shell and `scutil` have to answer.
const SHELL_WAIT: Duration = Duration::from_secs(3);
const SYSTEM_WAIT: Duration = Duration::from_secs(3);

static SAID: Mutex<Option<(Instant, Arc<Said>)>> = Mutex::new(None);

/// The route of `request`: where this computer says the host is reached. A request to a test's own server, and every request of a run that is not a person's own window (`own_run`), is direct.
pub fn route_for(request: &Request) -> Route {
    if request.local || !super::own_run() {
        return Route::Direct;
    }
    said().route(route::host_of(request.url))
}

/// Forgets what was read of the computer's proxy: the next request reads it again. A press of `Check for Updates` or of `Update` is where a person has just changed something, and says so. It is
/// called from the thread that draws, so it never waits: a read that is going on this very moment is as new as a forgetting would make it.
pub fn forget() {
    match SAID.try_lock() {
        Ok(mut slot) => *slot = None,
        Err(TryLockError::Poisoned(poisoned)) => *poisoned.into_inner() = None,
        Err(TryLockError::WouldBlock) => {}
    }
}

/// What the computer says, read once and kept.
fn said() -> Arc<Said> {
    kept(Instant::now(), || Said::read(environment(), login_shell, system))
}

/// What was kept, if it is not older than `KEPT` at `now`; else what `read` gives, kept from `now` on. The lock is held while it is read, so that two requests that begin together read it once.
pub(super) fn kept(now: Instant, read: impl FnOnce() -> Said) -> Arc<Said> {
    let mut slot = SAID.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, said)) = slot.as_ref()
        && now.saturating_duration_since(*at) < KEPT
    {
        return said.clone();
    }
    let said = Arc::new(read());
    *slot = Some((now, said.clone()));
    said
}

/// The six variables of a proxy in this window's own environment, as the lines that a shell says them in (`route::MARK`).
fn environment() -> String {
    route::NAMES.iter().filter_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty() && !value.contains(['\n', '\r'])).map(|value| format!("{}{name}={value}\n", route::MARK))).collect()
}

/// What the person's login shell says of the six variables, for a shell that is of a kind whose words are known: what a person's startup files make of them is in the shell and not in the window.
fn login_shell() -> Option<String> {
    if cfg!(windows) {
        return None;
    }
    let shell = crate::os_shell::default_shell();
    let script = shell_script(&shell)?;
    Some(crate::agents::login_shell_output(&shell, script, SHELL_WAIT))
}

/// The same words in a script that the shell can run: for a shell of the POSIX kind, and for fish. Another shell is none.
pub(super) fn shell_script(shell: &Path) -> Option<&'static str> {
    const POSIX: &str = r#"for n in https_proxy HTTPS_PROXY all_proxy ALL_PROXY no_proxy NO_PROXY; do eval "v=\${$n}"; if [ -n "$v" ]; then printf 'cursio-proxy:%s=%s\n' "$n" "$v"; fi; done"#;
    const FISH: &str = r#"for n in https_proxy HTTPS_PROXY all_proxy ALL_PROXY no_proxy NO_PROXY; if set -q $n; printf 'cursio-proxy:%s=%s\n' $n (string join , $$n); end; end"#;
    match shell.file_name()?.to_str()? {
        "zsh" | "bash" | "sh" | "dash" | "ksh" | "mksh" | "ash" => Some(POSIX),
        "fish" => Some(FISH),
        _ => None,
    }
}

/// What the system's network settings say, on a Mac: the text of `scutil --proxy`.
fn system() -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let (ok, text, _) = crate::catalogue::output_of_binary_within_up_to(Path::new("/usr/sbin/scutil"), &["--proxy"], SYSTEM_WAIT, 64 * 1024)?;
    ok.then_some(text)
}
