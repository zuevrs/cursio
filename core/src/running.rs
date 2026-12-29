//! What an agent left running (`build151`, t1): the programs that its commands started and that are still there when the command is over (a dev
//! server, a watcher, a shell with a job in it). A Thread says them in one list, the chip `Running 2` over its field and the tray that it opens: a row for
//! each COMMAND, with how long it has been there and a `Stop`, and the line `Processes · N` of its pane's menu and the card of its tab are made of this same
//! list (b2647), so that no place counts a program that another does not. A command that started several programs together (`du | sort | head`) is ONE
//! row, named by them all, and the Stop of the row ends all of it.
//!
//! The agent is not asked. What is known without asking is what the system says of the processes under the program that the engine started
//! (`procinfo`: its children, and what is in its group, which is where a job that lost its parent stays). Most of what is there is the agent's
//! own machinery, which is not a thing it LEFT: the helper that `claude` starts, the servers of its plugins. What tells the two apart is when a
//! process began. A command's call has a beginning and an end that the engine sees; a process that began while a command's call was open and
//! is still there after it ended is what that command left (`Watch::look`); one that began when no command ran, and stays, is the agent's own
//! and is listed apart (`Watch::own_rows`, b2648): a name and a time, no Stop, and nothing in it keeps the Thread awake. A program that the
//! agent's card names as its own machinery (`Look::own`) is that, whenever it began: one that an agent starts in a command's call (OpenCode's
//! manager of terminals) and keeps for the session is no leaving of the command.
//!
//! Everything here is data in, data out: `Watch` is given the calls and the looks and answers with rows, so that a test makes both up and a
//! real process is needed only for the two small functions at the end (`scan`, which reads the system, and `end`, which signals).

use crate::procinfo;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

/// The most that one Thread lists. A build that starts forty compilers is not forty rows of a card.
pub const MOST_ROWS: usize = 12;
/// The most processes that one look reads: the tree under an agent that starts more than this is not a list to show.
pub const MOST_SEEN: usize = 96;
/// The lines of a program's output that a row keeps.
pub const TAIL_LINES: usize = 5;
/// How long a process must be seen to have been left behind before it is listed. The last child of a command that is still going out when the
/// command's call ends is gone by the next look, and a chip that is there for one look and then not says nothing.
pub const SETTLE: Duration = Duration::from_millis(1200);
/// How long a process that no command began must be seen before it is the agent's own. What a tool of the agent's runs (a search, a formatter, the status of
/// the repository) ends within moments; what stays this long is a helper. A longer wait than `SETTLE`'s, since nothing here is a program that a person
/// would want to stop in time, and a row that came and went would only be noise in a line that is shut.
pub const OWN_SETTLE: Duration = Duration::from_secs(15);
/// The wait between asking a program to end and offering the hard stop.
pub const GRACE: Duration = Duration::from_secs(4);
/// A process's start is told in whole seconds and a call's time is the engine's own, so a process that began this close outside a call
/// is counted as that call's.
const SLACK: Duration = Duration::from_secs(2);
/// How many calls that have ended are remembered: a process is seen within a look or two of the end of its call.
const SPANS_KEPT: usize = 64;
/// How deep the folders of an output file's path or a program's name may be cut, for a row of a card at 300 points: the words are cut at the
/// window's side; this is only the bound of what travels.
const NAME_AT_MOST: usize = 80;
/// A line of output longer than this is cut when it is kept.
const LINE_AT_MOST: usize = 200;
/// What is read of the end of an output file to find its last lines.
const TAIL_BYTES: u64 = 8 * 1024;

/// One process, as the system told it at one look. A test makes these up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub pid: i32,
    /// The process that started it: how a program under a shell is told from the shell.
    pub ppid: i32,
    /// When it began, in whole seconds since 1970: with its number this names it, since a number is given to another program when one ends.
    pub started: u64,
    /// What a person calls it (`npm run dev`, `vite`, `server.js`).
    pub name: String,
    pub folder: Option<String>,
    /// The last lines of what it prints, when it prints to a file (`npm run dev > dev.log`); none when its output goes to the agent.
    pub tail: Vec<String>,
}

