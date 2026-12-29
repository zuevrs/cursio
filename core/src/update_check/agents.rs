//! The agents' half of the pass (`update_check.rs` tells the whole of it): for each agent that is installed on this Mac and whose card has
//! a feed (`vendors::update_feed`), which version runs and which one its own place says is the newest.
//!
//! One agent at a time, in the order of the Agents page: first the program's own `--version` (what is installed), and only when that says a
//! version, ONE request for its feed (a page, the head of a GitHub release, an npm package's `latest`, a JSON manifest that names the version, or an
//! install script that has the newest build in one line of it). A program that does not say a version is not asked about, an agent that is not
//! installed is not looked at, and an agent with no feed, or with no file for this kind of computer, has no row. Every request is
//! made by `curl`, https only, with nothing followed, no version of Cursio, no login and no cookie in it, and what comes back is bounded
//! before a byte of it is read. Nothing here is a window: the window's side (when to look, who waits for whom) is
//! `workspace/update_notice.rs`, and every rule here has a literal test, the programs being stand-ins that a test stages itself.

use super::give::{can_give, offered_newest, Cause, Give, Reason};
use super::way::{self, Came};
use super::{ask, asks_due, transport, Answer, Record, DAY};
use crate::vendors::{update_feed::{self, Feed}, VendorId, VendorSpec};
use crate::{catalogue, update_version};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long an agent's program is given to say its version. A program that has never run before is looked at by the system first, and
/// that takes seconds; one that does not answer in time says nothing, which is not an error.
const VERSION_WITHIN: Duration = Duration::from_secs(5);

/// The pause between two agents: the programs are started one at a time, two seconds apart, and not in a burst.
pub const PAUSE: Duration = Duration::from_secs(2);

/// The most bytes read of a page whose body is a version (a few characters, in truth), of an install script (a few kilobytes of shell: a longer
/// page is not one) and of a manifest (a package's `latest` of npm, which lists the package's dependencies and can run to a hundred kilobytes;
/// the files that Devin and Antigravity publish are about two kilobytes). More is not what was asked for.
const MOST_TEXT_BYTES: u64 = 4 * 1024;
const MOST_SCRIPT_BYTES: u64 = 64 * 1024;
pub(super) const MOST_MANIFEST_BYTES: u64 = 1024 * 1024;

/// The most words of the line that `--version` printed that are looked at for a version. A real line has two or three.
const MOST_WORDS: usize = 16;

/// What one look found of one agent, as it is kept in `update.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentLook {
    /// The card's key (`claude`), as `vendors::by_key` has it.
    pub key: String,
    /// The version that runs, read out of the program's own `--version`.
    pub installed: String,
    /// The newest version its feed named: the one of the look before when the feed said nothing this time.
    pub newest: String,
}

/// One agent that the pass looks at: it has a feed, and its program is in one of the places that agents are searched in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub vendor: VendorId,
    /// Where the program is.
    pub program: PathBuf,
}

/// What the look at one candidate came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Look {
    /// The program did not say a version that can be read (no answer in time, an error, no number in the line): its feed was not asked.
    Unread,
    /// The version that runs is read, and its feed named nothing that can be read (no answer, an error, a page that is not a version).
    Silent { installed: String },
    /// Both are read.
    Told { installed: String, newest: String },
}

/// What a look found of the COPY that it looked at, besides its versions (`Look`): how it came to stand where it does (`way::came_of`), and what its way is known to bring. They are kept in the
/// record (`Record::agents_ways`) and `give::can_give` asks them with the versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub came: Came,
    pub reach: Reach,
}

/// What is known of the newest version that the way of a copy brings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    /// Nothing that is known limits it: what the feed names stands.
    Open,
    /// The copy follows a channel that trails the feed (`update_feed::Channel`), and this is the newest that channel names.
    Is(String),
    /// The copy follows such a channel and its page said nothing this time: what the look before found of it stands, and none is believed where there was none.
    Unsaid,
}

