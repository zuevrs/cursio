//! The npm adapters that Claude Code, Codex and pi speak ACP through, installed once and started as `node FILE` (fix105, `w2`).
//!
//! `npx -y PACKAGE` asks the registry every time it starts, and may fetch a new release first: 3.5 to 10 s before the adapter says a
//! word, where the same adapter started as `node FILE` took 0.8 to 1.8 s (real adapters, `initialize` alone).
//! So each adapter is put on this computer once, beside the other files of Cursio, and started from there. The cards pin the version
//! (`npx -y PACKAGE@VERSION`, fix153 t1: the one that was read and tried with the real agent): that one is installed, a newer one is never
//! looked for, and a version moves with a release of Cursio (`docs/RELEASE.md`). Where a card names none, a newer one is looked for in the
//! background, at most once a day, and is taken on the NEXT start. Whatever is not as expected (no node, no npm, an install that
//! failed, an adapter command of the person's own) leaves today's `npx` line to run. The one exception is an install that failed for a cause that `npx` would
//! meet again in the same way, because it asks the same registry through the same network (a certificate that is not trusted, no network, a proxy that wants a
//! sign-in, a registry that refuses: `Reason::npx_meets_it`): the start ends at once and says why (`Ready::Stopped`), where `npx` would have waited more than a
//! minute to say the same, or to say nothing.
//!
//! The adapter is put on the computer BEFORE a first Thread asks for it, in three places (build81_thread_ready_start, `b4`): the welcome's Continue
//! does it for each agent that it gives a Thread to (`install_in_background`), every window does it as it starts for each agent that the person has
//! and whose adapter is not yet the one that this Cursio uses (none here, or another version of a pinned one: `install_ahead`, quiet, at a low
//! priority), and a Thread that starts while an install goes on joins it by its lock (`Lock::take`) and says `Getting NAME ready (first time only)`
//! until it ends. Where none of that was in time the Thread installs as it starts, as it always did.
//!
//! A pinned adapter has no newest to look for, so no day's gate stands before its move (the owner's A741: the Agents page said `The adapter is 2.3.0,
//! this Cursio uses 2.6.0` and waited for a Thread and for a day): a start moves it as soon as it asks, and what holds a start back is only a try that
//! failed less than `RETRY_AFTER` ago, so that a computer with no network is not asked at every start. The person's own press (`move_to_pin`, the
//! Agents page's `Move now`) and `cursio adapters update` ask at once and wait for nothing.
//!
//! Under `<Cursio home>/adapters/`:
//!   `claude-1.2.3/`            an install that is whole: `node_modules/PACKAGE/...`. npm works in `.claude-installing-PID-N/` and one
//!                              `rename` gives the folder its name, so a folder that has a name is whole and the other is never used
//!   `claude.current`           the folder that starts (a line of text, written whole by `atomic_file`)
//!   `claude.next`              a newer folder that is installed and has not answered `initialize` yet: the next start tries it, and
//!                              when it answers it becomes `current` (`proved`); the old folder is kept a day for what still runs from it
//!   `claude.skip`              a folder that ended before it answered: it is not installed again
//!   `claude.checked`           when a newer one was last looked for (seconds); only an adapter that has no pin asks the registry, so only it has one
//!   `claude.failed`            when a move to the pinned version last failed (seconds), and, where npm's own words told why, the cause as a word beside the time
//!                              (`1732912345 certificate`, `Reason::key`): a start does not try again for `RETRY_AFTER`, and a person's `Try again` takes it away
//!   `claude.warmed`            the folder whose native program was run once after the folder was put in place (`warm_in_background`): macOS
//!                              looks at a program that npm has just written the first time it runs, which costs seconds (Codex 10.0 s, Claude
//!                              Code 7.6 s, then 0.05 s), so it is run once for each version, in the background, and not by the first Thread
//!   `claude.lock`              who is installing it (a process and a time), so that two windows do not do it twice
//!
//! Which agents go through a package is in the cards of `vendors` (`default_acp_command` that begins with `npx -y`): Claude Code, Codex
//! and pi. The others start their own program (`omp acp`, `gemini --acp`, `cursor-agent acp`, `opencode acp`, ...) and have nothing to install.

use crate::{atomic_file, config, vendors};
use serde::Serialize;
use std::cell::Cell;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use crate::os_fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The person's own program in the place of the copy that the adapter fetches, the words of a fetch that is about to begin, and the person's Stop of it.
#[path = "adapters_own.rs"]
mod own;
pub use own::{fetch_plan, is_fetching, npx_fetch_plan, npx_has_it, stop_fetch};

/// What a window does for an adapter before a Thread asks for it (`adapters_ahead.rs`).
#[path = "adapters_ahead.rs"]
pub(crate) mod ahead;

/// The old versions of the adapters, taken away by what runs from them and not by the clock (`adapters_prune.rs`). What taking them away would give back is counted by the window's own
/// Storage code, which reads the folders from here.
#[path = "adapters_prune.rs"]
pub(crate) mod prune;
pub(crate) use prune::remove_old;

/// A newer adapter is looked for at most this often.
pub const LOOK_EVERY: Duration = Duration::from_secs(24 * 3600);

/// A move to the pinned version that failed is not tried again by a start for this long: a computer with no network is not asked at every start of a window and
/// of a Thread. The person's own press and the command line try at once (`update` with `force`).
pub const RETRY_AFTER: Duration = Duration::from_secs(30 * 60);

/// How long the old folder is kept after a newer one has taken its place: an adapter that still runs from it may read one more file.
pub const KEEP_OLD_FOR: Duration = Duration::from_secs(24 * 3600);

/// An install is given up on when nothing has been written to its folder for this long (npm waits for a bad network a long time): a slow line that brings the package
/// a piece at a time is not given up on while pieces come (`Patience`), and one that brings nothing is, as it always was, after these 180 seconds.
const INSTALL_QUIET_FOR: Duration = Duration::from_secs(180);

/// The most that an install is given in all, however much it writes: a quarter of an hour, which brings a package of 130 MB at 150 KB/s.
const INSTALL_MOST: Duration = Duration::from_secs(15 * 60);

/// How often the folder of an install is looked at for what it holds (`folder_bytes`: a few thousand sizes, no file opened).
const GROWTH_EVERY: Duration = Duration::from_secs(2);

/// A look at the registry that takes longer than this is given up on.
const LOOK_WITHIN: Duration = Duration::from_secs(30);

/// A lock older than this is a crashed install's: the longest that an install is let to go on (`INSTALL_MOST`) and two minutes more.
const LOCK_STALE_AFTER: Duration = Duration::from_secs(INSTALL_MOST.as_secs() + 120);

/// The most that a start waits for another start that is installing the same adapter: as long as that one may take, and a few seconds for its end to be seen.
const LOCK_WAIT: Duration = Duration::from_secs(INSTALL_MOST.as_secs() + 10);

/// How long a start waits for another one whose install shows no sign of life (nothing written to its folder, or no folder at all): as long as that one itself waits for a
/// quiet install (`INSTALL_QUIET_FOR`), and a few seconds for its end to be seen. A holder that writes is waited for up to `LOCK_WAIT`; one that does not (a lock whose number a
/// program that has nothing to do with it took over, an install that hangs before it writes) is not waited for a quarter of an hour.
const LOCK_QUIET_FOR: Duration = Duration::from_secs(INSTALL_QUIET_FOR.as_secs() + 10);

/// A folder of an install under way that is older than this was left by a crash.
const LEFTOVER_AFTER: Duration = Duration::from_secs(3600);

/// How often the end of what is waited for is looked at.
const LOOK_EVERY_MS: u64 = 40;

/// How often `progress` is told the time that went by.
const TELL_EVERY: Duration = Duration::from_millis(250);

/// Where the adapters are kept.
pub fn home() -> PathBuf {
    config::data_dir().join("adapters")
}

/// What a start asks of this computer, so that a test gives its own: the folder of the adapters and the places a program is looked for.
#[derive(Clone, Debug)]
pub struct Where {
    pub home: PathBuf,
    pub path: OsString,
}

impl Where {
    pub fn here() -> Where {
        Where { home: home(), path: std::env::var_os("PATH").unwrap_or_default() }
    }

    /// What the window itself asks of this computer: the places that a program of this kind may be in (`agents::search_dirs`), where `here` has the PATH alone.
    /// A window that was opened from the Dock has a bare PATH with no `npx` in it (so a move that it makes by itself found no npm and said nothing), where the
    /// `cursio acp` of a Thread, which the person's login shell starts, has the person's own.
    pub fn of_window() -> Where {
        let path = std::env::join_paths(crate::agents::search_dirs()).unwrap_or_else(|_| std::env::var_os("PATH").unwrap_or_default());
        Where { home: home(), path }
    }

    /// `of_window` for a press on the thread that draws the window: the folders are asked together for a moment at the most (`agents::search_dirs_within`), for a share that is gone holds a plain
    /// walk of them for half a minute, and the press must not wait for it. A folder that did not answer is left out.
    pub fn of_window_within() -> Where {
        let path = std::env::join_paths(crate::agents::search_dirs_within()).unwrap_or_else(|_| std::env::var_os("PATH").unwrap_or_default());
        Where { home: home(), path }
    }
}

/// Whether the person (or a script) turned the direct start off: `CURSIO_ADAPTERS=npx`.
pub fn off() -> bool {
    off_by(std::env::var("CURSIO_ADAPTERS").ok().as_deref())
}

pub(crate) fn off_by(value: Option<&str>) -> bool {
    value.is_some_and(|word| word.trim().eq_ignore_ascii_case("npx"))
}

/// One agent that speaks ACP through an npm package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Adapter {
    /// The card's key: `claude`, `codex`, `pi`.
    pub name: &'static str,
    /// What the Thread calls the agent.
    pub display: &'static str,
    /// The npm package, with its scope, and no version.
    pub package: String,
    /// The version the card's line names (`npx -y PACKAGE@VERSION`, fix153 t1): the one that is installed and the only one that is asked for, so a
    /// release of the adapter that nobody has read does not reach a person. None where a line names none.
    pub pin: Option<String>,
}

impl Adapter {
    /// What npm is asked to install: the pinned version, or the newest where the card pins none.
    pub fn spec(&self) -> String {
        format!("{}@{}", self.package, self.pin.as_deref().unwrap_or("latest"))
    }
}

/// The adapters that the cards run through a package.
pub fn known() -> Vec<Adapter> {
    vendors::VendorId::ALL
        .iter()
        .filter_map(|id| {
            let spec = id.spec();
            let words: Vec<String> = spec.default_acp_command?.split_whitespace().map(str::to_string).collect();
            let (spec_word, _) = launcher(&words)?;
            let (package, pin) = vendors::npm_spec::split(&spec_word);
            Some(Adapter { name: spec.key, display: spec.display_name, package: package.to_string(), pin: pin.map(str::to_string) })
        })
        .collect()
}

/// What the Thread calls an agent that is started through an adapter, by the name a start or a card knows it by (`claude`, `Claude Code`, in
/// any case). None for an agent that has no adapter. Only the window says it (the session server and the command line have no card).
pub fn display_of(agent: &str) -> Option<&'static str> {
    let lower = agent.trim().to_lowercase();
    known().into_iter().find(|adapter| lower == adapter.name || lower == adapter.display.to_lowercase()).map(|adapter| adapter.display)
}

/// The seconds of a first-time install are told from this one on: a `1s` that turns into `2s` in a wait that is nearly over is noise, and a
/// picture of the line would depend on how fast a script ran. (The command line counts from it too: `acp::list::quiet`.)
pub(crate) const COUNT_FROM: u32 = 3;

/// The size of an install is told from this one on: a first megabyte is no news, and a line that said `0.3 MB` would only move.
const SHOW_SIZE_FROM: u64 = 1 << 20;

/// From this second on a first install says that it is STILL going, and its time keeps its seconds. A fetch that does not end reads the same as a long one, and npm tries for a quarter of an
/// hour (`INSTALL_MOST`) before it gives up on a network that does not answer, so a count that sat on `1m` for sixty seconds told a person nothing: the word and the moving seconds say that
/// the wait is long and alive, and a size that does not move beside them says that it is not coming. The card of a first fetch (`chat_ui::start_card::how_far`) reads the same number.
pub(crate) const STILL_FROM: u32 = 60;

/// The time that a first install has gone on, as its line and its card tell it: the ladder of `elapsed::span` (`41s`) up to `STILL_FROM`, then the minutes with their seconds (`1m 14s`, the
/// way a turn's time is told, `elapsed::took_secs`) for as long as they fit, so that the count moves every second of a long wait and not once a minute.
pub(crate) fn install_time(secs: u32) -> String {
    if secs < STILL_FROM { crate::elapsed::span(secs) } else { crate::elapsed::took_secs(secs) }
}

/// The line that says an agent's adapter is being put on this computer for the first time, with the time that has gone by once it is worth
/// telling, in the ladder of `elapsed`, and how much of the package has come by then (`preparing_line_sized`; the size is the install's own folder, `fetched_for`).
/// One place for the words, so that the Thread's start line, the card of a switch and the command line say the same.
pub fn preparing_line(who: &str, secs: u32) -> String {
    let bytes = if secs >= COUNT_FROM { fetched_for(who) } else { None };
    preparing_line_sized(who, secs, bytes)
}