/// One look: when it was made, by the engine's clock and by the system's, and what the system said.
pub struct Look<'a> {
    /// The engine's own time (what `Engine::now` says).
    pub at: Duration,
    /// The system's time in whole seconds since 1970 at the same moment: what a process's start is read against.
    pub unix: u64,
    pub seen: &'a [Seen],
    /// The numbers of programs that a pane runs. A program in a pane is in the rail already and is not left behind by anything, and what
    /// runs under it is its own.
    pub panes: &'a [i32],
    /// The names (`name_of`) of the programs that the agent's card says are its own machinery wherever they began (`VendorAcpQuirks::own_programs`): one of them is never what a command left,
    /// even when it began in the call of one, and what runs under it is looked at as it is.
    pub own: &'a [&'a str],
}

/// A program that was left running, as a window is told of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left {
    pub pid: i32,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// When it began, in whole seconds since 1970; the window counts how long with its own clock. With `pid` it names the program.
    pub since: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tail: Vec<String>,
    #[serde(default, skip_serializing_if = "StopState::is_plain")]
    pub stop: StopState,
}

/// How far a Stop has got with a program. The window never says which signal to send: the first press asks, and only a second press, after
/// the wait, ends it with no asking, so a window that is wrong or hostile cannot skip the asking.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopState {
    /// Nothing was asked of it.
    #[default]
    Running,
    /// It was asked to end a moment ago and is still there.
    Asked,
    /// It was asked and is still there after the wait: another press ends it with no asking.
    Stuck,
    /// The signal could not be sent, or it was sent and nothing came of it: what was said, in a person's words.
    Failed { why: String },
}

impl StopState {
    fn is_plain(&self) -> bool {
        matches!(self, StopState::Running)
    }
}

/// How many letters of a program's name a row keeps: its own name and the first words after it (the engine cut it at `NAME_AT_MOST` already).
pub const LABEL_MOST: usize = 60;

/// How many letters of the reason that a Stop could not be sent a row keeps.
pub const WHY_MOST: usize = 80;

/// The programs of a list that a window was told, as every place that counts them reads it: the tray over a Thread's field, the line `Processes` of its
/// pane's menu, the card of its pane and the card of its tab (b2647), so that the four say the same number. Each program is listed once (a program told
/// twice, by its number and the second it began in, is one: the first telling stands), oldest first, and a number that cannot be a program's (zero or
/// less: a signal to it would reach a whole group, or every program there is) is no row at all. The window does not trust what it is told.
pub fn listed(left: &[Left]) -> Vec<&Left> {
    let mut told = BTreeSet::new();
    let mut each: Vec<&Left> = left.iter().filter(|one| one.pid > 0 && told.insert((one.pid, one.since))).collect();
    each.sort_by_key(|one| (one.since, one.pid));
    each
}

/// What a row calls a program: its name made one plain line (a newline, a control character and a character that turns the text round are out) and cut
/// whole at `LABEL_MOST` letters. None where nothing is left of it, and the place says that the program has no name.
pub fn label(left: &Left) -> Option<String> {
    crate::wire::tidy(&left.name, LABEL_MOST)
}

/// How many letters of a program's last line of output a row keeps.
pub const TAIL_MOST: usize = 100;

/// The last line that a program printed where it can be read, as a row says it under the name: the last of its lines that has anything in it, made one plain line and cut whole at
/// `TAIL_MOST` letters. None where it prints nowhere that can be read, or has printed nothing yet.
pub fn last_line(left: &Left) -> Option<String> {
    left.tail.iter().rev().find_map(|line| crate::wire::tidy(line, TAIL_MOST))
}

/// How far a Stop has got with a program, as a row says it: the reason that a signal could not be sent is made plain and cut at `WHY_MOST`.
pub fn stop_of(left: &Left) -> StopState {
    match &left.stop {
        StopState::Failed { why } => StopState::Failed { why: crate::wire::tidy(why, WHY_MOST).unwrap_or_default() },
        other => other.clone(),
    }
}

