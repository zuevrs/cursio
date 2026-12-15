//! The sessions that agents say they had, for the Earlier list of the sessions' panel.
//!
//! Claude Code, Codex and omp keep their sessions in files that `sessions` reads. The other agents keep theirs where
//! only they can read them, and the Agent Client Protocol has a way to ask: `session/list`. `cursio acp --list` does the
//! asking (see `acp::list`); this decides which agents are asked, keeps what they answered on disk (one small file for
//! each agent and project, so that a window shows it at once the next time), says when an answer is old enough to ask
//! again, and which of the sessions are to be shown. It starts nothing by itself: the window does, in the background,
//! when the Earlier list is shown, and when the list of tabs follows a project (`the_list_may_ask`).
//!
//! dsh says which sessions it has and gives no time for them, so the time is read off what dsh keeps (see
//! `dsh_time`); and an agent that lists many sessions that have no title is shown the newest few of them (see `shown`).

use crate::acp::{self, Listed};
use crate::agents::{self, Agent, Form};
use crate::far::{self, Far, Question};
use crate::pipe_drain::{Drain, GRACE};
use crate::sessions::Product;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long an answer is believed: an agent is asked again, for a project, no sooner than this, whatever came of the
/// last time.
pub const EVERY: Duration = Duration::from_secs(600);
/// How long an agent that is asked in the background has to answer, and how long one has that a click asked for
/// (it may have to be fetched first).
pub const WITHIN_AUTO: Duration = Duration::from_secs(30);
pub const WITHIN_CLICK: Duration = Duration::from_secs(120);
/// The most that a pane switching from an agent's own screen to its Thread waits for the agent to say which conversation the screen was in. It is a ceiling
/// and not a budget: the wait ends at the answer, or when the agent ends, and only an agent that says nothing is waited for to the end of it. It is ONE value, the
/// same in a test build as in the app (it was three seconds in the app and thirty in a test, so no test met the cut that a real `agy acp`, which
/// signs in before it answers, met at 3.1 s: his A1135b); a test that must see the wait run out says its own shorter time (`lookup_ceiling` in `workspace/forms.rs`).
pub const WITHIN_SWITCH: Duration = Duration::from_secs(20);
/// How many agents are asked at the same time.
pub const AT_ONCE: usize = 3;
/// The most that is read of what an agent printed.
const MOST_PRINTED: usize = 4 << 20;
/// The most that is read of a file that keeps an answer.
const MOST_KEPT: u64 = 1 << 20;
/// What a session is called that has no title and no agent's name to stand for it (the last resort: a session of an agent is called by the agent).
pub const UNTITLED: &str = "Untitled session";

// ---- what an agent said --------------------------------------------------------------------------

/// A session that an agent said it had.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// The agent, as the chat list calls it. It is the cache's to say, and is put in when the cache is read.
    #[serde(skip)]
    pub agent: String,
    pub id: String,
    pub cwd: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Seconds since 1970 of the last thing in it, when the agent said so in a way that was read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}

impl Said {
    /// The title the agent gave it, when it gave one.
    fn titled(&self) -> Option<&str> {
        self.title.as_deref().map(str::trim).filter(|title| !title.is_empty())
    }

    /// Whether the agent gave it no title: such a session waits behind the one row `No title (N)` in the Sessions panel and is not in the run of the list.
    pub fn is_untitled(&self) -> bool {
        self.titled().is_none()
    }

    /// What the row is called: the title; and for a session with none, the agent's own name, never a piece of its id (`design26_sessions_door` s2 and s3, his A668
    /// and A682: `Session 296319af…` read as a title said nothing, and the age and the agent that the row says beside the name tell the session apart). A session that
    /// has no agent to name it is "Untitled session".
    pub fn title_said(&self) -> String {
        match self.titled() {
            Some(title) => title.to_string(),
            None => match self.agent.trim() {
                "" => UNTITLED.to_string(),
                agent => agent.to_string(),
            },
        }
    }

    pub fn when(&self) -> Option<SystemTime> {
        self.at.map(time_of)
    }

    /// Whether the title is the one its agent gives a session that has never had a turn (`VendorAskedStore::is_placeholder`, the card's word):
    /// there is nothing in such a session to go back to.
    fn is_placeholder_of(&self, product: Option<Product>) -> bool {
        placeholder(product, self.titled())
    }

    /// The session as one of `product`, which is what going back to it in the agent's own screen is told by
    /// (`Product::resume`). It has no file here: the agent keeps it.
    pub fn past(&self, product: Product) -> crate::sessions::Past {
        crate::sessions::Past {
            product,
            id: self.id.clone(),
            // The product is known here, so the name of a session with no title is its agent's even where `agent` was not put in.
            title: self.titled().map_or_else(|| product.name().to_string(), str::to_string),
            cwd: PathBuf::from(&self.cwd),
            at: self.when().unwrap_or(UNIX_EPOCH),
            file: None,
            archived: false,
            named: false,
        }
    }
}

/// Whether `title` is what the card of `product` says its agent calls a session before anything was asked in it. An agent whose card says none
/// (every one but OpenCode: none was seen in their stored lists), or one that is not known, has no placeholder.
fn placeholder(product: Option<Product>, title: Option<&str>) -> bool {
    let (Some(store), Some(title)) = (product.and_then(|product| product.spec().asked_sessions), title) else { return false };
    store.is_placeholder(title)
}

fn said_of(listed: Listed) -> Said {
    Said {
        agent: String::new(),
        id: listed.session_id,
        cwd: listed.cwd,
        title: listed.title,
        at: listed.updated_at.as_deref().and_then(acp::seconds_of).and_then(|secs| u64::try_from(secs).ok()),
    }
}

/// What one agent answered about one project, as it is kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cache {
    pub agent: String,
    pub root: String,
    /// The computer it was asked of, when that is not this one (by the name the config gives it): what two computers say
    /// of a folder of the same name is not one answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// Seconds since 1970 when it answered.
    pub when: u64,
    pub sessions: Vec<Said>,
}

pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// The last second of the year 9999 (`9999-12-31T23:59:59Z`): the last year that a calendar of four digits has, and as far as `acp::seconds_of`
/// reads a date. A time that a file kept as more is not one that any clock made.
pub(crate) const LAST_SECOND: u64 = 253_402_300_799;

/// The moment that a file kept as seconds since 1970: none for a number that no clock holds (a file that was edited by hand or damaged:
/// `UNIX_EPOCH` plus `Duration::from_secs(u64::MAX)` panics) or that no calendar does (past the year 9999: the days of `sessions::spend` are
/// counted on a number of seconds that is made for no more). A caller that has a time of its own to go by goes by that, or shows the row without
/// a time, and never a time that was made up.
pub fn time_of_secs(secs: u64) -> Option<SystemTime> {
    if secs > LAST_SECOND {
        return None;
    }
    UNIX_EPOCH.checked_add(Duration::from_secs(secs))
}

/// `time_of_secs` where the caller wants a time at all costs: a number that is no time is 1970 itself, so that a line of the Sessions panel says
/// an odd time and the window starts.
pub fn time_of(secs: u64) -> SystemTime {
    time_of_secs(secs).unwrap_or(UNIX_EPOCH)
}

/// `time_of` for milliseconds, which is how omp and pi write the time of a message: none where the number is one that no clock or calendar
/// holds, so that a caller that has a time of its own to go by (the time its file was written) goes by that, and not by 1970. `UNIX_EPOCH`
/// plus `Duration::from_millis(18_446_744_073_709_551_615)` panics on Windows, whose clock ends in the year 30828.
pub fn time_of_millis(millis: u64) -> Option<SystemTime> {
    if millis / 1000 > LAST_SECOND {
        return None;
    }
    UNIX_EPOCH.checked_add(Duration::from_millis(millis))
}

/// Whether an agent is to be asked again: it never answered, or it did long enough ago. An answer that is dated in the
/// future (the clock was set back) is not believed.
pub fn due(cache: Option<&Cache>, now: u64) -> bool {
    match cache {
        None => true,
        Some(cache) => now >= cache.when.saturating_add(EVERY.as_secs()) || cache.when > now.saturating_add(EVERY.as_secs()),
    }
}

/// How soon an agent is asked AHEAD of a press again for the same folder (`workspace::switch_ahead`): what it said a moment ago is as good for the press as what it would say now, and an agent that is asked
/// again and again for nothing is a program started for nothing. The press itself looks at whatever was kept (`older_than_pane`).
pub const AHEAD_EVERY: Duration = Duration::from_secs(60);

/// Whether the agent `agent` is to be asked ahead of a press about `folder`: it never answered for this folder, or it did `AHEAD_EVERY` ago or longer. An answer that is dated in the future (the clock
/// was set back) is not believed.
pub fn ahead_is_due(dir: &Path, agent: &str, folder: &Path, now: u64) -> bool {
    let every = AHEAD_EVERY.as_secs();
    load(dir, None, agent, folder).is_none_or(|cache| now >= cache.when.saturating_add(every) || cache.when > now.saturating_add(every))
}

// ---- which agents are asked -----------------------------------------------------------------------

/// An agent of the chat list that can be asked which sessions it has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asker {
    /// What the chat list calls it.
    pub name: String,
    /// The command line that a pane runs for a chat with it: `"$CURSIO_BIN" acp --name "…" -- cursor-agent acp`.
    pub chat: String,
    /// What follows its `--`: the agent's own program and arguments.
    pub argv: Vec<String>,
    /// Asked only when a click says so: it is run by a package runner (`npx`), which would fetch it.
    pub on_click: bool,
}

/// Whether a program is one that fetches what it is told to run, and runs it. The engine asks it too: such a program is given longer to
/// answer `initialize` than one that is on the disk (`FETCHING_START_WITHIN` in `acp::engine`).
pub(crate) fn fetches(program: &str) -> bool {
    matches!(crate::os_paths::last_part(program), "npx" | "bunx" | "pnpx" | "uvx" | "pipx")
}

/// Whether the agent of this name keeps its sessions in files that Cursio reads itself, so that asking it adds nothing.
fn keeps_files(name: &str) -> bool {
    Product::named(name).is_some_and(Product::keeps_files)
}

/// The words of a command line that is run without a shell: quotes group, and a backslash makes the next letter plain, outside quotes; inside double quotes it does so
/// before `"`, `\`, `$` and a backtick only and is a letter before any other, as a shell reads it, so that the path of a Windows program in double quotes keeps its backslashes
/// (`"C:\Program Files\Tool\tool.exe"`, b4837). A
/// line that a shell would do more with (a variable, a pipe, a glob, a command in it) is none, and so is a quote that is
/// not shut, and a line that begins with a variable that is set for it.
fn words_of(line: &str) -> Option<Vec<String>> {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut began = false;
    let mut quote: Option<char> = None;
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') => match chars.clone().next() {
                Some(escaped @ ('"' | '\\' | '$' | '`')) => {
                    word.push(escaped);
                    chars.next();
                }
                _ => word.push('\\'),
            },
            (Some('"'), '$' | '`') => return None,
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => {
                quote = Some(ch);
                began = true;
            }
            (None, '\\') => {
                word.push(chars.next()?);
                began = true;
            }
            (None, c) if c.is_whitespace() => {
                if began {
                    words.push(std::mem::take(&mut word));
                    began = false;
                }
            }
            (None, '$' | '`' | '|' | '&' | ';' | '<' | '>' | '(' | ')' | '{' | '}' | '*' | '?' | '~' | '!' | '#') => return None,
            (None, c) => {
                word.push(c);
                began = true;
            }
        }
    }
    if quote.is_some() {
        return None;
    }
    if began {
        words.push(word);
    }
    // `FOO=1 agent` is a shell's way to set what the agent is run with.
    if words.first().is_none_or(|first| first.contains('=')) {
        return None;
    }
    Some(words)
}

/// The agents of the chat list that can be asked, given the programs that were found. An agent is one that has a form
/// that is a chat, whose program is there. Those whose sessions are in files that Cursio reads (`Product::keeps_files`: Claude Code,
/// Codex, omp, pi) are never asked, whatever runs their chat: the files say all of it, and a press on a `Load` row of one of them
/// listed only the ids that the files had not (the owner, 2026-11-07: "I do not understand why these buttons are in the Sessions
/// block"). Of the rest, one whose program a package runner fetches (a person's own `npx` or `uvx` agent) is asked only when a click
/// says so. Everything else is asked by itself, when it is time to.
pub fn askers(candidates: &[Agent], found: &HashSet<String>) -> Vec<Asker> {
    let mut askers: Vec<Asker> = Vec::new();
    for agent in candidates {
        let Some(chat) = [Some(agent.command.as_str()), agent.twin.as_deref()]
            .into_iter()
            .flatten()
            .find(|command| agents::form_of(command) == Form::Chat)
        else {
            continue;
        };
        let Some(argv) = agents::acp_command_of(chat).and_then(words_of) else { continue };
        let Some(program) = agents::needs_of(chat) else { continue };
        if !found.contains(program) || agents::lacks_own_program(agent, found) {
            continue;
        }
        // Cursor Agent and OpenCode are a `Product` too (for going back to a session in their own screen), but keep no
        // files that Cursio reads: asking is the only way to know their sessions. The four that do keep files are not asked.
        if keeps_files(&agent.name) {
            continue;
        }
        let on_click = fetches(program);
        if askers.iter().any(|known| known.name == agent.name) {
            continue;
        }
        askers.push(Asker { name: agent.name.clone(), chat: chat.to_string(), argv, on_click });
    }
    askers
}

/// Builds an [`Asker`] for a single chat command `chat` (`"$CURSIO_BIN" acp --name "…" -- <argv>`) named `name`.
pub fn asker_of(name: &str, chat: &str) -> Option<Asker> {
    let argv = agents::acp_command_of(chat).and_then(words_of)?;
    let program = agents::needs_of(chat)?;
    Some(Asker {
        name: name.to_string(),
        chat: chat.to_string(),
        argv,
        on_click: fetches(program),
    })
}