/// The version in the line that a program prints for `--version`: the first word of it that reads as one (`2.1.2 (Claude Code)`,
/// `codex-cli 0.162.0`, `omp 1.4.2`, `v1.2.3`), without the `v`. A word needs a digit first and a dot in it, so that `build 9` is no version.
pub fn installed_in(line: &str) -> Option<String> {
    let separators = |sign: char| sign.is_whitespace() || matches!(sign, '(' | ')' | '[' | ']' | ',' | ';' | ':' | '"' | '\'' | '/' | '=');
    line.split(separators).filter(|word| !word.is_empty()).take(MOST_WORDS).find_map(|word| {
        let word = word.strip_prefix(['v', 'V']).unwrap_or(word);
        if !word.starts_with(|sign: char| sign.is_ascii_digit()) || !word.contains('.') {
            return None;
        }
        update_version::from_tag(word)
    })
}

/// The version that a page names in its body, when the body is that and nothing else: `2.1.9`, with or without its newline.
pub fn read_text(body: &[u8]) -> Option<String> {
    update_version::from_tag(std::str::from_utf8(body).ok()?.trim())
}

/// The version that a JSON manifest names (its top-level `version`), when the body is one: the registry's `latest` of an npm package and the files
/// that Devin and Antigravity publish for their own updates have this shape, and what else is in them is not read. A body of any other shape (no
/// object, no `version`, a `version` that is not a string or that no version can be read from) names none.
pub fn read_manifest(body: &[u8]) -> Option<String> {
    #[derive(Deserialize)]
    struct Manifest {
        version: String,
    }
    let manifest: Manifest = serde_json::from_slice(body).ok()?;
    update_version::from_tag(&manifest.version)
}

/// The build that an install script names, when it names one that can be read: of the FIRST line that has `marker` in it, the text after the
/// marker up to the next `/` (`.../lab/2026.11.13-eacade1/${OS}/...` gives `2026.11.13-eacade1`), and only when that is a build named by its day
/// and the start of its commit (`update_version::is_dated_build`). It is the script as text and never run. A line that has the marker and no
/// such build after it says nothing, and a later line is not tried: the first line is the answer or there is none. A body that is not text
/// (bytes that are not UTF-8, or a NUL anywhere in it) is not a script, and an empty marker finds nothing.
pub fn read_script(body: &[u8], marker: &str) -> Option<String> {
    if marker.is_empty() || body.contains(&0) {
        return None;
    }
    let text = std::str::from_utf8(body).ok()?;
    let line = text.lines().find(|line| line.contains(marker))?;
    let after = &line[line.find(marker)? + marker.len()..];
    let version = after.split('/').next()?;
    update_version::is_dated_build(version).then(|| version.to_string())
}

/// Asks `program` (`curl`) for the page at `url` and gives its body, when the program ended well and wrote no more than `most` bytes. The request is the check's own (`transport`): the same words,
/// the computer's proxy where it has one, two more tries after a failure of the road.
fn fetch(program: &OsStr, url: &str, most: u64) -> Option<Vec<u8>> {
    let request = transport::Request::new(url, transport::Ask::Page, transport::FEED);
    let route = transport::route_for(&request);
    match transport::asked(&transport::again, &mut || transport::read(program, &request, &route, most)) {
        Ok(read) if !read.cut => Some(read.bytes),
        _ => None,
    }
}

/// The newest version that `feed` names, when it names one that can be read. One request at the most; none for an agent with no feed, and none
/// for a manifest that has a file for each kind of computer when this computer is of a kind that has none.
pub fn ask_feed(program: &OsStr, feed: Feed) -> Option<String> {
    ask_feed_on(program, feed, crate::vendors::update_feed::platform_here())
}

/// `ask_feed` for a computer whose platform word (`update_feed::platform_word`) is given, which a test makes each of.
pub(super) fn ask_feed_on(program: &OsStr, feed: Feed, platform: Option<&str>) -> Option<String> {
    match feed {
        Feed::None => None,
        Feed::GithubTag(repo) => match ask(program, repo) {
            Answer::Newest(version) => Some(version),
            Answer::NoRelease | Answer::Nothing => None,
        },
        Feed::Text(url) => read_text(&fetch(program, url, MOST_TEXT_BYTES)?),
        Feed::Npm(_) | Feed::Manifest(_) => read_manifest(&fetch(program, &feed.body_url_on(platform)?, MOST_MANIFEST_BYTES)?),
        Feed::Script { url, marker } => read_script(&fetch(program, url, MOST_SCRIPT_BYTES)?, marker),
    }
}