/// What a press of Stop makes the program of the engine do: the signal, to the process that the row is listed by and to the others that the row stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Do {
    pub pid: i32,
    /// When the process began, as it was listed: a number that has been given to another program since is not touched.
    pub started: u64,
    /// `SIGKILL` and not `SIGTERM`.
    pub hard: bool,
    /// The rest of what the row stands for, each by its number and the second it began in: the other programs of the same command and everything that runs
    /// under any of them (`Watch::rows_of`). A row is a command and not one process, so a Stop that ended only `pid` left the rest of it going, to be listed
    /// as a row that came back. Each is checked as `pid` is.
    pub also: Vec<Key>,
}

type Key = (i32, u64);

/// What has been done to a program with Stop.
#[derive(Debug, Default, Clone)]
struct Stopping {
    asked_at: Option<Duration>,
    hard_at: Option<Duration>,
    failed: Option<String>,
}

impl Stopping {
    fn state(&self, now: Duration) -> StopState {
        if let Some(why) = &self.failed {
            return StopState::Failed { why: why.clone() };
        }
        let waited = |at: Duration| now.saturating_sub(at) >= GRACE;
        match (self.asked_at, self.hard_at) {
            (_, Some(at)) if waited(at) => StopState::Failed { why: "it is still there".to_string() },
            (_, Some(_)) => StopState::Asked,
            (Some(at), None) if waited(at) => StopState::Stuck,
            (Some(_), None) => StopState::Asked,
            (None, None) => StopState::Running,
        }
    }
}

/// The calls of commands, and what they left.
#[derive(Debug, Default)]
pub struct Watch {
    /// The commands that are being run, by the id of their call, and when each began.
    open: BTreeMap<String, Duration>,
    /// The commands that ended: when each began and when it ended.
    spans: VecDeque<(Duration, Duration)>,
    /// Processes that look left behind and that have been seen so for less than `SETTLE`: when each was first seen so.
    candidates: BTreeMap<Key, Duration>,
    /// Processes that were left behind. One is remembered until it ends, and a number that is given to another program is another key.
    left: BTreeSet<Key>,
    stops: BTreeMap<Key, Stopping>,
    /// The rows of the last look, as the look made them (`rows` says how far a Stop has got).
    base: Vec<Left>,
    /// What each row of the last look stands for besides the program that lists it, by that program's key: the other programs of its command and what runs under them.
    also: BTreeMap<Key, Vec<Key>>,
    /// Processes that no command began, seen so for less than `OWN_SETTLE`: when each was first seen so.
    own_candidates: BTreeMap<Key, Duration>,
    /// Processes that no command began and that stayed: the agent's own machinery. One is remembered until it ends, as a program that was left is.
    own: BTreeSet<Key>,
    /// The rows of the agent's own as the last look made them.
    own_base: Vec<Left>,
}

impl Watch {
    /// The call `id` of a command began. A call that is told again is the same call.
    pub fn began(&mut self, id: &str, at: Duration) {
        self.open.entry(id.to_string()).or_insert(at);
    }

    /// The call `id` ended. A call that was not a command is not known and is nothing here.
    pub fn ended(&mut self, id: &str, at: Duration) {
        if let Some(from) = self.open.remove(id) {
            self.spans.push_back((from, at.max(from)));
            while self.spans.len() > SPANS_KEPT {
                self.spans.pop_front();
            }
        }
    }

    /// Nothing runs for the agent any longer: the calls that never said they ended (a turn that was cut short) end now.
    pub fn close_all(&mut self, at: Duration) {
        let open: Vec<String> = self.open.keys().cloned().collect();
        for id in open {
            self.ended(&id, at);
        }
    }

    /// Whether anything is listed: what a Thread that is let go of would take with it.
    pub fn any(&self) -> bool {
        !self.base.is_empty()
    }

    /// Whether a process that began `born` milliseconds from engine time zero (before it, when negative: it began before the engine did, and no call
    /// of a command is there) began while a command that has ended was being run.
    fn in_a_span(&self, born: i64) -> bool {
        let ms = |at: Duration| i64::try_from(at.as_millis()).unwrap_or(i64::MAX);
        let slack = ms(SLACK);
        self.spans.iter().any(|&(from, to)| born.saturating_add(slack) >= ms(from) && born <= ms(to).saturating_add(slack))
    }

