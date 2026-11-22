//! The versions of an agent that are known not to work with Cursio, from one small file, with the rows that every card has built in as the
//! fallback (`build140_switch_text_and_agent_faults` t6, research31b i06: Zeron keeps a list of bad releases of the agents it runs).
//!
//! The built-in rows are `VendorSpec::known_bad` (pi's, and Gemini CLI's one version, today). A card learns a bad release only with a new build of Cursio, which is too
//! slow for a release that was found bad last night: this file is the same rows, in a place that can be changed without a release. It is
//! DATA: nothing in it is run, installed or opened, and what it can do is show the one dim line that a built-in row shows, in the place
//! where a built-in row shows it (the Agents page, the line of a silent start).
//!
//! WHERE: the file `known_bad.json` at the head of the repository that the update check asks about (`update_check::release_repo`), by the
//! same kind of plain request: `curl`, https only, nothing followed, no login, no cookie, no version of Cursio in it. A repository that is not
//! open answers 404 for it, which is every request today, and then the built-in rows are the whole list. It is asked at most once in an hour
//! (`EVERY`, counted from the last try whether it came to anything or not), by whoever reads the rows (`refresh_soon`: the Agents page and the
//! Thread's start line, off their threads), where the update check would ask at all (a repository is told, and `check_updates` is not off).
//!
//! WHAT IS KEPT: the file as it was read, in Cursio's folder (`FILE`), written whole or not at all (`atomic_file`), for the start with no
//! network. What an ask came to: the file (read and kept); a 404 (the file is gone: nothing is kept, and what was kept before is let go of,
//! so a row that was taken out of the file stops being said); a body that is no file (the same); no answer at all (no network, a timeout: the
//! copy stays as it is).
//!
//! THE SHAPE is written in `docs/REFERENCE.md`: `{"known_bad": [{"agent": "omp", "from": "14.9.0", "before": "14.9.3", "words": "..."}]}`.
//! A row that is not whole (an agent that no card has, a version that is none, a window that is empty, a wrong type) is left out and the
//! others stand; a file that is not an object with a list is no file. `words` that are missing or empty are the card's own sentence
//! (`This version of omp is known not to work with Cursio.`), and any are cut to one line of `MOST_WORDS` characters.

use crate::vendors::{VendorId, VendorSpec};
use crate::{graphemes, update_version};
#[cfg(any(unix, not(test)))]
use crate::atomic_file;
#[cfg(any(unix, not(test)))]
use std::ffi::OsStr;
use std::io::Read as _;
use std::path::{Path, PathBuf};
#[cfg(any(unix, not(test)))]
use std::process::Stdio;

/// The name of the file, in the repository and in Cursio's folder.
pub const FILE: &str = "known_bad.json";

/// The file that holds the time of the last try, in seconds since 1970, beside the copy.
#[cfg(any(unix, not(test)))]
const TRIED: &str = "known_bad.tried";

/// How long after a try the next one may be made.
#[cfg(any(unix, not(test)))]
pub const EVERY: u64 = 3_600;

/// The most bytes of a file that are read: a list of bad releases is a few hundred bytes, and more is not one.
const MOST_BYTES: u64 = 64 * 1024;

/// The most rows that are taken from a file.
const MOST_ROWS: usize = 200;

/// The most characters of a row's words.
const MOST_WORDS: usize = 300;

/// How many different sentences may be kept for the length of a run. A sentence is kept for good (the rows say `&'static str`, as the built-in
/// ones do), so a file that changes its words every hour for a month cannot grow the program without a bound: past this the card's own sentence
/// stands in.
const MOST_SENTENCES: usize = 1_000;

/// The exit code that `curl --fail` ends with for an answer that is an error (404 among them).
#[cfg(any(unix, not(test)))]
const HTTP_ERROR: i32 = 22;

/// The words of the program's command line before the address: `-q` first (the person's own `.curlrc` is not read), `--fail` so that an error
/// page is not a body, ten seconds at the most, https only, no `-L`, and `--` so that the address is never taken for an option.
#[cfg(any(unix, not(test)))]
const CURL_WORDS: [&str; 10] = ["-q", "--silent", "--fail", "--max-time", "10", "--proto", "=https", "--user-agent", "Cursio", "--"];

/// Where the file is asked for: the head of the repository, so that a row is added or taken out by a change of one file.
#[cfg(any(unix, not(test)))]
pub fn url(repo: &str) -> String {
    format!("https://raw.githubusercontent.com/{repo}/HEAD/{FILE}")
}

/// One row of the file: the same window of versions as a built-in row (`first_hour::KnownBad`), and what a person is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub agent: VendorId,
    /// The first version in the window (it is in it).
    pub from: String,
    /// The first version that is out of it.
    pub before: String,
    pub words: &'static str,
}