/// `preparing_line` with the size of what the install has written so far (`Getting Codex ready (first time only)... 41s, 220 MB`): a person who waits a minute
/// or two for a first install can see that the line is alive, and how far it has come. No size is told below `SHOW_SIZE_FROM`, or before the count of seconds begins.
/// From `STILL_FROM` the line says `Still getting ...` and goes on with the seconds (`install_time`).
pub fn preparing_line_sized(who: &str, secs: u32, bytes: Option<u64>) -> String {
    let who = if who.is_empty() { "the agent" } else { who };
    if secs < COUNT_FROM {
        return format!("Getting {who} ready (first time only)\u{2026}");
    }
    let span = install_time(secs);
    let lead = if secs >= STILL_FROM { "Still getting" } else { "Getting" };
    match bytes.filter(|bytes| *bytes >= SHOW_SIZE_FROM) {
        Some(bytes) => format!("{lead} {who} ready (first time only)\u{2026} {span}, {}", crate::figures::size_words(bytes)),
        None => format!("{lead} {who} ready (first time only)\u{2026} {span}"),
    }
}

/// `npx -y PACKAGE ARGS...` taken apart: the package, and what follows it. Any other flag of npx, or any other program, is not this.
fn launcher(command: &[String]) -> Option<(String, Vec<String>)> {
    let program = Path::new(command.first()?).file_name()?.to_str()?;
    // On Windows npm makes `npx.cmd` (and `npx.exe` is what another install has): the name is `npx` with the ending of a program taken off, as `vendors::by_binary` reads it.
    if !vendors::without_program_extension(program).eq_ignore_ascii_case("npx") {
        return None;
    }
    let mut words = command[1..].iter();
    let mut package = None;
    for word in words.by_ref() {
        match word.as_str() {
            "-y" | "--yes" => {}
            flag if flag.starts_with('-') => return None,
            name => {
                package = Some(name.to_string());
                break;
            }
        }
    }
    Some((package?, words.cloned().collect()))
}

/// The adapter that a command line runs through `npx`, and the arguments it is given. A line that names no version is the card's (a Thread that
/// was saved before the cards pinned one); a version that is the card's pin is the card's too. Any other version of its own (`PACKAGE@0.3.1`,
/// and `@latest`, which asks for the newest where the card pins one) is the person's choice and stays npx's.
pub fn adapter_for(command: &[String]) -> Option<(Adapter, Vec<String>)> {
    let (spec, args) = launcher(command)?;
    let (package, version) = vendors::npm_spec::split(&spec);
    known().into_iter().find(|adapter| adapter.package == package && version.is_none_or(|version| adapter.pin.as_deref() == Some(version))).map(|adapter| (adapter, args))
}

/// Why npm could not put an adapter on this computer, for the causes that a person can do something about. Each is read from what npm itself printed (`reason_of`: its
/// codes, `npm error code ENOTFOUND`, and where it printed none the words it uses), never from the words of an agent, and a Thread says it in plain words with what to do
/// (`thread_states::adapter_words`). A failure that none of these fits has no reason of its own, and what npm said is told as it said it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The network re-signs what it carries with a certificate that this computer does not trust: a company's network, or a program that looks into the traffic
    /// (`UNABLE_TO_VERIFY_LEAF_SIGNATURE`, `SELF_SIGNED_CERT_IN_CHAIN`, `CERT_HAS_EXPIRED`).
    Certificate,
    /// There is no way to the registry: no network, a name that has no address, a connection that was refused, dropped or never answered (`ENOTFOUND`,
    /// `ECONNREFUSED`, `ETIMEDOUT`).
    Offline,
    /// A proxy between this computer and the registry wants a sign-in of its own first (`E407`).
    ProxyLogin,
    /// The registry answered, and not with the package: it refuses it, does not have it, or is down (`E401`, `E403`, `E404`, `E429`, `E5xx`).
    Registry,
    /// The disk has no room for it (`ENOSPC`).
    DiskFull,
    /// Cursio may not write to its own folder (`EACCES`, `EPERM`).
    NoRight,
    /// The install wrote nothing for too long, or went on for longer than any install is let to (`Patience`).
    TooSlow,
    /// Another start was installing it, and did not end in the time that was waited for it.
    Busy,
    /// The person pressed Stop on the card that said the adapter was being fetched (`own::stop_fetch`): npm was ended with all it had started, and what it had written was taken away.
    Stopped,
    /// npm finished and the agent's own program, which the package brings as an optional part of itself, did not come with it (npm leaves out an optional package that failed to
    /// arrive and says nothing: a line that dropped in the big part ends an install whole to look at that cannot run the agent). Not the person's program that stands in its place.
    NoProgram,
    /// The person's own program is older than the least that the adapter is read to work with (`vendors::npm_spec::OwnProgram::oldest`): nothing is fetched for it, and the agent's own
    /// way to update it is offered (`OwnProgram::update`).
    OldProgram,
}

impl Reason {
    /// Every reason, in the order that `reason_of` prefers them where one text says more than one.
    pub const ALL: [Reason; 11] = [
        Reason::Certificate,
        Reason::ProxyLogin,
        Reason::DiskFull,
        Reason::NoRight,
        Reason::Registry,
        Reason::Offline,
        Reason::TooSlow,
        Reason::Busy,
        Reason::Stopped,
        Reason::NoProgram,
        Reason::OldProgram,
    ];

    /// The word that stands for it in `NAME.failed` and in the note that tells a Thread (`not_put_in_place_note`). Cursio's own words, the same in every language: a file that
    /// a Cursio of another language wrote is read the same.
    pub fn key(self) -> &'static str {
        match self {
            Reason::Certificate => "certificate",
            Reason::Offline => "offline",
            Reason::ProxyLogin => "proxy-login",
            Reason::Registry => "registry",
            Reason::DiskFull => "disk-full",
            Reason::NoRight => "no-right",
            Reason::TooSlow => "too-slow",
            Reason::Busy => "busy",
            Reason::Stopped => "stopped",
            Reason::NoProgram => "no-program",
            Reason::OldProgram => "old-program",
        }
    }

    /// The reason that a key stands for (`key`); none for any other word.
    pub fn from_key(key: &str) -> Option<Reason> {
        Reason::ALL.into_iter().find(|reason| reason.key() == key)
    }

    /// Whether `npx`, which a failed install leaves the start to, would meet the same thing: it asks the same registry through the same network and writes to the same disk, so a
    /// start that goes on to it only waits (more than a minute, as npm tries again) to end the same way, or to say nothing. The causes that are this computer's own folder and this
    /// start's (a folder that may not be written to, an install that was slow, another start that did not end) are not of the network or of the disk: `npx` keeps its files elsewhere
    /// and goes on as it always did.
    pub fn npx_meets_it(self) -> bool {
        // The three that came with the first Thread of an agent that has to be fetched (`Stopped`, `NoProgram`, `OldProgram`) end the start at once too: `npx` would fetch the same
        // package over the same line, after the person's own Stop, and run the same program that is too old.
        matches!(
            self,
            Reason::Certificate | Reason::Offline | Reason::ProxyLogin | Reason::Registry | Reason::DiskFull | Reason::Stopped | Reason::NoProgram | Reason::OldProgram
        )
    }
}

/// What a code that npm or the system printed stands for. Whole codes only, in capitals as npm prints them.
fn reason_of_code(code: &str) -> Option<Reason> {
    match code {
        "UNABLE_TO_VERIFY_LEAF_SIGNATURE" | "SELF_SIGNED_CERT_IN_CHAIN" | "DEPTH_ZERO_SELF_SIGNED_CERT" | "UNABLE_TO_GET_ISSUER_CERT" | "UNABLE_TO_GET_ISSUER_CERT_LOCALLY" | "CERT_HAS_EXPIRED"
        | "CERT_NOT_YET_VALID" | "CERT_UNTRUSTED" | "ERR_TLS_CERT_ALTNAME_INVALID" => Some(Reason::Certificate),
        "E407" => Some(Reason::ProxyLogin),
        "ENOSPC" | "EDQUOT" => Some(Reason::DiskFull),
        "EACCES" | "EPERM" | "EROFS" => Some(Reason::NoRight),
        "ENOTFOUND" | "EAI_AGAIN" | "ECONNREFUSED" | "ECONNRESET" | "ETIMEDOUT" | "ESOCKETTIMEDOUT" | "ENETUNREACH" | "EHOSTUNREACH" | "ECONNECTIONTIMEOUT" | "EIDLETIMEOUT"
        | "ERESPONSETIMEOUT" | "ETRANSFERTIMEOUT" => Some(Reason::Offline),
        _ if is_registry_status(code) => Some(Reason::Registry),
        _ => None,
    }
}

/// npm's code for an answer of the registry: `E` and the status, three digits, from 400 up (`E403`, `E404`, `E429`, `E503`). `E407` is the proxy's (`reason_of_code`).
fn is_registry_status(code: &str) -> bool {
    code.strip_prefix('E').is_some_and(|status| status.len() == 3 && status.bytes().all(|digit| digit.is_ascii_digit()) && matches!(status.as_bytes()[0], b'4' | b'5'))
}

/// The words that npm uses for each cause where its text has no code of its own (an older npm, a program that stands between, a code that is only in a sentence). Lower case.
const PHRASES: [(&str, Reason); 11] = [
    ("unable to verify the first certificate", Reason::Certificate),
    ("self signed certificate", Reason::Certificate),
    ("self-signed certificate", Reason::Certificate),
    ("certificate has expired", Reason::Certificate),
    ("unable to get local issuer certificate", Reason::Certificate),
    ("proxy authentication required", Reason::ProxyLogin),
    ("no space left on device", Reason::DiskFull),
    ("permission denied", Reason::NoRight),
    ("operation not permitted", Reason::NoRight),
    ("getaddrinfo", Reason::Offline),
    ("network is unreachable", Reason::Offline),
];

/// The code on a line that npm prints it on: `npm error code E403` (npm 10 and 11), `npm ERR! code E403` (before).
fn code_on(line: &str) -> Option<&str> {
    let line = line.trim();
    let rest = line.strip_prefix("npm error ").or_else(|| line.strip_prefix("npm ERR! "))?;
    rest.strip_prefix("code ")?.split_whitespace().next()
}

/// The cause that what npm printed names, or none. npm ends with the code of what it stopped for, so the last `code` line is the cause and the lines before it are what it
/// met on the way (a retry of a timeout, then a refusal); a text with no such line is read for any code and any of npm's words, and where it names more than one the order of
/// `Reason::ALL` decides, the cause that a person can mend before the one that only says the network is bad.
pub(crate) fn reason_of(printed: &str) -> Option<Reason> {
    if let Some(reason) = printed.lines().rev().find_map(code_on).and_then(reason_of_code) {
        return Some(reason);
    }
    let mut seen: Vec<Reason> = printed.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter_map(reason_of_code).collect();
    let lower = printed.to_ascii_lowercase();
    seen.extend(PHRASES.iter().filter(|(phrase, _)| lower.contains(phrase)).map(|(_, reason)| *reason));
    Reason::ALL.into_iter().find(|reason| seen.contains(reason))
}

/// The code that npm printed on a line where its prefix stands anywhere on it (`code_on` is for a line that begins with it).
fn code_in(line: &str) -> Option<&str> {
    let after = |prefix: &str| line.find(prefix).map(|at| &line[at + prefix.len()..]);
    after("npm error ").or_else(|| after("npm ERR! "))?.trim_start().strip_prefix("code ")?.split_whitespace().next()
}

/// The cause that npm gave in a text that an agent's start left, where npm ran as the agent's start (the `npx` that a failed install leaves a start to): by the `code` of an npm error
/// and by nothing else, wherever on its line it stands (the engine quotes the first line of what a program printed after its own words: `... the first it printed was: npm error code
/// EACCES`). The words of an agent's own error, a trace, a code that stands alone are no npm's, and are no cause of its adapter.
pub(crate) fn reason_npm_gave(text: &str) -> Option<Reason> {
    text.lines().rev().find_map(code_in).and_then(reason_of_code)
}

/// The words of a failure, to be said as they are, and the cause where it is one that a person can do something about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    /// What happened, in one line: for the command line, and for the technical note of a start that ended.
    pub words: String,
    /// Why, where npm's own words said one of the causes (`Reason`).
    pub reason: Option<Reason>,
    /// What npm printed of it, as it printed it, for `Details` (`printed_lines`); nothing where no npm ran.
    pub printed: Vec<String>,
}

impl Failed {
    /// A failure that is only words.
    pub fn said(words: impl Into<String>) -> Failed {
        Failed { words: words.into(), reason: None, printed: Vec::new() }
    }

    /// A failure of a cause that is known without reading anything of npm's.
    fn because(reason: Reason, words: impl Into<String>) -> Failed {
        Failed { reason: Some(reason), ..Failed::said(words) }
    }
}

impl std::fmt::Display for Failed {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.write_str(&self.words)
    }
}

impl From<io::Error> for Failed {
    fn from(error: io::Error) -> Failed {
        let reason = match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Some(Reason::DiskFull),
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => Some(Reason::NoRight),
            _ => None,
        };
        Failed { reason, ..Failed::said(crate::io_words::why(&error)) }
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Where a program is, and what a folder holds.

/// The first place of `path` that has a program of this name. Only the folders named from the root are looked in (`agents::path_dirs`,
/// fix102 s7): `node` is never taken from the folder a project's own file adds relative to the process.
pub fn find_in(path: &OsStr, name: &str) -> Option<PathBuf> {
    crate::os_exec::find_program(name, path)
}

/// The node and the npm that the `npx` of these places belongs to. An npm is the one that stands in the same folder as the `npx` that
/// would have run: a stand-in `npx` that someone put first (a test, a person's own wrapper) has none beside it, and then nothing is
/// installed and what they put first runs, as it did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tools {
    pub node: PathBuf,
    pub npm: PathBuf,
}

