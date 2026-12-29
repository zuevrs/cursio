//! The download of the model: asked for by a person's own press, checked, and put in its place whole or not at all.
//!
//! One run (`run`) does everything and decides nothing for the person: it looks at the room first, takes the lock of the folder (two windows are one download), fetches into a `.part` file (taking up
//! from what that holds), checks the size, the head and the SHA-256 of what came, and only then moves it into its place in one rename. A failure on the road is told and the part is kept, so that a
//! press of `Retry` goes on from it; nothing is tried again by itself. A part that fails its check is taken away at once (never installed, never kept to be resumed into the same fault), and a stop
//! leaves it where it is.
//!
//! The way the bytes come is a `Transport`, so that the whole of this is shown with a fake that serves, stops, cuts and lies on cue. The real one is `curl`, started as the updater starts it
//! (`update_check::transport`), asked to follow no redirect that this does not read first: only the hosts of the repository are followed, and the digest decides the rest.

use super::cancel::Cancel;
use super::pins::{self, Model};
use super::store::{Standing, Store};
use super::verify::{self, Wrong};
use crate::update_check::download;
use crate::update_check::route::Route;
use crate::update_check::transport::{self, Ask, Request, Stop};
use std::ffi::OsString;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

/// The room that stays free after the model is on the disk, so that the download does not take the last of it.
pub const MARGIN: u64 = 64 * 1024 * 1024;

/// How the bytes could not be had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The person's stop ended it.
    Stopped,
    /// The road failed: no network, a connection that dropped, a stall. In the words of the transport, with the cause and no address.
    Road(String),
    /// The address says there is no such file.
    Gone,
    /// The address leads to a host that is not the repository's, and was not followed.
    Foreign,
    /// The disk refused what was written: in the system's words.
    Disk(String),
    /// More came than the model is.
    TooBig,
    /// The program that fetches could not be started: in the system's words.
    NotStarted(String),
    /// What came is shorter than the model, and the transport did not say why.
    Incomplete,
}

/// The way the model's bytes are fetched.
pub trait Transport {
    /// Fetches `url` into `part`, taking up from what `part` holds when `resume`. `bytes` is the most that may come. `progress` is told how many bytes `part` holds, as it grows. `stop` is looked at
    /// often, and the transport ends at once when it is set, leaving what it has in `part`.
    fn get(&mut self, url: &str, bytes: u64, part: &Path, resume: bool, progress: &mut dyn FnMut(u64), stop: &Cancel) -> Result<(), Fault>;
}

/// What a run tells while it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The download begins at this many bytes (more than none for one that goes on).
    Fetching { from: u64 },
    /// `have` of the model's bytes are on the disk.
    Fetched { have: u64 },
    /// The bytes are all there and are being checked: `read` of them so far.
    Checking { read: u64 },
}

/// What a run came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The file disappeared or was replaced before Check acquired the lock. Refresh the row.
    Changed,
    /// The model is in its place, checked.
    Installed,
    /// It was in its place already: nothing was fetched.
    Already,
    /// The person stopped it. What was fetched is kept (`kept` bytes) and a press of the button goes on from it.
    Stopped { kept: u64 },
    /// There is not room: the bytes that are still to come, and the bytes that are free, with the margin that is kept.
    NoRoom { need: u64, free: u64 },
    /// The bytes could not be had. What was fetched is kept (`kept` bytes): a press of `Retry` goes on from it.
    Failed { fault: Fault, kept: u64 },
    /// What came is not the pinned model. It was taken away, and nothing was put in the model's place.
    Damaged(Wrong),
    /// Another window or program is downloading it.
    Busy,
    /// Something on the disk stands in the way (the folder cannot be made, a folder stands where the model goes): the system's words.
    Blocked(String),
}

impl Outcome {
    /// Only a published, verified model can be used by the live host.
    pub(crate) fn prewarm_if_verified(&self, idle: Option<u32>, prewarm: impl FnOnce(Option<u32>)) {
        if matches!(self, Self::Installed | Self::Already) {
            prewarm(idle);
        }
    }
}

/// One download, to the end or until it fails or is stopped. `free` says the room at a place (the real one is `disk::free_bytes`); `now` is the time, in seconds since 1970, for the note.
pub fn run(
    store: &Store,
    model: &Model,
    transport: &mut dyn Transport,
    free: &dyn Fn(&Path) -> Option<u64>,
    now: u64,
    tell: &mut dyn FnMut(Event),
    stop: &Cancel,
) -> Outcome {
    run_with(store, model, Some(transport), free, now, tell, stop)
}

/// Verification has no transport. Only a separate download press can fetch a missing file.
pub fn check(store: &Store, model: &Model, now: u64, tell: &mut dyn FnMut(Event), stop: &Cancel) -> Outcome {
    run_with(store, model, None, &|_| None, now, tell, stop)
}