/// The agents Cursio knows, in the order of the Agents page of Settings, which is the order of the first screen and does not change when a step is
/// taken: what the notice lists and what the page lists stand the same way round (the cards' own order is not it: omp, Pi and OpenCode
/// come before Gemini CLI there).
fn in_page_order() -> impl Iterator<Item = VendorId> {
    crate::welcome::Agent::all().iter().copied().map(VendorId::from)
}

/// The agents that the pass looks at, in the order of the Agents page: each one that has a feed that can be asked on this computer (a manifest with
/// a file for each kind of computer has none for a kind that its installer names no file for), whose card says how its program is asked for its
/// version (`version_args`), and whose program is in `dirs`.
pub fn candidates(dirs: &[PathBuf]) -> Vec<Candidate> {
    in_page_order()
        .filter(|vendor| vendor.spec().update_feed.is_asked_here() && vendor.spec().version_args.is_some())
        .filter_map(|vendor| crate::agents::find(vendor.spec().tui_binary, dirs).map(|program| Candidate { vendor, program }))
        .collect()
}

/// The look at one candidate: its version first, and its feed only when that is read.
pub fn look(curl: &OsStr, candidate: &Candidate) -> Look {
    let Some(words) = candidate.vendor.spec().version_args else { return Look::Unread };
    let said = catalogue::version_of_binary_within(&candidate.program, words, VERSION_WITHIN);
    let Some(installed) = said.as_deref().and_then(installed_in) else { return Look::Unread };
    match ask_feed(curl, candidate.vendor.spec().update_feed) {
        Some(newest) => Look::Told { installed, newest },
        None => Look::Silent { installed },
    }
}

/// What the look at one candidate found of the copy: how it came, and the newest that its way brings where that may trail the feed: one request for the page of the package that npm brings a copy of
/// npm's from (where the card's feed is not that package), or for the channel's page of a copy of the agent's own installer whose settings name the channel that trails (`update_feed::Channel`).
/// An agent whose version was not read is not looked at further.
pub fn facts(curl: &OsStr, candidate: &Candidate, found: &Look) -> Facts {
    let came = way::came_of(&candidate.program);
    let spec = candidate.vendor.spec();
    // A test reads none of the person's own settings (`channel::home_of`), and `reach_on` is given a folder of the test's own where one is wanted.
    let folder = super::channel::home_of(spec);
    let reach = if matches!(found, Look::Unread) { Reach::Open } else { reach_on(spec, came, &folder, |feed| ask_feed(curl, feed)) };
    Facts { came, reach }
}

/// What is known of the newest version that a copy of this way brings, for an agent whose folder is `folder`, asked with `ask` (one request at the most):
/// - a copy of npm's follows the package that the card's way with npm installs (`way::npm_package`), whose page is asked where the card's feed is another place (a GitHub release comes before its package
///   does), and not where the feed is that very package;
/// - a copy of the agent's own installer follows the channel that its settings name, and where that is the one that trails the feed (`update_feed::Channel`) the channel's page is asked.
///
/// Any other way, any other agent, and a settings file that names no such channel say nothing is limited. A page that said nothing is `Unsaid`, and so is a settings file that could not be read just
/// now (the agent may be writing it): no page is asked, and what the look before found stands, as it does for a page that said nothing.
pub(super) fn reach_on(spec: &VendorSpec, came: Came, folder: &Path, ask: impl FnOnce(Feed) -> Option<String>) -> Reach {
    use super::channel::{Standing, standing};
    let page = match (came, way::npm_package(spec), spec.update_channel()) {
        (Came::Npm, Some(package), _) if spec.update_feed != Feed::Npm(package) => Feed::Npm(package),
        (Came::Own, _, Some(channel)) => match standing(folder, &channel) {
            Standing::Follows => Feed::Text(channel.newest),
            Standing::Left => return Reach::Open,
            Standing::Unsaid => return Reach::Unsaid,
        },
        _ => return Reach::Open,
    };
    ask(page).map_or(Reach::Unsaid, Reach::Is)
}