pub fn tools_in(path: &OsStr) -> Result<Tools, Failed> {
    let npx = find_in(path, "npx").ok_or_else(|| Failed::said("npx was not found"))?;
    let dir = npx.parent().ok_or_else(|| Failed::said("npx has no folder"))?;
    let Some(npm) = crate::os_exec::program_in(dir, "npm") else {
        return Err(Failed::said("npm was not found beside npx"));
    };
    let node = crate::os_exec::program_in(dir, "node").or_else(|| find_in(path, "node")).ok_or_else(|| Failed::said("node was not found"))?;
    Ok(Tools { node, npm })
}

/// A name of a folder of this adapter: `NAME-VERSION`, and no path in it.
fn is_folder_name(folder: &str, name: &str) -> bool {
    folder
        .strip_prefix(name)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|version| !version.is_empty() && version.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_')))
}

fn package_root(folder: &Path, package: &str) -> PathBuf {
    package.split('/').fold(folder.join("node_modules"), |path, part| path.join(part))
}

fn package_json(folder: &Path, package: &str) -> Option<serde_json::Value> {
    serde_json::from_str(&fs::read_to_string(package_root(folder, package).join("package.json")).ok()?).ok()
}

/// The file that the package's own `bin` names, when it is whole in `folder`: a string, or the entry of the package's short name (else the
/// first). A file that leaves the package (`..`, an absolute path) is not taken.
pub fn bin_of(folder: &Path, package: &str) -> Option<PathBuf> {
    let json = package_json(folder, package)?;
    let file = match json.get("bin")? {
        serde_json::Value::String(file) => file.clone(),
        serde_json::Value::Object(map) => {
            let short = crate::os_paths::last_part(package);
            map.get(short).or_else(|| map.values().next())?.as_str()?.to_string()
        }
        _ => return None,
    };
    if !Path::new(&file).components().all(|part| matches!(part, Component::Normal(_) | Component::CurDir)) {
        return None;
    }
    let path = package_root(folder, package).join(file);
    path.is_file().then_some(path)
}

