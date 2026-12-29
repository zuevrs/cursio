//! The one thing Cursio asks the network for of its own accord: which version of Cursio is the newest (and, when it is newer than the one that runs, the
//! file of it: `download.rs`).
//!
//! The question is one request, made by `curl` (Cursio has no client of its own), for the head of
//! `https://github.com/OWNER/NAME/releases/latest`, which GitHub answers with a redirect and no body. It is not followed: the address in
//! the answer is the whole of what is wanted. `.../releases/tag/TAG` names the newest full release, `.../releases` says there is none yet
//! (a repository that has only pre-releases, or nothing), and anything else (a 404 of a repository that is not open yet, a login page, a
//! network that is not there) says NOTHING: no note, no card, no mark, and the next start asks again, twice in a day at the most. The
//! request has no version number of Cursio in it, no account and no cookie; it says `Cursio` as its user agent and no more.
//!
//! It is asked at most once in 24 hours, when the app starts, and again only when a person presses `Check for Updates` (`now.rs`: at once, at most once a
//! minute, with a sentence for every answer), and not while an agent is at work in the window (the window waits a minute and looks again, ten times at the
//! most: `step`). `update_channel = "preview"` asks the feed of the releases in place of the head of the latest one (`feed.rs`): one request either way, to
//! the same place and in the same words. `check_updates = false` in the config asks nothing, on either channel, and forgets what was found. The day of
//! the last ANSWER, the version it named and the version whose card was shown are kept in `update.json` in Cursio's folder (`Record`), written the way
//! every file of Cursio's own is.
//!
//! WHICH repository is not in the code. `CURSIO_RELEASE_REPO` (`OWNER/NAME`) of the run, else what the build was given (`bundle.sh` passes
//! it through when it is set, and the release workflow sets it to its own repository). With neither, which is every build a developer makes
//! and every test, `release_repo` is nothing and nobody asks which version of Cursio is the newest.
//!
//! The same pass also looks at the AGENTS (`agents.rs`, build34): for each agent that is installed on this Mac and whose card has a feed
//! (`vendors::update_feed`: a page, a GitHub release, an npm package, a JSON manifest or an install script) it asks that one place for the agent's newest version, one
//! request each, and runs the agent's own `--version` to learn which one is installed, one program at a time. What it found is kept in
//! the same file, with a day of its own (`agents_answered`): while the repository is not open the app's own ask fails at every start, and
//! that must not bring the agents' places back every time. The agents' part needs no repository: it is made in every window that a person
//! runs, told one or not (`agents_half_runs`), and only the app's part is behind it. A unit test and a run that a script or a picture drives
//! make it only where a repository is told, so that nothing of theirs starts an agent or asks a network (`own_run`). It has the same switch
//! and the same waiting for an agent at work as the app's part.
//!
//! Every request that is made here (the look, the feeds of the releases and of the agents, the sums, the signed list and the file) goes out the same way (`transport.rs`): the same words, the
//! proxy that the computer says GitHub is reached through where there is one (`route.rs`: a window that was opened from the Dock has no shell around it, and curl does not read the system's settings),
//! a failure of the road asked again twice (`retry.rs`), and one line in the log for each failure that says the step, the host, the way and curl's exit code; what the window says of it is `now.rs`.
//!
//! Nothing here has a window; the window's side is `workspace/update_notice.rs`. What is decided is pure (`read_head`, `due`, `step`,
//! `repo_from`) and has literal tests; what is run is `ask` and `run`, tested on a stand-in `curl` that is a script of the test's own.

pub mod agents;
pub mod channel;
pub mod download;
pub mod feed;
pub mod follow;
pub mod give;
pub mod lineage;
pub mod now;
pub mod official;
pub mod reread;
pub mod retry;
pub mod route;
pub mod signed;
pub mod thread_program;
pub mod thread_tie;
pub mod transport;
pub mod way;

use crate::{atomic_file, update_version};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The name of the variable that says which repository is asked, at run time.
pub const REPO_VARIABLE: &str = "CURSIO_RELEASE_REPO";

/// A day, in seconds: an answer that came is good for this long, and a failed ask is counted for this long.
pub const DAY: u64 = 86_400;

/// How many asks that failed may be made in a day: the next start asks again once, and then not before tomorrow.
const MOST_FAILED_A_DAY: usize = 2;

