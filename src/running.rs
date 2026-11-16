//! What an agent left running (`build151`, t1): the programs that its commands started and that are still there when the command is over (a dev
//! server, a watcher, a shell with a job in it). A Thread has a chip over its field, `Running 2`, only while there is one; its card names each
//! program and its folder, says how long it has been there, shows the last lines of what it prints, and has a `Stop`.
//!
//! The agent is not asked. What is known without asking is what the system says of the processes under the program that the engine started
//! (`procinfo`: its children, and what is in its group, which is where a job that lost its parent stays). Most of what is there is the agent's
//! own machinery, which is not a thing it LEFT: the helper that `claude` starts, the servers of its plugins. What tells the two apart is when a
//! process began. A command's call has a beginning and an end that the engine sees; a process that began while a command's call was open and
//! is still there after it ended is what that command left (`Watch::look`); one that began when no command ran is the agent's own.
//!
//! Two things more are read from the same looks (`b2043`, `b2047`). A program that was listed and is not there at a later look has ENDED: it is told once (`Watch::take_gone`,
//! `Gone`) with how long it ran and whether the person's Stop ended it or it ended on its own, and the Thread says so in one quiet line. And the command that is at work
//! now, when it is the only one, has a program of its own and what runs under it (`Watch::foreground`, `Foreground`): that is what a Stop on the command's row ends, with the
//! turn going on (`Watch::stop_command`).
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
const MOST_SEEN: usize = 96;
/// The lines of a program's output that a row keeps.
pub const TAIL_LINES: usize = 5;
/// How long a process must be seen to have been left behind before it is listed. The last child of a command that is still going out when the
/// command's call ends is gone by the next look, and a chip that is there for one look and then not says nothing.
pub const SETTLE: Duration = Duration::from_millis(1200);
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
/// A look that read this many processes or more met the bound of `MOST_SEEN` (a few that were read are gone again by the time the rest are) and may
/// have left out one that is still there: it says nothing of what is gone, and it changes nothing.
const HEAVY_LOOK: usize = MOST_SEEN * 3 / 4;
/// A process of the command that is at work began this much before the call that the engine saw, at most: its start is told in whole seconds.
const FORE_SLACK: Duration = Duration::from_secs(1);
/// How many programs that are gone wait to be told: a look tells them at once, so this is only a bound for a watch that nobody asks.
const MOST_GONE: usize = 64;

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

/// What a press of Stop makes the program of the engine do: the signal, to this process and to no other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Do {
    pub pid: i32,
    /// When the process began, as it was listed: a number that has been given to another program since is not touched.
    pub started: u64,
    /// `SIGKILL` and not `SIGTERM`.
    pub hard: bool,
}

/// How a program that was listed came to be gone, as the Thread says it of it (`Event::RunEnded`). Nothing tells why a process ended unless the window
/// did it: a program that was not stopped from here ended, by itself or by something else, and the line says only that (`ended`); its exit code is
/// not known to the engine, which is not the program's parent, so no word of success or failure is guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// It is gone and nobody here asked it to be.
    Ended,
    /// The person pressed Stop on it (on its row of the tray, or on the row of the command that ran it) and it is gone.
    Stopped,
}

/// A program that was listed as left running and is not among the processes any longer (`Watch::take_gone`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gone {
    pub name: String,
    /// When it began, in whole seconds since 1970: with `secs` this says when it ended.
    pub since: u64,
    /// How long it ran, to the look that found it gone, in whole seconds.
    pub secs: u64,
    pub how: End,
}

/// The command that is at work and the program that a Stop on its row ends, as a window is told of it (`Event::Foreground`): the id of the call, the
/// number of the first program that the command started, and how far a Stop has got with it. What runs under that program goes with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Foreground {
    pub call: String,
    pub pid: i32,
    #[serde(default, skip_serializing_if = "StopState::is_plain")]
    pub stop: StopState,
}