/// The version that the package says it is, as a word that can stand in a folder's name.
fn version_of(folder: &Path, package: &str) -> Option<String> {
    let version = package_json(folder, package)?.get("version")?.as_str()?.to_string();
    (!version.is_empty() && version.len() <= 40 && version.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'))).then_some(version)
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The pointers.

fn pointer(home: &Path, name: &str, kind: &str) -> PathBuf {
    home.join(format!("{name}.{kind}"))
}

fn read_folder(home: &Path, name: &str, kind: &str) -> Option<String> {
    let text = fs::read_to_string(pointer(home, name, kind)).ok()?;
    let folder = text.trim();
    is_folder_name(folder, name).then(|| folder.to_string())
}

fn write_pointer(home: &Path, name: &str, kind: &str, text: &str) -> io::Result<()> {
    atomic_file::write(&pointer(home, name, kind), format!("{text}\n").as_bytes(), atomic_file::PRIVATE)
}

fn remove_pointer(home: &Path, name: &str, kind: &str) {
    let _ = fs::remove_file(pointer(home, name, kind));
}

fn unix_secs(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// The folder that is to start: a newer one that has not been tried yet (`trial`), else the one that has been. A folder that is not whole
/// is none.
fn chosen(home: &Path, adapter: &Adapter) -> Option<(String, bool)> {
    let whole = |folder: &String| bin_of(&home.join(folder), &adapter.package).is_some();
    let skipped = read_folder(home, adapter.name, "skip");
    if let Some(next) = read_folder(home, adapter.name, "next").filter(|next| whole(next) && skipped.as_ref() != Some(next)) {
        return Some((next, true));
    }
    read_folder(home, adapter.name, "current").filter(whole).map(|current| (current, false))
}

/// What of an adapter is on this computer, for what tells a person how an agent stands (`agents_health`): it only reads, and starts nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnDisk {
    /// A whole install: the version its package says (the name of its folder says it where the package does not), and whether it is a newer
    /// one that has not answered `initialize` yet.
    Installed { version: Option<String>, trial: bool },
    /// The install that was made ended before it answered, and a start does not put it in again (`skip`).
    DidNotStart,
    /// None: the first Thread of the agent puts it in place.
    Nothing,
}

/// What of `adapter` is under `home` (`home()` is the one of this computer).
pub fn on_disk(home: &Path, adapter: &Adapter) -> OnDisk {
    if let Some((folder, trial)) = chosen(home, adapter) {
        let named = folder.strip_prefix(adapter.name).and_then(|rest| rest.strip_prefix('-')).map(str::to_string);
        return OnDisk::Installed { version: version_of(&home.join(&folder), &adapter.package).or(named), trial };
    }
    if read_folder(home, adapter.name, "skip").is_some() { OnDisk::DidNotStart } else { OnDisk::Nothing }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The start.

/// The folder an adapter is started from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InUse {
    pub adapter: Adapter,
    pub folder: String,
    /// A newer one that has not answered `initialize` yet.
    pub trial: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// `node FILE ARGS`, from an install that is whole; `bin_dir` is what the adapter's own programs are looked for in.
    Direct { in_use: InUse, argv: Vec<String>, bin_dir: PathBuf },
    /// As given. `why` is a line for the person where a direct start could have been and was not.
    AsGiven { why: Option<String> },
}

/// The value of `PATH` for an adapter that starts from its folder: the folder's own programs first, as `npx` makes it for the package it runs.
pub fn path_with(bin_dir: &Path) -> Option<OsString> {
    let old = std::env::var_os("PATH").unwrap_or_default();
    let places = std::iter::once(bin_dir.to_path_buf()).chain(crate::agents::path_dirs(&old));
    std::env::join_paths(places).ok()
}

/// The value of `PATH` for a program that stands in a folder that the PATH does not name: the PATH as it is, with that folder added LAST, so that whatever the person has first on theirs still
/// wins. `npx` is a script that asks `env` for `node` by its name, and a window opened from the Dock, or a pane that no login shell began, has a PATH with neither of them in it:
/// `agents::search_dirs` finds the `npx` of Homebrew, nvm or Volta all the same, the `node` that stands beside it was never on the child's PATH, and the start ended with 127 and
/// `env: node: No such file or directory`. None where the folder is on the PATH already, or cannot be joined to it: nothing is set and the child inherits as it did.
pub fn path_with_last(dir: &Path) -> Option<OsString> {
    path_with_last_in(&std::env::var_os("PATH").unwrap_or_default(), dir)
}

fn path_with_last_in(old: &OsStr, dir: &Path) -> Option<OsString> {
    // A PATH with nothing in it has one empty entry when it is cut, and an empty entry is the folder the process is in: it is not carried over.
    let mut places = if old.is_empty() { Vec::new() } else { crate::os_exec::split_search_path(old) };
    if places.iter().any(|place| place == dir) {
        return None;
    }
    places.push(dir.to_path_buf());
    std::env::join_paths(places).ok()
}

/// The PATH that the line that was given runs with when its program is Node's own (`npx -y PACKAGE`, the fall back from a start from the adapter's folder) and was found by the places that
/// `agents::search_dirs` looks in, not by the PATH of this process: the folder it stands in, last (`path_with_last`), where the `node` that it asks for is. None for a program that is not
/// Node's (it has a way of its own to find what it needs), for a name that no folder had (it is left to fail in the words that a missing program fails in) and for a folder that is
/// on the PATH.
pub fn path_for_launcher(program: &Path) -> Option<OsString> {
    if !runs_on_node(program.to_str()?) {
        return None;
    }
    path_with_last(program.parent().filter(|dir| dir.is_absolute())?)
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The roots that Node believes.

/// The variable that makes Node believe the certificates of the system as well as the list of roots it carries (Node 22.15, 23.8 and every later one; an older Node
/// ignores it, so it is given always and `node --version` is never run). A company's network that re-signs the downloads it carries has its root in the store of the system and
/// not in Node's list, so the `npm` that installs an adapter and the `npx` that a Thread falls back to ended with `unable to verify the first certificate`, and Claude Code and
/// Codex never opened a Thread there (the owner's A1159c, a Windows computer: with this one variable the same install ended well). It says which roots Node believes and
/// nothing else: no token, no login and no address is read or sent.
pub const SYSTEM_CA_VAR: &str = "NODE_USE_SYSTEM_CA";

/// Whether `program` is Node, npm or npx, by its name and not by where it stands, with the ending of a program taken off (npm makes `npx.cmd` on Windows): the programs that are
/// given `SYSTEM_CA_VAR` when the line that was given runs as it is (`acp::cli::agent_env`), and no other, for an agent that is not Node's has a way of its own to trust a network.
pub fn runs_on_node(program: &str) -> bool {
    let name = Path::new(program).file_name().and_then(OsStr::to_str).map(crate::vendors::without_program_extension);
    name.is_some_and(|name| ["node", "npm", "npx"].iter().any(|node| name.eq_ignore_ascii_case(node)))
}

/// `SYSTEM_CA_VAR` for a program that is Node's, unless the person set it in the environment they gave (`own`): to `0` too it is theirs, and the program inherits it as it is.
fn system_ca(own: &dyn Fn(&str) -> bool) -> Option<(&'static str, &'static str)> {
    (!own(SYSTEM_CA_VAR)).then_some((SYSTEM_CA_VAR, "1"))
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The compile cache of Node.

/// The variable that makes Node keep the compiled code of the modules it loads, so that the next start of the same adapter does not compile
/// them again (Node 22.1 and newer; an older Node ignores it, so it is given always and `node --version` is never run). Measured with the
/// real adapters, `initialize` alone, under a load: Codex about 0.3 s sooner, Claude none that was clear (median 1.7 s against 1.9 s), pi
/// about 0.05 s. It costs one line and no process, and it is not what makes a start fast: leaving `npx` was.
pub const COMPILE_CACHE_VAR: &str = "NODE_COMPILE_CACHE";

/// How much the cache may weigh. Node names a folder of its own for each version of Node inside it and writes a file for each module it
/// compiled, so a new version of an adapter adds its own files and the old ones are left; this is the bound on them. An install holds the cache to it,
/// and so does a server that keeps running, every few hours (`tidy_compile_cache`).
pub const COMPILE_CACHE_MOST: u64 = 200 << 20;

/// Where the cache is kept: one folder under the adapters, for all of them.
pub fn compile_cache_in(home: &Path) -> PathBuf {
    home.join(".compile-cache")
}

/// What the environment of an adapter gets besides `PATH` when it is started from its folder (`direct`): the compile cache, and the roots of the system for Node
/// (`SYSTEM_CA_VAR`; the start is `node FILE`, so no name is asked). Nothing for a start that runs the line that was given (`CURSIO_ADAPTERS=npx`, or a start that fell back
/// from the folder: that line is given the roots by the name of its program, `acp::cli::agent_env`), and nothing of a variable that the person has set of their own (`own` says
/// whether a variable is set in the environment the program was given). The Codex bridge starts its adapter by this list too.
pub fn direct_env(direct: bool, home: &Path, own: &dyn Fn(&str) -> bool) -> Vec<(&'static str, OsString)> {
    if !direct {
        return Vec::new();
    }
    let cache = (!own(COMPILE_CACHE_VAR)).then(|| (COMPILE_CACHE_VAR, compile_cache_in(home).into_os_string()));
    let roots = system_ca(own).map(|(name, value)| (name, OsString::from(value)));
    cache.into_iter().chain(roots).collect()
}

/// Every file of the cache, with its size and its time, looked for a few folders deep and never through a link.
fn cache_files(dir: &Path, depth: u32, into: &mut Vec<(PathBuf, u64, SystemTime)>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(meta) = fs::symlink_metadata(entry.path()) else { continue };
        if meta.is_file() {
            into.push((entry.path(), meta.len(), meta.modified().unwrap_or(UNIX_EPOCH)));
        } else if meta.is_dir() && depth > 0 {
            cache_files(&entry.path(), depth - 1, into);
        }
    }
}

/// How many bytes the compile cache holds (what `cursio adapters list --json` says).
pub fn compile_cache_size(home: &Path) -> u64 {
    let mut files = Vec::new();
    cache_files(&compile_cache_in(home), 4, &mut files);
    files.iter().map(|(_, size, _)| size).sum()
}

/// Takes away what the cache holds that is older than `KEEP_OLD_FOR`, and then the oldest files until it weighs no more than `most`. What
/// Node finds missing it compiles again: nothing waits for this, and nothing in it is the person's.
pub(crate) fn tidy_cache_at(home: &Path, now: SystemTime, most: u64) {
    let cache = compile_cache_in(home);
    let mut files = Vec::new();
    cache_files(&cache, 4, &mut files);
    files.sort_by_key(|(_, _, at)| *at);
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    for (path, size, at) in files {
        let old = now.duration_since(at).is_ok_and(|age| age > KEEP_OLD_FOR);
        if !old && total <= most {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
    // Folders that are empty now go too; the cache's own folder stays.
    if let Ok(entries) = fs::read_dir(&cache) {
        for entry in entries.flatten() {
            if fs::symlink_metadata(entry.path()).is_ok_and(|meta| meta.is_dir()) {
                let _ = fs::remove_dir(entry.path());
            }
        }
    }
}

/// Holds the compile cache of this computer to its day and its bound (`COMPILE_CACHE_MOST`), now. An install does it as it begins, and so does a server that keeps running, every few
/// hours (`server::DISK_TIDY_EVERY`): the Node programs that an agent runs (a build, a test run, a linter) have the cache in their environment too, and each module that one loads adds a
/// file, so the cache grows between installs, and a computer that does not update never installs.
pub fn tidy_compile_cache() {
    tidy_compile_cache_in(&home(), SystemTime::now());
}

fn tidy_compile_cache_in(home: &Path, now: SystemTime) {
    tidy_cache_at(home, now, COMPILE_CACHE_MOST);
}

/// How a command line is to be started now. Nothing is installed here and nothing is waited for.
pub fn start_of(command: &[String]) -> Start {
    start_in(&Where::here(), command)
}

pub fn start_in(w: &Where, command: &[String]) -> Start {
    let as_given = Start::AsGiven { why: None };
    let Some((adapter, args)) = adapter_for(command) else { return as_given };
    if off() {
        return as_given;
    }
    let Some((folder, trial)) = chosen(&w.home, &adapter) else { return as_given };
    // A folder that cannot start the agent (its program did not come, and none of the person's stands in its place) is no folder: the start makes one that can (`ensure`).
    if !own::usable(w, &adapter, &folder) {
        return as_given;
    }
    let Some(node) = tools_in(&w.path).map(|tools| tools.node).ok().or_else(|| find_in(&w.path, "node")) else {
        return Start::AsGiven { why: Some(format!("{} starts through npx: node was not found", adapter.display)) };
    };
    let root = w.home.join(&folder);
    let Some(bin) = bin_of(&root, &adapter.package) else { return as_given };
    let mut argv = vec![node.to_string_lossy().into_owned(), bin.to_string_lossy().into_owned()];
    argv.extend(args);
    Start::Direct { in_use: InUse { adapter, folder, trial }, argv, bin_dir: root.join("node_modules").join(".bin") }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Running npm.

static COUNT: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// Set on the thread of an install that no person is waiting for (`install_ahead`): the programs that it starts run at a low priority, so that a
    /// window that has just come up does not feel npm at work.
    static LOWER: Cell<bool> = const { Cell::new(false) };
}

/// How much nicer than the window an install that nobody waits for runs (`nice`, up to 19 in all).
const NICE_AHEAD: i32 = 10;

/// Makes a program that was just started `NICE_AHEAD` nicer than this process, up to 19: the priority of what nobody waits for.
#[cfg(unix)]
fn lower_priority(pid: u32) {
    // SAFETY: this only reads the priority of this process and changes that of the one just made; what it starts after this takes it from it.
    unsafe {
        let own = libc::getpriority(libc::PRIO_PROCESS, 0);
        libc::setpriority(libc::PRIO_PROCESS, pid as libc::id_t, (own + NICE_AHEAD).min(19));
    }
}

/// On Windows the priority of a program is a class (`SetPriorityClass` with `BELOW_NORMAL_PRIORITY_CLASS`: M4), so until then an install that nobody waits
/// for runs at the priority of the window; it takes longer to be felt than to be done, and nothing else changes.
#[cfg(windows)]
fn lower_priority(pid: u32) {
    let _ = (pid, NICE_AHEAD);
}

struct Ran {
    out: String,
    err: String,
    ok: bool,
}

/// How long a wait for npm lasts: until nothing has been written for `quiet`, and never more than `most` in all. An install that writes (a slow line brings the package a piece
/// at a time) is let to go on, and one that has written nothing for `quiet` has stopped, whatever has gone by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Patience {
    quiet: Duration,
    most: Duration,
}

impl Patience {
    /// A wait that ends at `within` however it goes: for a look at the registry, which writes nothing.
    const fn flat(within: Duration) -> Patience {
        Patience { quiet: within, most: within }
    }

    /// Whether the wait is over: `elapsed` is the time since npm was started, `quiet_for` the time since its folder was last seen to change.
    fn is_over(&self, elapsed: Duration, quiet_for: Duration) -> bool {
        elapsed > self.most || quiet_for > self.quiet
    }

    /// How often the folder is looked at: every `GROWTH_EVERY`, and oftener where the quiet allowed is short (a test's).
    fn look_every(&self) -> Duration {
        GROWTH_EVERY.min(self.quiet / 4).max(Duration::from_millis(50))
    }
}

/// The patience of an install: a test gives a short one for the thread that runs it.
fn install_patience() -> Patience {
    given_by_a_test().unwrap_or(Patience { quiet: INSTALL_QUIET_FOR, most: INSTALL_MOST })
}

/// The patience of a start that waits for another start's install (`Lock::take`): the longest that one may take, and, where it shows no sign of life, the time that it itself waits
/// for a quiet install.
fn lock_patience() -> Patience {
    Patience { quiet: LOCK_QUIET_FOR, most: LOCK_WAIT }
}

#[cfg(test)]
thread_local! {
    /// The patience that a test gives the installs of its own thread (`install_patience`).
    static PATIENCE: Cell<Option<Patience>> = const { Cell::new(None) };
}

#[cfg(test)]
fn given_by_a_test() -> Option<Patience> {
    PATIENCE.with(Cell::get)
}

#[cfg(not(test))]
fn given_by_a_test() -> Option<Patience> {
    None
}

/// The most entries that a walk of an install's folder looks at: a package has thousands, and a folder that has more is not an install.
const WALK_MOST: usize = 200_000;

/// What the files under `dir` add up to: a walk of sizes alone, no file opened and no link followed, so it costs a few thousand `stat`s for a package that has come whole.
fn folder_bytes(dir: &Path) -> u64 {
    let (mut total, mut looked) = (0u64, 0usize);
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            looked += 1;
            if looked > WALK_MOST {
                return total;
            }
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() {
                total += entry.metadata().map_or(0, |meta| meta.len());
            }
        }
    }
    total
}

/// What the installs of the adapter `name` that go on write, in all: the folders `.NAME-installing-PID-N` of a process that is there (one that is gone left it behind, `tidy_at`).
/// None where no install goes on.
pub(crate) fn installing_bytes(home: &Path, name: &str) -> Option<u64> {
    let prefix = format!(".{name}-installing-");
    let mut found: Option<u64> = None;
    for entry in fs::read_dir(home).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix(&prefix) else { continue };
        // The process that makes it is in its name (`PID-N`).
        if rest.split('-').next().and_then(|pid| pid.parse::<i32>().ok()).is_some_and(|pid| crate::os_process::seen(pid) == Some(false)) {
            continue;
        }
        found = Some(found.unwrap_or(0) + folder_bytes(&entry.path()));
    }
    found
}

/// What the last look at an install's size found, and for whom (`fetched_for`).
struct Sized {
    who: String,
    at: Instant,
    bytes: Option<u64>,
    looking: bool,
    /// When a look last found the folder other than the look before found it, or the first look at it: what `idle_for` counts from.
    grew: Instant,
}

/// The last look at an install's size (`fetched_for`).
static LAST: Mutex<Option<Sized>> = Mutex::new(None);

/// When the folder of the install for `who` last came to be other than it was: the moment of the look that found `bytes` where the look before found something else, else the
/// moment that look found it first (`before`). A look that finds the same size leaves the moment where it was.
fn grown_at(before: Option<&Sized>, who: &str, bytes: Option<u64>, now: Instant) -> Instant {
    before.filter(|sized| sized.who == who && sized.bytes == bytes).map_or(now, |sized| sized.grew)
}

/// How old a size may be before it is looked at again.
const SIZE_FRESH_FOR: Duration = Duration::from_secs(1);

/// The size of the install that goes on for the agent that `who` names (`Adapter::display`), as it was a second ago at the most. The walk of the folder is made on a thread of
/// its own, one at a time, so that a window that draws the line (the Thread's, a switch's, a helper's row: they all say it) never stops for the disk; what is answered meanwhile
/// is the last size that was found for the same agent. None for a name that is no adapter's, and where no install goes on on this computer.
fn fetched_for(who: &str) -> Option<u64> {
    let mut last = LAST.lock().ok()?;
    let fresh = last.as_ref().is_some_and(|sized| sized.who == who && sized.at.elapsed() < SIZE_FRESH_FOR);
    let looking = last.as_ref().is_some_and(|sized| sized.looking);
    if !fresh && !looking {
        let adapter = known().into_iter().find(|adapter| adapter.display == who)?;
        let (bytes, at, grew) = last.as_ref().filter(|sized| sized.who == who).map_or((None, Instant::now(), Instant::now()), |sized| (sized.bytes, sized.at, sized.grew));
        *last = Some(Sized { who: who.to_string(), at, bytes, looking: true, grew });
        let name = who.to_string();
        let walk = std::thread::Builder::new().name("adapters-size".into()).spawn(move || {
            let bytes = installing_bytes(&home(), adapter.name);
            if let Ok(mut last) = LAST.lock() {
                let now = Instant::now();
                let grew = grown_at(last.as_ref(), &name, bytes, now);
                *last = Some(Sized { who: name, at: now, bytes, looking: false, grew });
            }
        });
        // A thread that could not be made looks at nothing, and the next ask tries again.
        if let (Err(_), Some(sized)) = (walk, last.as_mut()) {
            sized.looking = false;
        }
    }
    last.as_ref().filter(|sized| sized.who == who).and_then(|sized| sized.bytes)
}

/// How much of the package of the agent that `who` names has come so far, for the card of a first Thread that fetches it (`fetched_for`: asked a second at most, never stops the
/// window that asks). None below nothing: no install goes on here, or none that was seen yet.
pub fn fetched_so_far(who: &str) -> Option<u64> {
    fetched_for(who)
}

/// For how many seconds the install of Cursio's own that goes on for the agent that `who` names has brought nothing: its folder was last found other than the look before found it that
/// long ago (a look is made a second apart at most, `fetched_for`), or the first look at it was that long ago. None where no such install goes on, which is where a launcher is fetched
/// by `npx`: it writes to npm's own cache, which is not looked at, so nothing is said of what has come. The card of a first Thread says it from `STILL_FROM` on, so that an install that
/// sits at one size is told as that and not only as a long one.
pub fn idle_for(who: &str) -> Option<u32> {
    fetched_for(who);
    let last = LAST.lock().ok()?;
    let sized = last.as_ref().filter(|sized| sized.who == who && sized.bytes.is_some())?;
    Some(u32::try_from(sized.grew.elapsed().as_secs()).unwrap_or(u32::MAX))
}

/// The PATH that npm runs with: the folder of the node that belongs to it first, then the process's own (`path_with`). npm is a script that asks for `node` by its
/// name (`#!/usr/bin/env node`), and a window that was opened from the Dock has a bare PATH with none in it: the npm that was found by the places of `Where` could
/// not start the node that stands beside it.
fn npm_path(tools: &Tools) -> Option<OsString> {
    path_with(tools.node.parent()?)
}

/// The npm of `tools` with `args`, and what its environment is given besides what it inherits: no notice of a newer npm and no ask for funding, the folder of its own node first on
/// the PATH (`npm_path`), and the roots of the system for Node (`SYSTEM_CA_VAR`, unless the person set it: `own`). Nothing is run here.
fn npm_command(tools: &Tools, args: &[&OsStr], own: &dyn Fn(&str) -> bool) -> Command {
    let mut command = crate::os_exec::command(&tools.npm);
    command.args(args).env("npm_config_update_notifier", "false").env("npm_config_fund", "false");
    if let Some((name, value)) = system_ca(own) {
        command.env(name, value);
    }
    if let Some(path) = npm_path(tools) {
        command.env("PATH", path);
    }
    command
}

/// Runs the npm of `tools` in its own group and waits for it: `progress` is told the time that has gone by, and the program is ended when `patience` is over. Where `grows_in`
/// is a folder (the place an install writes to), the wait goes on while its size changes, up to the most that `patience` allows; where it is none the wait ends at `patience.quiet`.
fn run_tool(tools: &Tools, args: &[&OsStr], home: &Path, patience: Patience, grows_in: Option<&Path>, progress: &mut dyn FnMut(Duration)) -> Result<Ran, Failed> {
    let stem = format!(".npm-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
    let (out_file, err_file) = (home.join(format!("{stem}.out")), home.join(format!("{stem}.err")));
    let result = (|| {
        let mut command = npm_command(tools, args, &|name| std::env::var_os(name).is_some());
        command.stdin(Stdio::null()).stdout(Stdio::from(fs::File::create(&out_file)?)).stderr(Stdio::from(fs::File::create(&err_file)?));
        let mut child = crate::os_process::own_group(&mut command).spawn()?;
        if LOWER.with(Cell::get) {
            lower_priority(child.id());
        }
        let (begun, mut told) = (Instant::now(), Instant::now());
        // What the folder held at the last look, when it was looked at, and when it was last seen to have changed.
        let (mut size, mut looked, mut changed) = (grows_in.map_or(0, folder_bytes), Instant::now(), Instant::now());
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if let Some(folder) = grows_in.filter(|_| looked.elapsed() >= patience.look_every()) {
                looked = Instant::now();
                let now = folder_bytes(folder);
                if now != size {
                    (size, changed) = (now, Instant::now());
                }
            }
            let stopped = own::stop_wanted();
            if stopped || patience.is_over(begun.elapsed(), changed.elapsed()) {
                // The group is the one this made for the program.
                let _ = crate::os_process::kill_hard_group(child.id() as crate::os_process::Pid);
                #[cfg(windows)]
                let _ = child.kill();
                let _ = child.wait();
                return Err(if stopped { Failed::because(Reason::Stopped, "you stopped it") } else { Failed::because(Reason::TooSlow, "it took too long") });
            }
            if told.elapsed() >= TELL_EVERY {
                told = Instant::now();
                progress(begun.elapsed());
            }
            std::thread::sleep(Duration::from_millis(LOOK_EVERY_MS));
        };
        Ok(Ran {
            out: fs::read_to_string(&out_file).unwrap_or_default(),
            err: fs::read_to_string(&err_file).unwrap_or_default(),
            ok: status.success(),
        })
    })();
    let _ = fs::remove_file(&out_file);
    let _ = fs::remove_file(&err_file);
    result
}

/// What npm printed on a line, without its own prefix (`npm error code E403` is `code E403`): a line that has none is as it was.
fn npm_body(line: &str) -> &str {
    let line = line.trim();
    line.strip_prefix("npm error").or_else(|| line.strip_prefix("npm ERR!")).map_or(line, str::trim)
}

/// A line of npm's error that is no part of what went wrong: what is blank, a line of a stack, and the pointer to npm's own log, which is a path on this computer that a person
/// cannot use and is what the LAST line of an npm error always is.
fn is_noise_line(body: &str) -> bool {
    body.is_empty() || body.starts_with("A complete log of this run") || body.starts_with("at ")
}

/// A line of npm's that only names a field of the error (`code`, `errno`, `syscall`, `path`, `dest`), and says nothing of why.
fn is_name_line(body: &str) -> bool {
    ["code ", "errno ", "syscall ", "path ", "dest "].iter().any(|name| body.starts_with(name))
}

/// What npm said of a failure, in one line that a person can read: its first line that is words, and not the names that every error opens with (`code`, `errno`, `syscall`)
/// nor the pointer to its log, cut. Where all it said was names, the first of them; where it said nothing, that it did not.
fn what_npm_said(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(npm_body).filter(|body| !is_noise_line(body)).collect();
    let line = lines.iter().copied().find(|body| !is_name_line(body)).or_else(|| lines.first().copied()).unwrap_or("it ended with no words");
    crate::graphemes::head(line, 160).to_string()
}

/// The most lines of what npm printed that a Thread keeps for `Details`, and the most of each: npm's longest line is the one of a certificate, which ends with its own hint
/// (`try running Node.js with --use-system-ca`, about 220 characters), and a line that is cut there loses the part that tells what to do.
const MOST_PRINTED: usize = 8;
const PRINTED_LINE: usize = 400;

/// What npm printed of a failure, as it printed it, for a person who wants to read all of it (`Details`): its own lines one by one, without the blank ones, the stack and the
/// pointer to its log, no line twice, the first `MOST_PRINTED` of them, each cut.
fn printed_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !is_noise_line(npm_body(line))) {
        let line = crate::graphemes::head(line, PRINTED_LINE).to_string();
        if !lines.contains(&line) {
            lines.push(line);
        }
        if lines.len() == MOST_PRINTED {
            break;
        }
    }
    lines
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The lock.