/// Whether the list of tabs may ask this agent by itself when a project comes up (his A1248f: the past sessions of dsh came in only after its Thread was started): the ones that the
/// Sessions panel asks by itself, but not Cursor Agent. Its program is the unified one and bills the person's account, so nothing starts it behind a person's back: it is asked when the
/// panel is opened or by a click, as it was.
pub fn the_list_may_ask(asker: &Asker) -> bool {
    !asker.on_click && Product::named(&asker.name) != Some(Product::Cursor)
}

// ---- what is kept -----------------------------------------------------------------------------------

/// What an agent and a project are called in a file name: the letters and digits of the agent, and a hash of both (and of
/// the computer, when it is another one), so that two that differ in what was left out do not share a file.
fn file_name(machine: Option<&str>, agent: &str, root: &Path) -> String {
    let letters: String = agent
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch.to_ascii_lowercase() } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    // What this computer kept before computers were told apart is named as it was.
    let hash = match machine {
        None => crate::sha256::hex(format!("{agent}\n{}", root.display()).as_bytes()),
        Some(machine) => crate::sha256::hex(format!("machine:{machine}\n{agent}\n{}", root.display()).as_bytes()),
    };
    format!("{}-{}.json", letters.chars().take(24).collect::<String>(), &hash[..12])
}

/// Where what an agent answered about a project is kept, in the folder of what Cursio remembers: of the computer
/// that is not this one, when `machine` names one.
pub fn cache_file(dir: &Path, machine: Option<&str>, agent: &str, root: &Path) -> PathBuf {
    dir.join("asked").join(file_name(machine, agent, root))
}

/// What was kept of an agent's answer about a project, if it was and can be read.
pub fn load(dir: &Path, machine: Option<&str>, agent: &str, root: &Path) -> Option<Cache> {
    let mut bytes = Vec::new();
    std::fs::File::open(cache_file(dir, machine, agent, root)).ok()?.take(MOST_KEPT).read_to_end(&mut bytes).ok()?;
    let mut cache: Cache = serde_json::from_slice(&bytes).ok()?;
    // A folder whose name is not text was kept as its lossy form (`keep`), which is not that folder as a path: the two are the same project.
    let same_root = Path::new(&cache.root) == root || cache.root == root.to_string_lossy();
    if cache.agent != agent || !same_root || cache.machine.as_deref() != machine {
        return None;
    }
    for session in &mut cache.sessions {
        session.agent = cache.agent.clone();
    }
    Some(cache)
}

/// How many folders up from a pane's folder are looked in for what was asked of a project: the project is the folder or one of
/// those above it, and none of them is far.
const MOST_UP: usize = 16;

/// Whether an agent said, when it was last asked, that it has the session `id` and that something was said in it: it listed it
/// with a title, which an agent makes of what was asked first. It is for the agents that keep their sessions where only they can
/// read them, where a list is all there is to go by. The one session is looked up by its id in what is kept for the folder `cwd`
/// and the folders above it (the project was asked about, and a pane may be in a folder of it): a session that was not listed, or
/// was listed with no title, or with the title its agent gives a session that was never written in (`placeholder`), is not said to have content,
/// which is what was said before there was a lookup.
pub fn has_content(dir: &Path, agent: &str, cwd: &Path, id: &str) -> bool {
    let real = crate::os_fs::canonical(cwd).ok();
    let product = Product::named(agent);
    [Some(cwd), real.as_deref()]
        .into_iter()
        .flatten()
        .flat_map(|folder| folder.ancestors().take(MOST_UP))
        .any(|root| {
            load(dir, None, agent, root)
                .is_some_and(|cache| cache.sessions.iter().any(|said| said.id == id && said.titled().is_some() && !said.is_placeholder_of(product)))
        })
}

/// Whether what is kept for `agent` in `cwd` (or a folder above it) is missing or was answered in an earlier second than
/// `program_began`, so that a Terminal -> Thread switch should ask the agent again before deciding whether a session was
/// started in that pane.
pub fn older_than_pane(dir: &Path, agent: &str, cwd: &Path, program_began: SystemTime) -> bool {
    let began_secs = program_began.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let real = crate::os_fs::canonical(cwd).ok();
    let newest = [Some(cwd), real.as_deref()]
        .into_iter()
        .flatten()
        .flat_map(|folder| folder.ancestors().take(MOST_UP))
        .filter_map(|root| load(dir, None, agent, root).map(|cache| cache.when))
        .max();
    newest.is_none_or(|when| when < began_secs)
}

/// The sessions of `product` that were kept in `dir` for `roots` (or a project folder above them), filtered by `reach`.
/// Entries with no timestamp (`at: None`) are skipped so they are never mistaken for live candidates.
pub fn sessions_in(
    product: Product,
    dir: &Path,
    roots: &[PathBuf],
    reach: crate::sessions::Reach<'_>,
) -> Vec<crate::sessions::Past> {
    let agent = product.spec().display_name;
    let mut seen: Vec<crate::sessions::Past> = Vec::new();
    for root in roots.iter().flat_map(|folder| folder.ancestors().take(MOST_UP)) {
        let Some(cache) = load(dir, None, agent, root) else { continue };
        for said in cache.sessions {
            let Some(at) = said.when() else { continue };
            if reach.only.is_some_and(|only| said.id != only) || !reach.takes(at) {
                continue;
            }
            let said_cwd = Path::new(&said.cwd);
            if said.is_placeholder_of(Some(product)) {
                continue;
            }
            if !crate::sessions::within(roots, said_cwd)
                && !crate::os_fs::canonical(said_cwd).is_ok_and(|real| crate::sessions::within(roots, &real))
            {
                continue;
            }
            let past = said.past(product);
            if let Some(existing) = seen.iter_mut().find(|existing| existing.id == past.id) {
                if past.at > existing.at {
                    *existing = past;
                }
            } else {
                seen.push(past);
                if seen.len() >= reach.files {
                    return seen;
                }
            }
        }
    }
    seen
}

/// Keeps an answer: the file is written whole and put in its place, so that one that is read meanwhile is never half, and a link at its
/// place is written where it points (`atomic_file`: two windows on a project, or a window and `cursio acp --list`, keep the same
/// answer at the same moment, each with a new file of its own). It is on the disk when it takes its place (b38): an answer that a power
/// cut leaves empty reads as "never asked", and the agent is a program that is started again. This waits for the disk because it is
/// written seldom (`EVERY`: once in ten minutes for an agent and a project, and once for a click or a switch of a pane) and never on the
/// window's own thread (`card_ask` and `lookup_switched_session` write from the background executor); a writer that is not seldom, or
/// that is on the window's thread, must not take this as its example.
pub fn save(dir: &Path, cache: &Cache) -> std::io::Result<()> {
    let file = cache_file(dir, cache.machine.as_deref(), &cache.agent, Path::new(&cache.root));
    // The titles of the sessions are the person's own words (what they first asked), so the file is theirs alone.
    crate::atomic_file::write(&file, &serde_json::to_vec(cache).map_err(std::io::Error::other)?, crate::atomic_file::PRIVATE)
}

/// Takes a session out of what was kept of an agent's answers, in the file of every project that has it: a session that the agent has deleted is not in its list any more, and what
/// was kept of the list must not bring the row back before the agent is asked again. What another computer said is not touched (the session was deleted on this one). Every file
/// is read and written whole, as `load` and `save` do, so this waits for the disk and is for the background, never for the window's own thread.
pub fn forget(dir: &Path, agent: &str, id: &str) {
    let Ok(files) = std::fs::read_dir(dir.join("asked")) else { return };
    for file in files.flatten() {
        let path = file.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let mut bytes = Vec::new();
        let Some(mut cache) = std::fs::File::open(&path)
            .ok()
            .and_then(|opened| opened.take(MOST_KEPT).read_to_end(&mut bytes).ok())
            .and_then(|_| serde_json::from_slice::<Cache>(&bytes).ok())
        else {
            continue;
        };
        if cache.agent != agent || cache.machine.is_some() || !cache.sessions.iter().any(|said| said.id == id) {
            continue;
        }
        cache.sessions.retain(|said| said.id != id);
        let _ = save(dir, &cache);
    }
}

// ---- what dsh keeps ----------------------------------------------------------------------------------

/// The chat list's name for dsh, the DeepSeek Harness.
const DSH: &str = "dsh";

pub(crate) use crate::vendors::dsh::{dsh_project_key, dsh_segment, dsh_session_has_no_turn, dsh_sessions, dsh_time, iso_of};

/// Takes out of what dsh said the sessions that nothing was said in: `session/new` writes a session folder at once, and dsh's list has it with no title
/// and no time (the canary of 2026-10-29), so a row called `Session 1f2e3d4c...` for every Thread that was opened and left would be all there is to see
/// (fix130, g5). A session whose log is not there or cannot be read stays, and no file is touched: it is only not listed.
pub(crate) fn dsh_without_empty_logs(sessions: &Path, said: &mut Vec<Said>) {
    said.retain(|session| !dsh_session_has_no_turn(sessions, &session.cwd, &session.id));
}

/// The same, for sessions as they are told over the connection to another computer.
pub(crate) fn dsh_listed_without_empty_logs(sessions: &Path, listed: &mut Vec<Listed>) {
    listed.retain(|session| !dsh_session_has_no_turn(sessions, &session.cwd, &session.session_id));
}

/// The sessions that dsh said it had, with the time of the ones it gave none for, from what it keeps in `sessions`.
fn dsh_times(sessions: &Path, said: &mut [Said]) {
    for session in said.iter_mut().filter(|session| session.at.is_none()) {
        session.at = dsh_time(sessions, &session.cwd, &session.id);
    }
}

/// The same, for sessions as they are told over the connection to another computer: the time goes where an agent that
/// knows it puts it (`updatedAt`), so that a window that is older than this reads it as it reads any.
fn dsh_listed_times(sessions: &Path, listed: &mut [Listed]) {
    for session in listed.iter_mut().filter(|session| session.updated_at.is_none()) {
        session.updated_at = dsh_time(sessions, &session.cwd, &session.session_id).map(iso_of);
    }
}

// ---- asking -------------------------------------------------------------------------------------------

/// What an agent printed on its error output, as the reason: the last line it had, cut.
fn reason_of(printed: &str) -> Option<String> {
    let line = printed.lines().map(str::trim).rfind(|line| !line.is_empty())?;
    let line = line.strip_prefix("cursio: acp --list: ").unwrap_or(line);
    Some(crate::graphemes::head(line, 200).to_string())
}

/// The command that asks: `cursio acp --list` for the folder, with the agent's own program and arguments after the
/// `--`. The program is looked for where a terminal would, which a window that was opened from the Dock does not have in
/// its own PATH, and the agent is given that PATH too, for the one that is a script of something else.
pub fn command_for(exe: &Path, root: &Path, argv: &[String]) -> Command {
    let mut argv = argv.to_vec();
    if let Some(found) = argv.first().and_then(|program| agents::find(program, &agents::search_dirs())) {
        argv[0] = found.to_string_lossy().into_owned();
    }
    let mut command = crate::os_exec::command(exe);
    command.arg("acp").arg("--list").arg("--cwd").arg(root).arg("--").args(argv);
    if let Ok(path) = std::env::join_paths(agents::search_dirs()) {
        command.env("PATH", path);
    }
    command
}

/// What a pipe that is read in the background said, as text, taken when the program has ended and not when the pipe has: a helper that the agent left running holds its
/// output open for as long as it lives, and the sessions that were printed are not to wait for it.
fn printed(pipe: Option<Drain>) -> String {
    pipe.map(|pipe| String::from_utf8_lossy(&pipe.finish(GRACE).0).into_owned()).unwrap_or_default()
}

