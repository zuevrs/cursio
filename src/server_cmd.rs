//! `cursio server status | start | stop | logs`: what a person looks at the session server with. The one server of the data folder was seen only through
//! `--list` (its panes) and `--kill-server` (the end of it). `status` says in a line whether it runs, `start` starts it as a window or a verb that wants
//! panes does, `stop` is `--kill-server` (one function says it for both), and `logs` writes the end of its log and, with `--follow`, goes on writing what is
//! added to it until it is interrupted.
//!
//! The words are plain English, as those of every verb of the command line are.

use crate::control::{self, Args};
use crate::server::{self, Probe};
use crate::wire::Request;
use crate::zone::Zone;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::Path;
use std::time::{Duration, Instant, UNIX_EPOCH};

/// How many lines of the log `logs` writes when it is not told.
const LINES: usize = 40;

/// How much of the end of the log is read at one time: far more than anyone reads of it, and a log that has grown for months is not read whole.
const WINDOW: u64 = 1 << 20;

/// How often `logs --follow` looks at the file again.
const LOOK_EVERY: Duration = Duration::from_millis(250);

/// How much of the end of what was shown is kept to find the place again after the log was cut (`log_tidy`): a few lines.
const MARK: usize = 512;

/// How long `start` waits for the server it started to answer. The first start of a program on a PC that scans every new program takes seconds.
const COMES_UP_WITHIN: Duration = Duration::from_secs(20);

/// What the command line finds of the session server.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Standing {
    NotRunning,
    /// Something is at the socket that does not answer as the server of this build should, and what it did instead.
    Troubled(String),
    Running(Facts),
}

/// What is known of a server that answers.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Facts {
    pub panes: usize,
    /// The program that is the server and the port it listens on, as its key file says them. A Unix has a socket instead of the file, which says neither.
    pub program: Option<u32>,
    pub port: Option<u16>,
    /// Since when it has the socket, as a person reads a moment.
    pub since: Option<String>,
}

/// `cursio server WORD`.
pub fn command(args: &[String]) -> i32 {
    let Some((word, rest)) = args.split_first() else {
        eprint!("{}", usage());
        return 2;
    };
    match word.as_str() {
        "status" | "start" | "stop" => {
            if let Err(message) = takes_nothing(word, rest) {
                eprintln!("cursio: {message}");
                return 2;
            }
            match word.as_str() {
                "status" => status(),
                "start" => start(),
                _ => stop(),
            }
        }
        "logs" => logs(rest),
        other => {
            eprintln!("cursio: server {other}: there is no such word (status, start, stop, logs)\n\n{}", usage());
            2
        }
    }
}

fn usage() -> String {
    crate::cli_hooks::usage_of("server").unwrap_or_default()
}

/// `status`, `start` and `stop` take no word and no option.
fn takes_nothing(word: &str, rest: &[String]) -> Result<(), String> {
    let args = Args::read(rest, &[], &[]).map_err(|message| format!("server {word}: {message}"))?;
    match args.words.first() {
        Some(extra) => Err(format!("server {word}: {extra} is not wanted here (`cursio server --help` says what each word takes)")),
        None => Ok(()),
    }
}

/// What the command line finds of the server now.
pub(crate) fn standing() -> Standing {
    match server::probe() {
        Probe::NotRunning => Standing::NotRunning,
        Probe::Troubled(why) => Standing::Troubled(why),
        Probe::Running(panes) => Standing::Running(facts_of(&server::socket(), panes)),
    }
}

fn facts_of(socket: &Path, panes: usize) -> Facts {
    let (program, port) = key_file_facts(socket);
    let since = std::fs::metadata(socket)
        .and_then(|found| found.modified())
        .ok()
        .and_then(|moment| moment.duration_since(UNIX_EPOCH).ok())
        .and_then(|elapsed| i64::try_from(elapsed.as_secs()).ok())
        .map(|unix| Zone::local().show(unix));
    Facts { panes, program, port, since }
}

/// The program and the port that the key file of a Windows server says. What a person is told of the file is those two, and never the key that is in it.
#[cfg(windows)]
fn key_file_facts(socket: &Path) -> (Option<u32>, Option<u16>) {
    let Ok(text) = std::fs::read_to_string(socket) else { return (None, None) };
    let Ok(said) = serde_json::from_str::<serde_json::Value>(&text) else { return (None, None) };
    let number = |name: &str| said.get(name).and_then(serde_json::Value::as_u64);
    (number("pid").and_then(|pid| u32::try_from(pid).ok()), number("port").and_then(|port| u16::try_from(port).ok()))
}

#[cfg(not(windows))]
fn key_file_facts(_socket: &Path) -> (Option<u32>, Option<u16>) {
    (None, None)
}

/// `1 pane`, `3 panes`, `no panes`.
fn panes_words(panes: usize) -> String {
    match panes {
        0 => "no panes".to_string(),
        1 => "1 pane".to_string(),
        many => format!("{many} panes"),
    }
}