/// One install of one adapter at a time over all the windows: a file made by `create_new`, with the process and the time in it.
struct Lock {
    path: PathBuf,
}

impl Lock {
    fn take(home: &Path, name: &str, progress: &mut dyn FnMut(Duration)) -> Result<Lock, Failed> {
        Lock::take_with(home, name, progress, lock_patience())
    }

    /// As `take`, waiting as `patience` says: for the holder's install to end, while its folder grows (a slow line is waited for up to `patience.most`), and not for one that shows no
    /// sign of life for `patience.quiet`.
    fn take_with(home: &Path, name: &str, progress: &mut dyn FnMut(Duration), patience: Patience) -> Result<Lock, Failed> {
        let path = pointer(home, name, "lock");
        let (begun, mut told) = (Instant::now(), Instant::now());
        // What the holder's install had written at the last look, when it was looked at, and when it was last seen to have written more.
        let (mut written, mut looked, mut changed) = (installing_bytes(home, name), Instant::now(), Instant::now());
        loop {
            match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
                Ok(mut file) => {
                    let _ = write!(file, "{} {}", std::process::id(), unix_secs(SystemTime::now()));
                    return Ok(Lock { path });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    if Lock::is_stale(&path) {
                        // A stale lock that cannot be taken away (another program has it open) is waited for like any other: to ask again at once would never end.
                        match fs::remove_file(&path) {
                            Ok(()) => continue,
                            Err(gone) if gone.kind() == io::ErrorKind::NotFound => continue,
                            Err(_) => {}
                        }
                    }
                    if looked.elapsed() >= patience.look_every() {
                        looked = Instant::now();
                        let now = installing_bytes(home, name);
                        if now != written {
                            (written, changed) = (now, Instant::now());
                        }
                    }
                    if own::stop_wanted() {
                        return Err(Failed::because(Reason::Stopped, "you stopped it"));
                    }
                    if patience.is_over(begun.elapsed(), changed.elapsed()) {
                        return Err(Failed::because(Reason::Busy, "another start is still installing it"));
                    }
                    if told.elapsed() >= TELL_EVERY {
                        told = Instant::now();
                        progress(begun.elapsed());
                    }
                    std::thread::sleep(Duration::from_millis(LOOK_EVERY_MS));
                }
                Err(error) => return Err(error.into()),
            }
        }
    }

    /// A lock of a process that is gone, or one that is older than any install is allowed to be. A lock that has no words yet is being
    /// written: it is given a few seconds.
    fn is_stale(path: &Path) -> bool {
        let text = fs::read_to_string(path).unwrap_or_default();
        let mut words = text.split_whitespace();
        let (pid, at) = (words.next().and_then(|w| w.parse::<i32>().ok()), words.next().and_then(|w| w.parse::<u64>().ok()));
        match (pid, at) {
            (Some(pid), Some(at)) => {
                // A process that cannot be asked after is not taken for gone: the lock then goes by its age alone.
                let gone = crate::os_process::seen(pid) == Some(false);
                gone || unix_secs(SystemTime::now()).saturating_sub(at) > LOCK_STALE_AFTER.as_secs()
            }
            _ => fs::metadata(path).and_then(|meta| meta.modified()).ok().and_then(|at| at.elapsed().ok()).is_some_and(|age| age > Duration::from_secs(5)),
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Installing.

/// Puts one package under its own name: npm works in a folder of its own that nothing uses, and one `rename` gives it the name
/// `NAME-VERSION` when it is whole. Returns the folder's name.
fn install_package(w: &Where, tools: &Tools, adapter: &Adapter, spec: &str, progress: &mut dyn FnMut(Duration)) -> Result<String, Failed> {
    fs::create_dir_all(&w.home)?;
    let temp = w.home.join(format!(".{}-installing-{}-{}", adapter.name, std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
    fs::create_dir(&temp)?;
    let mut published = false;
    let lean = own::lean_wanted(w, adapter);
    let flags = own::install_flags(adapter, lean);
    let result = (|| {
        // npm tries a request again twice, after 10 s and after a minute, for a refused connection, a reset, a timeout and a 5xx of the registry: a person who is told nothing
        // for 70 s of that has waited as long as the `npx` that follows would make them. One try again, after two seconds at the least and ten at the most, ends such a start in
        // seconds and says why (the options are npm's own, `fetch-retries` and `fetch-retry-*timeout`; they are one word each, `=` and all, as the stand-ins of the tests skip them).
        // `flags`: no optional package where the person's own program is used (`--omit=optional`), and the cache of npm first where the card pins the version (`--prefer-offline`);
        // they stand after the folder, so that the line still ends as it always did (`--no-audit --no-fund --ignore-scripts SPEC`, which the script of the e2e suite reads).
        let mut args: Vec<&OsStr> = vec![OsStr::new("install"), OsStr::new("--prefix"), temp.as_os_str()];
        args.extend(flags.iter().map(|flag| OsStr::new(*flag)));
        args.extend([
            OsStr::new("--fetch-retries=1"),
            OsStr::new("--fetch-retry-mintimeout=2000"),
            OsStr::new("--fetch-retry-maxtimeout=10000"),
            OsStr::new("--no-audit"),
            OsStr::new("--no-fund"),
            OsStr::new("--ignore-scripts"),
            OsStr::new(spec),
        ]);
        let ran = run_tool(
            tools,
            &args,
            &w.home,
            install_patience(),
            Some(&temp),
            progress,
        )?;
        if !ran.ok {
            return Err(Failed {
                reason: reason_of(&ran.err),
                printed: printed_lines(&ran.err),
                ..Failed::said(format!("npm could not install {}: {}", adapter.package, what_npm_said(&ran.err)))
            });
        }
        let version = version_of(&temp, &adapter.package).ok_or_else(|| Failed::said(format!("npm finished and {} is not whole", adapter.package)))?;
        if spec.rsplit_once('@').is_some_and(|(_, requested)| requested != "latest" && requested != version) {
            return Err(Failed::said(format!("Expected {spec}, found {version}. Check the package source and retry.")));
        }
        bin_of(&temp, &adapter.package).ok_or_else(|| Failed::said(format!("npm finished and {} has no program to start", adapter.package)))?;
        // npm leaves out an optional package that did not arrive and says nothing: the agent's own program is looked for where the person's does not stand in its place.
        let temp_name = temp.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        if !lean && own::program_is_missing(&w.home, &temp_name, adapter, std::env::consts::OS, std::env::consts::ARCH) {
            return Err(Failed {
                printed: vec![format!("npm finished and the program of {} is not in what it fetched", adapter.display)],
                ..Failed::because(Reason::NoProgram, format!("npm finished and the program of {} did not come with {}", adapter.display, adapter.package))
            });
        }
        let mut folder = format!("{}-{}", adapter.name, version);
        let target = w.home.join(&folder);
        // A folder that is there and cannot start the agent (a lean one, from when the person's own program was found, and it is not any more) is taken out of the way by a whole one.
        if bin_of(&target, &adapter.package).is_none() || (!lean && own::program_is_missing(&w.home, &folder, adapter, std::env::consts::OS, std::env::consts::ARCH)) {
            folder = crate::agents::publication::publish(&w.home, &temp, &folder)?;
            published = true;
            // A folder that was just put in place holds a program that no one has run: the system looks at it the first time, which costs seconds.
            // It is done here, in the background, so that the first Thread of the agent does not pay it (the install's result is not held back).
            warm_in_background(w, adapter, &folder);
        }
        Ok(folder)
    })();
    if !published {
        let _ = fs::remove_dir_all(&temp);
    }
    result
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The first run of the native program (fix143, i1).

/// How long the first run of a native program may take before it is ended: it is `--version`, which ended in 10 s at the worst on a Mac at a
/// load of 30, so a minute is a program that has hung and is not waited for.
const WARM_WITHIN: Duration = Duration::from_secs(60);

/// What one first run came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Warmed {
    /// The program ran and ended by itself, whatever it said.
    Ended,
    /// It was still going when the clock ran out and was ended, with everything it had started.
    Killed,
    /// It could not be started.
    NotStarted,
}

/// The threads that run a first run (`warm_in_background`), kept so that the command line, which ends its process when it is done, can wait for
/// them (`finish_warming`) and a window, which goes on, never does.
static WARMING: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());

/// The native program of this adapter that `folder` holds for a machine, when it is there and can be run: the file that the agent's card names
/// (`VendorAcpQuirks::native_program`) and nothing else. The folder is never searched, and no other program of it is taken.
pub(crate) fn native_program_in(home: &Path, folder: &str, adapter: &Adapter, os: &str, arch: &str) -> Option<PathBuf> {
    let relative = vendors::by_key(adapter.name)?.spec().acp_quirks.native_program(os, arch)?;
    // The card's word is trusted, and a way out of the package is still never taken.
    if !Path::new(relative).components().all(|part| matches!(part, Component::Normal(_))) {
        return None;
    }
    let program = home.join(folder).join("node_modules").join(relative);
    crate::os_fs::is_executable(&program).then_some(program)
}

/// Decides that the first run of `folder`'s native program is to be done, and says so on the disk at once (`NAME.warmed`), so that it is done once
/// for each version however many ask: a second window, a start again. None where there is nothing to run: the direct start is `off`, the card names
/// no program for this machine (or none at all, as pi's), the file is not there, or the mark says this folder was done.
pub(crate) fn claim_warm(w: &Where, adapter: &Adapter, folder: &str, os: &str, arch: &str, off: bool) -> Option<PathBuf> {
    if off || read_folder(&w.home, adapter.name, "warmed").as_deref() == Some(folder) {
        return None;
    }
    let program = native_program_in(&w.home, folder, adapter, os, arch)?;
    write_pointer(&w.home, adapter.name, "warmed", folder).ok()?;
    Some(program)
}

/// Runs `program --version` once, at the lower priority of what nobody waits for, its words thrown away, in a group of its own so that the clock
/// ends all of it: a program that is still going after `within` is ended.
pub(crate) fn warm_run(program: &Path, within: Duration) -> Warmed {
    let mut command = crate::os_exec::command(program);
    command.arg("--version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let Ok(mut child) = crate::os_process::own_group(&mut command).spawn() else {
        return Warmed::NotStarted;
    };
    lower_priority(child.id());
    let begun = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return Warmed::Ended,
            Ok(None) if begun.elapsed() <= within => {}
            // The clock is out, or the program cannot be asked any more: either way it is not left behind.
            _ => {
                // The group is the one this made for the program.
                let _ = crate::os_process::kill_hard_group(child.id() as crate::os_process::Pid);
                #[cfg(windows)]
                let _ = child.kill();
                let _ = child.wait();
                return Warmed::Killed;
            }
        }
        std::thread::sleep(Duration::from_millis(LOOK_EVERY_MS));
    }
}

/// After an install that put a new folder in place: the one native program of the adapter is run once with `--version`, in the background, so that
/// no Thread pays for the system's first look at it. Nothing waits for it: the install's result is back at once, and a Thread that starts the agent
/// meanwhile pays the same look side by side with this one, so nothing is lost.
fn warm_in_background(w: &Where, adapter: &Adapter, folder: &str) {
    let Some(program) = claim_warm(w, adapter, folder, std::env::consts::OS, std::env::consts::ARCH, off()) else { return };
    let spawned = std::thread::Builder::new().name("adapters-warm".into()).spawn(move || {
        let _ = warm_run(&program, WARM_WITHIN);
    });
    if let (Ok(handle), Ok(mut running)) = (spawned, WARMING.lock()) {
        running.retain(|thread| !thread.is_finished());
        running.push(handle);
    }
}

/// Waits for the first runs that are under way (each is ended by its own clock at the latest). For the command line only: its process ends when it is
/// done, which would cut off a first run that has begun, and the first run is the point of the install; a window goes on and never waits.
fn finish_warming() {
    let running = WARMING.lock().map(|mut running| std::mem::take(&mut *running)).unwrap_or_default();
    for thread in running {
        let _ = thread.join();
    }
}

/// An adapter that is ready to start: the folder, installing it first when there is none. It waits for another start that is doing the
/// same, and `progress` is told how long it has waited.
pub fn ensure(w: &Where, adapter: &Adapter, progress: &mut dyn FnMut(Duration)) -> Result<String, Failed> {
    if let Some((folder, _)) = chosen(&w.home, adapter).filter(|(folder, _)| own::usable(w, adapter, folder)) {
        return Ok(folder);
    }
    // What was installed and did not start is not installed again by a start: only the look for a newer one does it.
    if read_folder(&w.home, adapter.name, "skip").is_some() {
        return Err(Failed::said(format!("the {} adapter that was installed did not start", adapter.display)));
    }
    let tools = tools_in(&w.path)?;
    fs::create_dir_all(&w.home)?;
    // From here a person waits: the Thread says so at once, and then at every quarter of a second that goes by.
    progress(Duration::ZERO);
    let _lock = Lock::take(&w.home, adapter.name, progress)?;
    if let Some((folder, _)) = chosen(&w.home, adapter).filter(|(folder, _)| own::usable(w, adapter, folder)) {
        return Ok(folder);
    }
    tidy(&w.home, adapter);
    let folder = install_package(w, &tools, adapter, &adapter.spec(), progress)?;
    write_pointer(&w.home, adapter.name, "current", &folder)?;
    remove_pointer(&w.home, adapter.name, "next");
    Ok(folder)
}

/// What a look for a newer adapter came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Looked {
    /// Looked less than a day ago (an adapter that asks the registry which is the newest), or a move to the pin failed less than `RETRY_AFTER` ago.
    NotDue,
    /// What there is, is the newest (or the newest is one that did not start), or is the pin.
    UpToDate,
    /// A newer one is installed beside the old: the next start tries it.
    Installed(String),
}

