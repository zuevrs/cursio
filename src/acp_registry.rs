//! The official registry of agents that speak the Agent Client Protocol, as Settings, Agents shows it under `Find an agent` (`build122`, his
//! answer A of `first_hour`). The registry is ONE JSON file at ONE address that is written here and nowhere else; it lists, for each agent, a
//! name, a line of what it is, a page and how it is started over the protocol (an `npx` or `uvx` package, or the name of a program that the
//! person brings). This module reads that file and gives the rows; the page shows them and `Add` fills the form of an agent of your own with
//! one, which the person still has to look at and save. Nothing here downloads an agent, runs one, installs one or writes a config.
//!
//! The read is made only when the person opens the list (never when the page opens, never at the start of Cursio), by `curl` as every other ask of
//! Cursio is (there is no HTTP client in it, `outbound_tests/hosts.rs`): `-q` so that the person's own `.curlrc` is not read, `--fail` so that an
//! error page is no body, twenty seconds in all (a person looks at the page while it is read: a run that used them up is not made again), https only, no `-L` (a file
//! that has moved says nothing: it is told as unreadable), no cookie
//! and no header of the person's, and not a byte past one mebibyte. What comes back is a file of a stranger: it is parsed by `serde_json` (which
//! stops at a depth of 128), each row is read on its own so that one that is odd is left out and counted and never a crash, every word that
//! could start a program is checked (`parse.rs`), and text that is shown is one line with no control sign.
//!
//! The one thing that is kept is the file itself, in `acp-registry.json` of Cursio's data folder, with the time it was read (`atomic_file`, for the
//! person alone). A look within a day of it reads it and asks nothing; one past a day asks again and replaces it. Where the ask does not come through (no network,
//! an answer with an error, no answer in time, a certificate that was not accepted) the old file is shown with how old it is, and with none there is nothing but the
//! word for what went wrong: the list of agents that is made by hand stays as it is. There is no setting: the read happens only when a person opens the list, and deleting `acp-registry.json` forgets what was kept.

use crate::{atomic_file, catalogue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Read as _;
use std::path::{Path, PathBuf};

mod parse;

pub use parse::rows_of_value;
#[cfg(test)]
pub use parse::rows_of;

/// The one address that is asked, the file of the registry that is current. A host that is written in code is a row of
/// `outbound_tests/hosts.rs` and a line of `docs/REFERENCE.md`.
pub const ADDRESS: &str = "https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json";

/// The most that is read from the address or from the file that is kept: one mebibyte. A byte more is `Why::TooBig` and nothing of it is kept.
pub const MOST_BYTES: u64 = 1024 * 1024;

/// How long the file that is kept is the one that is read: a look inside it asks nothing.
pub const FRESH_FOR: u64 = 24 * 60 * 60;

/// The most rows that are read from a file; the rest are counted as left out.
pub const MOST_ROWS: usize = 300;

/// The most letters of the line that says what an agent is, and of its name as the list shows it.
pub const MOST_ABOUT: usize = 140;
pub const MOST_NAME_SHOWN: usize = 60;

/// What the file that is kept may hold besides the registry itself: the time it was read and the braces round it.
const KEPT_WRAPPER: u64 = 1024;

/// How many seconds in all the one request of the list has: a person is looking at `Reading the list` for as long as it takes.
const PATIENCE_SECONDS: u32 = 20;

/// What a line of the log calls the request for the file (`update_check::transport`).
const STEP: &str = "registry";

/// How a row starts its agent, which says what the person has to bring: nothing, for a package that `npx` or `uvx` fetches when the agent
/// starts, or the program itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Npx,
    Uvx,
    Binary,
}

/// One agent of the registry, as the list shows it. Every text of it is one line that has passed `parse.rs`, and `command` is words that are data:
/// they are shown, put in the form as one quoted line (`line`) and never given to a shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The registry's own name for it (`gemini`): letters, digits, `.`, `_` and `-`.
    pub id: String,
    pub name: String,
    /// What it is, in one line; empty when the registry says nothing.
    pub about: String,
    /// An `https://` page of it, or empty.
    pub homepage: String,
    pub how: How,
    /// The program and its words that start the agent over the protocol, as the form of an agent of your own takes them.
    pub command: Vec<String>,
}