    /// Whether a process that began `born` milliseconds from engine time zero began while a command that is still going was being run, or so near the
    /// start of one that it cannot be told from a child of it. What it is is not known until that call ends: a span then, or none.
    fn in_an_open_call(&self, born: i64) -> bool {
        let ms = |at: Duration| i64::try_from(at.as_millis()).unwrap_or(i64::MAX);
        let slack = ms(SLACK);
        self.open.values().any(|&from| born.saturating_add(slack) >= ms(from))
    }

    /// The look: what the system says is under the agent now. A process that began while a command that has ended was being run, and is still
    /// there after it, is left behind once it has been seen so for `SETTLE`; it is listed until it ends. What began during a command that is still
    /// going is not listed yet. What began when no command ran is the agent's own once it has stayed `OWN_SETTLE` (`own_look`).
    pub fn look(&mut self, look: &Look) {
        let alive: BTreeSet<Key> = look.seen.iter().map(key_of).collect();
        self.candidates.retain(|key, _| alive.contains(key));
        self.left.retain(|key| alive.contains(key));
        self.own_candidates.retain(|key, _| alive.contains(key));
        self.own.retain(|key| alive.contains(key));
        self.stops.retain(|key, _| alive.contains(key));
        let by_pid: BTreeMap<i32, &Seen> = look.seen.iter().map(|seen| (seen.pid, seen)).collect();
        let mut outside: Vec<&Seen> = Vec::new();
        for seen in look.seen {
            let key = key_of(seen);
            if self.left.contains(&key) || is_in_a_pane(seen, &by_pid, look.panes) {
                continue;
            }
            // What the agent's card names as its own machinery is its own whenever it began: the time of a command's call says nothing of it (`Look::own`).
            if is_named_in(&seen.name, look.own) {
                outside.push(seen);
                continue;
            }
            let ago = i64::try_from(look.unix.saturating_sub(seen.started).saturating_mul(1000)).unwrap_or(i64::MAX);
            let born = i64::try_from(look.at.as_millis()).unwrap_or(i64::MAX).saturating_sub(ago);
            if !self.in_a_span(born) {
                if !self.in_an_open_call(born) {
                    outside.push(seen);
                }
                continue;
            }
            let first = *self.candidates.entry(key).or_insert(look.at);
            if look.at.saturating_sub(first) >= SETTLE {
                self.candidates.remove(&key);
                self.left.insert(key);
            }
        }
        (self.base, self.also) = Self::rows_of(&self.left, look, &by_pid, true);
        self.own_look(look, &by_pid, &outside);
    }

    /// What began when no command ran, as the look found it: `OWN_SETTLE` after it was first seen so, it is the agent's own, and stays so until it ends. What
    /// runs under a program that a command left (or is about to be) is that program's, whatever clock it began on: a dev server's child process starts a
    /// minute after the command, and is no helper of the agent's.
    fn own_look(&mut self, look: &Look, by_pid: &BTreeMap<i32, &Seen>, outside: &[&Seen]) {
        let outside_keys: BTreeSet<Key> = outside.iter().map(|seen| key_of(seen)).collect();
        self.own_candidates.retain(|key, _| outside_keys.contains(key));
        let mothers: BTreeSet<Key> = self.left.iter().chain(self.candidates.keys()).copied().collect();
        for seen in outside {
            let key = key_of(seen);
            if self.own.contains(&key) {
                continue;
            }
            if is_under(seen, by_pid, &mothers) {
                self.own_candidates.remove(&key);
                continue;
            }
            let first = *self.own_candidates.entry(key).or_insert(look.at);
            if look.at.saturating_sub(first) >= OWN_SETTLE {
                self.own_candidates.remove(&key);
                self.own.insert(key);
            }
        }
        // The window is told a name and a time of each, and no more: nothing here is stopped, and what a helper prints or where it stands is no one's to read.
        self.own_base = Self::rows_of(&self.own, look, by_pid, false)
            .0
            .into_iter()
            .map(|row| Left { folder: None, tail: Vec::new(), ..row })
            .collect();
    }