/// Puts the adapter that is wanted on this computer beside the old one: `next` is what the next start tries. Where nothing is installed yet it is the first
/// install. An adapter that its card pins is never looked for, and the pinned version is the one that is wanted, so a computer that has another one installed
/// (from before the pin, or a newer one that an earlier Cursio took) gets the pinned one beside it, takes it on the next start by the same trial, and nothing asks
/// the registry which version is the newest; no day's gate stands before that move (`put_the_pin_in_place`: a try that failed lately waits `RETRY_AFTER`, unless
/// `force`). An adapter that its card does not pin is looked for at most once a day unless `force`.
pub fn update(w: &Where, adapter: &Adapter, now: SystemTime, force: bool, progress: &mut dyn FnMut(Duration)) -> Result<Looked, Failed> {
    if let Some(pin) = &adapter.pin {
        return put_the_pin_in_place(w, adapter, pin, now, force, progress);
    }
    let checked = fs::read_to_string(pointer(&w.home, adapter.name, "checked")).ok().and_then(|text| text.trim().parse::<u64>().ok());
    if !force && checked.is_some_and(|at| unix_secs(now).saturating_sub(at) < LOOK_EVERY.as_secs()) {
        return Ok(Looked::NotDue);
    }
    let tools = tools_in(&w.path)?;
    fs::create_dir_all(&w.home)?;
    // Said before the look: a network that is down is not asked again at every start of the day.
    write_pointer(&w.home, adapter.name, "checked", &unix_secs(now).to_string())?;
    let ran = run_tool(&tools, &[OsStr::new("view"), OsStr::new(&adapter.package), OsStr::new("version")], &w.home, Patience::flat(LOOK_WITHIN), None, progress)?;
    if !ran.ok {
        return Err(Failed {
            reason: reason_of(&ran.err),
            printed: printed_lines(&ran.err),
            ..Failed::said(format!("npm could not look for {}: {}", adapter.package, what_npm_said(&ran.err)))
        });
    }
    let latest = ran.out.trim().to_string();
    let wanted = format!("{}-{}", adapter.name, latest);
    if !is_folder_name(&wanted, adapter.name) {
        return Err(Failed::said(format!("npm said a version of {} that is not one", adapter.package)));
    }
    let have = |kind: &str| read_folder(&w.home, adapter.name, kind).is_some_and(|folder| {
        crate::agents::publication::matches_version(&folder, &wanted)
            && (kind == "skip" || bin_of(&w.home.join(folder), &adapter.package).is_some())
    });
    if have("current") || have("next") || have("skip") {
        return Ok(Looked::UpToDate);
    }
    let _lock = Lock::take(&w.home, adapter.name, progress)?;
    // What waited for the lock may find the work done: a Thread that began while this look went on put the adapter on the computer, and
    // an install that is made twice is two minutes of npm for nothing (build81_thread_ready_start, `b4`).
    if have("current") || have("next") || have("skip") {
        return Ok(Looked::UpToDate);
    }
    tidy(&w.home, adapter);
    let folder = install_package(w, &tools, adapter, &format!("{}@{}", adapter.package, latest), progress)?;
    let kind = if chosen(&w.home, adapter).is_some() { "next" } else { "current" };
    write_pointer(&w.home, adapter.name, kind, &folder)?;
    Ok(Looked::Installed(folder))
}

/// The move of a pinned adapter (`update`): the pinned folder is put beside what is there, or it is found to be there already. In place is a few reads and nothing
/// else, with no npm to be found, and nothing is written for it: a window and a Thread both ask at every start. A try that failed less than `RETRY_AFTER` ago is
/// not made again by a start (`force`, the person's press, makes it), and a failure is stamped (`failed`) so that the next start knows. No npm to be found is not a
/// failed try: it costs a few reads to see again at the next start, and a stamp of it would hold back another place that has one.
fn put_the_pin_in_place(w: &Where, adapter: &Adapter, pin: &str, now: SystemTime, force: bool, progress: &mut dyn FnMut(Duration)) -> Result<Looked, Failed> {
    let wanted = format!("{}-{}", adapter.name, pin);
    if !is_folder_name(&wanted, adapter.name) {
        return Err(Failed::said(format!("the card of {} names a version of {} that is not one", adapter.display, adapter.package)));
    }
    // Nothing to do where the pinned folder is whole and is the one that starts or the one on trial, and where it was put in and did not start (`skip`: a start
    // does not put in again what did not start, and nor does a press: it says so).
    let in_place = || pin_is_in(&w.home, adapter, &wanted) || read_folder(&w.home, adapter.name, "skip").is_some_and(|folder| crate::agents::publication::matches_version(&folder, &wanted));
    if in_place() {
        // The folder of an older version that a move left beside the pin goes when its day is over, by the start that finds nothing to install.
        sweep_at(&w.home, adapter, now);
        return Ok(Looked::UpToDate);
    }
    if !force && failed_lately(&w.home, adapter, now) {
        return Ok(Looked::NotDue);
    }
    let tools = tools_in(&w.path)?;
    fs::create_dir_all(&w.home)?;
    let put: Result<Looked, Failed> = (|| {
        let _lock = Lock::take(&w.home, adapter.name, progress)?;
        // What waited for the lock may find the work done: another window, or a Thread, put the pin there while this one waited.
        if in_place() {
            return Ok(Looked::UpToDate);
        }
        tidy(&w.home, adapter);
        let folder = install_package(w, &tools, adapter, &adapter.spec(), progress)?;
        let kind = if chosen(&w.home, adapter).is_some() { "next" } else { "current" };
        write_pointer(&w.home, adapter.name, kind, &folder)?;
        Ok(Looked::Installed(folder))
    })();
    match &put {
        Ok(_) => remove_pointer(&w.home, adapter.name, "failed"),
        Err(failed) => stamp_failure(w, adapter, now, failed.reason),
    }
    put
}

/// Says on the disk that a try failed, when, and, where npm's words told it, why (`1732912345 certificate`): the time is what holds the quiet moves back (`failed_lately`), the
/// word is what a person who looks at the file can tell from it without running npm again. A Cursio that wrote only the time (before the word) is read the same.
fn stamp_failure(w: &Where, adapter: &Adapter, now: SystemTime, reason: Option<Reason>) {
    let at = unix_secs(now);
    let stamp = match reason {
        Some(reason) => format!("{at} {}", reason.key()),
        None => at.to_string(),
    };
    let _ = write_pointer(&w.home, adapter.name, "failed", &stamp);
}

/// The person pressed `Try again` on a Thread whose adapter could not be put in place: what held a start back is forgotten, so that the next one tries at once and says what it
/// finds as if it were the first. That is the stamp of the failed try (`failed`, which keeps the quiet moves of a window from asking again for `RETRY_AFTER`) and the reason
/// that was said (`said`, which keeps the same words from being said twice). This is a press, and the folder of the adapters is in the person's own profile, which may be on a share that does not answer:
/// the two files are taken away by ONE question to the folder (`stuck_disk::looked`) that is waited for a blink at the most. A folder that does not answer is left to the question that is out for it, which takes the
/// files away when the disk answers, and a press that comes while it is out is turned away at once and does not add a thread to it (the next press, after the folder is back, takes them away).
pub fn forget_failure(w: &Where, adapter: &Adapter) {
    let (asked, adapter) = (w.clone(), adapter.clone());
    let _ = crate::stuck_disk::looked(&forgetting(&adapter), &w.home, move || {
        remove_pointer(&asked.home, adapter.name, "failed");
        forget_said(&asked, &adapter);
    });
}

/// The kind of the question that `forget_failure` asks of the folder of the adapters, for one adapter: the question of an adapter does not turn away the press of another.
fn forgetting(adapter: &Adapter) -> String {
    format!("forget-{}", adapter.name)
}

/// `forget_failure` for the agent that a command starts, where it is started through an adapter (`adapter_for`); nothing for any other.
pub fn forget_failure_of(w: &Where, command: &[String]) {
    if let Some((adapter, _)) = adapter_for(command) {
        forget_failure(w, &adapter);
    }
}

/// `forget_failure_of` for the line that a pane was started with (`cursio acp --name Codex -- npx -y PACKAGE`): the agent's own command is what follows the first ` -- `.
pub fn forget_failure_of_pane(w: &Where, pane_command: &str) {
    if let Some(agent) = crate::agents::acp_command_of(pane_command) {
        forget_failure_of(w, &agent.split_whitespace().map(str::to_string).collect::<Vec<_>>());
    }
}

/// Whether the folder `wanted` (`NAME-PIN`) is here whole and is what starts or what is on trial: a pointer to a folder that was taken away, or that npm left
/// half done, is no adapter in place, and the move puts it there again.
fn pin_is_in(home: &Path, adapter: &Adapter, wanted: &str) -> bool {
    chosen(home, adapter).is_some_and(|(folder, _)| crate::agents::publication::matches_version(&folder, wanted))
}

/// Whether a move to the pin failed less than `RETRY_AFTER` before `now`. A stamp of a time that has not come yet (a clock that was put back) is no reason to wait.
fn failed_lately(home: &Path, adapter: &Adapter, now: SystemTime) -> bool {
    // The time is the first word; a stamp that an older Cursio wrote has no other.
    let at = fs::read_to_string(pointer(home, adapter.name, "failed")).ok().and_then(|text| text.split_whitespace().next()?.parse::<u64>().ok());
    at.is_some_and(|at| unix_secs(now).checked_sub(at).is_some_and(|ago| ago < RETRY_AFTER.as_secs()))
}

/// What the Agents page's `Move now` does (the owner's A741): puts the pinned version of this adapter beside the one that is on this computer at once, whatever the
/// day and whatever failed lately, and says the version that the next start will use, or why it could not be put there. Nothing is started and no Thread is needed.
/// What is said is read from the folders after the try and not from what was meant: a pinned folder that did not start before is not put in again, and is not said
/// to be there.
pub fn move_to_pin(w: &Where, adapter: &Adapter) -> Result<String, Failed> {
    let Some(pin) = adapter.pin.clone() else {
        return Err(Failed::said(format!("the card of {} pins no version of its adapter", adapter.display)));
    };
    update(w, adapter, SystemTime::now(), true, &mut |_| {})?;
    let starts = match on_disk(&w.home, adapter) {
        OnDisk::Installed { version, .. } => version,
        OnDisk::DidNotStart | OnDisk::Nothing => None,
    };
    if starts.as_deref() == Some(pin.as_str()) {
        return Ok(pin);
    }
    let skipped = read_folder(&w.home, adapter.name, "skip").as_deref() == Some(format!("{}-{}", adapter.name, pin).as_str());
    Err(Failed::said(match (skipped, starts) {
        (true, Some(version)) => format!("{pin} did not start on this computer before, so it is not put in again, and {} stays at {version}", adapter.display),
        (true, None) => format!("{pin} did not start on this computer before, so it is not put in again"),
        (false, Some(version)) => format!("the {} adapter on this computer says it is {version}, not {pin}", adapter.display),
        (false, None) => format!("the {} adapter is not on this computer", adapter.display),
    }))
}