/// How long a window with an agent at work waits before it looks again, and how many times: ten minutes in all, and then it
/// gives up until the next start.
pub const WAIT: Duration = Duration::from_secs(60);
pub const MOST_WAITS: u32 = 10;

/// How long a window waits before it looks again by itself after a look that got no answer, by how many looks it has made since: a computer that woke before its network did is answered within the
/// minute, and one that stays off the network is asked once in ten minutes for as long as the window is open. A failed look is never the last word on what the window says.
pub const LOOK_AGAIN: [Duration; 4] = [Duration::from_secs(30), Duration::from_secs(120), Duration::from_secs(300), Duration::from_secs(600)];

/// The pause before look number `tries` (counted from 0) after a look that got no answer.
pub fn look_again_after(tries: usize) -> Duration {
    LOOK_AGAIN[tries.min(LOOK_AGAIN.len() - 1)]
}

/// What is read of what the program writes: the head of a redirect is a few hundred bytes. More is not the answer of GitHub.
const MOST_HEAD_BYTES: u64 = 64 * 1024;

/// The most characters of the address in an answer that are read.
const MOST_ADDRESS: usize = 512;

/// What the request says about itself. No number of a version is in it.
const USER_AGENT: &str = "Cursio";

/// What the repository that is asked is, when it is told. Neither of the two said it (or what they said is not `OWNER/NAME`): nothing,
/// and then nothing is asked. The run's own word wins over the build's, and an empty one is no word.
pub fn release_repo() -> Option<String> {
    repo_from(std::env::var(REPO_VARIABLE).ok().as_deref(), option_env!("CURSIO_RELEASE_REPO"))
}

/// Whether the check of a window looks at the AGENTS: where a repository is told (as it always did), and where none is when the run is a person's own
/// (`own_run`). The agents' part reads each agent's own `--version` and asks that agent's own place, so it needs no repository of Cursio's; a build made
/// from the source has no repository and still has it, and only the app's part, the ask for the newest Cursio, stays behind the repository.
pub fn agents_half_runs(repo_told: bool, own_run: bool) -> bool {
    repo_told || own_run
}

/// Whether this run is a person's own window, and not a unit test or a run that a script (`CURSIO_SCRIPT`) or a run of pictures drives: the line that
/// `chrome_buttons::calm_window` draws for the same reason, that nothing of a test's own starts an agent or asks a network of a machine that is not
/// the person's.
pub fn own_run() -> bool {
    if cfg!(any(test, test_support)) || std::env::var_os("CURSIO_SCRIPT").is_some() {
        return false;
    }
    if crate::motion_flags::deterministic_clock() {
        return false;
    }
    true
}

/// `release_repo` with the two words given, so that a test does not depend on the environment of its process.
fn repo_from(run: Option<&str>, build: Option<&str>) -> Option<String> {
    let said = [run, build].into_iter().flatten().map(str::trim).find(|text| !text.is_empty())?;
    valid_repo(said).then(|| said.to_string())
}

/// Whether `text` is `OWNER/NAME` as GitHub has them: two names of letters, digits, `-`, `_` and `.`, neither of them a dot alone.
pub fn valid_repo(text: &str) -> bool {
    let name = |part: &str| {
        !part.is_empty()
            && part.len() <= 100
            && part != "."
            && part != ".."
            && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };
    text.split_once('/').is_some_and(|(owner, repo)| name(owner) && name(repo))
}

/// The page that a person is sent to, and the address that is asked: the latest release of the repository.
pub fn latest_url(repo: &str) -> String {
    format!("https://github.com/{repo}/releases/latest")
}

/// The page of one release of the repository: its notes, at the tag of `version` (`update_version::tag_of`). It is where `What's new` and
/// `Release Notes` send a person for the version that runs; nothing is asked of the network to find it.
pub fn release_url(repo: &str, version: &str) -> String {
    format!("https://github.com/{repo}/releases/tag/{}", update_version::tag_of(version))
}

type TagReader = fn(&str) -> Option<String>;

/// What GitHub said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The latest full release is this version (the tag without its `v`).
    Newest(String),
    /// The repository has no full release yet.
    NoRelease,
    /// Nothing that can be read: an error, a status that is not a redirect, another address, no network.
    Nothing,
}