/// The programs of the command at work, as the last look found them: the first that it started, which is what a press names, and every one
/// that runs under it, first the handle itself.
#[derive(Debug, Clone)]
struct Fore {
    call: String,
    handle: Key,
    members: Vec<Key>,
}

type Key = (i32, u64);

/// What has been done to a program with Stop.
#[derive(Debug, Default)]
struct Stopping {
    asked_at: Option<Duration>,
    hard_at: Option<Duration>,
    failed: Option<String>,
}

impl Stopping {
    /// Whether a Stop was pressed on it, once or twice: what makes its end a stop and not an end.
    fn was_pressed(&self) -> bool {
        self.asked_at.is_some() || self.hard_at.is_some()
    }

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
    /// The programs that were listed at one look and are gone at the next, not yet taken (`take_gone`).
    gone: Vec<Gone>,
    /// The command at work and its programs, when one command only is at work and its programs are seen (`fore_of`).
    fore: Option<Fore>,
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
            // A command that is over is no longer one that a Stop on its row ends: the next look finds the one that is at work, if any.
            if self.fore.as_ref().is_some_and(|fore| fore.call == id) {
                self.fore = None;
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
        let slack = ms(SLACK);
        self.spans.iter().any(|&(from, to)| born.saturating_add(slack) >= ms(from) && born <= ms(to).saturating_add(slack))
    }

    /// The look: what the system says is under the agent now. A process that began while a command that has ended was being run, and is still
    /// there after it, is left behind once it has been seen so for `SETTLE`; it is listed until it ends. What began when no command ran, or
    /// during one that is still going, is not.
    pub fn look(&mut self, look: &Look) {
        if look.seen.len() >= HEAVY_LOOK {
            return;
        }
        let alive: BTreeSet<Key> = look.seen.iter().map(key_of).collect();
        self.note_gone(look, &alive);
        self.candidates.retain(|key, _| alive.contains(key));
        self.left.retain(|key| alive.contains(key));
        self.stops.retain(|key, _| alive.contains(key));
        let by_pid: BTreeMap<i32, &Seen> = look.seen.iter().map(|seen| (seen.pid, seen)).collect();
        for seen in look.seen {
            let key = key_of(seen);
            if self.left.contains(&key) || is_in_a_pane(seen, &by_pid, look.panes) {
                continue;
            }
            if !self.in_a_span(born_of(seen, look)) {
                continue;
            }
            let first = *self.candidates.entry(key).or_insert(look.at);
            if look.at.saturating_sub(first) >= SETTLE {
                self.candidates.remove(&key);
                self.left.insert(key);
            }
        }
        self.base = self.rows_of(look, &by_pid);
        self.fore = self.fore_of(look, &by_pid);
    }

    /// The programs that the last look listed and this one does not find: each is kept to be told once (`take_gone`), as stopped where a Stop was
    /// pressed on it and as ended where not. A program that was never listed (one that was not seen to stay, the agent's own) is never told.
    fn note_gone(&mut self, look: &Look, alive: &BTreeSet<Key>) {
        for row in &self.base {
            let key = (row.pid, row.since);
            if alive.contains(&key) || self.gone.len() >= MOST_GONE {
                continue;
            }
            let how = if self.stops.get(&key).is_some_and(Stopping::was_pressed) { End::Stopped } else { End::Ended };
            self.gone.push(Gone { name: row.name.clone(), since: row.since, secs: look.unix.saturating_sub(row.since), how });
        }
    }

    /// The programs that went since the last time this was asked, each once, oldest first.
    pub fn take_gone(&mut self) -> Vec<Gone> {
        std::mem::take(&mut self.gone)
    }