fn run_with(
    store: &Store,
    model: &Model,
    transport: Option<&mut dyn Transport>,
    free: &dyn Fn(&Path) -> Option<u64>,
    now: u64,
    tell: &mut dyn FnMut(Event),
    stop: &Cancel,
) -> Outcome {
    if let Err(error) = store.make_dir(model) {
        return Outcome::Blocked(crate::io_words::why(&error));
    }
    let _lock = match download::take(&store.dir(model)) {
        Ok(Some(lock)) => lock,
        Ok(None) => return Outcome::Busy,
        Err(error) => return Outcome::Blocked(crate::io_words::why(&error)),
    };
    let part = store.part(model);
    match store.standing(model) {
        Standing::Installed => return Outcome::Already,
        Standing::Unreadable(why) => return Outcome::Blocked(why),
        // A file that is there and was not put there by this: it is checked as it stands, and never fetched over.
        Standing::Unverified => return finish_unverified(store, model, now, tell, stop),
        Standing::Damaged(wrong) if store.path(model).exists() => return Outcome::Damaged(wrong),
        // A part that is bigger than the model can never become it.
        Standing::Damaged(_) if transport.is_none() => return Outcome::Changed,
        Standing::Damaged(_) => {
            let _ = std::fs::remove_file(&part);
        }
        Standing::Absent | Standing::Partial { .. } => {}
    }
    let Some(transport) = transport else { return Outcome::Changed };
    let have = std::fs::metadata(&part).map_or(0, |meta| meta.len());
    if stop.is_cancelled() {
        return Outcome::Stopped { kept: have };
    }
    if have < model.bytes {
        let need = model.bytes - have;
        if let Some(free) = free(&store.dir(model))
            && free < need.saturating_add(MARGIN)
        {
            return Outcome::NoRoom { need, free };
        }
        tell(Event::Fetching { from: have });
        let got = transport.get(model.url, model.bytes, &part, have > 0, &mut |held| tell(Event::Fetched { have: held }), stop);
        let kept = std::fs::metadata(&part).map_or(0, |meta| meta.len());
        match got {
            Err(Fault::Stopped) => return Outcome::Stopped { kept },
            Err(fault) => return Outcome::Failed { fault, kept },
            Ok(()) if stop.is_cancelled() => return Outcome::Stopped { kept },
            Ok(()) => {}
        }
        if kept < model.bytes {
            return Outcome::Failed { fault: Fault::Incomplete, kept };
        }
    }
    check_and_install(store, model, now, tell, stop)
}

/// Checks the part that holds all the model's bytes, and moves it into its place.
fn check_and_install(store: &Store, model: &Model, now: u64, tell: &mut dyn FnMut(Event), stop: &Cancel) -> Outcome {
    let part = store.part(model);
    match verify::deep(&part, model.bytes, model.sha256, &mut |read| tell(Event::Checking { read }), stop) {
        Ok(()) => {}
        Err(Wrong::Cancelled) => return Outcome::Stopped { kept: model.bytes },
        Err(Wrong::Unreadable(why)) => return Outcome::Failed { fault: Fault::Disk(why), kept: std::fs::metadata(&part).map_or(0, |meta| meta.len()) },
        Err(wrong) => {
            // It is not the model, and a part that is not cannot be gone on from: it is taken away, and the person is told.
            let _ = std::fs::remove_file(&part);
            return Outcome::Damaged(wrong);
        }
    }
    match store.install(model, now) {
        Ok(()) => Outcome::Installed,
        Err(error) => Outcome::Failed { fault: Fault::Disk(crate::io_words::why(&error)), kept: model.bytes },
    }
}

/// A file that stands in the model's place with no note of it: checked against the digest, and noted if it is the one.
fn finish_unverified(store: &Store, model: &Model, now: u64, tell: &mut dyn FnMut(Event), stop: &Cancel) -> Outcome {
    match store.adopt(model, now, &mut |read| tell(Event::Checking { read }), stop) {
        Ok(()) => Outcome::Installed,
        Err(Wrong::Cancelled) => Outcome::Stopped { kept: model.bytes },
        Err(Wrong::Unreadable(why)) => Outcome::Blocked(why),
        // The person's own file: it is left where it is, and told.
        Err(wrong) => Outcome::Damaged(wrong),
    }
}

// ---- the real road: curl --------------------------------------------------------------------------------------------------

/// How often a download that is going on looks at its stop and at the size of its part.
const LOOK: Duration = Duration::from_millis(100);

/// What the first answer of the repository says: its status and, for a redirect, where it goes.
fn status_and_location(head: &str) -> (u16, Option<&str>) {
    let mut lines = head.lines();
    let code = lines.next().and_then(|status| status.split_whitespace().nth(1)).and_then(|code| code.parse().ok()).unwrap_or(0);
    let location = lines
        .map_while(|line| (!line.trim().is_empty()).then_some(line))
        .find_map(|line| line.split_once(':').filter(|(name, _)| name.trim().eq_ignore_ascii_case("location")).map(|(_, value)| value.trim()));
    (code, location)
}