/// The answer in the head that the program wrote: the status line, then the headers, one of them `location`. A status that is not a
/// redirect, no location, a place that is not this repository's releases, a tag that is not a version, all say nothing.
pub fn read_head(head: &str, repo: &str) -> Answer {
    head_with(head, repo, update_version::from_tag)
}

fn head_with(head: &str, repo: &str, parse: TagReader) -> Answer {
    let mut lines = head.lines();
    let status = lines.next().unwrap_or("");
    let code: u16 = status.split_whitespace().nth(1).and_then(|code| code.parse().ok()).unwrap_or(0);
    if !(300..400).contains(&code) {
        return Answer::Nothing;
    }
    let location = lines
        .map_while(|line| (!line.trim().is_empty()).then_some(line))
        .find_map(|line| line.split_once(':').filter(|(name, _)| name.trim().eq_ignore_ascii_case("location")).map(|(_, value)| value.trim()));
    match location {
        Some(location) => read_location(location, repo, parse),
        None => Answer::Nothing,
    }
}

/// The place that GitHub sent to, as an answer about `repo`.
fn read_location(location: &str, repo: &str, parse: TagReader) -> Answer {
    if location.is_empty() || location.len() > MOST_ADDRESS {
        return Answer::Nothing;
    }
    let prefix = "https://github.com";
    let path = match location.get(..prefix.len()) {
        // The host ends at the slash: `github.com.example.org` and `github.com@example.org` are other places.
        Some(head) if head.eq_ignore_ascii_case(prefix) && location[prefix.len()..].starts_with('/') => &location[prefix.len()..],
        _ if location.starts_with('/') && !location.starts_with("//") => location,
        _ => return Answer::Nothing,
    };
    let path = path.split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
    let mut parts = path.trim_start_matches('/').split('/');
    let (Some(owner), Some(name)) = (parts.next(), parts.next()) else { return Answer::Nothing };
    // A repository that was renamed is sent on to its new name: that is not an answer about this one.
    if !format!("{owner}/{name}").eq_ignore_ascii_case(repo) || parts.next() != Some("releases") {
        return Answer::Nothing;
    }
    match parts.next() {
        None => Answer::NoRelease,
        Some("tag") => match (parts.next(), parts.next()) {
            (Some(tag), None) => parse(tag).map_or(Answer::Nothing, Answer::Newest),
            _ => Answer::Nothing,
        },
        Some(_) => Answer::Nothing,
    }
}

/// Asks `program` (`curl`) for the head of the latest release of `repo` and reads what comes back. A program that cannot be started,
/// that ends in an error, that writes more than a head is, or that writes what is not an answer, is `Nothing`.
pub fn ask(program: &OsStr, repo: &str) -> Answer {
    ask_url(program, repo, &latest_url(repo), false, update_version::from_tag).0
}

/// `ask`, and with it what to say when there was no answer (`now::look_trouble`, `io_words::not_started`, `now::head_words`): the sentence of
/// `Check for Updates` is `Could not reach GitHub: why`. The request is made as every request of the updater is (`transport`): the same words, the computer's proxy where it has one, and
/// two more tries after a failure of the road.
pub fn ask_why(program: &OsStr, repo: &str) -> (Answer, Option<String>) {
    ask_url(program, repo, &latest_url(repo), false, update_version::app_tag)
}

/// `ask_why` against a stand-in on this computer's own address, in plain http (`testkit::release_server`): nothing but a test can name one.
#[cfg(any(test, test_support))]
pub fn ask_why_from(program: &OsStr, repo: &str, origin: &str) -> (Answer, Option<String>) {
    ask_url(program, repo, &format!("{origin}/{repo}/releases/latest"), true, update_version::app_tag)
}

fn ask_url(program: &OsStr, repo: &str, url: &str, local: bool, parse: TagReader) -> (Answer, Option<String>) {
    let request = transport::Request::new(url, transport::Ask::Head, transport::LOOK).local(local);
    let route = transport::route_for(&request);
    // A run that used up its time is not made again here: the person who pressed `Check for Updates` waits behind it, and the window looks again by its own pauses (`look_again_after`).
    let head = match transport::asked(&transport::again_in_a_hurry, &mut || transport::read(program, &request, &route, MOST_HEAD_BYTES)) {
        Ok(read) if !read.cut => read.bytes,
        Ok(_) => return (Answer::Nothing, Some(now::TOO_MUCH.to_string())),
        Err(stop) => return (Answer::Nothing, Some(stop.look_words(&route))),
    };
    let head = String::from_utf8_lossy(&head);
    let answer = head_with(&head, repo, parse);
    let why = (answer == Answer::Nothing).then(|| now::head_words(&head));
    (answer, why)
}