impl Row {
    /// The command as ONE line for the form to show: a word that has a space, a quote or a character a shell would use is put in double quotes,
    /// so that the form reads the line back as the same words.
    pub fn line(&self) -> String {
        catalogue::shown_line(&self.command)
    }

    /// Whether `known`, the command of an agent that is in the list already, starts this same agent: the same program and the same words, the
    /// version of the package left out (the card of an agent pins one version and the registry names the newest).
    pub fn is_known_by(&self, known: &[String]) -> bool {
        parse::same_command(&self.command, known)
    }
}

/// What a file said: its rows, and how many agents it had that could not be read (a shape that is odd, no way to start it on this Mac, a
/// second row of one name, or more than `MOST_ROWS`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Registry {
    pub rows: Vec<Row>,
    pub skipped: usize,
}

/// Why nothing new came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// `curl` could not be started, or the address could not be asked at all (a name that did not resolve, a refused or a dropped connection).
    NoNetwork,
    /// More than `MOST_BYTES` came.
    TooBig,
    /// A file came that is not a registry, or is cut short, or has no agent that can be read.
    Unreadable,
    /// The host answered with an error status (a page that is not there, a rate limit, a gateway that is down): the network is there, and the answer is not.
    Refused,
    /// No answer came in the time that a person who watches is given (`PATIENCE_SECONDS`).
    TooSlow,
    /// The certificate of the host was not accepted: with a clock that is far off, every one is.
    NotSecure,
}

/// What a look came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    /// The rows: the ones just read, the ones of the file that is kept, or none.
    pub registry: Registry,
    /// How old the file that the rows come from is, in seconds: nothing when it has no rows.
    pub age: Option<u64>,
    /// Why the address gave nothing new, when it was asked and did not.
    pub trouble: Option<Why>,
    /// Whether the address was asked in this look: a file that was less than a day old is read and the address is left alone.
    pub asked: bool,
}

/// Where the file comes from.
#[derive(Clone, Debug)]
pub enum Source {
    /// What the window reads: `curl` (as `agents::on_path` finds it, so that a scripted run's own PATH counts) and the one address.
    Address { curl: PathBuf, address: String },
    /// A file that a test made, read with the same cap and the same look as the address is.
    #[cfg(test)]
    File(PathBuf),
}

impl Source {
    /// The one address, asked by the `curl` that is found now.
    pub fn official() -> Source {
        Source::Address { curl: crate::agents::on_path("curl"), address: ADDRESS.to_string() }
    }
}

/// The name of this computer's kind as the registry names the platform of a program: `darwin-aarch64`, `darwin-x86_64`, `linux-x86_64` ...
pub fn platform() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("{os}-{}", std::env::consts::ARCH)
}

/// Where the file that is kept lies: one name in the data folder of Cursio.
pub fn cache_path() -> PathBuf {
    crate::config::data_dir().join("acp-registry.json")
}

/// Up to `MOST_BYTES` of what `from` says: `TooBig` when there is a byte more. Only the file of a test is read this way; the address goes through `update_check::transport`.
#[cfg(test)]
fn read_up_to(from: impl std::io::Read) -> Result<Vec<u8>, Why> {
    let mut body = Vec::new();
    from.take(MOST_BYTES + 1).read_to_end(&mut body).map_err(|_| Why::NoNetwork)?;
    if body.len() as u64 > MOST_BYTES { Err(Why::TooBig) } else { Ok(body) }
}

/// What a stop of `curl` comes to for the person: the host answered with an error (`--fail`), no answer came in time, its certificate was not accepted, or the address could not be asked at all.
/// Only the last is a missing network; the others are a network that is there and a host that is not well, which no check of the connection mends.
fn why_of(stop: &crate::update_check::transport::Stop) -> Why {
    match stop.code() {
        Some(22) => Why::Refused,
        Some(crate::update_check::retry::TIMED_OUT) => Why::TooSlow,
        Some(51 | 60) => Why::NotSecure,
        _ => Why::NoNetwork,
    }
}