/// What is said inside the brackets of a server that runs: `program 4321, port 51234, since Wed 2026-11-18 14:02 +03:00, 3 panes`.
pub(crate) fn running_words(facts: &Facts) -> String {
    let mut parts = Vec::new();
    if let Some(program) = facts.program {
        parts.push(format!("program {program}"));
    }
    if let Some(port) = facts.port {
        parts.push(format!("port {port}"));
    }
    if let Some(since) = &facts.since {
        parts.push(format!("since {since}"));
    }
    parts.push(panes_words(facts.panes));
    parts.join(", ")
}

/// What is said of a socket that something holds and that does not answer as a server.
pub(crate) fn troubled_words(why: &str) -> String {
    if why.starts_with("the session server") {
        why.to_string()
    } else {
        format!("the session server: {why}")
    }
}

/// `server status`: one line. It is the answer, so it is on the standard output also where no server runs; the exit code is what a script reads.
fn status() -> i32 {
    match standing() {
        Standing::Running(facts) => {
            println!("cursio: the session server is running ({})", running_words(&facts));
            0
        }
        Standing::NotRunning => {
            println!("cursio: {}", control::server_words(&std::io::ErrorKind::NotFound.into()));
            1
        }
        Standing::Troubled(why) => {
            eprintln!("cursio: {}", troubled_words(&why));
            1
        }
    }
}

/// `server start`, as a window or a verb that wants panes starts one.
fn start() -> i32 {
    start_with(|| server::connect().map(drop))
}

/// `start` with the way a server is started given. A server that has no pane, no window and no schedule to keep ends by itself a few seconds after it
/// came up, so what a person is told is how it came and, if it keeps nothing, that.
pub(crate) fn start_with(starter: impl FnOnce() -> std::io::Result<()>) -> i32 {
    start_within(starter, COMES_UP_WITHIN)
}

/// `1 second`, `20 seconds`.
fn seconds_words(wait: Duration) -> String {
    match wait.as_secs() {
        1 => "1 second".to_string(),
        seconds => format!("{seconds} seconds"),
    }
}

/// `start_with`, waiting `wait` for the server that was started to answer.
pub(crate) fn start_within(starter: impl FnOnce() -> std::io::Result<()>, wait: Duration) -> i32 {
    match standing() {
        Standing::Running(facts) => {
            println!("cursio: the session server is already running ({})", running_words(&facts));
            return 0;
        }
        Standing::Troubled(why) => {
            eprintln!("cursio: {}", troubled_words(&why));
            return 1;
        }
        Standing::NotRunning => {}
    }
    let began = Instant::now();
    if let Err(error) = starter() {
        // A start that did not see the socket within its own wait is waited for a while longer below; any other trouble is said at once.
        if !matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused) {
            eprintln!("cursio: the session server did not start: {}", crate::io_words::why(&error));
            return 1;
        }
    }
    loop {
        match standing() {
            Standing::Running(facts) => {
                println!("cursio: the session server was started ({})", running_words(&facts));
                if facts.panes == 0 {
                    println!("with no pane, window or schedule to keep, it ends by itself a few seconds after");
                }
                return 0;
            }
            Standing::Troubled(why) => {
                eprintln!("cursio: {}", troubled_words(&why));
                return 1;
            }
            Standing::NotRunning if began.elapsed() < wait => std::thread::sleep(Duration::from_millis(100)),
            Standing::NotRunning => {
                eprintln!("cursio: the session server did not come up within {} (`cursio server logs` says what it wrote)", seconds_words(wait));
                return 1;
            }
        }
    }
}

/// `server stop` and `--kill-server`: the same words, because it is the same act.
pub(crate) fn stop() -> i32 {
    match server::ask(Request::Shutdown) {
        Ok(_) => {
            println!("cursio: the session server was told to end");
            0
        }
        Err(error) => {
            eprintln!("cursio: {}", control::server_words(&error));
            1
        }
    }
}

/// `server logs [-n N] [--follow]`.
fn logs(rest: &[String]) -> i32 {
    let args = match Args::read(rest, &["--follow"], &["-n", "--lines"]) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("cursio: server logs: {message}");
            return 2;
        }
    };
    if let Some(extra) = args.words.first() {
        eprintln!("cursio: server logs: {extra} is not wanted here (`cursio server --help` says what it takes)");
        return 2;
    }
    let lines = match args.number(&["-n", "--lines"]) {
        Ok(found) => found.map_or(LINES, |count| count as usize),
        Err(message) => {
            eprintln!("cursio: server logs: {message}");
            return 2;
        }
    };
    let follow = args.flag(&["--follow"]);
    let path = crate::config::log_path();
    let mut place = match read_end(&path, lines) {
        Ok((shown, place)) => {
            put(&shown);
            // A server that has had nothing to say has written nothing, and a reader cannot tell that from a verb that shows nothing.
            if place.at == 0 {
                eprintln!("cursio: the log of the session server is empty: it has written nothing yet ({})", path.display());
            }
            place
        }
        Err(error) if follow && error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("cursio: there is no log yet at {}; waiting for the session server to write it", path.display());
            Follow { at: 0, mark: Vec::new() }
        }
        Err(error) => {
            let hint = if error.kind() == std::io::ErrorKind::NotFound { " (the session server has not run here yet)" } else { "" };
            eprintln!("cursio: {}{hint}", crate::io_words::cannot_at("read", &path, &error));
            return 1;
        }
    };
    if !follow {
        return 0;
    }
    loop {
        std::thread::sleep(LOOK_EVERY);
        // A log that cannot be opened this moment (it is being cut, or is not made yet) is looked at again.
        if let Ok(added) = place.look(&path) {
            put(&added);
        }
    }
}