/// What is kept between starts, in `update.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    /// When the last answer came, in seconds since 1970; 0 when none has. An answer is anything that was read: a version, or that there is
    /// no full release yet. A failed ask is not one.
    pub answered: u64,
    /// The version that answer named; empty when it named none.
    pub newest: String,
    /// When the asks that failed were made (seconds), the ones of the last day.
    pub failed: Vec<u64>,
    /// A manual check lost its connection. Retry on restart without spending the daily failure budget.
    pub retry_app_at: u64,
    /// The version whose card was shown: the card comes once for each version.
    pub shown: String,
    /// When the last look at the agents' places was made and found its answer (seconds since 1970); 0 when none has. It is a day of its own:
    /// see the header.
    pub agents_answered: u64,
    /// When the looks at the agents that failed were made (seconds), the ones of the last day.
    pub agents_failed: Vec<u64>,
    /// What the last look found of each installed agent that has a feed, in the order of the Agents page: what runs and the newest it was told.
    pub agents: Vec<agents::AgentLook>,
    /// `KEY VERSION` of each agent whose card was shown, the newest version it was drawn for (one entry for each agent): the card comes once
    /// for each version of an agent, as `shown` says it for the app.
    pub agents_shown: Vec<String>,
    /// `KEY VERSION` of each agent whose update line ran to its end and left it on the version it was on (one entry for each agent): that newest version is not offered again, and the
    /// next one that is out is (`stick`, `is_stuck`; `agents::newer` leaves such a pair out).
    pub agents_stuck: Vec<String>,
    /// `KEY WAY` or `KEY WAY VERSION` of each agent whose copy the last look found to be one that its own installer's line does not simply update: `brew` or `npm` for the way it came
    /// (`way::Came::word`; an entry with another word is the agent's own), and after it the newest version that way is known to bring where that is not the feed's (`give::can_give`).
    /// None for an agent that came by its own installer with nothing known of a limit: a record that says nothing about it is the old behaviour.
    pub agents_ways: Vec<String>,
    /// `KEY VERSION` of each agent whose update line was run in place while that version was the newest, and needed the person (a password, an answer, a place it may not write, or it failed): the
    /// button of that pair is `Open in Terminal` from then on, whether or not the words of the run are held (`by_hand`, `is_by_hand`). One entry for each agent; a newer version is offered afresh.
    pub agents_by_hand: Vec<String>,
    /// `KEY SIZE CHANGED PATH` of the file that the version of each agent in `agents` was read from (one entry for each agent; `reread::Stamp`): a kept version is the word of that file as it was, and
    /// the window reads it again where the program that runs now is another file (`reread`). A record of an older build has none, and reads each agent once.
    pub agents_files: Vec<String>,
    /// The version of Cursio that ran last, as this file last heard it from the window: the first start of another version shows `What's new`
    /// once (`workspace/whats_new.rs`), and a start with none here (the first ever, or a file that could not be read) shows nothing and writes it.
    pub last_run_version: String,
    /// The tag of the version whose file is whole in `updates/TAG/` of Cursio's folder (`download.rs`); empty when none is. No path is kept: the folder is
    /// Cursio's own, and a file that is read back never names one of the person's.
    pub downloaded: String,
    /// The tag whose last download ended badly, when (seconds since 1970; 0 when none did) and in what words (`download::Failure::words`): no new try
    /// of that tag before the next day.
    pub download_failed: String,
    pub download_failed_at: u64,
    pub download_words: String,
    /// What the release's signed list said of the file that `downloaded` names (`signed::Trust::word`): `signed`, `unsigned` (a release that was made before releases were signed), or empty
    /// where nothing was asked (a build with no key, or a file that an older Cursio fetched).
    pub download_trust: String,
    /// What the release's signed list said of the program that runs (`official::Verdict::word`): empty where nothing was said (not asked yet, or the try ended with no answer).
    pub official: String,
    /// What that was made for: the version and the size and time of the program file (`official::stamp`), so that a build that took its place asks again.
    pub official_for: String,
    /// When the last try ended, in seconds since 1970, with or without a verdict: a try with none is made again after a day.
    pub official_at: u64,
}