/// Why a version could not be read, in words that go after a colon (`io_words`: lower case, no full stop): the card has no way to ask for it,
/// the program did not start or did not answer in time, it ended with an error, or it said something that has no version in it.
pub const NO_WAY: &str = "this agent has no known way to say it";
pub const NO_ANSWER: &str = "it did not answer";
pub const FAILED: &str = "it ended with an error";
pub const NO_VERSION: &str = "it printed no version";

/// Why the end of an update of a tab says nothing of the version: the copy that was read is not the one that a Thread runs, and the one that a Thread runs does not say the version that was read
/// (`thread_program::tied_read`), so that no version is told for it, neither as taken nor as not taken.
pub const OTHER_COPY: &str = "a Thread runs another copy than the one that was read";

/// The version of `vendor`'s program read AGAIN, as the first look read it (`look`): the program is found in `dirs`, started with the words of
/// the card (`version_args`) and given `VERSION_WITHIN`, and the version is read out of its first line (`installed_in`). Used after an update
/// that Cursio followed (`workspace/agent_update.rs`) to say which version the agent is now. It asks no feed and starts nothing else; the
/// answer is the version, or why there is none (`Err`: one of the words above, or what the system says of a program that is not there).
/// It waits for the program, so the window runs it out of its own way.
pub fn read_again(vendor: VendorId, dirs: &[PathBuf]) -> Result<String, String> {
    read_within(vendor, dirs, VERSION_WITHIN)
}

/// `read_again` for the end of an update that Cursio did not run itself (a tab that was followed, and the poll that goes on after it): a version that is another one than the row showed (`before`) is what the
/// program says now, and what the kept file holds of its version is let go of (`catalogue::forget_version_of`), as it is after a line that Cursio ran: that answer is kept by the size and the time of change
/// of the file, which an update of a launcher leaves as they were, and the Agents page would go on saying the old version for a day. The same version lets go of nothing: no change is known to have been made.
/// What comes back is the version for the program that the next Thread runs (`thread_program::tied_read`): where that is another file than the one that was read and it says another version, the answer is
/// `OTHER_COPY` and no version, so that a tab is never told as one that took, or one that did not, for a program that nothing runs or that the line was not shown to change. `line` is the person's own line
/// that starts a Thread of the agent (`thread_program::line_of`), empty where the card's starts it: what a Thread runs is asked of the line that starts it.
pub fn read_after_update(vendor: VendorId, dirs: &[PathBuf], before: Option<&str>, line: &[String]) -> Result<String, String> {
    let read = read_again(vendor, dirs);
    if let Ok(now) = &read
        && before.is_none_or(|before| before != now)
        && let Some(program) = crate::agents::find(vendor.spec().tui_binary, dirs)
    {
        catalogue::forget_version_of(&program);
    }
    super::thread_program::verified_read(vendor, dirs, before, line, read)
}

/// The version of `vendor`'s program read again at the very place that the window launched it from, as `read_again` reads it: after an update the program is not looked for again among the places
/// (the line may have put another copy ahead of it, where the shell that ran the line finds it first, and that is not the program that the window runs). Where the program is no longer there
/// (an update that moved it), the places are looked in again.
pub fn read_at(vendor: VendorId, program: &Path, dirs: &[PathBuf]) -> Result<String, String> {
    read_at_within(vendor, program, dirs, VERSION_WITHIN)
}

/// `read_at` with the time the program is given, which a test makes long.
pub(super) fn read_at_within(vendor: VendorId, program: &Path, dirs: &[PathBuf], within: Duration) -> Result<String, String> {
    let Some(words) = vendor.spec().version_args else { return Err(NO_WAY.to_string()) };
    if program.exists() { read_program(program, words, within, cfg!(windows)) } else { read_within(vendor, dirs, within) }
}

/// The version that THIS file says, read as `read_at` reads a program, and never that of another copy: a file that is not there is an error, where `read_at` looks the places over again (which is
/// what an update that moved a program needs, and what a program that the person named for a Thread must not be answered with: that copy's version would be told of a file that nothing runs).
pub fn read_exactly(vendor: VendorId, program: &Path) -> Result<String, String> {
    let Some(words) = vendor.spec().version_args else { return Err(NO_WAY.to_string()) };
    if !program.exists() {
        return Err(crate::io_words::why(&std::io::Error::from(std::io::ErrorKind::NotFound)));
    }
    read_program(program, words, VERSION_WITHIN, cfg!(windows))
}