    /// The command at work, when one command only is at work: the first program that began while it did (a program that began before its call, or
    /// that was left by a command before it, is not its) and what runs under that program. Two commands at once are two sets of programs that the
    /// time of their beginnings cannot tell apart, so there is none then, and none while nothing of it is seen.
    fn fore_of(&self, look: &Look, by_pid: &BTreeMap<i32, &Seen>) -> Option<Fore> {
        let mut open = self.open.iter();
        let (call, from) = open.next()?;
        if open.next().is_some() {
            return None;
        }
        let earliest = ms(*from).saturating_sub(ms(FORE_SLACK));
        let begun: Vec<&Seen> = look
            .seen
            .iter()
            .filter(|seen| born_of(seen, look) >= earliest && !self.left.contains(&key_of(seen)) && !is_in_a_pane(seen, by_pid, look.panes))
            .collect();
        let begun_pids: BTreeSet<i32> = begun.iter().map(|seen| seen.pid).collect();
        let handle = begun.iter().filter(|seen| !begun_pids.contains(&seen.ppid)).min_by_key(|seen| (seen.started, seen.pid))?;
        let mut members = vec![key_of(handle)];
        let mut at = 0;
        while at < members.len() && members.len() < MOST_SEEN {
            let parent = members[at].0;
            for seen in look.seen.iter().filter(|seen| seen.ppid == parent && !self.left.contains(&key_of(seen))) {
                if !members.contains(&key_of(seen)) {
                    members.push(key_of(seen));
                }
            }
            at += 1;
        }
        Some(Fore { call: call.clone(), handle: key_of(handle), members })
    }

    /// The command that is at work and can be stopped from its row, as it stands at engine time `now`: none, or the one.
    pub fn foreground(&self, now: Duration) -> Vec<Foreground> {
        self.fore
            .iter()
            .map(|fore| Foreground { call: fore.call.clone(), pid: fore.handle.0, stop: self.stops.get(&fore.handle).map_or(StopState::Running, |stopping| stopping.state(now)) })
            .collect()
    }