impl Record {
    /// Where it is kept.
    pub fn path() -> PathBuf {
        crate::config::data_dir().join("update.json")
    }

    /// What `path` holds; nothing there, or what cannot be read (it is kept beside as `update.json.bad` before the next save), is a record of
    /// nothing, which asks at once.
    pub fn load(path: &Path) -> Record {
        atomic_file::keep_what_cannot_be_read::<Record>(path);
        let mut record: Record = std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        // A file that someone filled does not grow what is held in memory.
        let extra = record.failed.len().saturating_sub(MOST_FAILED_A_DAY * 2);
        record.failed.drain(..extra);
        let extra = record.agents_failed.len().saturating_sub(MOST_FAILED_A_DAY * 2);
        record.agents_failed.drain(..extra);
        record.agents.truncate(crate::vendors::VendorId::ALL.len());
        record.agents_shown.truncate(crate::vendors::VendorId::ALL.len());
        record.agents_stuck.truncate(crate::vendors::VendorId::ALL.len());
        record.agents_ways.truncate(crate::vendors::VendorId::ALL.len());
        record.agents_by_hand.truncate(crate::vendors::VendorId::ALL.len());
        record.agents_files.truncate(crate::vendors::VendorId::ALL.len());
        // The words of a failed download are drawn on the About page: one line, cut by whole letters, with no control character in it.
        record.download_words.retain(|letter| !letter.is_control());
        record.download_words = crate::graphemes::head(&record.download_words, 200).to_string();
        // The word of the trust is one of the two that are written, or nothing: a file that someone filled cannot make the page say that a download is signed in other words.
        if signed::Trust::from_word(&record.download_trust) == signed::Trust::Unchecked {
            record.download_trust.clear();
        }
        if official::Verdict::from_word(&record.official).is_none() {
            record.official.clear();
        }
        record.official_for.retain(|letter| !letter.is_control());
        record.official_for = crate::graphemes::head(&record.official_for, 200).to_string();
        record
    }

    /// Writes it whole. Not waited for on the disk: it is made again by the next answer.
    pub fn save(&self, path: &Path) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = atomic_file::write_quick(path, &bytes, atomic_file::PRIVATE);
        }
    }

    /// Whether the update line of the agent with this key was run to its end and left it where it was while `newest` was the newest: the row is not offered again for that version.
    pub fn is_stuck(&self, key: &str, newest: &str) -> bool {
        self.agents_stuck.iter().any(|stuck| stuck.split_once(' ') == Some((key, newest)))
    }

    /// Keeps that the update line of the agent with this key left it where it was while `newest` was the newest. One entry for each agent: a newer version that comes later is offered.
    pub fn stick(&mut self, key: &str, newest: &str) {
        self.agents_stuck.retain(|stuck| stuck.split_once(' ').map(|(has, _)| has) != Some(key));
        self.agents_stuck.push(format!("{key} {newest}"));
    }

    /// Forgets what `stick` kept of the agent with this key, and says whether there was something: the agent has moved to another version since the line that was said to change nothing ended (a tab
    /// whose end was read too early), so that is no more what is known of it.
    pub fn unstick(&mut self, key: &str) -> bool {
        let before = self.agents_stuck.len();
        self.agents_stuck.retain(|stuck| stuck.split_once(' ').map(|(has, _)| has) != Some(key));
        self.agents_stuck.len() != before
    }

    /// Whether the update line of the agent with this key, run in place while `newest` was the newest, needed the person: its button is `Open in Terminal` for that version.
    pub fn is_by_hand(&self, key: &str, newest: &str) -> bool {
        self.agents_by_hand.iter().any(|by_hand| by_hand.split_once(' ') == Some((key, newest)))
    }

    /// Keeps that the update line of the agent with this key needed the person while `newest` was the newest. One entry for each agent: a newer version that comes later is offered afresh.
    pub fn by_hand(&mut self, key: &str, newest: &str) {
        self.agents_by_hand.retain(|by_hand| by_hand.split_once(' ').map(|(has, _)| has) != Some(key));
        self.agents_by_hand.push(format!("{key} {newest}"));
    }

    /// How the copy of the agent with this key came and the newest version its way is known to bring, as the last look kept them (`agents_ways`): the agent's own installer and none known where
    /// the file says nothing, which is what a record of an older build is. A version that is no version (a file that someone changed) is none.
    pub fn way_of(&self, key: &str) -> (way::Came, Option<&str>) {
        let Some(entry) = self.agents_ways.iter().find(|entry| entry.split(' ').next() == Some(key)) else { return (way::Came::Own, None) };
        let mut words = entry.split(' ').skip(1);
        let came = words.next().map_or(way::Came::Own, way::Came::from_word);
        (came, words.next().filter(|reach| update_version::is_version(reach)))
    }

    /// The version that is newer than `installed`, when the last answer named one.
    pub fn newer_than(&self, installed: &str) -> Option<&str> {
        update_version::app_upgrade(installed, &self.newest).then_some(self.newest.as_str())
    }
}