    /// The rows: one for each COMMAND of `set`, and not one for what runs under it. A shell is not a row by itself (a shell that the agent keeps for its commands
    /// is not what it left), and stands for what it has left in it. The programs that one parent began in the same second are the programs of one command (the
    /// stages of `du | sort | head`, the jobs of a loop) and make ONE row, named by all of them; with `together` off, as for the agent's own machinery, which has no Stop
    /// and is counted program by program, each program is a row. The second value is what each row stands for besides the program that lists it: the other
    /// programs of its command and everything that runs under any of them, which a Stop of the row ends too (`Do::also`).
    fn rows_of(set: &BTreeSet<Key>, look: &Look, by_pid: &BTreeMap<i32, &Seen>, together: bool) -> (Vec<Left>, BTreeMap<Key, Vec<Key>>) {
        let listed = |seen: &Seen| set.contains(&key_of(seen)) && !is_in_a_pane(seen, by_pid, look.panes);
        let listed_all: Vec<&Seen> = look.seen.iter().filter(|seen| listed(seen)).collect();
        let children_of = |pid: i32| -> Vec<&Seen> { listed_all.iter().copied().filter(|seen| seen.ppid == pid).collect() };
        let mut leads: Vec<&Seen> = Vec::new();
        let mut stack: Vec<&Seen> = listed_all.iter().copied().filter(|seen| !listed_all.iter().any(|up| up.pid == seen.ppid)).collect();
        // A shell is walked through, to the programs in it.
        while let Some(seen) = stack.pop() {
            if procinfo::is_shell(&seen.name) {
                stack.extend(children_of(seen.pid));
            } else {
                leads.push(seen);
            }
        }
        leads.sort_by_key(|seen| (seen.started, seen.pid));
        let mut commands: Vec<Vec<&Seen>> = Vec::new();
        for lead in leads {
            // A parent that is not known (a number of nothing) tells nothing of what began together.
            let command = if together && lead.ppid > 0 { commands.iter_mut().find(|command| command[0].ppid == lead.ppid && command[0].started == lead.started) } else { None };
            match command {
                Some(command) => command.push(lead),
                None => commands.push(vec![lead]),
            }
        }
        commands.truncate(MOST_ROWS);
        let mut stands_for: BTreeMap<Key, Vec<Key>> = BTreeMap::new();
        let rows = commands
            .into_iter()
            .map(|command| {
                let first = command[0];
                // A program that prints nowhere that can be read (a pipe to the agent) may have a child that does; the first of the command that can be read is the row's.
                let tail = command
                    .iter()
                    .map(|seen| {
                        let mut tail = seen.tail.clone();
                        let mut below = children_of(seen.pid);
                        while tail.is_empty() && !below.is_empty() {
                            tail = below.iter().find(|child| !child.tail.is_empty()).map(|child| child.tail.clone()).unwrap_or_default();
                            below = below.iter().flat_map(|child| children_of(child.pid)).collect();
                        }
                        tail
                    })
                    .find(|tail| !tail.is_empty())
                    .unwrap_or_default();
                let mut rest: Vec<Key> = Vec::new();
                for seen in &command {
                    if seen.pid != first.pid {
                        rest.push(key_of(seen));
                    }
                    rest.extend(below(look.seen, seen.pid).into_iter().filter(|under| !is_in_a_pane(under, by_pid, look.panes)).map(key_of));
                }
                rest.sort_unstable();
                rest.dedup();
                stands_for.insert(key_of(first), rest);
                Left { pid: first.pid, name: command_name(&command), folder: first.folder.clone(), since: first.started, tail, stop: StopState::Running }
            })
            .collect();
        (rows, stands_for)
    }

    /// The agent's own machinery as the last look found it: what no command began and that stayed, as a name and the second it began, oldest first. There is no
    /// Stop for it (`stop` is for the rows that a command left), and it is no reason to keep a Thread awake (`any`).
    pub fn own_rows(&self) -> Vec<Left> {
        self.own_base.clone()
    }