    /// The rows: one for each program that was left, and not one for what runs under it. A shell is not a row by itself (a shell that the
    /// agent keeps for its commands is not what it left), and stands for what it has left in it.
    fn rows_of(&self, look: &Look, by_pid: &BTreeMap<i32, &Seen>) -> Vec<Left> {
        let listed = |seen: &Seen| self.left.contains(&key_of(seen)) && !is_in_a_pane(seen, by_pid, look.panes);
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
        leads.truncate(MOST_ROWS);
        leads
            .into_iter()
            .map(|seen| {
                let mut tail = seen.tail.clone();
                // A program that prints nowhere that can be read (a pipe to the agent) may have a child that does.
                let mut below = children_of(seen.pid);
                while tail.is_empty() && !below.is_empty() {
                    tail = below.iter().find(|child| !child.tail.is_empty()).map(|child| child.tail.clone()).unwrap_or_default();
                    below = below.iter().flat_map(|child| children_of(child.pid)).collect();
                }
                Left { pid: seen.pid, name: seen.name.clone(), folder: seen.folder.clone(), since: seen.started, tail, stop: StopState::Running }
            })
            .collect()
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

    /// The person pressed Stop on the program `pid`. Only a program in the list is touched, and the first press asks it to end; a press while
    /// that is waited for does nothing; a press after the wait, when it is still there, is the one that ends it with no asking.
    pub fn stop(&mut self, pid: i32, now: Duration) -> Option<Do> {
        let left = self.base.iter().find(|left| left.pid == pid)?;
        let key = (left.pid, left.since);
        let hard = self.press(key, now)?;
        Some(Do { pid, started: key.1, hard })
    }

    /// The person pressed Stop on the row of the command at work, which names its first program (`foreground`). Every program of the command is
    /// to be signalled, the first one first, with the one signal (the press goes through the same asking and the same wait as the row of a
    /// program that was left, kept for the first program); a number that is not the one of the command at work is nothing, so a window that is
    /// wrong or late cannot end any program by it.
    pub fn stop_command(&mut self, pid: i32, now: Duration) -> Vec<Do> {
        let Some(fore) = self.fore.as_ref().filter(|fore| fore.handle.0 == pid).cloned() else {
            return Vec::new();
        };
        let Some(hard) = self.press(fore.handle, now) else {
            return Vec::new();
        };
        fore.members.iter().map(|&(pid, started)| Do { pid, started, hard }).collect()
    }

    /// A press of Stop on the program `key`: whether the signal is the hard one, or none where the program was asked a moment ago and the wait is not over.
    fn press(&mut self, key: Key, now: Duration) -> Option<bool> {
        let stopping = self.stops.entry(key).or_default();
        match stopping.state(now) {
            StopState::Asked => None,
            StopState::Stuck => {
                *stopping = Stopping { asked_at: stopping.asked_at, hard_at: Some(now), failed: None };
                Some(true)
            }
            StopState::Running | StopState::Failed { .. } => {
                *stopping = Stopping { asked_at: Some(now), hard_at: None, failed: None };
                Some(false)
            }
        }
    }

    /// The signal of a Stop could not be sent: to a program of the list, or to one of those of the command at work (what is said is kept for the first).
    pub fn failed(&mut self, pid: i32, why: String) {
        let key = self
            .base
            .iter()
            .find(|left| left.pid == pid)
            .map(|left| (left.pid, left.since))
            .or_else(|| self.fore.as_ref().filter(|fore| fore.members.iter().any(|member| member.0 == pid)).map(|fore| fore.handle));
        if let Some(stopping) = key.and_then(|key| self.stops.get_mut(&key)) {
            stopping.failed = Some(why);
        }
    }
}

fn key_of(seen: &Seen) -> Key {
    (seen.pid, seen.started)
}

/// Milliseconds of a time of the engine's.
fn ms(at: Duration) -> i64 {
    i64::try_from(at.as_millis()).unwrap_or(i64::MAX)
}

/// When a process began, in milliseconds of the engine's own time (before its time zero, when negative): the look's own clock, less how long ago the
/// system says it began. A start is told in whole seconds, so this is right to a second.
fn born_of(seen: &Seen, look: &Look) -> i64 {
    let ago = i64::try_from(look.unix.saturating_sub(seen.started).saturating_mul(1000)).unwrap_or(i64::MAX);
    ms(look.at).saturating_sub(ago)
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
pub fn scan(root: i32) -> Vec<Seen> {
    let mut pids: Vec<i32> = procinfo::child_tree(root).into_iter().filter_map(|pid| i32::try_from(pid).ok()).collect();
    for member in procinfo::group_members(root) {
        if member != root && !pids.contains(&member) {
            pids.push(member);
        }
    }
    pids.truncate(MOST_SEEN);
    pids.into_iter().filter_map(read).collect()
}

/// One process, or none when it is gone, is not ours to read, or says nothing of what it is.
fn read(pid: i32) -> Option<Seen> {
    let started = procinfo::started_secs(pid)?;
    // Windows tells no arguments of another program (`process_args`), so a program there that would have no row at all is named by what the system calls it (`ping`, `node`).
    let args = procinfo::process_args(pid).or_else(|| if cfg!(windows) { procinfo::comm_of(pid).map(|name| vec![name]) } else { None })?;
    let name = name_of(&args);
    if name.is_empty() {
        return None;
    }
    let folder = procinfo::cwd_of(pid).map(|path| path.display().to_string());
    let tail = procinfo::output_file(pid).map(|path| last_lines(&path)).unwrap_or_default();
    Some(Seen { pid, ppid: procinfo::parent_of(pid).unwrap_or(0), started, name, folder, tail })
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

/// The signal of a Stop: to the process that was listed and to no other. A number that has been given to another program since (it began at
/// another second than the one listed) is not touched, and nor is one that is gone: both are what was asked for, nothing to do.
pub fn end(stop: &Do) -> Result<(), String> {
    if procinfo::started_secs(stop.pid) != Some(stop.started) {
        return Ok(());
    }
    let sent = if stop.hard { crate::os_process::kill_hard(stop.pid) } else { crate::os_process::terminate(stop.pid) };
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
mod ends_tests;
#[cfg(test)]
mod foreground_tests;