/// Runs the command, and ends it when it takes longer than `within`: `cursio acp --list` is told to end (it ends the agent,
/// which it started in a group of its own), and what is still there a moment later is killed.
fn run_list(mut command: Command, within: Duration) -> Result<Vec<Listed>, String> {
    #[cfg(all(test, feature = "offscreen"))]
    if crate::catalogue::refused_here() {
        return Err("cannot run it: not found".to_string());
    }
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    crate::os_process::own_group(&mut command);
    let mut child = command.spawn().map_err(|error| format!("cannot run it: {}", crate::io_words::why(&error)))?;
    let pid = child.id() as crate::os_process::Pid;
    let out = child.stdout.take().map(|pipe| Drain::start(pipe, MOST_PRINTED));
    let err = child.stderr.take().map(|pipe| Drain::start(pipe, MOST_PRINTED));
    let began = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(_) => break None,
        }
        if began.elapsed() >= within {
            // Signals the program that was just started, and the group of its own that it is the head of.
            let _ = crate::os_process::terminate(pid);
            let until = Instant::now() + Duration::from_secs(2);
            while Instant::now() < until && matches!(child.try_wait(), Ok(None)) {
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = crate::os_process::kill_hard_group(pid);
            #[cfg(windows)]
            let _ = child.kill();
            let _ = child.wait();
            // What it printed is of no use now: the readers end with the pipes, and nothing waits for them.
            drop((out, err));
            return Err(format!("it did not answer in {}", crate::elapsed::span(within.as_secs())));
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    let (out, err) = (printed(out), printed(err));
    let code = status.and_then(|status| status.code());
    if code != Some(0) {
        return Err(reason_of(&err).unwrap_or_else(|| match code {
            Some(code) => format!("it ended with code {}", crate::acp::exit_words(code)),
            None => "it was ended".to_string(),
        }));
    }
    let listed: Vec<Listed> = serde_json::from_str(out.trim()).map_err(|_| "what it said is not a list of sessions".to_string())?;
    // An empty list that has a reason is not an answer: the agent could not say (it wants signing in, it cannot list).
    if listed.is_empty()
        && let Some(why) = reason_of(&err)
    {
        return Err(why);
    }
    Ok(listed)
}

fn ask_with(command: Command, within: Duration) -> Result<Vec<Said>, String> {
    run_list(command, within).map(|listed| listed.into_iter().map(said_of).collect())
}

/// Keeps what an agent said, for the project, as the answer of `machine` (none: this computer). What went wrong is the
/// error, and what was kept stays as it was.
fn keep(dir: &Path, machine: Option<&str>, root: &Path, asker: &Asker, said: Result<Vec<Said>, String>) -> Result<Cache, String> {
    let mut sessions = match said {
        Ok(sessions) => sessions,
        // An agent that has no list of sessions to ask for has none to show: an empty answer like any other, which is kept so that it is not
        // asked again for ten minutes. It is no fault of the agent, and no retry mends it (a red line for it would stand for ever).
        Err(why) if why == acp::NO_LIST => Vec::new(),
        Err(why) => return Err(why),
    };
    for session in &mut sessions {
        session.agent = asker.name.clone();
    }
    let machine = machine.map(str::to_string);
    let cache = Cache { agent: asker.name.clone(), root: root.to_string_lossy().into_owned(), machine, when: unix_now(), sessions };
    // An answer that cannot be kept is shown all the same: it is asked again the next time.
    let _ = save(dir, &cache);
    Ok(cache)
}

/// Asks the agent which sessions it has in the project, by running the command (`command_for`), and keeps what it says in
/// `dir`. What went wrong is the error, and what was kept stays as it was.
pub fn refresh(dir: &Path, command: Command, root: &Path, asker: &Asker, within: Duration) -> Result<Cache, String> {
    let began = Instant::now();
    let mut said = ask_with(command, within);
    if asker.name == DSH
        && let Ok(said) = &mut said
    {
        dsh_times(&dsh_sessions(), said);
        dsh_without_empty_logs(&dsh_sessions(), said);
    }
    with_the_screens_sessions(asker, root, &mut said, within.saturating_sub(began.elapsed()));
    keep(dir, None, root, asker, said)
}

/// What `session/list` leaves out, put into an answer that was given: Hermes lists only the sessions that a protocol run began, and the sessions that its own screen began are in the table of
/// `hermes sessions list` (`hermes_sessions.rs`). Only an answer that was given is added to, so that a failure of the protocol is shown as it was and not as a shorter list. `left` is what
/// remains of the time that the asker was given: the table is asked for after the protocol's list, and is not given more than is left (b5064).
fn with_the_screens_sessions(asker: &Asker, root: &Path, said: &mut Result<Vec<Said>, String>, left: Duration) {
    if let Ok(said) = said
        && Product::named(&asker.name) == Some(Product::Hermes)
    {
        crate::vendors::hermes_sessions::add_screen_sessions(said, &asker.argv, root, left);
    }
    // Gemini CLI has no list to ask for (`acp::NO_LIST`): its sessions are the chat files that it keeps, read for the one folder (`gemini_sessions.rs`).
    if Product::named(&asker.name) == Some(Product::Gemini) {
        crate::vendors::gemini_sessions::fill(said, root);
    }
}

/// Asks `asker.argv` directly in `root` via [`acp::list_within`] (without spawning an intermediate `cursio` process) and
/// keeps what it says in `dir`.
pub fn refresh_direct(dir: &Path, root: &Path, asker: &Asker, within: Duration) -> Result<Cache, String> {
    let began = Instant::now();
    let mut said = acp::list_within(&asker.argv, root, within)
        .map(|listed| listed.into_iter().map(said_of).collect::<Vec<_>>());
    if asker.name == DSH
        && let Ok(said) = &mut said
    {
        dsh_times(&dsh_sessions(), said);
        dsh_without_empty_logs(&dsh_sessions(), said);
    }
    with_the_screens_sessions(asker, root, &mut said, within.saturating_sub(began.elapsed()));
    keep(dir, None, root, asker, said)
}

// ---- asking on another computer ----------------------------------------------------------------------

/// What the far end is given beyond what it asked for: the time it needs to end what it started, and to say so.
const SLACK: Duration = Duration::from_secs(15);

/// An agent that a computer can be asked about, as it tells it: the name the chat list has for it, the command line that
/// one of its panes runs for a chat with it (what a session is gone back to with), and whether only a click asks it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskerTold {
    pub name: String,
    pub chat: String,
    #[serde(default)]
    pub on_click: bool,
}

/// The most agents that are taken from what a computer tells of the ones it can ask.
const MOST_ASKERS: usize = 64;

/// The agents that another computer said it can ask, as askers: only those with a chat command that is Cursio's own
/// (`cursio acp ... -- the agent`), which is what a session is gone back to with, there. The ones that keep files are not taken,
/// as they are not asked here: a Cursio of an older build there still tells them (it asked them on a click), and the window reads
/// their files over there itself.
pub fn askers_told(told: &[AskerTold]) -> Vec<Asker> {
    let mut askers: Vec<Asker> = Vec::new();
    for one in told {
        let Some(argv) = agents::acp_command_of(&one.chat).and_then(words_of) else { continue };
        if one.name.trim().is_empty() || askers.iter().any(|known| known.name == one.name) || askers.len() >= MOST_ASKERS || keeps_files(&one.name) {
            continue;
        }
        askers.push(Asker { name: one.name.clone(), chat: one.chat.clone(), argv, on_click: one.on_click });
    }
    askers
}

/// A session that another computer told of, as far as it is believed: an id that `--resume` takes, a folder that is a full
/// path, and a title that is one line. The program there made it so (it is `cursio acp --list`); one that is not that
/// program is not taken at its word.
fn believed(mut listed: Listed) -> Option<Listed> {
    if !acp::usable_id(&listed.session_id) || !crate::os_paths::is_rooted(&listed.cwd) {
        return None;
    }
    listed.title = listed.title.and_then(|title| {
        let title = crate::wire::without_turning(&title);
        let line = title.split(|ch: char| ch.is_whitespace() || ch.is_control()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
        (!line.is_empty()).then(|| crate::graphemes::head(&line, 160).to_string())
    });
    Some(listed)
}

/// Asks another computer's agent which sessions it has in the project, over the connection to that computer (it runs
/// `cursio acp --list` there, see `Place::ask`), and keeps what it says in `dir` as the answer of `machine`. `within` is
/// what the agent is given there (`WITHIN_AUTO`, or `WITHIN_CLICK` for a click). What went wrong is the error.
pub fn refresh_far(dir: &Path, machine: &str, far: &Far, root: &Path, asker: &Asker, within: Duration) -> Result<Cache, String> {
    let question = Question::AskedSessions { dir: far::text_of(root), agent: asker.name.clone(), click: within > WITHIN_AUTO };
    let said = far
        .ask_within(question, within + SLACK)
        .map_err(|why| far::explained(&why, far.host()))
        .map(|told| told.listed.into_iter().filter_map(believed).take(MOST_ANSWERED).map(said_of).collect());
    keep(dir, Some(machine), root, asker, said)
}

/// The most sessions that are taken from what a computer tells of one agent (`cursio acp --list` keeps this many).
const MOST_ANSWERED: usize = 200;

/// What a computer knows of itself, to answer for its agents: its chat list, the programs that are on it, and the Cursio
/// that does the asking (this one).
pub struct Place {
    pub candidates: Vec<Agent>,
    pub found: HashSet<String>,
    pub exe: PathBuf,
}

/// Which of the programs that the chat list needs are on this computer: where a terminal would look, and what its login
/// shell adds (version managers). The login shell is a slow thing to start, so it is asked once for as long as this runs.
fn found_here(candidates: &[Agent]) -> HashSet<String> {
    static FOUND: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    FOUND
        .get_or_init(|| {
            let programs: Vec<String> = candidates.iter().flat_map(|agent| agent.programs().into_iter().map(str::to_string).collect::<Vec<_>>()).collect();
            let words: Vec<&str> = programs.iter().map(String::as_str).collect();
            let mut found = agents::installed(&words, &agents::search_dirs());
            found.extend(agents::ask_login_shell(&programs));
            found
        })
        .clone()
}

impl Place {
    /// This computer: its own config says which agents there are, and its own path where they are.
    pub fn here() -> Place {
        let candidates = agents::candidates(&crate::config::Config::load().0);
        let found = found_here(&candidates);
        // No way is no way: the bare name `cursio` was made up here once, and a name is looked up on a PATH (`Place::command` refuses it).
        Place { candidates, found, exe: std::env::current_exe().unwrap_or_default() }
    }

    /// The command that asks an agent about `root`: this program's own, `exe`, by its way from the root. A `exe` that is only a name (or
    /// nothing: `here` has no way to say where this program is when `current_exe` fails) is not run: the system would look a name up on the
    /// PATH that the child has, and a relative entry of it is a folder of the project that the child starts in (fix114 q1).
    fn command(&self, root: &Path, argv: &[String]) -> Result<Command, String> {
        if !self.exe.is_absolute() {
            return Err("this Cursio does not know where its own program is, so it cannot ask for sessions".to_string());
        }
        Ok(command_for(&self.exe, root, argv))
    }

    /// The agents that can be asked here, as the sessions' panel of this computer would ask them.
    pub fn askers_told(&self) -> Vec<AskerTold> {
        askers(&self.candidates, &self.found)
            .into_iter()
            .map(|asker| AskerTold { name: asker.name, chat: asker.chat, on_click: asker.on_click })
            .collect()
    }

    /// What the agent of this name says it has in the folder. The agent is known by its name, from the table of this
    /// Cursio (and the config here), and never by a command that is given: a name that is not there, or whose program is
    /// not, is answered and nothing is run. The same bounds as for the agents of this computer's own card apply, and
    /// `cursio acp --list` does the asking and the sanitising. Sessions are told in the folder as it was asked about,
    /// where the agent said it through a link.
    pub fn ask(&self, dir: &str, name: &str, click: bool) -> Result<Vec<Listed>, String> {
        let root = Path::new(dir);
        if !root.is_absolute() || !root.is_dir() {
            return Err(format!("{dir} is not a folder on this computer"));
        }
        let Some(agent) = self.candidates.iter().find(|agent| agent.name == name) else {
            return Err(format!("this Cursio does not know an agent called {name}"));
        };
        let Some(asker) = askers(&self.candidates, &self.found).into_iter().find(|asker| asker.name == name) else {
            return Err(match agent.programs().into_iter().find(|program| !self.found.contains(*program)) {
                Some(program) => format!("{program}, which {name} needs, is not on this computer"),
                None => format!("{name} is not asked about its sessions on this computer"),
            });
        };
        if asker.on_click && !click {
            return Err(format!("{name} is run by a package runner, which would fetch it: it is asked when a click says so"));
        }
        let within = if click { WITHIN_CLICK } else { WITHIN_AUTO };
        let mut listed = run_list(self.command(root, &asker.argv)?, within)?;
        // Said before the folders are told as they were asked about: dsh keeps them by the folder it knows.
        if name == DSH {
            dsh_listed_times(&dsh_sessions(), &mut listed);
            dsh_listed_without_empty_logs(&dsh_sessions(), &mut listed);
        }
        if let Ok(real) = crate::os_fs::canonical(root)
            && real != root
        {
            for session in &mut listed {
                if let Ok(rest) = Path::new(&session.cwd).strip_prefix(&real) {
                    let told = if rest.as_os_str().is_empty() { root.to_path_buf() } else { root.join(rest) };
                    session.cwd = told.to_string_lossy().into_owned();
                }
            }
        }
        Ok(listed)
    }
}

// ---- showing -------------------------------------------------------------------------------------------

/// What the Earlier list shows of what the agents answered: every session, those with no title too (the list keeps those behind one row,
/// `No title (N)`, and no longer counts some of them away: `design26_sessions_door` s2).
#[derive(Debug, PartialEq, Eq)]
pub struct Shown {
    pub rows: Vec<Said>,
}

/// The sessions to show of what the agents answered: those that were in the project (or a folder of it, `roots` being how
/// the project is written), not the ones that a file told of already (`known`, by id), no session twice, the newest first,
/// and what has no time last. A session with no title is a row like the others here (the list arranges it behind `No title (N)`).
pub fn shown(caches: &[Cache], roots: &[PathBuf], known: &HashSet<&str>, most: usize) -> Shown {
    let mut all: Vec<Said> = Vec::new();
    // Where each session stands in `all`, by its agent and its id: a cache of thousands of sessions is looked through once, and not once for each of them.
    let mut place: HashMap<(&str, &str), usize> = HashMap::new();
    for cache in caches {
        let product = Product::named(&cache.agent);
        for session in &cache.sessions {
            // A session that has never had a turn (OpenCode's `New session - <time>`) has nothing to go back to, so it is no row.
            if session.is_placeholder_of(product) {
                continue;
            }
            let cwd = Path::new(&session.cwd);
            let here = roots.iter().any(|root| crate::os_fs::is_within(cwd, root))
                || crate::projects::infer_copy_root(cwd)
                    .is_some_and(|(proj, _)| roots.iter().any(|root| crate::projects::same_folder(root, &proj)));
            // What `Write for me` asked of the agent is no session of the person's: told by its words, or by the folder it was asked in.
            let one_off = session.title.as_deref().is_some_and(crate::sessions::one_off::marked) || crate::sessions::one_off::throwaway(cwd);
            if !here || one_off || known.contains(session.id.as_str()) {
                continue;
            }
            // A session that the answers list twice is one row, and it is the copy with the later time (it has the words of the later turn; a copy with a time is later than one with none).
            if let Some(&at) = place.get(&(cache.agent.as_str(), session.id.as_str())) {
                if session.at > all[at].at {
                    all[at] = Said { agent: cache.agent.clone(), ..session.clone() };
                }
                continue;
            }
            place.insert((cache.agent.as_str(), session.id.as_str()), all.len());
            all.push(Said { agent: cache.agent.clone(), ..session.clone() });
        }
    }
    all.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.agent.cmp(&b.agent)).then_with(|| a.id.cmp(&b.id)));
    all.truncate(most);
    Shown { rows: all }
}