impl Row {
    /// Whether `version` is in the window, as a built-in row says it: from `from` up to just below `before`, and a text that is no version is in none.
    pub fn covers(&self, version: &str) -> bool {
        !update_version::is_newer(version, &self.from) && update_version::is_newer(version, &self.before)
    }
}

/// The sentence of a row that says none, in the words of the card.
fn own_words(agent: VendorId) -> String {
    format!("This version of {} is known not to work with Cursio.", agent.spec().display_name)
}

/// `words` as one line of at most `MOST_WORDS` characters, with no control character in it, or nothing where it says nothing.
fn one_line(words: &str) -> String {
    let flat: String = words.chars().map(|sign| if sign.is_control() { ' ' } else { sign }).collect();
    let text = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    graphemes::head(&text, MOST_WORDS).trim_end().to_string()
}

/// The sentence for the length of the run, once for each different one.
fn kept_sentence(words: &str) -> Option<&'static str> {
    use std::sync::Mutex;
    static SEEN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(known) = seen.iter().find(|known| **known == words) {
        return Some(known);
    }
    if seen.len() >= MOST_SENTENCES {
        return None;
    }
    let leaked: &'static str = Box::leak(words.to_string().into_boxed_str());
    seen.push(leaked);
    Some(leaked)
}

/// The row that one entry of the list is, when it is whole.
fn row_of(entry: &serde_json::Value) -> Option<Row> {
    let text = |name: &str| entry.get(name).and_then(serde_json::Value::as_str);
    let agent = crate::vendors::by_key(text("agent")?.trim())?;
    let (from, before) = (update_version::from_tag(text("from")?)?, update_version::from_tag(text("before")?)?);
    // A window that holds nothing (or is turned round) says nothing about any version: it is a mistake, and is left out.
    if !update_version::is_newer(&from, &before) {
        return None;
    }
    let said = one_line(text("words").unwrap_or(""));
    let sentence = if said.is_empty() { own_words(agent) } else { said };
    let words = kept_sentence(&sentence).or_else(|| kept_sentence(&own_words(agent)))?;
    Some(Row { agent, from, before, words })
}

/// The rows of a file as it was read. `None` where it is no file of this shape (not JSON, not an object, no list, too long); the whole rows of
/// one that is, which may be none (`{"known_bad": []}` is a file that says that nothing is known to be bad).
pub fn parse(bytes: &[u8]) -> Option<Vec<Row>> {
    if bytes.len() as u64 > MOST_BYTES {
        return None;
    }
    // The three bytes that a Windows editor puts in front of a text are the mark of its encoding and no part of the file: JSON has no place for them, and a file that has them was read as no file.
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let file: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let list = file.as_object()?.get("known_bad")?.as_array()?;
    Some(list.iter().take(MOST_ROWS).filter_map(row_of).collect())
}

/// The folder where the copy and the time of the last try are kept. Under a test nothing reads it: the rows are the ones the test gave (`rows_in_tests`).
#[cfg(not(test))]
pub fn folder() -> PathBuf {
    crate::config::data_dir()
}

/// The rows of the copy that `dir` has: none where there is none, or where it is not a file of this shape.
pub fn kept_in(dir: &Path) -> Vec<Row> {
    let path = dir.join(FILE);
    let Ok(file) = std::fs::File::open(path) else { return Vec::new() };
    let mut bytes = Vec::new();
    if file.take(MOST_BYTES + 1).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    parse(&bytes).unwrap_or_default()
}

/// The words of the first row of `rows` for `agent` that covers `version`.
pub fn words_in(rows: &[Row], agent: VendorId, version: &str) -> Option<&'static str> {
    rows.iter().find(|row| row.agent == agent && row.covers(version)).map(|row| row.words)
}

/// What a card's own rows do not say and the file may: the rows for `spec`'s agent, from the copy kept in this run's folder (under a test: from the
/// rows that the test gave, `rows_in_tests`, so that no test reads what another wrote).
pub fn rows_for(spec: &VendorSpec) -> Vec<Row> {
    all_rows().into_iter().filter(|row| row.agent == spec.id).collect()
}

#[cfg(not(test))]
fn all_rows() -> Vec<Row> {
    kept_in(&folder())
}