/// Whether an ask may be made at `now` (seconds since 1970): not when an answer came in the last 24 hours, and, when asks have failed,
/// not the third in a day. A time in the future (the clock was put back) counts for nothing, so that a wrong clock cannot stop the asks.
pub fn due(record: &Record, now: u64) -> bool {
    asks_due(app_answered(record), &record.failed, now)
}

/// An old cache may contain a development tag. Its timestamp cannot suppress a fresh check.
fn app_answered(record: &Record) -> u64 {
    if record.retry_app_at != 0 || (!record.newest.is_empty() && !update_version::app_release(&record.newest)) {
        return 0;
    }
    record.answered
}

/// Whether the last ask that was made got no answer and none has come since: an ask of this day failed, and no answer is a day old. A window that holds such a record looks again by itself
/// (`workspace/update_now.rs`): the two failed asks of a day close the starts of the app, and a failed look must not be the last word until tomorrow.
pub fn failed_lately(record: &Record, now: u64) -> bool {
    let lately = |at: u64| now.checked_sub(at).is_some_and(|age| age < DAY);
    let answered = app_answered(record);
    (record.retry_app_at != 0 && lately(record.retry_app_at))
        || (!(answered != 0 && lately(answered)) && record.failed.iter().any(|at| lately(*at)))
}

/// `due` for one kind of ask: when its last answer came and when its failed ones were made. The app's ask and the agents' are two of them.
fn asks_due(answered: u64, failed: &[u64], now: u64) -> bool {
    let lately = |at: u64| now.checked_sub(at).is_some_and(|age| age < DAY);
    !(answered != 0 && lately(answered)) && failed.iter().filter(|at| lately(**at)).count() < MOST_FAILED_A_DAY
}

/// What a window does when it looks at whether to ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Ask now.
    Ask,
    /// An agent is at work: look again after `WAIT`.
    Wait,
    /// It was at work for all the waits: no ask until the next start.
    GiveUp,
}

/// `waited` is how many times the window has waited already.
pub fn step(working: bool, waited: u32) -> Step {
    match (working, waited < MOST_WAITS) {
        (false, _) => Step::Ask,
        (true, true) => Step::Wait,
        (true, false) => Step::GiveUp,
    }
}

/// Seconds since 1970.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// The check on the stable channel (the one that was here before `update_channel`), for the tests that run it as it was; the window calls `check_on`.
#[cfg(any(test, test_support))]
pub fn check(program: &OsStr, repo: &str, record: Record, now: u64) -> Record {
    check_on(crate::config::UpdateChannel::Stable, program, repo, record, now)
}

/// The check on a record in hand, for the window, on the channel that the config names (`update_channel`): `stable` asks for the head of the latest
/// release, `preview` for the feed of the releases. It asks when the record is `due`, and gives the record as it is after. An answer replaces the
/// version that was found; an ask that failed is counted and leaves what was found before it as it was. Nothing is read or written here:
/// the window is the one that keeps the record (it knows which card it showed), so there is one writer of the file and not two.
pub fn check_on(channel: crate::config::UpdateChannel, program: &OsStr, repo: &str, record: Record, now: u64) -> Record {
    if !due(&record, now) {
        return record;
    }
    learn(record, &ask_on(channel, program, repo).0, now, true)
}

/// `ask_why` on the channel that the config names: the head of the latest release (`stable`, the check as it always was) or the feed of the releases
/// (`preview`, `feed.rs`). One request either way, to the same place, in the same words.
pub fn ask_on(channel: crate::config::UpdateChannel, program: &OsStr, repo: &str) -> (Answer, Option<String>) {
    match channel {
        crate::config::UpdateChannel::Stable => ask_why(program, repo),
        crate::config::UpdateChannel::Preview => feed::ask_why(program, repo),
    }
}