    /// The rows as they stand at engine time `now`: what the last look found, and how far a Stop has got with each.
    pub fn rows(&self, now: Duration) -> Vec<Left> {
        self.base
            .iter()
            .cloned()
            .map(|mut left| {
                if let Some(stopping) = self.stops.get(&(left.pid, left.since)) {
                    left.stop = stopping.state(now);
                }
                left
            })
            .collect()
    }

    /// The person pressed Stop on the row that lists the program `pid`. Only a row of the list is touched, and the first press asks it to end; a press while
    /// that is waited for does nothing; a press after the wait, when it is still there, is the one that ends it with no asking. The row is the whole command (`Do::also`),
    /// and how far its Stop has got is the row's: it is kept for every program of it, so that the row that is left when the first of them has ended is not a row
    /// that nobody asked.
    pub fn stop(&mut self, pid: i32, now: Duration) -> Option<Do> {
        let left = self.base.iter().find(|left| left.pid == pid)?;
        let key = (left.pid, left.since);
        let also = self.also.get(&key).cloned().unwrap_or_default();
        let stopping = self.stops.entry(key).or_default();
        let (next, hard) = match stopping.state(now) {
            StopState::Asked => return None,
            StopState::Stuck => (Stopping { asked_at: stopping.asked_at, hard_at: Some(now), failed: None }, true),
            StopState::Running | StopState::Failed { .. } => (Stopping { asked_at: Some(now), hard_at: None, failed: None }, false),
        };
        for other in &also {
            self.stops.insert(*other, next.clone());
        }
        self.stops.insert(key, next);
        Some(Do { pid, started: key.1, hard, also })
    }

    /// The signal of a Stop could not be sent.
    pub fn failed(&mut self, pid: i32, why: String) {
        let Some(left) = self.base.iter().find(|left| left.pid == pid) else { return };
        let key = (left.pid, left.since);
        for each in self.also.get(&key).into_iter().flatten().copied().chain(std::iter::once(key)) {
            if let Some(stopping) = self.stops.get_mut(&each) {
                stopping.failed = Some(why.clone());
            }
        }
    }
}

fn key_of(seen: &Seen) -> Key {
    (seen.pid, seen.started)
}

/// What a row of a command that started several programs is called: their names in the order they began, with a bar between them as the agent wrote the command
/// (`du | sort | head`); the same name one after another is said once, with how many (`sleep \u{d7}3`), as a loop that starts jobs says it.
fn command_name(command: &[&Seen]) -> String {
    let mut parts: Vec<(&str, usize)> = Vec::new();
    for seen in command {
        match parts.last_mut() {
            Some((name, count)) if *name == seen.name.as_str() => *count += 1,
            _ => parts.push((seen.name.as_str(), 1)),
        }
    }
    let said: Vec<String> = parts.iter().map(|(name, count)| if *count > 1 { format!("{name} \u{d7}{count}") } else { (*name).to_string() }).collect();
    crate::graphemes::head(&said.join(" | "), NAME_AT_MOST).to_string()
}

/// Everything that runs under the process `pid` in this look, however deep: what a Stop of the row of `pid` ends besides it.
fn below(seen: &[Seen], pid: i32) -> Vec<&Seen> {
    let mut found: Vec<&Seen> = Vec::new();
    let mut parents = vec![pid];
    while let Some(parent) = parents.pop() {
        for child in seen.iter().filter(|child| child.ppid == parent && child.pid != pid) {
            if !found.iter().any(|known| known.pid == child.pid) {
                found.push(child);
                parents.push(child.pid);
            }
        }
    }
    found
}

/// Whether the program called `name` (`name_of`) is one of `names`, as a card writes them: the same letters in any case, and without the `.exe` that Windows puts after a program.
fn is_named_in(name: &str, names: &[&str]) -> bool {
    let lowered = name.to_ascii_lowercase();
    let bare = lowered.strip_suffix(".exe").unwrap_or(&lowered);
    names.iter().any(|own| bare == own.to_ascii_lowercase())
}