/// The file as the source says it: ONE request at the most, `MOST_BYTES` at the most, and nothing written.
pub fn fetch(source: &Source) -> Result<Vec<u8>, Why> {
    match source {
        Source::Address { curl, address } => {
            // The request is the update check's own (`update_check::transport`): the same words, the computer's proxy where it has one, two more tries after a failure of the road. A person
            // watches `Reading the list` for as long as it takes, so it has `PATIENCE_SECONDS` in all and a run that used them up is not made again.
            use crate::update_check::transport;
            let request = transport::Request::new(address, transport::Ask::Page, STEP).within(PATIENCE_SECONDS);
            let route = transport::route_for(&request);
            match transport::asked(&transport::again_in_a_hurry, &mut || transport::read(curl.as_os_str(), &request, &route, MOST_BYTES)) {
                Ok(read) if read.cut => Err(Why::TooBig),
                Ok(read) => Ok(read.bytes),
                Err(stop) => Err(why_of(&stop)),
            }
        }
        #[cfg(test)]
        Source::File(path) => read_up_to(std::fs::File::open(path).map_err(|_| Why::NoNetwork)?),
    }
}

/// What is kept: the file as it came and the second it was read at.
#[derive(Deserialize)]
struct Kept {
    fetched: u64,
    registry: Value,
}

#[derive(Serialize)]
struct KeptNow<'a> {
    fetched: u64,
    registry: &'a Value,
}

/// The file that is kept, when it can be read whole, is under the cap and has rows: the second it was read at and the rows it comes to on this
/// platform. A file that is damaged, cut, swollen or empty of rows is no copy.
fn kept(path: &Path, platform: &str) -> Option<(u64, Registry)> {
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MOST_BYTES + KEPT_WRAPPER + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MOST_BYTES + KEPT_WRAPPER {
        return None;
    }
    let kept: Kept = serde_json::from_slice(&bytes).ok()?;
    let registry = rows_of_value(&kept.registry, platform).ok().filter(|registry| !registry.rows.is_empty())?;
    Some((kept.fetched, registry))
}

/// Keeps the file that came, whole or not at all, for the person alone. A disk that refuses is no reason to lose the rows: the copy is only a
/// way to ask less often.
fn keep(path: &Path, now: u64, registry: &Value) {
    if let Ok(bytes) = serde_json::to_vec(&KeptNow { fetched: now, registry }) {
        let _ = atomic_file::write(path, &bytes, atomic_file::PRIVATE);
    }
}

/// The look: the file that is kept when it is less than a day old (and nothing is asked); else the address is asked, and a file that has rows
/// is kept and shown; else, whatever came or did not, the old file is shown with its age and the reason, or there is nothing but the reason.
/// `now` is seconds since 1970 and is given, so that a test is never at the mercy of the clock.
pub fn look(source: &Source, cache: &Path, now: u64, platform: &str) -> Look {
    let old = kept(cache, platform).filter(|(fetched, _)| *fetched <= now);
    if let Some((fetched, registry)) = &old
        && now - fetched < FRESH_FOR
    {
        return Look { registry: registry.clone(), age: Some(now - fetched), trouble: None, asked: false };
    }
    let new = fetch(source).and_then(|body| {
        let value: Value = serde_json::from_slice(&body).map_err(|_| Why::Unreadable)?;
        let registry = rows_of_value(&value, platform)?;
        if registry.rows.is_empty() { Err(Why::Unreadable) } else { Ok((value, registry)) }
    });
    match (new, old) {
        (Ok((value, registry)), _) => {
            keep(cache, now, &value);
            Look { registry, age: Some(0), trouble: None, asked: true }
        }
        (Err(why), Some((fetched, registry))) => Look { registry, age: Some(now - fetched), trouble: Some(why), asked: true },
        (Err(why), None) => Look { registry: Registry::default(), age: None, trouble: Some(why), asked: true },
    }
}

/// The rows that have every word of what is typed in them, in any case: in the name, the id, what it says of itself or the line that starts it.
/// Nothing typed is every row.
pub fn narrowed<'a>(rows: &'a [Row], query: &str) -> Vec<&'a Row> {
    let wanted: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    rows.iter()
        .filter(|row| {
            let text = format!("{} {} {} {}", row.name, row.id, row.about, row.line()).to_lowercase();
            wanted.iter().all(|word| text.contains(word.as_str()))
        })
        .collect()
}

#[cfg(test)]
mod tests;