/// What an answer does to the record. An answer that named a version or said there is none replaces what was found and forgets the failures;
/// only scheduled failures spend the daily budget. A manual failure still needs a retry after restart.
pub fn learn(mut record: Record, answer: &Answer, now: u64, count_failed: bool) -> Record {
    match answer {
        Answer::Newest(version) if update_version::app_release(version) => {
            record.retry_app_at = 0;
            record.answered = now;
            record.newest = version.clone();
            record.failed.clear();
        }
        Answer::NoRelease => {
            record.retry_app_at = 0;
            record.answered = now;
            record.newest.clear();
            record.failed.clear();
        }
        _ if count_failed => {
            record.failed.retain(|at| now.checked_sub(*at).is_some_and(|age| age < DAY));
            record.failed.push(now);
        }
        _ => record.retry_app_at = now,
    }
    record
}

/// `check` on what `path` holds, keeping what came there: the whole of a check as the tests run it, with no window.
#[cfg(any(test, test_support))]
pub fn run(program: &OsStr, repo: &str, path: &Path, now: u64) -> Record {
    let before = Record::load(path);
    let after = check(program, repo, before.clone(), now);
    if after != before {
        after.save(path);
    }
    after
}

#[cfg(test)]
mod tests;
// The stand-ins of this module's tests (a `curl` that answers from files, programs that print a version) are also the ones that the windows' tests of the notices run the check with.
#[cfg(any(test, test_support))]
pub mod agents_tests;
#[cfg(test)]
mod agents_major_tests;
#[cfg(test)]
mod script_feed_tests;
#[cfg(test)]
mod page_tests;
#[cfg(test)]
mod feed_doors_tests;
#[cfg(test)]
mod now_tests;
#[cfg(test)]
mod download_tests;
#[cfg(test)]
mod lock_clock_tests;
// What each failure of a download says, and the failures that the page of the release is a way round.
#[cfg(test)]
mod failure_words_tests;
#[cfg(test)]
mod feed_tests;
#[cfg(test)]
mod reread_tests;
// The same on a Windows PC that has two copies of an agent and names a place more than one way: stand-ins in folders of the test's own, and nothing started.
#[cfg(all(test, windows))]
mod reread_windows_tests;
// Whether an update that took on one copy is one for the program that the next Thread runs: the decision alone, with the disk, the places and the person's words handed in.
#[cfg(test)]
mod thread_tie_tests;
// What the next Thread of each agent runs, from the cards, the places and the words that a test says.
#[cfg(all(test, unix))]
mod thread_program_tests;
#[cfg(test)]
mod follow_tests;
#[cfg(test)]
mod read_again_tests;
#[cfg(test)]
mod follow_quiet_tests;
#[cfg(test)]
mod follow_not_run_tests;
#[cfg(test)]
mod asset_tests;
#[cfg(test)]
mod loopback_tests;
// The bodies that were seen (and `tag_head`) are also what the windows' tests of the notices answer the check with.
#[cfg(any(test, test_support))]
pub mod real_feeds_tests;
#[cfg(any(test, test_support))]
pub mod download_signed_tests;
// Whether the build that runs is the one that was published (`official.rs`); it uses the stand-in for GitHub of the tests above.
// That stand-in exists on Unix only, so a Windows test build leaves these tests out.
#[cfg(all(test, unix))]
mod official_tests;
// The road that a request goes by: where a proxy is read from, how a failure of the road is asked again, and the words that every kind of request is made of.
#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod retry_tests;
#[cfg(test)]
mod transport_tests;
// What the download does when the road fails under it; the stand-in of its tests is a shell script, so a Windows test build leaves them out.
#[cfg(all(test, unix))]
mod download_road_tests;
// The check and the download against a stand-in for GitHub that fails in every way a network does: the real `curl` of the system asks a server of the test's own.
#[cfg(test)]
mod modes_tests;
// A failed look is never the last word: the pauses before the next, the record that it is made for, and a network that is down at the first ask and up at the second.
#[cfg(test)]
mod look_again_tests;
// What an update can be given to a copy: the one function every offer asks, the table of the cards' ways, and what a record makes of it.
#[cfg(test)]
mod give_tests;
// The release channel that the person follows, and the one page that is asked for what a way brings.
#[cfg(test)]
mod channel_tests;