/// The sessions that agents keeping no files of their own (`Cursor Agent`, `OpenCode`) said they had in `root`
/// (or a worktree of it), as [`crate::sessions::Past`] rows ready to resume, newest first and capped at `limit`.
pub fn earlier(dir: &Path, root: &Path, known: &HashSet<&str>, limit: usize) -> Vec<crate::sessions::Past> {
    if limit == 0 {
        return Vec::new();
    }
    let mut roots = vec![root.to_path_buf()];
    if let Ok(real) = crate::os_fs::canonical(root)
        && real != root
    {
        roots.push(real);
    }
    for copy in crate::projects::copies_of(root) {
        if let Ok(real) = crate::os_fs::canonical(&copy.root)
            && real != copy.root
            && !roots.contains(&real)
        {
            roots.push(real);
        }
        if !roots.contains(&copy.root) {
            roots.push(copy.root);
        }
    }
    let mut caches = Vec::new();
    for &product in Product::all() {
        if product.keeps_files() {
            continue;
        }
        let agent = product.name();
        for candidate in &roots {
            if let Some(cache) = load(dir, None, agent, candidate)
                && !caches.iter().any(|kept: &Cache| kept.agent == cache.agent && kept.root == cache.root)
            {
                caches.push(cache);
            }
        }
    }
    shown(&caches, &roots, known, limit)
        .rows
        .into_iter()
        .filter_map(|said| {
            let product = Product::named(&said.agent)?;
            product.resume(&said.id)?;
            Some(said.past(product))
        })
        .collect()
}

/// What is typed in a shell to go back to a session as a chat: the command that starts the agent as one, with `--resume`
/// before the `--` that its own command line follows. An id that is not what an agent writes as one is not typed.
pub fn resume_command(chat: &str, id: &str) -> Option<String> {
    if !acp::usable_id(id) {
        return None;
    }
    let (before, after) = chat.split_once(" -- ")?;
    Some(format!("{before} --resume {id} -- {after}"))
}

/// A program that stands in for the Cursio that does the asking, for the tests here and in `far`: it is given what
/// `command_for` gives, and says `script`.
#[cfg(unix)]
#[cfg(test)]
pub fn stand_in_cursio(name: &str, script: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("asked-place-{name}"));
    let path = crate::testkit::stage::executable(&dir.join("cursio"), format!("#!/bin/sh\n[ -n \"$CURSIO_WARM\" ] && exit 0\n{script}\n"));
    // It is run once, to no effect, until it runs: the first run of a program that was never run is held back by the system on
    // macOS (about 0.2 s, one program at a time over the whole Mac), and this is where a test pays it, and not the first
    // question that has a time of its own. A spawn that is refused ("text file busy") is tried again.
    for _ in 0..200 * crate::testkit::slack() {
        match Command::new(&path).env("CURSIO_WARM", "1").output() {
            Err(error) if error.raw_os_error() == Some(libc::ETXTBSY) => std::thread::sleep(Duration::from_millis(10)),
            _ => break,
        }
    }
    path
}

// ---- subagent asks surfaced on parent panes -------------------------------------------------------

/// A child pane's ask or completion event surfaced on its `parent_pane` entry so waking or answering
/// the parent is immediate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubagentAskEntry {
    pub parent_pane: u32,
    pub child_pane: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_name: Option<String>,
    pub state: crate::wire::AgentState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
    pub at: u64,
}

/// Tracks child subagent asks and wake events indexed by `parent_pane`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubagentAskStore {
    entries: Vec<SubagentAskEntry>,
}

impl SubagentAskStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a child pane transition (`Waiting` / `Done` / `Error` / `Working`) against its `parent_pane`.
    /// When the child transitions to `Waiting`, its ask is surfaced on the parent's entry; when it transitions
    /// away from `Waiting`, any stale ask for that child is cleared while recording the completion state.
    pub fn record(&mut self, wake: &crate::wire::SubagentWake, now: u64) {
        let ask = if wake.state == crate::wire::AgentState::Waiting {
            wake.ask.clone().or_else(|| wake.message.clone()).or_else(|| Some("Needs input".to_string()))
        } else {
            None
        };
        let entry = SubagentAskEntry {
            parent_pane: wake.parent_pane,
            child_pane: wake.child_pane,
            child_name: wake.child_name.clone(),
            state: wake.state,
            message: wake.message.clone(),
            ask,
            at: now,
        };
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|item| item.parent_pane == wake.parent_pane && item.child_pane == wake.child_pane)
        {
            *existing = entry;
        } else {
            if self.entries.len() >= 256 {
                let drop_ix = self
                    .entries
                    .iter()
                    .position(|item| item.state != crate::wire::AgentState::Waiting)
                    .unwrap_or(0);
                self.entries.remove(drop_ix);
            }
            self.entries.push(entry);
        }
    }

    /// Returns the first active child ask (`AgentState::Waiting`) surfaced on `parent_pane`.
    pub fn ask_for_parent(&self, parent_pane: u32) -> Option<&SubagentAskEntry> {
        self.entries
            .iter()
            .find(|item| item.parent_pane == parent_pane && item.state == crate::wire::AgentState::Waiting && item.ask.is_some())
    }

    /// Returns the question that `child_pane` waits with, whichever pane began it: the chat of the pane at the head of a family lists its
    /// panes at any depth, and a pane that was begun by a pane under the head has that one for its `parent_pane`.
    pub fn ask_of_child(&self, child_pane: u32) -> Option<&SubagentAskEntry> {
        self.entries
            .iter()
            .find(|item| item.child_pane == child_pane && item.state == crate::wire::AgentState::Waiting && item.ask.is_some())
    }

    /// Returns all recorded child wake entries for `parent_pane`.
    #[cfg(test)]
    pub fn wakes_for_parent(&self, parent_pane: u32) -> Vec<&SubagentAskEntry> {
        self.entries.iter().filter(|item| item.parent_pane == parent_pane).collect()
    }

    /// Clears all entries where `pane` is either the `parent_pane` or the `child_pane`.
    pub fn clear_pane(&mut self, pane: u32) {
        self.entries.retain(|item| item.parent_pane != pane && item.child_pane != pane);
    }
}

static SUBAGENT_ASKS: std::sync::OnceLock<std::sync::Mutex<SubagentAskStore>> = std::sync::OnceLock::new();

fn global_subagent_asks() -> &'static std::sync::Mutex<SubagentAskStore> {
    SUBAGENT_ASKS.get_or_init(|| std::sync::Mutex::new(SubagentAskStore::new()))
}

pub fn record_subagent_wake(wake: &crate::wire::SubagentWake) {
    let mut guard = global_subagent_asks().lock().unwrap_or_else(|e| e.into_inner());
    guard.record(wake, unix_now());
}

pub fn subagent_ask_for(parent_pane: u32) -> Option<String> {
    let guard = global_subagent_asks().lock().unwrap_or_else(|e| e.into_inner());
    guard.ask_for_parent(parent_pane).map(|entry| {
        let who = entry.child_name.as_deref().unwrap_or("subagent");
        let ask = entry.ask.as_deref().unwrap_or("Needs input");
        format!("pane {} ({who}): {ask}", entry.child_pane)
    })
}

/// The question that the pane `child_pane` waits with, as its parent was told of it (see `SubagentAskStore::record`): the chat roster
/// shows it beside the pane and answers it in place.
pub fn subagent_question_of(child_pane: u32) -> Option<String> {
    let guard = global_subagent_asks().lock().unwrap_or_else(|e| e.into_inner());
    guard.ask_of_child(child_pane).and_then(|entry| entry.ask.clone())
}

pub fn clear_subagent_asks_for(pane: u32) {
    let mut guard = global_subagent_asks().lock().unwrap_or_else(|e| e.into_inner());
    guard.clear_pane(pane);
}

// ---- what the caps refused ------------------------------------------------------------------------

/// How long a refusal stays on the row of the pane that was refused: long enough to be seen when the person comes back to the window,
/// short enough not to be a stale accusation. A start that goes through, or the end of the pane, takes it away at once.
pub const REFUSED_FOR: u64 = 15 * 60;
/// How many panes' refusals are kept: the oldest goes first.
const MOST_REFUSED: usize = 64;

/// The last start that the caps of `orchestration` refused for each pane, as the server worded it (`wire::Reply::Refused`): the Sessions
/// panel and the chat's roster say it on the row of the pane that asked, with the way to Settings, Agents.
#[derive(Default)]
pub struct Refusals {
    /// The pane that asked, when it was said (seconds since 1970), the words.
    entries: Vec<(u32, u64, String)>,
}

impl Refusals {
    /// Keeps what was said for `parent` in place of what was said before: a second refusal is the same news again.
    pub fn record(&mut self, parent: u32, message: &str, now: u64) {
        self.entries.retain(|(pane, ..)| *pane != parent);
        if self.entries.len() >= MOST_REFUSED {
            self.entries.remove(0);
        }
        self.entries.push((parent, now, message.to_string()));
    }

    /// What `parent` was told when it was refused last, while that is no older than `REFUSED_FOR`.
    pub fn of(&self, parent: u32, now: u64) -> Option<&str> {
        let (_, at, message) = self.entries.iter().find(|(pane, ..)| *pane == parent)?;
        (now.saturating_sub(*at) <= REFUSED_FOR).then_some(message.as_str())
    }

    /// Forgets what `pane` was told: it started something, or it is gone.
    pub fn clear(&mut self, pane: u32) {
        self.entries.retain(|(held, ..)| *held != pane);
    }
}

static REFUSALS: std::sync::OnceLock<std::sync::Mutex<Refusals>> = std::sync::OnceLock::new();

fn global_refusals() -> std::sync::MutexGuard<'static, Refusals> {
    REFUSALS.get_or_init(|| std::sync::Mutex::new(Refusals::default())).lock().unwrap_or_else(|e| e.into_inner())
}

pub fn record_refusal(parent: u32, message: &str) {
    global_refusals().record(parent, message, unix_now());
}

/// What the server said when it refused a start that `parent` asked for, while it is news.
pub fn refusal_of(parent: u32) -> Option<String> {
    global_refusals().of(parent, unix_now()).map(str::to_string)
}

pub fn clear_refusal(pane: u32) {
    global_refusals().clear(pane);
}