/// Whether the process stands under one of `mothers` (as a child process stands under its server), as far up as a tree can be followed.
fn is_under(seen: &Seen, by_pid: &BTreeMap<i32, &Seen>, mothers: &BTreeSet<Key>) -> bool {
    let mut at = by_pid.get(&seen.ppid).copied();
    for _ in 0..16 {
        let Some(here) = at else { return false };
        if mothers.contains(&key_of(here)) {
            return true;
        }
        at = by_pid.get(&here.ppid).copied();
    }
    false
}

/// Whether the process is a pane's program or is under one.
fn is_in_a_pane(seen: &Seen, by_pid: &BTreeMap<i32, &Seen>, panes: &[i32]) -> bool {
    let mut at = Some(seen);
    for _ in 0..16 {
        let Some(here) = at else { return false };
        if panes.contains(&here.pid) {
            return true;
        }
        at = by_pid.get(&here.ppid).copied();
    }
    false
}

/// The processes under `root` (the program that the engine started): what it started, and what is in its group, which is where a job whose
/// parent ended stays (the agent has a group of its own, `os_process::own_group`). `root` itself is not one of them.
///
/// A Windows says what runs under a program, who started each and what each is called only by the list of every program on the computer, which takes milliseconds of the processor
/// to read. This is done for every Thread that a window shows, every second and a half, so the list is read ONCE for the look (`procinfo::Listed`) and not once for each program
/// in the tree and twice for each program found.
pub fn scan(root: i32) -> Vec<Seen> {
    let mut listed = procinfo::Listed::default();
    let mut pids: Vec<i32> = listed.child_tree(root).into_iter().filter_map(|pid| i32::try_from(pid).ok()).collect();
    for member in listed.group_members(root) {
        if member != root && !pids.contains(&member) {
            pids.push(member);
        }
    }
    pids.truncate(MOST_SEEN);
    pids.into_iter().filter_map(|pid| read(pid, &mut listed)).collect()
}

/// One process, or none when it is gone, is not ours to read, or says nothing of what it is. `listed` is the list of the programs that this look reads from.
fn read(pid: i32, listed: &mut procinfo::Listed) -> Option<Seen> {
    let started = procinfo::started_secs(pid)?;
    // Windows tells no arguments of another program (`process_args`), so a program there that would have no row at all is named by what the system calls it (`ping`, `node`).
    let args = procinfo::process_args(pid).or_else(|| if cfg!(windows) { listed.comm_of(pid).map(|name| vec![name]) } else { None })?;
    // The holder that Cursio keeps in an agent's group (`os_process::guard_group_gently`) is a member of it and no job of the agent's: a person is not told of it,
    // and it does not keep the computer awake.
    if crate::os_process::is_holder(&args) {
        return None;
    }
    let name = name_of(&args);
    if name.is_empty() {
        return None;
    }
    let folder = procinfo::cwd_of(pid).map(|path| path.display().to_string());
    let tail = procinfo::output_file(pid).map(|path| last_lines(&path)).unwrap_or_default();
    Some(Seen { pid, ppid: listed.parent_of(pid).unwrap_or(0), started, name, folder, tail })
}

/// What a person calls a program that started with `args`: its name, and for a runner that says nothing by itself (`npm`, `cargo`) what it was
/// told to run (`npm run dev`). A word that holds a secret is not shown (`report::redact`).
pub fn name_of(args: &[String]) -> String {
    let program = procinfo::friendly_name(args, "");
    let runner = matches!(
        program.as_str(),
        "npm" | "npx" | "yarn" | "pnpm" | "bun" | "cargo" | "make" | "uv" | "go" | "deno" | "just" | "docker" | "rake" | "mix" | "gradle"
    );
    let mut name = program.clone();
    if runner {
        let after = args.iter().skip_while(|arg| crate::os_paths::last_part(arg) != program.as_str()).skip(1);
        for word in after.filter(|word| !word.starts_with('-')).take(2) {
            name.push(' ');
            name.push_str(word);
        }
    }
    let name = crate::report::redact(&name);
    crate::graphemes::head(&name, NAME_AT_MOST).to_string()
}