/// Puts the adapter of this agent on this computer in the background, so that its first Thread does not wait for it: what the welcome's Continue does for each agent it gives a Thread to, and
/// what Settings does when the person puts an agent on (`ahead::fetch_for`). Nothing is waited for; a fetch that goes on is joined and one that is done is not made again. A test and a
/// scripted window never reach for the network.
pub fn install_in_background(name: &str) {
    ahead::fetch_for(name);
}

/// The agents whose adapter a window puts on this computer as it starts (`install_ahead`): each that goes through a package, whose adapter is not in place
/// (`in_place`: none here, or, for a pinned one, another version than the pin), and that this person has (`been_here`). An agent that the person never had is
/// not put on the computer: its first Thread installs it as it starts.
pub(crate) fn wanted_ahead(w: &Where, been_here: &dyn Fn(&Adapter) -> bool) -> Vec<Adapter> {
    known().into_iter().filter(|adapter| !in_place(&w.home, adapter) && been_here(adapter)).collect()
}

/// Whether a window has nothing to put on the computer ahead for this agent. What was installed and did not start (`skip`, of any version) is not mended
/// behind a person's back: a start that ends before it answers waits for the person's own press, or for a Thread that has started. Where the card names no
/// version, an adapter that is here is enough, as it always was; where it does, the one that is wanted is the pinned one, as the one that starts or the one on
/// trial, and another version that is here is not (the owner's A741: the Codex row said `The adapter is 2.3.0, this Cursio uses 2.6.0` and nothing moved it).
fn in_place(home: &Path, adapter: &Adapter) -> bool {
    if read_folder(home, adapter.name, "skip").is_some() {
        return true;
    }
    match &adapter.pin {
        Some(pin) => pin_is_in(home, adapter, &format!("{}-{}", adapter.name, pin)),
        None => chosen(home, adapter).is_some(),
    }
}

/// Whether the person has this agent: its own program is on the way that a program is looked for (the folders of the PATH named from the root, and in a window the places that tools
/// of this kind install to: `own::own_dirs`, the same places that `agent start` looks in). A folder of the agent's is no sign of it: one is left by an agent that was taken off,
/// by a sign-in made on another computer or by a program that only reads another's folder, and an adapter put on the computer ahead of a Thread that could never start is a
/// download for nothing and, where it ran, a copy of the agent that the person never installed. A few `stat` calls, so a window asks it as it starts.
pub(crate) fn been_here(w: &Where, adapter: &Adapter) -> bool {
    vendors::by_key(adapter.name).is_some_and(|card| crate::agents::find(card.spec().tui_binary, &own::own_dirs(w)).is_some())
}

/// The program of the agent, when `command` (what follows the `--` of a Thread's line) runs the agent through an adapter and the person's own program of it is on no way that a
/// program is looked for, and no variable of the person's names one (`own::own_of`): there is nothing for the adapter to run but the copy that its package fetches, and a Thread of
/// an agent that is not installed must not become one by that (the copy runs against the vendor's servers with a login that the person never made here, and fails with whatever the
/// network says). None for a line that is no adapter's, for an agent whose program is there, and for a person's own version of the adapter (`adapter_for`).
pub(crate) fn missing_program(w: &Where, command: &[String]) -> Option<&'static str> {
    let (adapter, _) = adapter_for(command)?;
    // The program on the way is the cheap answer, and the common one. A variable of the person's that names one (`CLAUDE_CODE_EXECUTABLE`) is theirs as it is, and so is a program that
    // the relay of Codex runs: both are `own_of`'s, and it says `Nothing` only where the adapter would be left with its own copy.
    if been_here(w, &adapter) || own::own_of(w, &adapter) != own::Own::Nothing {
        return None;
    }
    Some(vendors::by_key(adapter.name)?.spec().tui_binary)
}

/// One agent's adapter, put on this computer the way a start does it (`update` with no `force`: a look for the newest at most once a day, a move to the pin
/// not again for `RETRY_AFTER` after a failure, so a computer with no network is not asked at every start of a window), at a low priority, saying nothing.
/// What it came to is not told to anyone: a Thread that finds no adapter installs it as it starts.
fn install_quietly(w: &Where, adapter: &Adapter) -> Result<Looked, Failed> {
    LOWER.with(|lower| lower.set(true));
    let done = update(w, adapter, SystemTime::now(), false, &mut |_| {});
    LOWER.with(|lower| lower.set(false));
    done
}

/// What a window does as it starts, out of its way: the adapter of each agent that the person has and has on (`on`: `ahead::on_in`, the agents that are not hidden and open as a Thread) and whose
/// adapter is not the one this Cursio uses (none here yet, or another version than the pinned one) is put on this computer, one after the other, so that the first Thread of that agent does not wait for
/// npm (build81_thread_ready_start, `b4`: the first Thread of Claude Code in a fresh home took 53.8 s of its 55 s there) and a pinned adapter moves within
/// minutes of the window starting, with no Thread needed (A741). Not in a test and not in a scripted window (they never reach for the network), and not
/// where the person turned the direct start off. A Thread that starts while it goes on joins it (`Lock::take`). The older folders whose day is over go first (`sweep_all`), for every agent.
pub fn install_ahead(on: Vec<&'static str>) {
    if cfg!(test) || std::env::var_os("CURSIO_SCRIPT").is_some() || off() {
        return;
    }
    let _ = std::thread::Builder::new().name("adapters-ahead".into()).spawn(move || {
        let w = Where::of_window();
        // First, because it is quick: the person's own program is asked its version, so that no Thread pays the system's first look at a file that was just updated.
        ahead::ask_own_versions(&w);
        let _ = put_ahead(&w, &|adapter| on.contains(&adapter.name) && been_here(&w, adapter));
    });
}

/// What `install_ahead` does on its own thread: the folders of older versions whose day is over are taken away first (`sweep_all`, which asks nothing of npm), then the versions that no program
/// runs from and that are not the newest (`remove_old`), then the adapter of each agent that `wanted_ahead` names is put on the computer, one after the other, and what each came to is given
/// back for a test to read, and told to no one else.
pub(crate) fn put_ahead(w: &Where, been_here: &dyn Fn(&Adapter) -> bool) -> Vec<(&'static str, Result<Looked, Failed>)> {
    sweep_all(&w.home, SystemTime::now());
    // The versions that no program runs from and that are not the newest go at the start, whatever the time of their folders says (`remove_old`).
    remove_old(&w.home);
    wanted_ahead(w, been_here).into_iter().map(|adapter| (adapter.name, ahead::quietly(w, &adapter))).collect()
}

/// Looks for a newer one in the background, once a day (an adapter with a pin has none to look for: its pin is put in place if it is not, the way a window does as
/// it starts), and says nothing: a person has no use for what it could not do.
pub fn look_in_background(adapter: Adapter) {
    std::thread::spawn(move || {
        let _ = update(&Where::here(), &adapter, SystemTime::now(), false, &mut |_| {});
    });
}

// ---------------------------------------------------------------------------------------------------------------------------------
// What a start proved.

/// The adapter that started from `folder` answered `initialize`: a newer one that was on trial is now the one that starts, and the old
/// folder is kept a day for what still runs from it.
pub fn proved(w: &Where, adapter: &Adapter, folder: &str) {
    if read_folder(&w.home, adapter.name, "next").as_deref() == Some(folder) {
        let old = read_folder(&w.home, adapter.name, "current");
        if write_pointer(&w.home, adapter.name, "current", folder).is_ok() {
            remove_pointer(&w.home, adapter.name, "next");
            remove_pointer(&w.home, adapter.name, "skip");
            // The day of the old folder is counted from now, not from the day it was installed (`tidy_at` goes by the folder's time).
            if let Some(old) = old.filter(|old| old != folder) {
                let _ = crate::os_fs::set_modified(&w.home.join(old), SystemTime::now());
            }
        }
    }
    if read_folder(&w.home, adapter.name, "current").as_deref() != Some(folder) {
        return;
    }
    // An answer is the end of the account of an end before it: the folder that answered did not go wrong for good (`distrust`).
    remove_pointer(&w.home, adapter.name, "gone");
    forget_said(w, adapter);
}

/// The adapter that started from `folder` ended before it answered. A newer one that was on trial (`next`) is not used again and not installed again, at once. The folder that
/// works (`current`) is kept through ONE such end, which is what a busy computer, a cut network or a sleep in the middle of a start does, and it is written down (`gone`): a pinned
/// adapter that was skipped is not put in place again, so one end used to leave the person with the `npx` line for good. The second end of the same folder, with no answer between
/// them (`proved` takes the note away), takes it away as before. A start that has no other folder has the `npx` line (the Thread that ended starts on it in any case).
pub fn distrust(w: &Where, adapter: &Adapter, folder: &str) {
    let (next, current) = (read_folder(&w.home, adapter.name, "next"), read_folder(&w.home, adapter.name, "current"));
    if next.as_deref() == Some(folder) {
        remove_pointer(&w.home, adapter.name, "next");
    } else if current.as_deref() == Some(folder) {
        if read_folder(&w.home, adapter.name, "gone").as_deref() != Some(folder) && write_pointer(&w.home, adapter.name, "gone", folder).is_ok() {
            return;
        }
        remove_pointer(&w.home, adapter.name, "current");
        remove_pointer(&w.home, adapter.name, "gone");
    } else {
        return;
    }
    let _ = write_pointer(&w.home, adapter.name, "skip", folder);
    // Other Threads may still use this package. The normal sweep retires it later.
}

/// Takes away what is left of installs that crashed, and the old folders whose day is over.
fn tidy(home: &Path, adapter: &Adapter) {
    tidy_at(home, adapter, SystemTime::now());
}

pub(crate) fn tidy_at(home: &Path, adapter: &Adapter, now: SystemTime) {
    tidy_cache_at(home, now, COMPILE_CACHE_MOST);
    sweep_at(home, adapter, now);
}

/// The folders of this adapter that are no longer wanted: what an install that crashed left, and the folder of an older version once its day is over (it is not the one that starts and not
/// the one on trial). A few reads of the adapters' folder and nothing else, so a start that has nothing to install does it too (`put_the_pin_in_place`): the move to a newer pin puts the
/// new folder beside the old, and the old one used to stay until some later install tidied it, which on a computer that moves seldom was never (the 100 MB that a person found in the
/// support files of Cursio).
fn sweep_at(home: &Path, adapter: &Adapter, now: SystemTime) {
    let Ok(entries) = fs::read_dir(home) else { return };
    let (current, next) = (read_folder(home, adapter.name, "current"), read_folder(home, adapter.name, "next"));
    let age = |path: &Path| fs::metadata(path).and_then(|meta| meta.modified()).ok().and_then(|at| now.duration_since(at).ok()).unwrap_or_default();
    for entry in entries.flatten() {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if name.starts_with(&format!(".{}-installing-", adapter.name)) {
            if age(&path) > LEFTOVER_AFTER {
                let _ = fs::remove_dir_all(&path);
            }
        } else if is_folder_name(&name, adapter.name) && path.is_dir() && current.as_deref() != Some(&name) && next.as_deref() != Some(&name) && age(&path) > KEEP_OLD_FOR {
            let _ = fs::remove_dir_all(&path);
        }
    }
    forget_warmed(home, adapter);
}

/// The mark of the first run goes with its folder: a folder of the same version that is put in place again is new on the disk, and the system looks at its program again.
fn forget_warmed(home: &Path, adapter: &Adapter) {
    if read_folder(home, adapter.name, "warmed").is_some_and(|done| !home.join(done).is_dir()) {
        remove_pointer(home, adapter.name, "warmed");
    }
}

/// `sweep_at` for every adapter that a card runs through a package, with nothing installed and nothing asked of the network: what a window does as it starts. The sweep of one adapter
/// otherwise runs where that adapter is installed or where a Thread of its agent starts, so the older folders of an agent whose Thread the person had stopped starting, or whose program
/// was taken off, stayed for good, and an adapter folder is tens of megabytes of the support files that an uninstaller lists. A few reads of the one folder.
pub(crate) fn sweep_all(home: &Path, now: SystemTime) {
    for adapter in known() {
        sweep_at(home, &adapter, now);
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// A start that makes the adapter ready.

/// What a start found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ready {
    /// Started directly from this folder.
    Direct(InUse),
    /// Through `npx`; `why` is for the person where a direct start was not possible.
    Npx { why: Option<String> },
    /// Not an adapter from a package: the program is the agent's own.
    Own,
    /// The install failed for a cause that `npx` would meet again (`Reason::npx_meets_it`): nothing is started, and the start ends at once with the reason.
    Stopped(Stopped),
}

/// A start that ends at once because the adapter could not be put on this computer and `npx`, which would ask the same registry through the same network, would not do better:
/// the reason, and what npm printed. The window says the reason in plain words and offers `Try again` (`thread_states::adapter_words`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stopped {
    pub reason: Reason,
    pub failed: Failed,
}