/// Writes bytes of the log as the text they are, and does not keep them in the buffer of the standard output.
fn put(bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    let mut out = std::io::stdout().lock();
    let written = out.write_all(String::from_utf8_lossy(bytes).as_bytes()).and_then(|()| out.flush());
    // A closed pipe ends the program as it does for every verb that writes (`closed_pipe`, which a `println!` leaves to the panic that it makes and a write by hand
    // must do itself: `--follow` looks at the log for as long as it runs, and a reader that has gone would never end it); any other failure of the write has
    // nowhere to be said.
    if let Err(error) = written
        && error.kind() == std::io::ErrorKind::BrokenPipe
    {
        crate::closed_pipe::die_of_the_signal();
    }
}

/// The last `lines` lines of the file at `path`, and where the reading of the rest of it goes on from. The card `Server log` of the About page reads the log the same way.
pub(crate) fn read_end(path: &Path, lines: usize) -> std::io::Result<(Vec<u8>, Follow)> {
    let mut file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    let from = len.saturating_sub(WINDOW);
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = Vec::new();
    (&mut file).take(WINDOW).read_to_end(&mut bytes)?;
    // A window that begins inside a line has the rest of that line first, which is not shown.
    let first = if from > 0 { bytes.iter().position(|byte| *byte == b'\n').map_or(0, |at| at + 1) } else { 0 };
    let place = Follow { at: from + bytes.len() as u64, mark: kept_mark(&[], &bytes) };
    Ok((last_lines(&bytes[first..], lines).to_vec(), place))
}

/// The last `count` lines of some bytes. The end of the last line is not a line of its own.
pub(crate) fn last_lines(bytes: &[u8], count: usize) -> &[u8] {
    if count == 0 {
        return &[];
    }
    let body = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    let mut seen = 0;
    for (at, byte) in body.iter().enumerate().rev() {
        if *byte == b'\n' {
            seen += 1;
            if seen == count {
                return &bytes[at + 1..];
            }
        }
    }
    bytes
}

/// The end of what has been shown, after `added` was shown too: the last `MARK` bytes of all of it.
pub(crate) fn kept_mark(old: &[u8], added: &[u8]) -> Vec<u8> {
    let mut all = old.to_vec();
    all.extend_from_slice(added);
    if all.len() > MARK {
        all.drain(..all.len() - MARK);
    }
    all
}

/// Where in `now`, the whole log after it was cut, what has not been shown begins: after the last place where the end of what was shown is found. A cut
/// keeps far more than a mark (a quarter of a mebibyte, against a few lines), so the mark is there; where it is not, the file is another one and everything
/// in it is new to the reader.
pub(crate) fn resume_after(mark: &[u8], now: &[u8]) -> usize {
    if mark.is_empty() || mark.len() > now.len() {
        return 0;
    }
    now.windows(mark.len()).rposition(|window| window == mark).map_or(0, |at| at + mark.len())
}

/// How far the log has been read and what its end was then.
pub(crate) struct Follow {
    pub at: u64,
    pub mark: Vec<u8>,
}

impl Follow {
    /// What has been added to the file at `path` since the last look.
    pub(crate) fn look(&mut self, path: &Path) -> std::io::Result<Vec<u8>> {
        let mut file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        // The log goes on from where it was read while the end of what was read is still where it was. When it is not the log has been cut to its end
        // (`log_tidy`, which the server does as it starts, and the file may be as long again by the time of the next look) or is another file.
        let back = self.mark.len() as u64;
        let grown = len >= self.at && self.at >= back && {
            let mut found = vec![0; self.mark.len()];
            file.seek(SeekFrom::Start(self.at - back))?;
            file.read_exact(&mut found).is_ok() && found == self.mark
        };
        if grown && len == self.at {
            return Ok(Vec::new());
        }
        let from = if grown { self.at.max(len.saturating_sub(WINDOW)) } else { len.saturating_sub(WINDOW) };
        file.seek(SeekFrom::Start(from))?;
        let mut bytes = Vec::new();
        (&mut file).take(WINDOW).read_to_end(&mut bytes)?;
        // After a cut the place is found again by the end of what was shown; where it is not found all that is in the file is new.
        let skip = if grown { 0 } else { resume_after(&self.mark, &bytes) };
        let added = bytes[skip..].to_vec();
        self.at = from + bytes.len() as u64;
        self.mark = if grown { kept_mark(&self.mark, &bytes) } else { kept_mark(&[], &bytes) };
        Ok(added)
    }
}

#[cfg(test)]
#[path = "server_cmd_tests.rs"]
mod tests;