/// `read_again` with the time the program is given, which a test makes short.
pub(super) fn read_within(vendor: VendorId, dirs: &[PathBuf], within: Duration) -> Result<String, String> {
    let spec = vendor.spec();
    let Some(words) = spec.version_args else { return Err(NO_WAY.to_string()) };
    let Some(program) = crate::agents::find(spec.tui_binary, dirs) else {
        return Err(crate::io_words::why(&std::io::Error::from(std::io::ErrorKind::NotFound)));
    };
    read_program(&program, words, within, cfg!(windows))
}

/// What `program` says its version is when it is asked with `words` and a plain program is given `within`. A script shim on Windows is given the longer time that
/// every other read of a version has (`catalogue::version_within_for`): what npm and an agent's own installer put on a Windows PATH starts a shell and then the
/// agent, and a cold or busy start runs past the plain time, so the read that follows an update would say that the agent did not answer. `windows` is the system,
/// given and not read, so that a test asks for both.
pub(super) fn read_program(program: &Path, words: &[&str], within: Duration, windows: bool) -> Result<String, String> {
    let within = catalogue::version_within_for(program, windows, within);
    let Some((ok, said, complained)) = catalogue::output_of_binary_within_up_to(program, words, within, 4096) else {
        return Err(NO_ANSWER.to_string());
    };
    if !ok {
        return Err(FAILED.to_string());
    }
    // The first line that says anything, as `version_of_binary_within` takes it for the first look (no control character in it): what the program
    // printed, or what it said on its other output when it printed nothing (some say it so).
    let first = |text: &str| {
        text.lines().map(|line| line.chars().filter(|sign| !sign.is_control()).collect::<String>().trim().to_string()).find(|line| !line.is_empty())
    };
    first(&said).or_else(|| first(&complained)).as_deref().and_then(installed_in).ok_or_else(|| NO_VERSION.to_string())
}

/// Whether the agents' places may be asked at `now`: the same rule as the app's own ask (not in a day after an answer, not the third
/// failed look in a day, a clock that was put back counting for nothing), with the agents' own answer and failures.
pub fn due(record: &Record, now: u64) -> bool {
    asks_due(record.agents_answered, &record.agents_failed, now)
}

/// The record after a pass that came to `looks` (in the order they were made), at `now`: the agents that have a row to show are exactly
/// the ones that were read this time; an agent whose feed said nothing keeps a still fresh answer from the look before, and an agent that was not
/// read or not found is gone. The pass has its answer when nothing needed asking or when one feed told; when feeds were asked and none
/// told (no network, a place that is not there) it is a failed look, and the next start looks again, twice in a day at the most.
pub fn learn(mut record: Record, looks: &[(VendorId, Look)], now: u64) -> Record {
    let told = looks.iter().any(|(_, look)| matches!(look, Look::Told { .. }));
    // Keep the last answer through the first offline day. A partial reply starts a new
    // daily interval, so it must not carry expired offers into that interval.
    let lifetime = if told { DAY } else { 2 * DAY };
    let fresh = record.agents_answered == 0 || now.checked_sub(record.agents_answered).is_some_and(|age| age < lifetime);
    let before = std::mem::take(&mut record.agents);
    let earlier = |key: &str| before.iter().find(|look| look.key == key).map(|look| look.newest.clone()).filter(|newest| !newest.is_empty());
    for (vendor, found) in looks {
        let key = vendor.spec().key;
        match found {
            Look::Unread => {}
            Look::Told { installed, newest } => record.agents.push(AgentLook { key: key.into(), installed: installed.clone(), newest: newest.clone() }),
            Look::Silent { installed } => {
                if fresh && let Some(newest) = earlier(key) {
                    record.agents.push(AgentLook { key: key.into(), installed: installed.clone(), newest });
                }
            }
        }
    }
    let asked = looks.iter().filter(|(_, look)| !matches!(look, Look::Unread)).count();
    if asked == 0 || told {
        record.agents_answered = now;
        record.agents_failed.clear();
    } else {
        record.agents_failed.retain(|at| now.checked_sub(*at).is_some_and(|age| age < DAY));
        record.agents_failed.push(now);
    }
    record
}