#[cfg(test)]
thread_local! {
    static ROWS_IN_TESTS: std::cell::RefCell<Vec<Row>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A test that wants `rows_for` to find rows of a file gives them for its thread.
#[cfg(test)]
#[cfg(unix)]
pub fn rows_in_tests(rows: Vec<Row>) {
    ROWS_IN_TESTS.set(rows);
}

#[cfg(test)]
fn all_rows() -> Vec<Row> {
    ROWS_IN_TESTS.with_borrow(Clone::clone)
}

/// What an ask came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(any(unix, not(test)))]
pub enum Refresh {
    /// It was asked less than an hour ago: nothing was asked.
    NotDue,
    /// The file was read and is kept.
    Fresh,
    /// The answer was an error (404): there is no file, and nothing is kept.
    Gone,
    /// There was a body that is no file of this shape: nothing is kept.
    Garbage,
    /// No answer: the copy stays as it was.
    Unreachable,
}

/// The seconds of the last try that `dir` has a note of, 0 where there is none.
#[cfg(any(unix, not(test)))]
fn tried_in(dir: &Path) -> u64 {
    std::fs::read_to_string(dir.join(TRIED)).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0)
}

/// Whether an ask may be made at `now` (seconds since 1970): not in an hour after a try. A try in the future (the clock was put back) counts for
/// nothing, so that a wrong clock cannot stop the asks.
#[cfg(any(unix, not(test)))]
pub fn due(dir: &Path, now: u64) -> bool {
    now.checked_sub(tried_in(dir)).is_none_or(|age| age >= EVERY)
}

/// What the program (`curl`) made of the request.
#[cfg(any(unix, not(test)))]
enum Fetched {
    Body(Vec<u8>),
    Gone,
    TooLong,
    Unreachable,
}

/// Asks `program` for the file of `repo`. The body is read to a bound and not past it; the exit code tells an answer that is an error from no
/// answer.
#[cfg(any(unix, not(test)))]
fn fetch(program: &OsStr, repo: &str) -> Fetched {
    let spawned = crate::os_exec::command(program).args(CURL_WORDS).arg(url(repo)).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(mut child) = spawned else { return Fetched::Unreachable };
    let mut body = Vec::new();
    if let Some(out) = child.stdout.take() {
        let _ = out.take(MOST_BYTES + 1).read_to_end(&mut body);
    }
    if body.len() as u64 > MOST_BYTES {
        let _ = child.kill();
        let _ = child.wait();
        return Fetched::TooLong;
    }
    match child.wait().ok().and_then(|status| status.code()) {
        Some(0) => Fetched::Body(body),
        Some(HTTP_ERROR) => Fetched::Gone,
        _ => Fetched::Unreachable,
    }
}

/// The ask: when it is due at `now`, `program` (`curl`) is asked for the file of `repo`, and what comes back is kept in `dir` or let go of, as the
/// header says. The time of the try is written BEFORE the request, so a request that hangs or a program that is killed still counts for the hour.
#[cfg(any(unix, not(test)))]
pub fn refresh(program: &OsStr, repo: &str, dir: &Path, now: u64) -> Refresh {
    if !due(dir, now) {
        return Refresh::NotDue;
    }
    let _ = atomic_file::write_quick(&dir.join(TRIED), now.to_string().as_bytes(), atomic_file::PRIVATE);
    let let_go = || {
        let _ = std::fs::remove_file(dir.join(FILE));
    };
    match fetch(program, repo) {
        Fetched::Body(bytes) => match parse(&bytes) {
            Some(_) => {
                let _ = atomic_file::write_quick(&dir.join(FILE), &bytes, atomic_file::PRIVATE);
                Refresh::Fresh
            }
            None => {
                let_go();
                Refresh::Garbage
            }
        },
        Fetched::Gone => {
            let_go();
            Refresh::Gone
        }
        Fetched::TooLong => {
            let_go();
            Refresh::Garbage
        }
        Fetched::Unreachable => Refresh::Unreachable,
    }
}

/// A look at whether the file is due, off the caller's thread, from the places that read the rows (the Agents page and the Thread's start line).
/// It is never made under a test, and nothing is asked where the update check would not ask: no repository told (every build that is no release,
/// every trial window), or `check_updates` turned off. The process looks at most once an hour.
#[cfg(not(test))]
pub fn refresh_soon() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LOOKED: AtomicU64 = AtomicU64::new(0);
    let now = crate::update_check::now();
    let last = LOOKED.load(Ordering::Relaxed);
    if last != 0 && now.checked_sub(last).is_some_and(|age| age < EVERY) {
        return;
    }
    LOOKED.store(now, Ordering::Relaxed);
    let Some(repo) = crate::update_check::release_repo() else { return };
    std::thread::spawn(move || {
        if crate::config::Config::load().0.check_updates() {
            refresh(crate::agents::on_path("curl").as_os_str(), &repo, &folder(), now);
        }
    });
}

/// Under a test nothing is asked, however the rows are read.
#[cfg(test)]
pub fn refresh_soon() {}

#[cfg(test)]
#[path = "known_bad_file_tests.rs"]
mod tests;

#[cfg(test)]
mod bom_tests;