#[cfg(test)]
mod epoch_tests;
#[cfg(test)]
mod held_pipe_tests;
#[cfg(test)]
mod placeholder_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod hostile_more_tests;
#[cfg(test)]
mod hostile_night2_tests;
#[cfg(test)]
mod hostile_leftovers_tests;
#[cfg(test)]
mod hostile_root_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod mode_tests;
#[cfg(test)]
mod quoted_program_tests;
#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod own_program_tests;
#[cfg(test)]
mod windows_paths_tests;
#[cfg(test)]
mod hostile_fourth_tests;
#[cfg(test)]
mod same_session_twice_tests;
#[cfg(test)]
mod many_sessions_tests;
#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod forget_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn found(programs: &[&str]) -> HashSet<String> {
        programs.iter().map(|program| program.to_string()).collect()
    }

    fn names(askers: &[Asker], on_click: bool) -> Vec<&str> {
        askers.iter().filter(|asker| asker.on_click == on_click).map(|asker| asker.name.as_str()).collect()
    }

    fn said(agent: &str, id: &str, cwd: &str, at: Option<u64>) -> Said {
        Said { agent: agent.into(), id: id.into(), cwd: cwd.into(), title: None, at }
    }

    fn cache(agent: &str, when: u64, sessions: Vec<Said>) -> Cache {
        Cache { agent: agent.into(), root: "/work/app".into(), machine: None, when, sessions }
    }

    #[test]
    fn the_agents_that_are_asked_by_themselves_are_those_of_the_chat_list_that_are_there_and_have_no_files() {
        let candidates = agents::candidates(&Config::default());
        let askers = askers(&candidates, &found(&["cursor-agent", "dsh", "opencode", "omp", "claude", "codex", "gemini", "goose"]));
        // Of the chat list, there, and nothing that fetches: asked in the background.
        for name in ["Cursor Agent", "dsh", "OpenCode", "Gemini CLI", "Goose"] {
            assert!(names(&askers, false).contains(&name), "{name} is asked by itself: {askers:?}");
        }
        // omp has its files read, and claude and codex are not asked here, for they need npx, which is not there.
        for name in ["omp", "Claude Code", "Codex"] {
            assert!(!askers.iter().any(|asker| asker.name == name), "{name} is not asked: {askers:?}");
        }
        // What is not there is not asked.
        assert!(!askers.iter().any(|asker| asker.name == "Cline"));
        let cursor = askers.iter().find(|asker| asker.name == "Cursor Agent").unwrap();
        assert_eq!(cursor.argv, ["cursor-agent", "acp"]);
        assert_eq!(cursor.chat, "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- cursor-agent acp");
        // dsh is only ever a chat, and is the entry itself.
        assert_eq!(askers.iter().find(|asker| asker.name == "dsh").unwrap().argv, ["dsh", "--profile", "acp"]);
    }

    // Mended to the NEW fact of build164 s1 (the owner's A608: "I do not understand why these buttons are in the Sessions block"). The old
    // pin said the opposite: that Claude Code, Codex and pi, whose sessions Cursio reads from their files, wait for a click when `npx`
    // is found. A press on that `Load` row asked the adapter and listed only the ids that the files had not, so the row is gone: a
    // file-keeper is never an asker, whatever runs its chat, and the only `Load` row left is a person's OWN agent (the next test).
    #[test]
    fn claude_code_codex_and_pi_are_never_asked_even_when_npx_is_found() {
        let candidates = agents::candidates(&Config::default());
        for programs in [&["npx", "claude", "codex", "omp", "pi", "cursor-agent"][..], &["npx", "pi"], &["npx"], &["claude", "codex", "omp"]] {
            let asked = askers(&candidates, &found(programs));
            for name in ["Claude Code", "Codex", "pi", "omp"] {
                assert!(!asked.iter().any(|asker| asker.name == name), "{name} is read from its files and never asked, with {programs:?} found: {asked:?}");
            }
            assert!(names(&asked, true).is_empty(), "no line waits for a click, with {programs:?} found: {asked:?}");
        }
        // The agents that keep no files are asked as they were: Cursor Agent by itself.
        let asked = askers(&candidates, &found(&["npx", "claude", "codex", "omp", "cursor-agent"]));
        assert_eq!(names(&asked, false), ["Cursor Agent"], "{asked:?}");
    }

    #[test]
    fn an_agent_of_the_users_own_that_a_package_runner_fetches_is_asked_only_when_a_click_says_so() {
        let mine = |name: &str, runner: &str| Agent {
            name: name.into(),
            command: format!("\"$CURSIO_BIN\" acp --name \"{name}\" -- {runner} mine-agent"),
            listed: true,
            twin: None,
        };
        let candidates = vec![mine("Fetched", "npx"), mine("Fetched too", "uvx"), mine("Not fetched", "mine-agent")];
        let asked = askers(&candidates, &found(&["npx", "uvx", "mine-agent"]));
        assert_eq!(names(&asked, true), ["Fetched", "Fetched too"], "{asked:?}");
        assert_eq!(names(&asked, false), ["Not fetched"], "{asked:?}");
        // Without the runner there is nothing to fetch it with.
        assert!(askers(&candidates, &found(&["mine-agent"])).iter().all(|asker| asker.name == "Not fetched"));
    }

    #[test]
    fn an_agent_that_the_user_listed_is_asked_when_it_is_a_chat_that_is_there() {
        let chat = |name: &str, program: &str| Agent {
            name: name.into(),
            command: format!("\"$CURSIO_BIN\" acp --name \"{name}\" -- {program}"),
            listed: true,
            twin: None,
        };
        let candidates = vec![
            chat("Mine", "mine --acp"),
            chat("Absent", "absent --acp"),
            // Needs a shell: a variable, a pipe.
            chat("Shelly", "env HOME=$HOME shelly"),
            chat("Piped", "piped | cat"),
            // Not a chat at all.
            Agent { name: "Plain".into(), command: "plain".into(), listed: true, twin: None },
        ];
        let askers = askers(&candidates, &found(&["mine", "env", "piped", "plain"]));
        assert_eq!(askers.len(), 1, "{askers:?}");
        assert_eq!((askers[0].name.as_str(), askers[0].argv.clone()), ("Mine", vec!["mine".to_string(), "--acp".to_string()]));
    }

    #[test]
    fn a_command_line_is_words_unless_a_shell_would_do_more_with_it() {
        let words = |line: &str| words_of(line);
        assert_eq!(words("dsh --profile acp"), Some(vec!["dsh".into(), "--profile".into(), "acp".into()]));
        assert_eq!(words("  junie --acp=true "), Some(vec!["junie".into(), "--acp=true".into()]));
        assert_eq!(words("agent --name 'two words' \"and \\\"more\\\"\""), Some(vec!["agent".into(), "--name".into(), "two words".into(), "and \"more\"".into()]));
        assert_eq!(words("agent ''"), Some(vec!["agent".into(), String::new()]));
        assert_eq!(words("npx -y @agentclientprotocol/codex-acp"), Some(vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()]));
        for line in ["", "FOO=1 agent", "agent $HOME", "agent \"$HOME\"", "agent `date`", "agent | cat", "agent > file", "agent 'open", "agent *", "agent ~/x", "a && b"] {
            assert_eq!(words(line), None, "{line}");
        }
        // In single quotes a dollar is a dollar.
        assert_eq!(words("agent '$HOME'"), Some(vec!["agent".into(), "$HOME".into()]));
    }

    #[test]
    fn saves_of_one_answer_that_race_each_leave_a_whole_file_and_none_of_them_fails() {
        let dir = std::env::temp_dir().join(format!("cursio-asked-race-{}-{}", std::process::id(), unix_now()));
        let root = Path::new("/work/app");
        let kept = Cache {
            agent: "Cursor Agent".into(),
            root: "/work/app".into(),
            machine: None,
            when: 1_000,
            sessions: (0..400)
                .map(|at| Said { title: Some(format!("A session with a title that takes a while to write {at}")), ..said("", &format!("s{at}"), "/work/app", Some(500)) })
                .collect(),
        };
        // Two windows on one project, or a window and `cursio acp --list`, keep the same answer at the same moment.
        std::thread::scope(|scope| {
            for _ in 0..6 {
                scope.spawn(|| {
                    for _ in 0..60 {
                        save(&dir, &kept).expect("a save that races others");
                        assert!(load(&dir, None, "Cursor Agent", root).is_some(), "what is read meanwhile is whole");
                    }
                });
            }
        });
        assert_eq!(load(&dir, None, "Cursor Agent", root).expect("read back").sessions.len(), 400);
        assert_eq!(std::fs::read_dir(dir.join("asked")).unwrap().count(), 1, "no part is left beside the file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_session_an_agent_listed_with_a_title_has_content_and_one_it_did_not_list_or_listed_with_none_has_not() {
        let dir = std::env::temp_dir().join(format!("cursio-asked-content-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = Path::new("/work/app");
        let kept = Cache {
            agent: "Cursor Agent".into(),
            root: "/work/app".into(),
            machine: None,
            when: 1_000,
            sessions: vec![
                Said { title: Some("Fix the parser".into()), ..said("", "titled", "/work/app", Some(500)) },
                said("", "untitled", "/work/app", Some(400)),
                Said { title: Some("   ".into()), ..said("", "blank", "/work/app", None) },
            ],
        };
        assert!(!has_content(&dir, "Cursor Agent", root, "titled"), "nothing is kept yet");
        save(&dir, &kept).expect("saved");
        assert!(has_content(&dir, "Cursor Agent", root, "titled"));
        assert!(!has_content(&dir, "Cursor Agent", root, "untitled"), "listed with no title: nothing says that something was said in it");
        assert!(!has_content(&dir, "Cursor Agent", root, "blank"), "a title of spaces is none");
        assert!(!has_content(&dir, "Cursor Agent", root, "not-listed"));
        // A pane in a folder of the project finds what was asked of the project; another agent's answer and another project's are not looked at.
        assert!(has_content(&dir, "Cursor Agent", &root.join("src/deep"), "titled"));
        assert!(!has_content(&dir, "OpenCode", root, "titled"));
        assert!(!has_content(&dir, "Cursor Agent", Path::new("/work/other"), "titled"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_an_agent_answered_is_kept_one_file_for_each_agent_and_project_and_read_back() {
        let dir = std::env::temp_dir().join(format!("cursio-asked-{}-{}", std::process::id(), unix_now()));
        let root = Path::new("/work/app");
        let kept = Cache {
            agent: "Cursor Agent".into(),
            root: "/work/app".into(),
            machine: None,
            when: 1_000,
            sessions: vec![
                Said { title: Some("Fix the parser".into()), ..said("", "s1", "/work/app", Some(500)) },
                said("", "s2", "/work/app/src", None),
            ],
        };
        assert_eq!(load(&dir, None, "Cursor Agent", root), None, "nothing is kept yet");
        save(&dir, &kept).expect("saved");
        let read = load(&dir, None, "Cursor Agent", root).expect("read back");
        assert_eq!(read.when, 1_000);
        assert_eq!(read.sessions.len(), 2);
        assert!(read.sessions.iter().all(|session| session.agent == "Cursor Agent"), "the agent is put in what is read");
        assert_eq!(read.sessions[0].title.as_deref(), Some("Fix the parser"));
        assert_eq!(read.sessions[1].title, None);
        assert_eq!(read.sessions[1].at, None);
        // Another agent or another project has a file of its own.
        assert_eq!(load(&dir, None, "dsh", root), None);
        assert_eq!(load(&dir, None, "Cursor Agent", Path::new("/work/other")), None);
        assert_ne!(cache_file(&dir, None, "Cursor Agent", root), cache_file(&dir, None, "Cursor Agent", Path::new("/work/other")));
        assert_ne!(cache_file(&dir, None, "Cursor Agent", root), cache_file(&dir, None, "Cursor-Agent!", root), "names that differ only in what is left out do not meet");
        // The file is small, and one that is not what it should be is no answer.
        let file = cache_file(&dir, None, "Cursor Agent", root);
        assert!(std::fs::metadata(&file).unwrap().len() < 1000);
        std::fs::write(&file, "{ not json").unwrap();
        assert_eq!(load(&dir, None, "Cursor Agent", root), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_agent_is_asked_again_after_ten_minutes_and_not_before() {
        let kept = cache("dsh", 1_000, Vec::new());
        assert!(due(None, 1_000));
        assert!(!due(Some(&kept), 1_000));
        assert!(!due(Some(&kept), 1_599));
        assert!(due(Some(&kept), 1_600));
        assert!(due(Some(&kept), 90_000));
        // An answer that is dated far ahead of the clock is not trusted to be recent.
        assert!(due(Some(&cache("dsh", 100_000, Vec::new())), 1_000));
        assert!(!due(Some(&cache("dsh", 1_100, Vec::new())), 1_000));
    }

    #[test]
    fn what_is_shown_is_the_projects_once_the_newest_first_and_not_what_a_file_told_of() {
        let roots = vec![PathBuf::from("/work/app")];
        let caches = vec![
            cache("Cursor Agent", 1, vec![
                said("", "c-old", "/work/app", Some(100)),
                said("", "c-new", "/work/app/src", Some(300)),
                said("", "c-other", "/work/another", Some(900)),
                said("", "c-same", "/work/app", Some(250)),
                said("", "c-same", "/work/app", Some(250)),
                said("", "c-none", "/work/app", None),
            ]),
            cache("dsh", 1, vec![said("", "d-mid", "/work/app", Some(200)), said("", "c-same", "/work/app", Some(250))]),
        ];
        let known: HashSet<&str> = ["d-mid"].into_iter().collect();
        let list = shown(&caches, &roots, &known, 12).rows;
        let ids: Vec<(&str, &str)> = list.iter().map(|session| (session.agent.as_str(), session.id.as_str())).collect();
        // c-same of the other agent is the other agent's own; d-mid is a file's; c-other is another project's.
        assert_eq!(ids, [("Cursor Agent", "c-new"), ("Cursor Agent", "c-same"), ("dsh", "c-same"), ("Cursor Agent", "c-old"), ("Cursor Agent", "c-none")]);
        assert_eq!(shown(&caches, &roots, &known, 2).rows.len(), 2, "at most so many");
        assert!(shown(&[], &roots, &known, 12).rows.is_empty());
    }

    #[test]
    fn going_back_to_a_session_is_the_chat_command_with_the_session_before_the_agents_own_words() {
        let chat = "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- cursor-agent acp";
        assert_eq!(
            resume_command(chat, "abc-123_x.y:z").as_deref(),
            Some("\"$CURSIO_BIN\" acp --name \"Cursor Agent\" --resume abc-123_x.y:z -- cursor-agent acp")
        );
        // What the user wrote of it stays.
        assert_eq!(
            resume_command("\"$CURSIO_BIN\" acp --approve read -- mine --acp -- x", "s1").as_deref(),
            Some("\"$CURSIO_BIN\" acp --approve read --resume s1 -- mine --acp -- x")
        );
        // An id that is typed in a shell is what an agent wrote and nothing that a shell would take for more.
        for id in ["", "a b", "a;b", "$(x)", "a/b", "'"] {
            assert_eq!(resume_command(chat, id), None, "{id}");
        }
        assert_eq!(resume_command("cursor-agent acp", "s1"), None, "that is no chat command");
    }

    #[test]
    fn a_session_that_cursor_agent_or_opencode_said_is_gone_back_to_in_their_screen_by_the_id_they_said_and_in_the_folder_it_was_in() {
        let said = Said {
            agent: "Cursor Agent".into(),
            id: "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44".into(),
            cwd: "/work/app".into(),
            title: Some("Fix the build".into()),
            at: Some(1_700_000_000),
        };
        let past = said.past(Product::named(&said.agent).unwrap());
        assert_eq!((past.product, past.id.as_str(), past.cwd.as_path(), past.title.as_str()), (Product::Cursor, "5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44", Path::new("/work/app"), "Fix the build"));
        assert_eq!(past.at, UNIX_EPOCH + Duration::from_secs(1_700_000_000));
        assert_eq!(past.file, None, "the agent keeps it");
        assert_eq!(past.product.resume(&past.id).as_deref(), Some("cursor-agent --resume 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44"));
        // With no time and no title it is called by its agent (mended by `design26_sessions_door` s3: it was `Untitled session`), and has the beginning of time: it sorts last.
        let bare = Said { title: None, at: None, agent: "OpenCode".into(), id: "ses_1".into(), ..said.clone() };
        let past = bare.past(Product::OpenCode);
        assert_eq!((past.title.as_str(), past.at), (Product::OpenCode.name(), UNIX_EPOCH));
        assert_eq!(past.product.resume(&past.id).as_deref(), Some("opencode --session ses_1"));
    }

    #[test]
    fn cursor_agent_and_opencode_are_asked_for_their_sessions_though_they_are_a_product_and_the_ones_that_keep_files_are_not() {
        let candidates = agents::candidates(&Config::default());
        let askers = askers(&candidates, &found(&["cursor-agent", "opencode", "omp", "claude", "codex", "pi", "npx"]));
        // The ones that keep files are read from them, so they are not asked at all (mended to the new fact of build164 s1: the
        // adapters that `npx` fetches were asked on a click, and are not); the two that do not are asked by themselves.
        assert!(names(&askers, true).is_empty(), "no line waits for a click: {askers:?}");
        let by_themselves = names(&askers, false);
        assert!(by_themselves.contains(&"Cursor Agent") && by_themselves.contains(&"OpenCode"), "{by_themselves:?}");
        assert!(["omp", "Claude Code", "Codex", "pi"].iter().all(|name| !by_themselves.contains(name)), "{by_themselves:?}");
        for name in ["Cursor Agent", "OpenCode"] {
            let asker = askers.iter().find(|asker| asker.name == name).unwrap_or_else(|| panic!("{name} is asked"));
            assert!(!asker.on_click, "{name}: its program is its own, nothing is fetched");
            // The chat that its rows go back to is the one that `Product` says.
            let product = Product::named(name).unwrap();
            assert_eq!(Some(asker.chat.as_str()), product.chat(None).as_deref(), "{name}");
            assert_eq!(resume_command(&asker.chat, "s-1"), product.resume_as_chat("s-1"), "{name}");
        }
        assert!(askers.iter().all(|asker| asker.name != "omp"), "omp is read from its files");
    }

    /// A command that says what a real run says, without a real one.
    #[cfg(unix)]
    fn says(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.arg("-c").arg(script);
        command
    }

    /// `says` for a test of both systems: on a Unix the shell that runs `script`, and on Windows the batch file of the lines `windows`, staged in a folder of its own.
    fn says_for(script: &str, windows: &str) -> Command {
        #[cfg(unix)]
        {
            let _ = windows;
            says(script)
        }
        #[cfg(windows)]
        {
            let _ = script;
            crate::os_exec::command(crate::testkit::stage_windows::batch(&crate::testkit::scratch::fresh("asked-says"), "says", windows))
        }
    }

    /// `stand_in_cursio` for a test of both systems: on a Unix the script that it stages (and runs once, for the first run that a Mac holds back), and on Windows a batch file `cursio.cmd`
    /// of the lines `windows`, which has no such first run.
    fn stand_in_cursio_for(name: &str, script: &str, windows: &str) -> PathBuf {
        #[cfg(unix)]
        {
            let _ = windows;
            stand_in_cursio(name, script)
        }
        #[cfg(windows)]
        {
            let _ = script;
            crate::testkit::stage_windows::batch(&crate::testkit::scratch::fresh(&format!("asked-place-{name}")), "cursio", windows)
        }
    }

    /// Makes `link` lead to the folder `real`: a symbolic link on a Unix, and on Windows what `link_folder` makes (a junction, where the person has no right to a symbolic link).
    fn linked(real: &Path, link: &Path) {
        #[cfg(unix)]
        crate::os_fs::symlink(real, link).unwrap();
        #[cfg(windows)]
        crate::os_fs::link_folder(real, link).unwrap();
    }

    #[test]
    fn the_answer_of_a_run_is_the_sessions_it_printed_and_a_reason_is_what_it_said_on_the_error_output() {
        let two = r#"echo '[{"sessionId":"s1","cwd":"/work/app","title":"Fix it","updatedAt":"2025-10-29T14:22:15Z","resume":"session/load"},{"sessionId":"s2","cwd":"/work/app","resume":"session/resume"}]'"#;
        let two_windows = r#"echo [{"sessionId":"s1","cwd":"/work/app","title":"Fix it","updatedAt":"2025-10-29T14:22:15Z","resume":"session/load"},{"sessionId":"s2","cwd":"/work/app","resume":"session/resume"}]"#;
        let list = ask_with(says_for(two, two_windows), Duration::from_secs(20)).expect("an answer");
        assert_eq!(list.len(), 2);
        assert_eq!((list[0].id.as_str(), list[0].title.as_deref(), list[0].at), ("s1", Some("Fix it"), Some(1_761_747_735)));
        assert_eq!((list[1].title.clone(), list[1].at), (None, None));
        assert_eq!(list[1].title_said(), UNTITLED, "an answer read here has no agent yet, which the cache says: the last resort");

        // Nothing, and nothing to say of why: the agent has no sessions there, and that is an answer.
        assert_eq!(ask_with(says_for("echo '[]'", "echo []"), Duration::from_secs(20)), Ok(Vec::new()));
        // Nothing, for a reason (what is said on the error output): not an answer.
        let wants = ask_with(
            says_for(
                "echo '[]'; echo 'cursio: acp --list: it wants you signed in: Authentication required' >&2",
                "echo []\n>&2 echo cursio: acp --list: it wants you signed in: Authentication required",
            ),
            Duration::from_secs(20),
        );
        assert_eq!(wants, Err("it wants you signed in: Authentication required".to_string()));
        // Sessions, and something said besides, are sessions.
        assert_eq!(ask_with(says_for(&format!("{two}; echo noise >&2"), &format!("{two_windows}\n>&2 echo noise")), Duration::from_secs(20)).expect("an answer").len(), 2);
        // The program ended badly, or said what is no list.
        assert_eq!(
            ask_with(says_for("echo 'cursio: acp: cannot run x: not found' >&2; exit 127", ">&2 echo cursio: acp: cannot run x: not found\nexit /b 127"), Duration::from_secs(20)),
            Err("cursio: acp: cannot run x: not found".to_string())
        );
        assert_eq!(ask_with(says_for("exit 3", "exit /b 3"), Duration::from_secs(20)), Err("it ended with code 3".to_string()));
        assert!(ask_with(says_for("echo hello", "echo hello"), Duration::from_secs(20)).unwrap_err().contains("not a list"));
        assert!(ask_with(Command::new("/nonexistent/cursio"), Duration::from_secs(20)).unwrap_err().contains("cannot run"));
        // The cause is said in words, not as the system's `No such file or directory (os error 2)`.
        assert_eq!(ask_with(Command::new("/nonexistent/cursio"), Duration::from_secs(20)), Err("cannot run it: it is not there".to_string()));
    }

    /// A program that Windows itself ended is told with its status in hex and in words, as every other line of a program's end says it (`acp::exit_words`), and not as `-1073741515`.
    #[cfg(windows)]
    #[test]
    fn a_run_that_windows_ended_is_told_with_its_status_in_words() {
        // 0xC0000135: a library that the program needs was not found.
        assert_eq!(ask_with(says_for("", "exit /b -1073741515"), Duration::from_secs(20)), Err("it ended with code 0xC0000135, a library it needs was not found".to_string()));
    }

    #[test]
    fn a_run_that_takes_too_long_is_ended_and_what_it_started_with_it() {
        let began = Instant::now();
        // The shell is the program, and the sleep is what it started: both are of the group that is ended.
        let answer = ask_with(says_for("sleep 60 & wait", "ping -n 61 127.0.0.1 >nul"), Duration::from_secs(1));
        assert_eq!(answer, Err("it did not answer in 1s".to_string()));
        assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(60)), "it was waited for: {:?}", began.elapsed());
    }

    #[test]
    fn the_answer_is_kept_and_what_was_kept_stays_when_it_is_not_given() {
        let dir = std::env::temp_dir().join(format!("cursio-asked-refresh-{}-{}", std::process::id(), unix_now()));
        let root = Path::new("/work/app");
        let asker = Asker { name: "Fake".into(), chat: String::new(), argv: vec!["fake".into()], on_click: false };
        let said_one = r#"echo '[{"sessionId":"new","cwd":"/work/app","title":"Newer","updatedAt":"2025-10-29T14:22:15Z","resume":"session/load"}]'"#;
        let said_one_windows = r#"echo [{"sessionId":"new","cwd":"/work/app","title":"Newer","updatedAt":"2025-10-29T14:22:15Z","resume":"session/load"}]"#;
        let before = unix_now();
        let answered = refresh(&dir, says_for(said_one, said_one_windows), root, &asker, Duration::from_secs(20)).expect("an answer");
        assert!(answered.when >= before);
        assert_eq!((answered.agent.as_str(), answered.root.as_str()), ("Fake", "/work/app"));
        assert_eq!(answered.sessions.len(), 1);
        assert_eq!(answered.sessions[0].agent, "Fake");
        // It is kept: what is read back is what was answered.
        assert_eq!(load(&dir, None, "Fake", root), Some(answered.clone()));
        // Asked again, and it cannot say: the error is told, and the file is as it was.
        let failed = refresh(
            &dir,
            says_for("echo '[]'; echo 'cursio: acp --list: it wants you signed in' >&2", "echo []\n>&2 echo cursio: acp --list: it wants you signed in"),
            root,
            &asker,
            Duration::from_secs(20),
        );
        assert_eq!(failed, Err("it wants you signed in".to_string()));
        assert_eq!(load(&dir, None, "Fake", root), Some(answered.clone()));
        // Asked again, and there are none: that is the answer, and it is kept.
        let none = refresh(&dir, says_for("echo '[]'", "echo []"), root, &asker, Duration::from_secs(20)).expect("an answer");
        assert!(none.sessions.is_empty());
        assert!(load(&dir, None, "Fake", root).expect("kept").sessions.is_empty());
        // The command that asks is `cursio acp --list` for the folder, with the agent's words after the `--`.
        let command = command_for(Path::new("/opt/cursio"), root, &["fake".to_string(), "--acp".to_string()]);
        let words: Vec<String> = command.get_args().map(|word| word.to_string_lossy().into_owned()).collect();
        assert_eq!(words, ["acp", "--list", "--cwd", "/work/app", "--", "fake", "--acp"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_agent_with_no_session_list_is_an_empty_answer_not_a_failure() {
        let dir = std::env::temp_dir().join(format!("cursio-asked-nolist-{}-{}", std::process::id(), unix_now()));
        let root = Path::new("/work/app");
        let asker = Asker { name: "Grok".into(), chat: String::new(), argv: vec!["grok".into()], on_click: false };
        // What `cursio acp --list` prints for an agent that says in `initialize` that it has no `sessionCapabilities.list`: an empty list,
        // and the reason on the error output. It is nothing wrong with the agent, so the panel has no `Couldn't load` line to draw for it.
        let nothing = "echo '[]'; echo 'cursio: acp --list: this agent does not list its sessions (it has no sessionCapabilities.list)' >&2";
        let nothing_windows = "echo []\n>&2 echo cursio: acp --list: this agent does not list its sessions (it has no sessionCapabilities.list)";
        let answered = refresh(&dir, says_for(nothing, nothing_windows), root, &asker, Duration::from_secs(20)).expect("an answer, and not a failure");
        assert!(answered.sessions.is_empty());
        // It is kept as the answer, as any other that has none: it is not asked again until the answer is old (`due`).
        assert_eq!(load(&dir, None, "Grok", root), Some(answered.clone()));
        assert!(!due(Some(&answered), answered.when + 60));
        // A reason that is something wrong still is a failure, and it keeps nothing new.
        let wants = refresh(
            &dir,
            says_for(
                "echo '[]'; echo 'cursio: acp --list: it wants you signed in: Authentication required' >&2",
                "echo []\n>&2 echo cursio: acp --list: it wants you signed in: Authentication required",
            ),
            root,
            &asker,
            Duration::from_secs(20),
        );
        assert_eq!(wants, Err("it wants you signed in: Authentication required".to_string()));
        assert_eq!(load(&dir, None, "Grok", root), Some(answered));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_another_computer_answered_is_kept_under_its_own_name_and_never_meets_this_ones() {
        let dir = std::env::temp_dir().join(format!("cursio-asked-machine-{}-{}", std::process::id(), unix_now()));
        let root = Path::new("/work/app");
        let theirs = Cache {
            machine: Some("macmini".into()),
            sessions: vec![Said { title: Some("Theirs".into()), ..said("", "m1", "/work/app", Some(500)) }],
            ..cache("Cursor Agent", 1_000, Vec::new())
        };
        let ours = Cache { sessions: vec![said("", "o1", "/work/app", Some(900))], ..cache("Cursor Agent", 2_000, Vec::new()) };
        save(&dir, &theirs).expect("saved");
        save(&dir, &ours).expect("saved");
        // The same agent and the same folder, and three files that never meet.
        let read_theirs = load(&dir, Some("macmini"), "Cursor Agent", root).expect("theirs");
        assert_eq!((read_theirs.when, read_theirs.sessions[0].id.as_str()), (1_000, "m1"));
        assert_eq!(read_theirs.machine.as_deref(), Some("macmini"));
        let read_ours = load(&dir, None, "Cursor Agent", root).expect("ours");
        assert_eq!((read_ours.when, read_ours.sessions[0].id.as_str(), read_ours.machine), (2_000, "o1", None));
        assert_eq!(load(&dir, Some("other"), "Cursor Agent", root), None, "another computer has said nothing");
        let files = [
            cache_file(&dir, None, "Cursor Agent", root),
            cache_file(&dir, Some("macmini"), "Cursor Agent", root),
            cache_file(&dir, Some("other"), "Cursor Agent", root),
        ];
        assert!(files[0] != files[1] && files[1] != files[2] && files[0] != files[2], "{files:?}");
        // What this computer kept before it was told apart from the others is still found where it was.
        let before = crate::sha256::hex("Cursor Agent\n/work/app".as_bytes());
        assert!(files[0].to_string_lossy().ends_with(&format!("cursor-agent-{}.json", &before[..12])), "{:?}", files[0]);
        // A file of one computer that is put in the place of another's is not believed.
        std::fs::copy(&files[1], &files[2]).unwrap();
        assert_eq!(load(&dir, Some("other"), "Cursor Agent", root), None);
        std::fs::copy(&files[1], &files[0]).unwrap();
        assert_eq!(load(&dir, None, "Cursor Agent", root), None);
        // How old each is, is its own: this one is due, the other is not.
        assert!(due(load(&dir, Some("macmini"), "Cursor Agent", root).as_ref(), 1_000 + EVERY.as_secs()));
        assert!(!due(Some(&Cache { machine: Some("macmini".into()), ..cache("Cursor Agent", 1_000, Vec::new()) }), 1_000 + EVERY.as_secs() - 1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    const TWO: &str = r#"echo '[{"sessionId":"s1","cwd":"@ROOT@","title":"Fix it","updatedAt":"2025-10-29T14:22:15Z","resume":"session/load"},{"sessionId":"s2","cwd":"@ROOT@/src","resume":"session/resume"}]'"#;

    /// `TWO` for a batch file. A folder of Windows is written in a JSON text with its backslashes doubled (`ROOT` is the place as a person writes it).
    const TWO_WINDOWS: &str = r#"echo [{"sessionId":"s1","cwd":"@ROOT@","title":"Fix it","updatedAt":"2025-10-29T14:22:15Z","resume":"session/load"},{"sessionId":"s2","cwd":"@ROOT@/src","resume":"session/resume"}]"#;

    /// What `TWO` and `TWO_WINDOWS` say of the folder `root`: the same, on a system whose folders have no backslash.
    fn in_json(root: &str) -> String {
        root.replace('\\', "\\\\")
    }

    fn place(programs: &[&str], exe: PathBuf) -> Place {
        Place { candidates: agents::candidates(&Config::default()), found: found(programs), exe }
    }

    #[test]
    fn a_computer_asked_about_an_agent_knows_it_by_name_and_runs_nothing_for_what_is_not_there() {
        let folder = crate::os_fs::canonical(std::env::temp_dir()).unwrap();
        let root = folder.to_string_lossy().into_owned();
        let ran = std::env::temp_dir().join(format!("cursio-asked-ran-{}", std::process::id()));
        let _ = std::fs::remove_file(&ran);
        // A Cursio that notes that it was run at all.
        let noting = stand_in_cursio_for("noting", &format!("echo run >> {}; echo '[]'", ran.display()), &format!(">> \"{}\" echo run\necho []", ran.display()));
        let mut here = place(&["cursor-agent", "npx", "claude"], noting);
        // One agent of a person's own that a package runner fetches: the only kind that is asked on a click now.
        here.candidates.push(Agent { name: "Fetched".into(), command: "\"$CURSIO_BIN\" acp --name \"Fetched\" -- npx fetched-agent".into(), listed: true, twin: None });
        let told = here.askers_told();
        let names: Vec<&str> = told.iter().map(|one| one.name.as_str()).collect();
        // Mended to the new fact of build164 s1: Claude Code and Codex keep files that are read, so a Computer does not tell them.
        assert_eq!(names, ["Cursor Agent", "Fetched"], "{told:?}");
        assert!(told.iter().filter(|one| one.on_click).map(|one| one.name.as_str()).eq(["Fetched"]), "{told:?}");
        assert_eq!(told[0].chat, "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- cursor-agent acp");
        // A name that is in no table is no agent; one that is, and whose program is not there, is not run either.
        let unknown = here.ask(&root, "Nobody", false).unwrap_err();
        assert!(unknown.contains("does not know an agent called Nobody"), "{unknown}");
        let missing = here.ask(&root, "dsh", false).unwrap_err();
        assert!(missing.contains("dsh, which dsh needs, is not on this computer"), "{missing}");
        // A folder is a full path of a folder that is there.
        assert!(here.ask("relative/dir", "Cursor Agent", false).unwrap_err().contains("is not a folder"));
        assert!(here.ask("/no/such/folder/anywhere", "Cursor Agent", false).unwrap_err().contains("is not a folder"));
        // What a package runner would fetch is for a click to ask.
        let fetched = here.ask(&root, "Fetched", false).unwrap_err();
        assert!(fetched.contains("package runner") && fetched.contains("click"), "{fetched}");
        // An agent whose files are read is not asked at all, by a click either.
        let files = here.ask(&root, "Claude Code", true).unwrap_err();
        assert!(files.contains("is not asked about its sessions on this computer"), "{files}");
        assert!(!ran.exists(), "nothing was run for any of them");
        // A name that is a command is not a name.
        assert!(here.ask(&root, "cursor-agent acp; touch /tmp/x", false).is_err());
        assert!(!ran.exists());
        // The one that is there is run, once, and has none to tell: that is an answer.
        assert_eq!(here.ask(&root, "Cursor Agent", false), Ok(Vec::new()));
        assert_eq!(std::fs::read_to_string(&ran).unwrap().lines().count(), 1);
        let _ = std::fs::remove_file(&ran);
    }

    #[test]
    fn a_computer_tells_the_sessions_the_agent_listed_and_why_when_there_are_none_or_it_is_not_a_list() {
        let folder = crate::os_fs::canonical(std::env::temp_dir()).unwrap();
        let root = folder.to_string_lossy().into_owned();
        let two = stand_in_cursio_for("two", &TWO.replace("@ROOT@", &root), &TWO_WINDOWS.replace("@ROOT@", &in_json(&root)));
        let told = place(&["cursor-agent"], two).ask(&root, "Cursor Agent", false).expect("two sessions");
        assert_eq!(told.len(), 2);
        assert_eq!((told[0].session_id.as_str(), told[0].title.as_deref(), told[0].resume.as_str()), ("s1", Some("Fix it"), "session/load"));
        assert_eq!((told[1].cwd.as_str(), told[1].title.clone()), (format!("{root}/src").as_str(), None));
        // What is not a list, and what ended badly, and what is no answer for a reason, say so.
        let garbage = place(&["cursor-agent"], stand_in_cursio_for("garbage", "echo 'Welcome! I am an agent.'", "echo Welcome! I am an agent."));
        assert!(garbage.ask(&root, "Cursor Agent", false).unwrap_err().contains("not a list of sessions"));
        let broke = place(
            &["cursor-agent"],
            stand_in_cursio_for("broke", "echo 'cursio: acp: cannot run cursor-agent: not found' >&2; exit 127", ">&2 echo cursio: acp: cannot run cursor-agent: not found\nexit /b 127"),
        );
        assert_eq!(broke.ask(&root, "Cursor Agent", false), Err("cursio: acp: cannot run cursor-agent: not found".to_string()));
        let wants = place(
            &["cursor-agent"],
            stand_in_cursio_for(
                "wants",
                "echo '[]'; echo 'cursio: acp --list: it wants you signed in: Authentication required' >&2",
                "echo []\n>&2 echo cursio: acp --list: it wants you signed in: Authentication required",
            ),
        );
        assert_eq!(wants.ask(&root, "Cursor Agent", false), Err("it wants you signed in: Authentication required".to_string()));
        // A click runs the agent that a package runner fetches, as it is asked to (a person's own: Claude Code is read from its files).
        let mut fetched = place(&["npx", "claude"], stand_in_cursio_for("fetched", &TWO.replace("@ROOT@", &root), &TWO_WINDOWS.replace("@ROOT@", &in_json(&root))));
        fetched.candidates.push(Agent { name: "Fetched".into(), command: "\"$CURSIO_BIN\" acp --name \"Fetched\" -- npx fetched-agent".into(), listed: true, twin: None });
        assert_eq!(fetched.ask(&root, "Fetched", true).expect("by a click").len(), 2);
    }

    #[test]
    fn a_session_that_the_agent_said_in_a_folder_through_a_link_is_told_in_the_folder_that_was_asked_about() {
        let real = crate::os_fs::canonical(std::env::temp_dir()).unwrap().join(format!("cursio-asked-real-{}", std::process::id()));
        let link = crate::os_fs::canonical(std::env::temp_dir()).unwrap().join(format!("cursio-asked-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&real);
        let _ = std::fs::remove_file(&link);
        std::fs::create_dir_all(real.join("src")).unwrap();
        linked(&real, &link);
        let said = stand_in_cursio_for("linked", &TWO.replace("@ROOT@", &real.to_string_lossy()), &TWO_WINDOWS.replace("@ROOT@", &in_json(&real.to_string_lossy())));
        let told = place(&["cursor-agent"], said).ask(&link.to_string_lossy(), "Cursor Agent", false).expect("two sessions");
        let cwds: Vec<&str> = told.iter().map(|one| one.cwd.as_str()).collect();
        assert_eq!(cwds, [link.to_string_lossy().as_ref(), link.join("src").to_string_lossy().as_ref()]);
        let _ = std::fs::remove_file(&link);
        // A junction is a folder that is taken away as one, and what it led to is taken away after it.
        #[cfg(windows)]
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&real);
    }

    #[test]
    fn the_agents_that_a_computer_said_it_can_ask_are_taken_when_their_chat_command_is_cursios_own() {
        let one = |name: &str, chat: &str, on_click: bool| AskerTold { name: name.into(), chat: chat.into(), on_click };
        let told = vec![
            one("Cursor Agent", "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- cursor-agent acp", false),
            one("Fetched", "\"$CURSIO_BIN\" acp --name \"Fetched\" -- npx fetched-agent", true),
            // An older Cursio there still tells the agents that keep files (it asked them on a click): they are not taken, as they are
            // not asked here (mended to the new fact of build164 s1; the window reads their files over there itself).
            one("Codex", "\"$CURSIO_BIN\" acp --name \"Codex\" -- npx -y @agentclientprotocol/codex-acp", true),
            one("Claude Code", "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y @agentclientprotocol/claude-agent-acp", true),
            // Twice, nothing, and a command that is not Cursio's chat at all: not taken.
            one("Cursor Agent", "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- cursor-agent acp", false),
            one("", "\"$CURSIO_BIN\" acp -- x", false),
            one("Evil", "rm -rf ~", false),
            one("Shelly", "\"$CURSIO_BIN\" acp --name \"Shelly\" -- shelly | cat", false),
        ];
        let askers = askers_told(&told);
        let names: Vec<(&str, bool)> = askers.iter().map(|asker| (asker.name.as_str(), asker.on_click)).collect();
        assert_eq!(names, [("Cursor Agent", false), ("Fetched", true)]);
        assert_eq!(askers[0].argv, ["cursor-agent", "acp"]);
        assert_eq!(resume_command(&askers[0].chat, "abc-1").as_deref(), Some("\"$CURSIO_BIN\" acp --name \"Cursor Agent\" --resume abc-1 -- cursor-agent acp"));
    }

    #[test]
    fn what_a_computer_tells_of_a_session_is_believed_as_far_as_it_could_be_resumed_and_shown() {
        let listed = |id: &str, cwd: &str, title: Option<&str>| Listed {
            session_id: id.into(),
            cwd: cwd.into(),
            title: title.map(str::to_string),
            updated_at: None,
            resume: "session/load".into(),
        };
        assert!(believed(listed("a b", "/work/app", None)).is_none(), "an id that --resume would not take");
        assert!(believed(listed("$(x)", "/work/app", None)).is_none());
        assert!(believed(listed("s1", "work/app", None)).is_none(), "a folder that is no full path");
        assert_eq!(believed(listed("s1", "/work/app", Some("  two\nlines\u{7}here  "))).unwrap().title.as_deref(), Some("two lines here"));
        assert_eq!(believed(listed("s1", "/work/app", Some(" \n "))).unwrap().title, None);
        let long = "x".repeat(500);
        assert_eq!(believed(listed("s1", "/work/app", Some(&long))).unwrap().title.map(|title| title.chars().count()), Some(160));
    }

    // ---- dsh: its sessions have a time from what it keeps, and a name when they have no title ----------------

    #[test]
    fn a_project_and_a_session_are_named_the_way_dsh_names_its_folders() {
        assert_eq!(dsh_project_key("/Users/me/Projects/app"), "--Users-me-Projects-app--");
        // A run of separators is one, and so is a drive's colon.
        assert_eq!(dsh_project_key("//a\\b:c"), "--a-b-c--");
        // Anything else is written as what it is in UTF-16: a space, a tilde, a letter with an accent, a face.
        assert_eq!(dsh_project_key("/a b/~/\u{e9}"), "--a~0020b-~007E-~00E9--");
        assert_eq!(dsh_project_key("/x/\u{1F600}"), "--x-~D83D~DE00--");
        // Nothing but separators is the root, and the key is bounded.
        assert_eq!(dsh_project_key("/"), "--root--");
        assert_eq!(dsh_project_key("/-/"), "--root--");
        assert_eq!(dsh_project_key(&format!("/{}", "a".repeat(400))), format!("--{}--", "a".repeat(251)));
        // A session is one segment: what could climb out of a folder is written out.
        assert_eq!(dsh_segment("1f2e3d4c-5a6b-7c8d-9e0f-aabbccddeeff"), "1f2e3d4c-5a6b-7c8d-9e0f-aabbccddeeff");
        assert_eq!(dsh_segment("a.b_c"), "a.b_c");
        assert_eq!(dsh_segment("a/b"), "a~002Fb");
        assert_eq!(dsh_segment("../x"), "..~002Fx");
        assert_eq!((dsh_segment("."), dsh_segment("..")), ("~002E".to_string(), "~002E~002E".to_string()));
    }

    fn set_time(path: &Path, secs: u64) {
        crate::os_fs::set_modified(path, UNIX_EPOCH + Duration::from_secs(secs)).unwrap();
    }

    /// A folder of what dsh keeps, as a test makes one: `sessions/<project>/` with the sessions it is given, as
    /// (name, whether it is a folder with a log in it, the time of the log, the time of the folder).
    fn dsh_store(name: &str, project: &str, sessions: &[(&str, bool, u64, u64)]) -> PathBuf {
        let home = std::env::temp_dir().join(format!("cursio-dsh-store-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let folder = home.join(dsh_project_key(project));
        std::fs::create_dir_all(&folder).unwrap();
        for (session, is_folder, log, own) in sessions {
            let entry = folder.join(dsh_segment(session));
            if *is_folder {
                std::fs::create_dir_all(&entry).unwrap();
                std::fs::write(entry.join("v3.jsonl.zst"), "x").unwrap();
                set_time(&entry.join("v3.jsonl.zst"), *log);
                set_time(&entry, *own);
            } else {
                std::fs::write(&entry, "x").unwrap();
                set_time(&entry, *log);
            }
        }
        home
    }

    #[test]
    fn the_time_of_a_session_of_dsh_is_what_its_folder_says_and_nothing_in_it_is_read() {
        let home = dsh_store(
            "time",
            "/work/app",
            &[("aaaa-1111", true, 3_000, 1_000), ("session-bbbb-2222", false, 2_000, 0), ("cccc-3333", false, 4_000, 0)],
        );
        // A folder with its log in it: the log is appended to without the folder's own time moving, so the newest is the log's.
        assert_eq!(dsh_time(&home, "/work/app", "aaaa-1111"), Some(3_000));
        // `session-<id>`, and a session that is a file, are told by the file's own time.
        assert_eq!(dsh_time(&home, "/work/app", "bbbb-2222"), Some(2_000));
        assert_eq!(dsh_time(&home, "/work/app", "cccc-3333"), Some(4_000));
        // No folder, no time: of the project, of the session, of an id that is nothing, and of one that climbs.
        assert_eq!(dsh_time(&home, "/work/app", "dddd-4444"), None);
        assert_eq!(dsh_time(&home, "/work/other", "aaaa-1111"), None);
        assert_eq!(dsh_time(&home, "/work/app", ""), None);
        assert_eq!(dsh_time(&home, "/work/app", "../../aaaa-1111"), None);
        assert_eq!(dsh_time(&home.join("nowhere"), "/work/app", "aaaa-1111"), None);
        // A session of no folder at all is where dsh keeps those.
        let none = home.join("_no-cwd");
        std::fs::create_dir_all(&none).unwrap();
        std::fs::write(none.join("eeee-5555"), "x").unwrap();
        set_time(&none.join("eeee-5555"), 5_000);
        assert_eq!(dsh_time(&home, "", "eeee-5555"), Some(5_000));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn dsh_gets_the_time_of_its_sessions_from_what_it_keeps_and_a_time_it_gave_is_left() {
        let home = dsh_store("fill", "/work/app", &[("s-new", true, 5_000, 0), ("s-old", true, 1_000, 0), ("s-told", true, 9_000, 0)]);
        let mut rows = vec![
            said("dsh", "s-new", "/work/app", None),
            said("dsh", "s-old", "/work/app", None),
            said("dsh", "s-told", "/work/app", Some(7)),
            said("dsh", "s-gone", "/work/app", None),
        ];
        dsh_times(&home, &mut rows);
        assert_eq!(rows.iter().map(|row| row.at).collect::<Vec<_>>(), [Some(5_000), Some(1_000), Some(7), None]);
        // Over a connection it is said where an agent puts one, which a window of any age reads as it reads any.
        let listed = |id: &str, updated_at: Option<&str>| Listed {
            session_id: id.into(),
            cwd: "/work/app".into(),
            title: None,
            updated_at: updated_at.map(str::to_string),
            resume: "session/load".into(),
        };
        let mut told = vec![listed("s-new", None), listed("s-told", Some("2025-10-29T14:22:15Z")), listed("s-gone", None)];
        dsh_listed_times(&home, &mut told);
        assert_eq!(told[0].updated_at.as_deref(), Some(iso_of(5_000).as_str()));
        assert_eq!(said_of(told[0].clone()).at, Some(5_000));
        assert_eq!(told[1].updated_at.as_deref(), Some("2025-10-29T14:22:15Z"), "what it said is not changed");
        assert_eq!(told[2].updated_at, None);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_time_is_said_as_iso_8601_and_read_back_as_it_was() {
        assert_eq!(iso_of(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_of(1_761_747_735), "2025-10-29T14:22:15Z");
        assert_eq!(iso_of(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso_of(4_102_444_799), "2099-12-31T23:59:59Z");
        for secs in (0..4_300_000_000u64).step_by(3_197_234) {
            assert_eq!(acp::seconds_of(&iso_of(secs)), i64::try_from(secs).ok(), "{secs}");
        }
    }

    /// `design26_sessions_door` s2 and s3 (his A668 and A682; it replaces `a_session_with_no_title_is_called_by_its_id_when_it_has_a_time_and_untitled_when_it_has_nothing`):
    /// a session with no title is called by its agent, whatever it has or has not of a time, and a piece of its id is never its name.
    #[test]
    fn a_session_with_no_title_is_called_by_its_agent_and_never_by_a_piece_of_its_id() {
        let row = |id: &str, title: Option<&str>, at: Option<u64>| Said { title: title.map(str::to_string), ..said("dsh", id, "/w", at) };
        let uuid = "1f2e3d4c-aaaa-bbbb-cccc-0123456789ab";
        for at in [Some(5), None] {
            assert_eq!(row(uuid, None, at).title_said(), "dsh", "the agent's name, with or without a time");
            assert_eq!(row(&format!("session-{uuid}"), None, at).title_said(), "dsh");
            assert_eq!(row("abc", None, at).title_said(), "dsh");
            assert_eq!(row(uuid, Some("  "), at).title_said(), "dsh", "a title of nothing is none");
            assert!(row(uuid, None, at).is_untitled() && row(uuid, Some(""), at).is_untitled());
            assert_eq!(row(uuid, Some("Fix the build"), at).title_said(), "Fix the build");
            assert!(!row(uuid, Some("Fix the build"), at).is_untitled());
        }
        // The same name where the agent is told by the product (what a way back to the session is made from).
        assert_eq!(row(uuid, None, Some(5)).past(Product::Cursor).title, Product::Cursor.name());
        // An agent that is not put in (an answer not yet read into a cache) leaves the last resort, which is no id either.
        let nobody = Said { agent: String::new(), ..row(uuid, None, Some(5)) };
        assert_eq!(nobody.title_said(), UNTITLED);
        for title in [row(uuid, None, Some(5)).title_said(), nobody.title_said(), nobody.past(Product::OpenCode).title] {
            assert!(!title.contains("1f2e3d4c") && !title.starts_with("Session "), "{title}");
        }
    }

    /// `design26_sessions_door` s2 (it replaces `an_agent_with_many_sessions_that_have_no_title_is_shown_the_newest_eight_and_the_rest_are_counted`, which pinned the
    /// choice of 2026-10-12): no session is counted away here any more, the ones with no title stay among the rows, the newest first, and the list puts them behind `No title (N)`.
    #[test]
    fn every_session_an_agent_said_is_shown_those_with_no_title_too_and_none_is_counted_away() {
        let roots = vec![PathBuf::from("/work/app")];
        let untitled = |agent: &str, count: u64| {
            (0..count).map(|ix| said(agent, &format!("{agent}-u{ix:02}"), "/work/app", Some(1_000 + ix))).collect::<Vec<_>>()
        };
        let titled = |agent: &str, ix: u64| Said {
            title: Some(format!("Task {ix}")),
            ..said(agent, &format!("{agent}-t{ix}"), "/work/app", Some(100 + ix))
        };
        let mut dsh = untitled("dsh", 24);
        dsh.extend((0..3).map(|ix| titled("dsh", ix)));
        let caches = vec![cache("dsh", 1, dsh), cache("Cursor Agent", 1, untitled("Cursor Agent", 5))];
        let known = HashSet::new();
        let list = shown(&caches, &roots, &known, 100);
        assert_eq!(list.rows.len(), 24 + 3 + 5, "nothing is left out");
        assert_eq!(list.rows.iter().filter(|row| row.agent == "dsh" && row.is_untitled()).count(), 24, "the 24 with no title are all there");
        let dsh_ids: Vec<&str> = list.rows.iter().filter(|row| row.agent == "dsh" && row.is_untitled()).map(|row| row.id.as_str()).take(3).collect();
        assert_eq!(dsh_ids, ["dsh-u23", "dsh-u22", "dsh-u21"], "the newest first");
        // The cut to what there is room for is the only one.
        assert_eq!(shown(&caches, &roots, &known, 12).rows.len(), 12);
        // What a file told of already is not shown.
        let told: HashSet<&str> = ["dsh-u00", "dsh-u01"].into_iter().collect();
        assert_eq!(shown(&[cache("dsh", 1, untitled("dsh", 10))], &roots, &told, 100).rows.len(), 8);
    }

    #[test]
    fn a_refusal_is_kept_for_the_pane_that_asked_until_it_is_old_or_the_pane_starts_something_or_ends() {
        let mut held = Refusals::default();
        assert_eq!(held.of(3, 100), None);
        held.record(3, "refused: pane 3 already started 6 agents", 100);
        held.record(4, "refused: subagent orchestration is disabled", 100);
        assert_eq!(held.of(3, 100), Some("refused: pane 3 already started 6 agents"));
        assert_eq!(held.of(4, 100 + REFUSED_FOR), Some("refused: subagent orchestration is disabled"));
        assert_eq!(held.of(3, 100 + REFUSED_FOR + 1), None, "an old refusal is not shown");
        // The same pane refused again: what was said last, once.
        held.record(3, "refused: pane 3 already started 6 agents (again)", 200);
        assert_eq!(held.of(3, 200), Some("refused: pane 3 already started 6 agents (again)"));
        assert_eq!(held.entries.iter().filter(|(pane, ..)| *pane == 3).count(), 1);
        held.clear(3);
        assert_eq!(held.of(3, 200), None);
        assert!(held.of(4, 200).is_some(), "another pane's refusal stays");
    }

    #[test]
    fn the_refusals_kept_are_bounded_and_the_oldest_goes_first() {
        let mut held = Refusals::default();
        for pane in 0..(MOST_REFUSED as u32 + 5) {
            held.record(pane, "refused", 10);
        }
        assert_eq!(held.entries.len(), MOST_REFUSED);
        assert_eq!(held.of(0, 10), None);
        assert_eq!(held.of(MOST_REFUSED as u32 + 4, 10), Some("refused"));
    }

    #[test]
    fn subagent_wake_surfaces_child_ask_on_parent_entry_and_clears_on_done_or_close() {
        use crate::wire::{AgentState, SubagentWake};
        let mut store = SubagentAskStore::new();
        let wake_ask = SubagentWake {
            background: 0,
            parent_pane: 10,
            child_pane: 11,
            child_name: Some("worker-a".into()),
            state: AgentState::Waiting,
            message: Some("Permission: Run npm test".into()),
            ask: Some("Allow `npm test`?".into()),
            report: None,
            waited: false,
        };
        store.record(&wake_ask, 100);
        let surfaced = store.ask_for_parent(10).expect("child ask surfaced on parent");
        assert_eq!(surfaced.child_pane, 11);
        assert_eq!(surfaced.ask.as_deref(), Some("Allow `npm test`?"));

        // When the child finishes, the ask is cleared while the completion wake stays recorded.
        let wake_done = SubagentWake {
            background: 0,
            parent_pane: 10,
            child_pane: 11,
            child_name: Some("worker-a".into()),
            state: AgentState::Done,
            message: Some("All tests passed".into()),
            ask: None,
            report: None,
            waited: false,
        };
        store.record(&wake_done, 110);
        assert!(store.ask_for_parent(10).is_none());
        assert_eq!(store.wakes_for_parent(10).len(), 1);
        assert_eq!(store.wakes_for_parent(10)[0].state, AgentState::Done);

        // Clearing the parent or child removes the entries.
        store.clear_pane(10);
        assert!(store.wakes_for_parent(10).is_empty());
    }

    #[test]
    fn the_question_of_a_pane_is_found_by_the_pane_whichever_pane_began_it() {
        use crate::wire::{AgentState, SubagentWake};
        let wake = |parent_pane, child_pane, state, ask: Option<&str>| SubagentWake {
            background: 0,
            parent_pane,
            child_pane,
            child_name: None,
            state,
            message: None,
            ask: ask.map(str::to_string),
            report: None,
            waited: false,
        };
        let mut store = SubagentAskStore::new();
        // Pane 12 was begun by pane 11, which pane 10 began: it asks, and the chat of pane 10 lists it.
        store.record(&wake(11, 12, AgentState::Waiting, Some("Delete the build folder?")), 1);
        store.record(&wake(10, 11, AgentState::Working, None), 2);
        assert_eq!(store.ask_of_child(12).and_then(|entry| entry.ask.as_deref()), Some("Delete the build folder?"));
        assert!(store.ask_of_child(11).is_none(), "a pane at work asks nothing");
        assert!(store.ask_of_child(10).is_none(), "a pane that nobody listed is asked of nothing");
        // It is answered: it works again, and the question goes with it.
        store.record(&wake(11, 12, AgentState::Working, None), 3);
        assert!(store.ask_of_child(12).is_none());
    }

    #[test]
    fn the_list_of_tabs_asks_what_the_panel_asks_by_itself_and_leaves_cursor_agent_out() {
        let asker = |name: &str, on_click: bool| Asker { name: name.into(), chat: String::new(), argv: vec![name.to_lowercase()], on_click };
        assert!(the_list_may_ask(&asker("dsh", false)));
        assert!(the_list_may_ask(&asker("OpenCode", false)));
        assert!(!the_list_may_ask(&asker("Cursor Agent", false)), "its program bills the person's account: nothing starts it behind a person's back");
        assert!(!the_list_may_ask(&asker("cursor-agent", false)), "and it is known by its program's name as well");
        assert!(!the_list_may_ask(&asker("OpenCode", true)), "a program that a package runner would fetch is a click's");
    }
}