impl Ready {
    /// How the adapter is said to be started in the clock of the switch (`switch_timeline`): `direct`, or `npx` for an agent that has a
    /// package; an agent that starts its own program has none to say, and nor has one that did not start at all.
    pub fn how(&self) -> Option<&'static str> {
        match self {
            Ready::Direct(_) => Some("direct"),
            Ready::Npx { .. } => Some("npx"),
            Ready::Own | Ready::Stopped(_) => None,
        }
    }
}

/// The first words of the note that tells a Thread that its adapter could not be put on this computer and that its start ended at once; the reason's key (`Reason::key`) follows.
/// Like the engine's own notes of an end (`chat_states::ended`) it is Cursio's own English in every language: the window reads it back (`reason_in_note`) and says the reason in
/// its own words.
pub const NOT_PUT_IN_PLACE: &str = "the adapter could not be put in place: ";

/// The note that tells a Thread why its start ended (`NOT_PUT_IN_PLACE` and the key).
pub fn not_put_in_place_note(reason: Reason) -> String {
    format!("{NOT_PUT_IN_PLACE}{}", reason.key())
}

/// The reason that a note tells, where it is that note (`not_put_in_place_note`); none for any other text.
pub fn reason_in_note(text: &str) -> Option<Reason> {
    Reason::from_key(text.trim().strip_prefix(NOT_PUT_IN_PLACE)?.trim())
}

/// Makes the adapter of this command ready on `w`, waiting for the first install when there is none (`progress` is told how long). Anything that
/// goes wrong leaves the `npx` line.
pub fn make_ready_in(w: &Where, command: &[String], progress: &mut dyn FnMut(&Adapter, Duration)) -> Ready {
    let Some((adapter, _)) = adapter_for(command) else { return Ready::Own };
    let _starting = own::starting();
    // The person's own program that is too old for the adapter is told before anything is fetched: a copy of the adapter does not make it newer. It is no failure of an install, so
    // nothing is stamped and nothing waits for `RETRY_AFTER`: the person updates it and presses Try again.
    if let Some(failed) = own::too_old(w, &adapter) {
        return Ready::Stopped(Stopped { reason: Reason::OldProgram, failed });
    }
    match start_in(w, command) {
        Start::Direct { in_use, .. } => return Ready::Direct(in_use),
        Start::AsGiven { why: Some(why) } => return Ready::Npx { why: Some(why) },
        Start::AsGiven { why: None } => {}
    }
    if off() {
        return Ready::Npx { why: None };
    }
    // A stand-in `npx` that someone put first has no npm beside it: it runs, and nothing is installed.
    if tools_in(&w.path).is_err() {
        return Ready::Npx { why: None };
    }
    match ensure(w, &adapter, &mut |waited| progress(&adapter, waited)) {
        Ok(_) => match start_in(w, command) {
            Start::Direct { in_use, .. } => Ready::Direct(in_use),
            Start::AsGiven { why } => Ready::Npx { why },
        },
        Err(failed) => match failed.reason.filter(|reason| reason.npx_meets_it()) {
            // A cause that `npx` would meet again ends the start at once: it would ask the same registry through the same network, wait more than a minute for npm to try
            // again, and say the same or nothing. The stamp (`failed`) keeps the quiet moves of the windows from asking again for `RETRY_AFTER`; `Try again` takes it away.
            Some(reason) => {
                stamp_failure(w, &adapter, SystemTime::now(), Some(reason));
                Ready::Stopped(Stopped { reason, failed })
            }
            None => Ready::Npx { why: Some(format!("{} starts through npx: {}", adapter.display, failed.words)) },
        },
    }
}

/// Says a reason once: the same words are not said again until something else has been said (or the direct start worked and the words
/// were forgotten by `proved`).
pub fn said_once(w: &Where, adapter: &Adapter, why: &str) -> bool {
    let file = pointer(&w.home, adapter.name, "said");
    if fs::read_to_string(&file).ok().is_some_and(|text| text.trim() == why) {
        return false;
    }
    let _ = fs::create_dir_all(&w.home);
    let _ = atomic_file::write(&file, why.as_bytes(), atomic_file::PRIVATE);
    true
}

pub fn forget_said(w: &Where, adapter: &Adapter) {
    remove_pointer(&w.home, adapter.name, "said");
}

// ---------------------------------------------------------------------------------------------------------------------------------
// `cursio adapters`.

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Row {
    pub name: &'static str,
    pub package: String,
    /// The version the card pins (`Adapter::pin`), where it does: the one that is installed and never looked past.
    pub pinned: Option<String>,
    pub current: Option<String>,
    pub next: Option<String>,
    pub skipped: Option<String>,
    pub checked: Option<u64>,
    pub program: Option<String>,
    /// How many bytes the compile cache of Node holds (`COMPILE_CACHE_VAR`): one cache for all the adapters, so every row says the same number.
    pub compile_cache_bytes: u64,
}

fn version_in_folder(folder: &str, name: &str) -> String {
    folder.strip_prefix(name).and_then(|rest| rest.strip_prefix('-')).unwrap_or(folder).to_string()
}

pub fn rows(w: &Where) -> Vec<Row> {
    let compile_cache_bytes = compile_cache_size(&w.home);
    known()
        .into_iter()
        .map(|adapter| {
            let kind = |kind: &str| read_folder(&w.home, adapter.name, kind);
            let program = chosen(&w.home, &adapter).and_then(|(folder, _)| bin_of(&w.home.join(folder), &adapter.package)).map(|file| file.to_string_lossy().into_owned());
            Row {
                name: adapter.name,
                package: adapter.package.clone(),
                pinned: adapter.pin.clone(),
                current: kind("current"),
                next: kind("next"),
                skipped: kind("skip"),
                checked: fs::read_to_string(pointer(&w.home, adapter.name, "checked")).ok().and_then(|text| text.trim().parse().ok()),
                program,
                compile_cache_bytes,
            }
        })
        .collect()
}

/// The table that `cursio adapters list` prints.
pub fn table(rows: &[Row], now: SystemTime) -> String {
    let mut text = format!("{:<8} {:<40} {:<10} {:<10} {}\n", "agent", "package", "installed", "newer", "looked for a newer one");
    for row in rows {
        let version = |folder: &Option<String>| folder.as_deref().map_or("-".to_string(), |folder| version_in_folder(folder, row.name));
        let looked = match &row.pinned {
            Some(pin) => format!("pinned at {pin}, a newer one is not looked for"),
            None => row.checked.map_or("never".to_string(), |at| {
                let hours = unix_secs(now).saturating_sub(at) / 3600;
                if hours == 0 { "less than an hour ago".to_string() } else { format!("{hours} h ago") }
            }),
        };
        text.push_str(&format!("{:<8} {:<40} {:<10} {:<10} {}\n", row.name, row.package, version(&row.current), version(&row.next), looked));
    }
    if let Some(row) = rows.first() {
        text.push_str(&format!("\nNode's compile cache: {} (at most {})\n", crate::figures::size_words(row.compile_cache_bytes), crate::figures::size_words(COMPILE_CACHE_MOST)));
    }
    text
}

const USAGE: &str = "\
cursio adapters: the adapters that Claude Code, Codex and pi speak ACP through, kept on this computer

  cursio adapters list [--json]       what is installed, and the version each is pinned at
  cursio adapters install [NAME]      installs the adapter (all of them with no name), once
  cursio adapters update [NAME]       puts the pinned version in place beside the old one when it is not there: the next start takes it
                                      (a newer version is never looked for: it moves with a release of Cursio)
  cursio adapters path NAME           the file that is started (node FILE), and exit 1 where none is installed

An agent that starts its own program (omp, Gemini, Cursor Agent, OpenCode) has none. CURSIO_ADAPTERS=npx keeps the npx line.
";

fn chosen_adapters(name: Option<&String>) -> Result<Vec<Adapter>, String> {
    let all = known();
    match name {
        None => Ok(all),
        Some(name) => all.into_iter().find(|adapter| adapter.name == name.as_str()).map(|adapter| vec![adapter]).ok_or_else(|| {
            format!("cursio adapters: no adapter is called {name} (they are {})", known().iter().map(|adapter| adapter.name).collect::<Vec<_>>().join(", "))
        }),
    }
}

/// `cursio adapters ...`; the exit code.
/// The options of `cursio adapters`: `--json` and `--help`. Another one is said, and nothing is done: `install` with no name installs every
/// adapter, so `install --claude` must not be read as `install`.
pub(crate) fn options_ok(args: &[String]) -> Result<(), String> {
    crate::control::check_options("cursio adapters", args, &["--json", "--help", "-h"])
}

/// The first word that the verb of `words` has no use for: `install`, `update` and `path` take one name, and `list` and `help` none. A second name is not read, and
/// `install claude codex` would install the first and say nothing of the second. A word that is no verb is left to the match in `command`, which says so.
pub(crate) fn surplus_word<'a>(words: &[&'a String]) -> Option<&'a String> {
    let names = match words.first()?.as_str() {
        "install" | "update" | "path" => 1,
        "list" | "help" => 0,
        _ => return None,
    };
    words.get(1 + names).copied()
}

pub fn command(args: &[String]) -> i32 {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print!("{USAGE}");
        return 0;
    }
    if let Err(message) = options_ok(args) {
        eprintln!("{message}");
        return 2;
    }
    let words: Vec<&String> = args.iter().filter(|arg| !arg.starts_with("--")).collect();
    if let Some(extra) = surplus_word(&words) {
        eprintln!("cursio adapters {}: {extra} is not wanted here (`cursio adapters --help` says what each word takes)", words[0]);
        return 2;
    }
    let w = Where::here();
    let json = args.iter().any(|arg| arg == "--json");
    let (verb, name) = (words.first().map(|word| word.as_str()), words.get(1).copied());
    let say_progress = |adapter: &Adapter, what: &str| eprintln!("cursio adapters: {what} {}", adapter.display);
    match verb {
        None | Some("list") => {
            let rows = rows(&w);
            if json {
                println!("{}", serde_json::to_string_pretty(&rows).unwrap_or_default());
            } else {
                print!("{}", table(&rows, SystemTime::now()));
            }
            0
        }
        Some("install") | Some("update") => {
            let adapters = match chosen_adapters(name) {
                Ok(adapters) => adapters,
                Err(words) => {
                    eprintln!("{words}");
                    return 2;
                }
            };
            let mut code = 0;
            for adapter in adapters {
                say_progress(&adapter, if verb == Some("install") { "installing" } else { "looking for a newer" });
                let done = if verb == Some("install") {
                    ensure(&w, &adapter, &mut |_| {}).map(|folder| format!("{} is in {folder}", adapter.display))
                } else {
                    update(&w, &adapter, SystemTime::now(), true, &mut |_| {}).map(|looked| match looked {
                        Looked::Installed(folder) => format!("{}: {folder} is installed; the next start takes it", adapter.display),
                        _ => format!("{} is up to date", adapter.display),
                    })
                };
                match done {
                    Ok(line) => println!("{line}"),
                    Err(failed) => {
                        eprintln!("cursio adapters: {}: {}", adapter.display, failed.words);
                        code = 1;
                    }
                }
            }
            // The result of each install is said by now: only the first run of a new program is left, and the process does not end before it has.
            finish_warming();
            code
        }
        Some("path") => match chosen_adapters(name) {
            Ok(adapters) if name.is_some() => match rows(&w).into_iter().find(|row| row.name == adapters[0].name).and_then(|row| row.program) {
                Some(program) => {
                    println!("{program}");
                    0
                }
                None => {
                    eprintln!("cursio adapters: {} is not installed", adapters[0].display);
                    1
                }
            },
            Ok(_) => {
                eprintln!("cursio adapters path: which one? ({})", known().iter().map(|adapter| adapter.name).collect::<Vec<_>>().join(", "));
                2
            }
            Err(words) => {
                eprintln!("{words}");
                2
            }
        },
        Some("help") => {
            print!("{USAGE}");
            0
        }
        Some(other) => {
            eprintln!("cursio adapters: unknown word {other}\n\n{USAGE}");
            2
        }
    }
}

#[cfg(test)]
#[path = "adapters_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "adapters_warm_tests.rs"]
mod warm_tests;

#[cfg(test)]
#[path = "adapters_pin_tests.rs"]
mod pin_tests;

#[cfg(test)]
#[path = "adapters_words_tests.rs"]
mod words_tests;

#[cfg(test)]
#[path = "adapters_lock_tests.rs"]
mod lock_tests;

#[cfg(test)]
#[path = "adapters_reason_tests.rs"]
mod reason_tests;

#[cfg(test)]
#[path = "adapters_forget_tests.rs"]
mod forget_tests;

#[cfg(test)]
#[path = "adapters_own_tests.rs"]
mod own_tests;

#[cfg(test)]
#[path = "adapters_cache_growth_tests.rs"]
mod cache_growth_tests;

#[cfg(test)]
#[path = "adapters_gone_tests.rs"]
mod gone_tests;

#[cfg(test)]
#[path = "adapters_present_tests.rs"]
mod present_tests;

#[cfg(test)]
#[path = "adapters_sweep_tests.rs"]
mod sweep_tests;

#[cfg(test)]
#[path = "adapters_prune_tests.rs"]
mod prune_tests;

#[cfg(test)]
#[path = "adapters_launcher_path_tests.rs"]
mod launcher_path_tests;

#[cfg(test)]
#[path = "adapters_npx_cache_tests.rs"]
mod npx_cache_tests;

#[cfg(test)]
#[path = "adapters_still_tests.rs"]
mod still_tests;

#[cfg(test)]
#[path = "adapters_idle_tests.rs"]
mod idle_tests;