/// The address that a redirect names, when it is one that a download may be taken from: https, a host of the repository (`pins::host_is_allowed`), no user in front of it, and a path. An address
/// that goes on from the page by a path alone is a path on the host that was asked.
pub fn followed(location: &str, asked: &str) -> Option<String> {
    let location = location.trim();
    if location.is_empty() || location.len() > 4096 || location.bytes().any(|byte| byte.is_ascii_control() || byte == b' ') {
        return None;
    }
    if location.starts_with('/') && !location.starts_with("//") {
        let host = asked.strip_prefix("https://")?.split('/').next()?;
        return pins::host_is_allowed(host).then(|| format!("https://{host}{location}"));
    }
    let rest = location.get(..8).filter(|scheme| scheme.eq_ignore_ascii_case("https://")).map(|_| &location[8..])?;
    let (host, path) = rest.split_once('/')?;
    (!host.contains(['@', ':']) && pins::host_is_allowed(host)).then(|| format!("https://{}/{path}", host.to_ascii_lowercase()))
}

/// `curl`, as the updater runs it. A test of the program that asks a server of its own on this computer (`local`) follows no rule of hosts, for it is the test's own.
pub struct Curl {
    program: OsString,
    local: bool,
}

impl Curl {
    pub fn new(program: impl Into<OsString>) -> Curl {
        Curl { program: program.into(), local: false }
    }

    /// A transport that asks a server on this computer, in plain http, and follows whatever it is sent to there.
    #[cfg(test)]
    pub fn local(program: impl Into<OsString>) -> Curl {
        Curl { program: program.into(), local: true }
    }

    /// Where the file is: the address itself when the repository answers, or the host that it redirects to, if that is one of its own.
    fn resolve(&self, url: &str) -> Result<String, Fault> {
        let request = Request::new(url, Ask::Head, transport::DOWNLOAD).local(self.local);
        let route = transport::route_for(&request);
        let head = match transport::read(&self.program, &request, &route, 16 * 1024) {
            Ok(read) => read.bytes,
            Err(stop) => return Err(fault_of(&stop, &route)),
        };
        let head = String::from_utf8_lossy(&head);
        match status_and_location(&head) {
            (200, _) => Ok(url.to_string()),
            (300..=399, Some(location)) if self.local => Ok(local_place(url, location)),
            (300..=399, Some(location)) => followed(location, url).ok_or(Fault::Foreign),
            (300..=399, None) => Err(Fault::Road(tr!("the address was sent on without saying where").to_string())),
            (404 | 410, _) => Err(Fault::Gone),
            (0, _) => Err(Fault::Road(tr!("there was no answer").to_string())),
            (code, _) => Err(Fault::Road(tr_f!("the server answered {code}", code = code))),
        }
    }
}

/// The place that a server of a test's own sends to: a path of that server, or an address.
fn local_place(url: &str, location: &str) -> String {
    if location.starts_with("http") {
        return location.to_string();
    }
    match url.split_once("://").and_then(|(scheme, rest)| rest.split_once('/').map(|(host, _)| format!("{scheme}://{host}"))) {
        Some(origin) => format!("{origin}{location}"),
        None => location.to_string(),
    }
}

fn fault_of(stop: &Stop, route: &Route) -> Fault {
    match stop {
        Stop::NotStarted(why) => Fault::NotStarted(why.clone()),
        Stop::Exit(Some(63)) => Fault::TooBig,
        Stop::Exit(Some(23)) => Fault::Disk(stop.words(route)),
        other => Fault::Road(other.words(route)),
    }
}

impl Transport for Curl {
    fn get(&mut self, url: &str, bytes: u64, part: &Path, resume: bool, progress: &mut dyn FnMut(u64), stop: &Cancel) -> Result<(), Fault> {
        if stop.is_cancelled() {
            return Err(Fault::Stopped);
        }
        let place = self.resolve(url)?;
        let request = Request::new(&place, Ask::Big { cap: bytes, to: part, resume }, transport::DOWNLOAD).local(self.local);
        let route = transport::route_for(&request);
        let mut child = transport::spawn(&self.program, &request, &route, Stdio::null()).map_err(|error| Fault::NotStarted(crate::io_words::not_started("curl", &error)))?;
        let began = Instant::now();
        let mut reported = std::fs::metadata(part).map_or(0, |meta| meta.len());
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    progress(std::fs::metadata(part).map_or(0, |meta| meta.len()));
                    if status.success() {
                        return Ok(());
                    }
                    return Err(fault_of(&Stop::Exit(status.code()), &route));
                }
                Ok(None) => {}
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Fault::Road(crate::io_words::why(&error)));
                }
            }
            if stop.is_cancelled() {
                // The program is ended as a program, at once, and waited for, so that nothing is left writing into the part.
                let _ = child.kill();
                let _ = child.wait();
                return Err(Fault::Stopped);
            }
            let held = std::fs::metadata(part).map_or(0, |meta| meta.len());
            if held != reported {
                reported = held;
                progress(held);
            }
            // A download that has only begun is looked at often, and one that has gone on for a while at the pace of `LOOK`.
            std::thread::sleep(LOOK.min(began.elapsed().max(Duration::from_millis(5))));
        }
    }
}

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