/// `learn`, and with the versions what each look found of the copy (`facts`): the ways that the record keeps are made again from them, for the agents that the pass found (`Record::agents_ways`).
/// A copy of the agent's own installer with nothing known to limit it has no entry, which is what a record of an older build says of every agent.
pub fn learn_with(record: Record, looks: &[(VendorId, Look)], found: &[(VendorId, Facts)], now: u64) -> Record {
    let mut record = learn(record, looks, now);
    let before = std::mem::take(&mut record.agents_ways);
    for (vendor, facts) in found {
        let key = vendor.spec().key;
        if !record.agents.iter().any(|look| look.key == key) {
            continue;
        }
        let kept = || before.iter().find(|entry| entry.split(' ').next() == Some(key)).and_then(|entry| entry.split(' ').nth(2)).map(str::to_string);
        let reach = match &facts.reach {
            Reach::Open => None,
            Reach::Is(newest) => Some(newest.clone()),
            Reach::Unsaid => kept(),
        };
        match (facts.came.word(), reach) {
            (None, None) => {}
            (Some(word), None) => record.agents_ways.push(format!("{key} {word}")),
            (word, Some(reach)) => record.agents_ways.push(format!("{key} {} {reach}", word.unwrap_or("own"))),
        }
    }
    record
}

/// An agent that has a newer version out: its card, the version that runs, the newest, and what can be given to the copy (`give::can_give`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newer {
    pub vendor: VendorId,
    pub installed: String,
    pub newest: String,
    /// `Update` or `Open in Terminal`: the other answers are not rows.
    pub give: Give,
}

impl Newer {
    /// The card's own way across to the newer MAJOR line, where this row is such a jump (OpenCode 1 and a 2 that is out): the row says what the agent says that line does and types it, and
    /// never runs it, for the agent's ordinary update line stays inside the line that runs. None for a newer version of the same line, and for an agent whose line goes across.
    pub fn major(&self) -> Option<update_feed::Major> {
        jump_of(self.vendor, &self.installed, &self.newest)
    }
}

/// The card's own way across from `installed` to `newest` where `newest` is of a later major line and the card has one (`Newer::major`): the one place that says it, so that the notice's
/// row and the Agents page's line cannot disagree.
pub fn jump_of(vendor: VendorId, installed: &str, newest: &str) -> Option<update_feed::Major> {
    vendor.spec().update_major.filter(|_| update_version::is_newer_major(installed, newest))
}

/// What a record says of one agent that it has a look of and whose card names a place for its newest version (a record that an older build kept may name an agent that has none): the two versions, what
/// can be given to the copy (`give::can_give`, with the way that the look found for it and what was tried of it), and whether the pair was tried and left the agent where it was. The ONE place
/// that puts the versions and the way together: the notice's rows, the Agents page's lines, the count on its entry, `Update all`, the mark and the doctor are all made from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub vendor: VendorId,
    pub installed: String,
    pub newest: String,
    pub give: Give,
    /// The update line ran to its end and left the agent where it was while this was the newest (`Record::is_stuck`): a line that cannot take it is not offered again for that version.
    pub kept: bool,
}

/// The offer of one agent: none where the record has no look of it or its card names no place for its newest version.
pub fn offer_of(record: &Record, vendor: VendorId) -> Option<Offer> {
    let spec = vendor.spec();
    let look = record.agents.iter().find(|look| look.key == spec.key)?;
    if !spec.update_feed.is_told() {
        return None;
    }
    let (came, reach) = record.way_of(spec.key);
    let mut give = can_give(spec, came, &look.installed, &look.newest, reach);
    // What a press gives is the version that the way brings (`give::offered_newest`), and what was tried is kept for that version (the pairs of `Record::stick` and `Record::by_hand`): a feed that
    // moves on while the way stays where it was does not bring a row back for a line that has just done nothing. A line that was run in place and needed the person stays the Terminal's for the version it
    // was tried for, whether or not the words of that run are held.
    let newest = offered_newest(spec, came, &look.installed, &look.newest, reach);
    if give == Give::Update && record.is_by_hand(spec.key, &newest) {
        give = Give::Terminal(Cause::Tried);
    }
    let kept = record.is_stuck(spec.key, &newest);
    Some(Offer { vendor, installed: look.installed.clone(), newest, give, kept })
}