/// The last lines of the file that a program prints to: plain text (no colour codes), cut, with what looks like a secret taken out.
fn last_lines(path: &std::path::Path) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = std::fs::File::open(path) else { return Vec::new() };
    let Ok(length) = file.metadata().map(|meta| meta.len()) else { return Vec::new() };
    if file.seek(SeekFrom::Start(length.saturating_sub(TAIL_BYTES))).is_err() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    if file.take(TAIL_BYTES).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    // Line by line, since the plain text of a line has no break in it: what a progress bar wrote before a carriage return was written over by what follows
    // it, and the escapes of a terminal are not words.
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| plain(line.rsplit('\r').next().unwrap_or(line)).trim_end().to_string())
        .filter(|line| !line.is_empty())
        .map(|line| crate::graphemes::head(&crate::report::redact(&line), LINE_AT_MOST).to_string())
        .collect();
    // A file that is read from the middle begins with half a line.
    if length > TAIL_BYTES && !lines.is_empty() {
        lines.remove(0);
    }
    let from = lines.len().saturating_sub(TAIL_LINES);
    lines.split_off(from)
}

/// What a line says without the escapes of the terminal that was to show it: colours, cursor moves and titles are not words. The one grammar of
/// `escapes` says where each ends, so that a string, or a sequence that was cut off, takes none of the words after it. The Thread's rows of a
/// command's output do the same (`chat_tools::strip_ansi`), which belongs to the window and is not in the build that has none.
fn plain(line: &str) -> String {
    crate::escapes::without_escapes(line)
        .chars()
        .filter_map(|c| match c {
            '\t' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

/// The signal of a Stop: to the process that was listed, and to the others that its row stands for (`Do::also`), and to no other. A number that has been given to
/// another program since (it began at another second than the one listed) is not touched, and nor is one that is gone: both are what was asked for, nothing to do.
/// What the row's own process answers is the answer of the Stop; what the rest of the row answers is nobody's (one that is gone, or that is not ours to signal,
/// does not make the Stop of the row fail while the program that it is listed by was ended).
///
/// On Windows ending a program does not end what it started (a dev server that a launcher began goes on when the launcher is ended, and nothing is left that shows it), so a Stop ends the
/// program that was listed and everything that runs under it, as ending a group does (`os_process::kill_hard_group`, `terminate_group`). A Unix signals each process of the row.
pub fn end(stop: &Do) -> Result<(), String> {
    let own = signal(stop.pid, stop.started, stop.hard);
    for &(pid, started) in &stop.also {
        let _ = signal(pid, started, stop.hard);
    }
    own
}

/// The signal to one process, if it is still the one that was listed.
fn signal(pid: i32, started: u64, hard: bool) -> Result<(), String> {
    if procinfo::started_secs(pid) != Some(started) {
        return Ok(());
    }
    #[cfg(windows)]
    let sent = if hard { crate::os_process::kill_hard_group(pid) } else { crate::os_process::terminate_group(pid) };
    #[cfg(not(windows))]
    let sent = if hard { crate::os_process::kill_hard(pid) } else { crate::os_process::terminate(pid) };
    match sent {
        Err(error) if is_gone(&error) => Ok(()),
        Err(error) => Err(crate::io_words::why(&error)),
        Ok(()) => Ok(()),
    }
}

/// Whether a signal found no such process: it ended between the look and the press, which is what the press asked for.
#[cfg(unix)]
fn is_gone(error: &std::io::Error) -> bool {
    error.raw_os_error() == Some(libc::ESRCH)
}

/// Windows says that the program is not there as `os_process` says it of a number that no program has: `NotFound`.
#[cfg(not(unix))]
fn is_gone(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod escapes_tests;
#[cfg(test)]
mod seen_tests;
#[cfg(test)]
mod listed_tests;
#[cfg(test)]
mod own_tests;
#[cfg(test)]
mod named_own_tests;
#[cfg(test)]
mod command_tests;
#[cfg(all(test, windows))]
mod windows_end_tests;
#[cfg(all(test, windows))]
mod family_tests;