/// The version that a press of the agent with this key is for in `record` (`Offer::newest`): the one that is kept when the line changed nothing or needed the person. None where the record has no offer
/// of it.
pub fn offered(record: &Record, key: &str) -> Option<String> {
    offer_of(record, crate::vendors::by_key(key)?).map(|offer| offer.newest)
}

/// The offers of a record that are rows, in the order of the Agents page, with the ones that are not of the same kind left out by `keep`: those whose newest version is itself one that their card knows
/// not to work (`catalogue::update_mends`: an update would give the same fault back, so there is nothing to offer, and the Agents page says so in a line of its own) are not among them.
fn offers_where(record: &Record, keep: impl Fn(&Offer) -> bool) -> Vec<Offer> {
    in_page_order().filter_map(|vendor| offer_of(record, vendor)).filter(|offer| keep(offer) && catalogue::update_mends(offer.vendor.spec(), Some(&offer.newest))).collect()
}

fn newer_of(offer: Offer) -> Newer {
    Newer { vendor: offer.vendor, installed: offer.installed, newest: offer.newest, give: offer.give }
}

/// The agents of a record that have a newer version out that can be offered to the copy that runs, in the order of the Agents page: `Update` for a copy whose way has a line, `Open in Terminal` for
/// one whose way has none, and not the ones whose update line ran to its end and left the agent where it was while that version was the newest (`Offer::kept`), and not the ones whose way is known to
/// bring nothing newer yet (`held`). Every other agent has no entry and no error. The notice's rows, the Agents page's lines and the count on its entry are all made from this.
pub fn newer(record: &Record) -> Vec<Newer> {
    offers_where(record, |offer| offer.give.is_offered() && !offer.kept).into_iter().map(newer_of).collect()
}

/// The agents that `newer` leaves out because their update line ran to its end and left them where they were (`Offer::kept`), while their newest version is still the one that was tried: a row of
/// the Updates page says so and sends the person to a Terminal, where the line that did nothing is not offered again. A newer version that is out later has no entry here, and `newer` has it.
pub fn stuck(record: &Record) -> Vec<Newer> {
    offers_where(record, |offer| offer.give.is_offered() && offer.kept).into_iter().map(newer_of).collect()
}

/// The agents that have a newer version out and are offered nothing for it, because the way their copy came by is known to bring no newer one yet (`Reason::Behind`): the Updates page says what the way
/// has, and nothing else counts or lists them.
pub fn held(record: &Record) -> Vec<Offer> {
    offers_where(record, |offer| matches!(offer.give, Give::Quiet(Reason::Behind { .. })))
}

/// The whole look on a record in hand, with no window: when it is `due`, each candidate in `dirs` is looked at in turn with `pause`
/// between two of them, and the record is given back as it is after. The window does the same by hand (it must wait for an agent at
/// work between two looks); the picture run of the scripted app and the tests use this one.
pub fn check(curl: &OsStr, dirs: &[PathBuf], record: Record, now: u64, pause: Duration) -> Record {
    if !due(&record, now) {
        return record;
    }
    let (mut looks, mut found, mut files) = (Vec::new(), Vec::new(), Vec::new());
    for candidate in candidates(dirs) {
        if !looks.is_empty() && !pause.is_zero() {
            std::thread::sleep(pause);
        }
        // The file is stamped before its version is read: a file that changes meanwhile is read again.
        files.push((candidate.vendor, super::reread::Stamp::of(&candidate.program)));
        let seen = look(curl, &candidate);
        found.push((candidate.vendor, facts(curl, &candidate, &seen)));
        looks.push((candidate.vendor, seen));
    }
    super::reread::learn_files(learn_with(record, &looks, &found, now), &files)
}

/// `check` on what `path` holds, keeping what came there: the whole of a look as the tests run it.
#[cfg(any(test, test_support))]
pub fn run(curl: &OsStr, dirs: &[PathBuf], path: &std::path::Path, now: u64) -> Record {
    let before = Record::load(path);
    let after = check(curl, dirs, before.clone(), now, Duration::ZERO);
    if after != before {
        after.save(path);
    }
    after
}
