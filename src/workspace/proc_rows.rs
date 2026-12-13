//! What runs in a pane, as rows that a person can read: an agent is one row under its own name, a program that the shell started is one
//! row under the words that started it (`npm run dev`, `cargo build`, `node server.js`), and what those started in turn belongs to
//! their row. Cursio's own helper programs (`cursio acp`, `cursio mcp`, `cursio hooks`) are not rows: what they hold is added to the
//! agent that they work for, and the row says so. One list of these is drawn in all three places that show them: the card of the
//! pane (`pane-proc-popover`), the word in the pane's head, and the hover card of the pane's tab.
//!
//! `rows_of` is a pure function of a sample of the processes (`project::pane_process_stats`) and a few facts of the pane, so that a
//! table of trees tests it. What a person sees changes with time as well (a program that ended says Done for a few seconds, one that
//! was told to stop says Stopping until it is gone), and that is what `Roster` keeps between one look and the next.

use crate::project::ProcStat;
use crate::running::{self, Left, StopState};
use crate::vendors::{self, VendorId};
use std::time::{Duration, Instant};

/// How long a program that ended by itself stays in the list, saying Done.
pub(super) const DONE_FOR: Duration = Duration::from_secs(6);
/// How long a program is given to go after it was told to stop. After it, its row says Still running and offers Stop anyway.
pub(super) const STOP_WAIT: Duration = Duration::from_secs(3);
/// How many programs that ended are kept in the list at most.
const DONE_MOST: usize = 4;

/// What kind of thing a row is: an agent, which has its own mark and is asked before it is stopped, or a program of the person's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowKind {
    Agent(VendorId),
    Program,
}

/// How a row stands. A program that runs is Running; one that ended by itself says Done for a few seconds (`DONE_FOR`); one that was told
/// to stop says Stopping until it is gone, and DidNotStop (Still running) when it is still there after `STOP_WAIT`, or when the system refused to end it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowState {
    Running,
    Done,
    Stopping,
    DidNotStop,
}

impl RowState {
    /// What a row says of how it stands, where it has nothing to press: the same words in the card of the pane, in the card of its tab and in the
    /// list of a Thread (`words_running`: `Stopping…`, `Still running`).
    pub(super) fn words(self) -> &'static str {
        match self {
            RowState::Running => tr!("Running"),
            RowState::Done => tr!("Done"),
            RowState::Stopping => tr!(crate::words_running::PROCESSES.asked),
            RowState::DidNotStop => tr!(crate::words_running::PROCESSES.still_running),
        }
    }
}

/// One program of a pane, as a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ProcRow {
    /// An agent by its name, any other program by the words that started it.
    pub name: String,
    /// What the row's own process is called, as a pane's tile calls its program (`ProcStat::name`: `cli.ts` for `bun cli.ts`). `name` is how a
    /// person reads the row; this is how the row is told from the pane's program in front (`is_the_pane_itself`).
    pub program: String,
    /// Where it works, from the home folder (`~/new/app`), for a quiet line under the name.
    pub folder: Option<String>,
    pub state: RowState,
    /// What it holds in memory, in bytes: all of what the row stands for (an agent's row has its helpers' in it).
    pub memory: u64,
    pub kind: RowKind,
    /// The process that the row is: what Stop is told to first.
    pub pid: u32,
    /// Every process the row stands for, `pid` first: what Stop and Stop anyway tell to end.
    pub members: Vec<u32>,
    /// Cursio's helper program is among them, and its memory is in `memory`.
    pub helper: bool,
    /// When the program began, in whole seconds since 1970, where whoever listed it knows (a Thread's engine does: `of_left`); the window's own sample of a
    /// pane has no time to say, and says the memory instead.
    pub since: Option<u64>,
}

impl ProcRow {
    /// A program that a Thread's engine listed (`chat::Event::Running`, the list its tray draws), as a row of a card: the name made one plain line, the folder
    /// from the home, and how its Stop stands as the engine says it (it is the engine that asks the program to end and that tells when it did not). The engine
    /// reads no memory, so the row holds none and says how long the program has been there (`since`); it has no processes of the window's sample to stand for,
    /// because a Stop on it is told to the engine and signals nothing from here.
    pub(super) fn of_left(left: &Left, home: Option<&str>) -> ProcRow {
        let name = running::label(left).unwrap_or_else(|| tr!(crate::words_running::PROCESSES.unnamed).to_string());
        let pid = u32::try_from(left.pid).unwrap_or(0);
        ProcRow {
            program: name.clone(),
            name,
            folder: left.folder.as_deref().map(|folder| crate::activity::cut_path(&from_home(folder, home), FOLDER_LONGEST)),
            state: match running::stop_of(left) {
                StopState::Running => RowState::Running,
                StopState::Asked => RowState::Stopping,
                StopState::Stuck | StopState::Failed { .. } => RowState::DidNotStop,
            },
            memory: 0,
            kind: RowKind::Program,
            pid,
            members: vec![pid],
            helper: false,
            since: Some(left.since),
        }
    }

    /// The program is there still: all but Done.
    pub(super) fn runs(&self) -> bool {
        self.state != RowState::Done
    }

    /// The row is an agent's.
    pub(super) fn is_agent(&self) -> bool {
        matches!(self.kind, RowKind::Agent(_))
    }

    /// Whether the head of a Terminal pane leaves this row out of what it says runs there, because the row is the pane itself: an agent (the
    /// agent is what the pane is; nobody can act on it from the head, and its row, which holds the question that Stop asks, stays the card's),
    /// or the program in front when the pane's tile says it is an agent's (`agent_in_front`), which is how an agent that runs behind another
    /// program shows: omp is `bun cli.ts`, a program as far as the rows can tell.
    pub(super) fn is_the_pane_itself(&self, agent_in_front: Option<&str>) -> bool {
        self.is_agent() || agent_in_front == Some(self.program.as_str())
    }
}

/// What the rows need to know of the pane besides its processes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct PaneFacts {
    /// The folder of the pane's own program: a row whose process did not say where it works is there.
    pub cwd: Option<String>,
    /// The home folder of the person, which the folders of the rows are written from.
    pub home: Option<String>,
    /// The pane shows a Thread. Its agent is the pane's own, and the Thread has the agent's Stop, so the agent is no program of the pane's
    /// and has no row; what the agent started is a row as it is anywhere.
    pub thread: bool,
    /// The agent of the pane's Thread, where a card knows it (`ChatLog::who`). What its engine (`cursio acp`) runs for it is the agent, however the
    /// pieces are called: the script of an adapter and the agent's own program below it, which no card knows by name (`thread_agents`). Only a Thread
    /// reads it; a Terminal counts what it always counted.
    pub agent: Option<VendorId>,
}

/// The longest a folder line is: a longer path loses its middle and keeps the name of the folder it ends in.
const FOLDER_LONGEST: usize = 34;

/// A path as a person writes it from home: `/Users/me/new/app` is `~/new/app`, and home itself `~`.
fn from_home(path: &str, home: Option<&str>) -> String {
    let rest = home.map(|home| home.trim_end_matches(crate::os_paths::separators())).filter(|home| !home.is_empty()).and_then(|home| path.strip_prefix(home));
    match rest {
        Some("") => "~".to_string(),
        Some(rest) if rest.starts_with(crate::os_paths::separators()) => format!("~{}", crate::os_paths::with_slashes(rest)),
        _ => path.to_string(),
    }
}

/// What a process is to the list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Is {
    /// One of Cursio's own programs that run beside an agent: no row.
    Helper,
    Agent(VendorId),
    Program,
}

/// Whether the process is the helper that speaks an agent's protocol in a Thread's pane (`cursio acp`): the agent that it works for is
/// the Thread's own.
fn speaks_for_a_thread(proc: &ProcStat) -> bool {
    proc.own && proc.command.split_whitespace().nth(1) == Some("acp")
}

fn what_is(proc: &ProcStat) -> Is {
    if proc.own {
        return Is::Helper;
    }
    let first = proc.command.split_whitespace().next().unwrap_or_default();
    match vendors::by_binary(&proc.name).or_else(|| vendors::by_binary(first)) {
        Some(vendor) => Is::Agent(vendor),
        None => Is::Program,
    }
}

/// The words of a shell: what an agent ran through one is a program of its own, never a part of the agent. The names are `procinfo`'s, the program's one list of them: this had a list of its own that
/// lacked `xonsh` and `elvish`, so what an agent ran through those was taken for a part of the agent.
fn is_a_shell(word: &str) -> bool {
    crate::procinfo::is_shell(word)
}

/// A program that runs a script: an adapter is such a script, and the agent's own program is one below it. Python is `Python` on a Mac (the
/// framework's own program, which `python3` becomes), and has its version in its name where it is not the one that the system chose
/// (`python3.12`): the e2e script of `fix176_thread_across_agents` showed `1 running` over a Thread whose stand-in was `Python`.
fn is_interpreter(word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    matches!(word.as_str(), "node" | "bun" | "deno" | "tsx" | "ts-node")
        || word.strip_prefix("python").is_some_and(|version| version.chars().all(|ch| ch.is_ascii_digit() || ch == '.'))
}

/// A program that fetches a package and runs it.
fn is_launcher(word: &str) -> bool {
    matches!(word, "npx" | "bunx" | "pnpx" | "uvx" | "pipx" | "yarn" | "pnpm" | "npm")
}

/// The first word of what started the process, by the name of the file: `node` of `node index.js`, `npx` of `npx -y pkg`.
fn first_word(proc: &ProcStat) -> &str {
    let word = proc.command.split_whitespace().next().unwrap_or(&proc.name);
    crate::os_paths::last_part(word)
}

/// Whether `child` is what an engine ran for its Thread: the interpreter of a script, a launcher, or a program that the card of the Thread's agent names (`cursio acp --name
/// Codex -- codex-acp` runs `codex-acp`). Never a shell. The program that the engine was told to run is not read from the engine's own words: what a sample says of a process
/// stops at its first flag (`project::command_words`), so the words after the `--` of `cursio acp --name Codex -- codex-acp` are never in it.
fn is_what_the_engine_ran(child: &ProcStat, vendor: VendorId) -> bool {
    let word = first_word(child);
    !is_a_shell(word) && (is_interpreter(word) || is_launcher(word) || vendors::by_binary(word) == Some(vendor))
}

/// Whether `below` is the agent going on and not something that it started. While the agent is still being launched (`launching`: no process
/// of the chain has been an interpreter yet) whatever the only child is, is the launch going on: `npx` runs the package that it fetched through
/// `sh -c`, which `command_words` tells by the package's name and not as a shell, and a wrapper script runs the adapter. From the adapter's
/// interpreter on it is the same interpreter that runs the process above it, or an interpreter or launcher that a launcher runs: never a
/// shell (what the agent ran through one is a row) and never a program of another name.
fn goes_on(above: &ProcStat, below: &ProcStat, launching: bool) -> bool {
    if launching {
        return true;
    }
    let (up, down) = (first_word(above), first_word(below));
    !is_a_shell(down) && ((is_interpreter(down) && (up == down || is_launcher(up))) || (is_launcher(down) && is_launcher(up)))
}

/// What the engines of a Thread (`cursio acp`) run for the Thread's agent, by the place of each process: what an engine ran first (an adapter
/// is a script that a launcher runs, `node index.js`, or `npx -y pkg`, the shell that `npx` runs it through and the script it ran, or a wrapper
/// script of the person's) and the processes that this hands on to, one below another (the agent's own program, `node cli.js`, `bun cli.ts`).
/// No card knows those names, so the agent was counted as a program that it had started, and `1 running` stood in the head of a Thread that
/// did nothing. The first is chosen by its words (an interpreter, a launcher, a program that the card of the agent names) and else it is the oldest
/// child of the engine that is no shell, which begins the agent before anything else (a wrapper script is none of those words, and the moment before it has
/// become its program is one that a look can fall on, as the first look at a new pane does; a number is no order once the system has gone round its numbers, so
/// what a person began in the Thread, a shell or a program, is no first for being numbered below the agent); a `git` is what the engine runs for the
/// checkpoints and never the agent. The chain ends where the agent has started something: a shell after the adapter's interpreter (what it ran
/// through one is a row), more than one child that is not Cursio's, a program that is not run by the same interpreter, and a process that a
/// card knows already. What is left out is a limit that is said: a program that the agent started with no shell, as the only child of an adapter
/// that the same interpreter runs, is taken for a part of the agent.
fn thread_agents(procs: &[ProcStat], is: &[Is], parent: &[Option<usize>], vendor: VendorId) -> Vec<usize> {
    let kids = |at: usize| -> Vec<usize> { (0..procs.len()).filter(|kid| parent[*kid] == Some(at) && is[*kid] != Is::Helper).collect() };
    let mut found: Vec<usize> = Vec::new();
    for engine in (0..procs.len()).filter(|at| is[*at] == Is::Helper && speaks_for_a_thread(&procs[*at])) {
        let mut firsts: Vec<usize> = kids(engine).into_iter().filter(|kid| first_word(&procs[*kid]) != "git").collect();
        firsts.sort_by_key(|kid| (!is_what_the_engine_ran(&procs[*kid], vendor), is_a_shell(first_word(&procs[*kid])), procs[*kid].pid));
        let Some(&first) = firsts.first() else { continue };
        let mut launching = true;
        let mut at = first;
        loop {
            let part = match is[at] {
                Is::Program => true,
                // The shell that a launcher runs its package through is told by the package's name, which a card may know as the adapter's
                // (`sh -c claude-agent-acp`), and is a shell by the name the system gave it.
                Is::Agent(known) => launching && known == vendor && is_a_shell(&procs[at].name),
                Is::Helper => false,
            };
            if !part || found.contains(&at) {
                break;
            }
            found.push(at);
            if is_interpreter(first_word(&procs[at])) {
                launching = false;
            }
            let below = kids(at);
            let [only] = below.as_slice() else { break };
            if !goes_on(&procs[at], &procs[*only], launching) {
                break;
            }
            at = *only;
        }
    }
    found
}

/// The rows of what runs in a pane, from a sample of the processes under its program (`project::pane_process_stats`: the pane's own
/// program is not in it). The agents come first, and each program after them in the order it was started (a process number only grows):
/// the system lists the children of a program in no order that stays, and a list whose rows changed places at every look would have a
/// person aim at one row and press another.
///
/// - An agent is one row, under the name of its vendor. The same agent's other processes (what it was started through, what it started
///   of itself) belong to it, and so does a program that only started it (`npx omp`): its memory is added.
/// - A program that the shell started is one row, and what it started belongs to it (`npm run dev` is the one row of npm, the shell it
///   ran and the server). What an agent started is a row of its own: a server that an agent began is what a person wants to see and stop.
/// - Cursio's own helpers are no rows. What they hold is added to the agent they work for: the nearest above them, or else the nearest
///   below. A helper with no agent in the pane is dropped.
/// - What an agent keeps for itself below a Thread's engine (the server of a tool, a kernel, a language server: `ProcStat::machinery`) is the agent's, not a
///   row, where a card knows the agent (`PaneFacts::agent`): the Thread at rest runs nothing (b716). What a tool or the person ran is a row as it was.
/// - In a Thread the agent that `cursio acp` works for is the pane itself, and has no row (`PaneFacts::thread`): the one place that says
///   so, for the card, the word in the head and the card of the tab alike. An engine that is not a known agent (an adapter of one's own)
///   keeps its row: it cannot be told from a program, and a row too many is better than a program that a person cannot stop.
/// - Where a card knows the Thread's agent (`PaneFacts::agent`), what the engine runs for it is the agent too, however its pieces are called: a
///   wrapper script, the shell that a launcher runs its package through, the script of an adapter and the agent's own program below it
///   (`thread_agents`). What the agent started through a shell is a row.
pub(super) fn rows_of(procs: &[ProcStat], pane: &PaneFacts) -> Vec<ProcRow> {
    let n = procs.len();
    let mut is: Vec<Is> = procs.iter().map(what_is).collect();
    let parent: Vec<Option<usize>> =
        procs.iter().enumerate().map(|(at, proc)| procs.iter().position(|other| other.pid == proc.ppid).filter(|above| *above != at)).collect();
    // In a Thread whose agent a card knows, what its engine runs for it is the agent, whatever the pieces are called (`thread_agents`).
    if let (true, Some(vendor)) = (pane.thread, pane.agent) {
        for at in thread_agents(procs, &is, &parent, vendor) {
            is[at] = Is::Agent(vendor);
        }
    }
    // The processes above one, nearest first. A list that is a ring is walked once round.
    let above = |at: usize| -> Vec<usize> {
        let mut found = Vec::new();
        let mut next = parent[at];
        while let Some(up) = next {
            if up == at || found.contains(&up) {
                break;
            }
            found.push(up);
            next = parent[up];
        }
        found
    };
    let above: Vec<Vec<usize>> = (0..n).map(above).collect();
    // What an agent keeps for itself below the Thread's engine is the agent's, as `cursio mcp` is: the server of a tool, a kernel, a language server
    // (`ProcStat::machinery`, told by `command_words::is_agent_machinery`) and what such a program started in turn. A Thread at rest has nothing running,
    // whatever its agent keeps beside it (b716). Only where a card knows the agent: for any other, and in a Terminal, they are programs as they were.
    if pane.thread && pane.agent.is_some() {
        let under_an_engine = |at: usize| above[at].iter().any(|up| is[*up] == Is::Helper && speaks_for_a_thread(&procs[*up]));
        let kept: Vec<usize> = (0..n)
            .filter(|at| is[*at] == Is::Program && under_an_engine(*at))
            .filter(|at| procs[*at].machinery || above[*at].iter().any(|up| is[*up] == Is::Program && procs[*up].machinery))
            .collect();
        for at in kept {
            is[at] = Is::Helper;
        }
    }
    // `home[at]`: the row that the process belongs to, by the place of the process that is that row.
    let mut home: Vec<Option<usize>> = vec![None; n];
    // The agents. One that has the same vendor's agent above it belongs to the top-most of them.
    for at in (0..n).filter(|at| matches!(is[*at], Is::Agent(_))) {
        let top = above[at].iter().rev().find(|up| is[**up] == is[at]).copied();
        home[at] = Some(top.unwrap_or(at));
    }
    // A program that started an agent, and only so: it belongs to the nearest agent below it. (An agent's own row is its place.)
    let roots: Vec<usize> = (0..n).filter(|at| matches!(is[*at], Is::Agent(_)) && home[*at] == Some(*at)).collect();
    for at in roots {
        for up in &above[at] {
            if is[*up] == Is::Program && home[*up].is_none() {
                home[*up] = Some(at);
            }
        }
    }
    // The other programs, from the top of the tree down: one that has a program above it (that is a row, or belongs to one) belongs to it.
    let mut order: Vec<usize> = (0..n).filter(|at| is[*at] == Is::Program && home[*at].is_none()).collect();
    order.sort_by_key(|at| (above[*at].len(), *at));
    for at in order {
        let up = above[at].iter().find(|up| is[**up] == Is::Program && home[**up].is_some_and(|row| is[row] == Is::Program));
        home[at] = Some(up.and_then(|up| home[*up]).unwrap_or(at));
    }
    // The helpers: what they hold is the memory of the agent they work for.
    let mut helped: Vec<usize> = Vec::new();
    // The rows (by the place of the process that is the row) of the agents that a Thread's own helper works for.
    let mut engines: Vec<usize> = Vec::new();
    for at in (0..n).filter(|at| is[*at] == Is::Helper) {
        let nearest_above = above[at].iter().find(|up| matches!(is[**up], Is::Agent(_))).and_then(|up| home[*up]);
        let nearest_below = (0..n)
            .filter(|below| matches!(is[*below], Is::Agent(_)))
            .filter_map(|below| above[below].iter().position(|up| *up == at).map(|steps| (steps, below)))
            .min()
            .and_then(|(_, below)| home[below]);
        if let Some(row) = nearest_above.or(nearest_below) {
            home[at] = Some(row);
            helped.push(row);
            if speaks_for_a_thread(&procs[at]) {
                engines.push(row);
            }
        }
    }
    let mut rows: Vec<ProcRow> = Vec::new();
    for at in (0..n).filter(|at| home[*at] == Some(*at) && !(pane.thread && engines.contains(at))) {
        // The row's own process first, and then what belongs to it in the order of the sample.
        let mut members = vec![at];
        members.extend((0..n).filter(|member| *member != at && home[*member] == Some(at)));
        let folder = procs[at].cwd.clone().or_else(|| pane.cwd.clone()).map(|folder| from_home(&folder, pane.home.as_deref()));
        let (name, kind) = match is[at] {
            Is::Agent(vendor) => (vendor.spec().chip_label.to_string(), RowKind::Agent(vendor)),
            _ => (if procs[at].command.is_empty() { procs[at].name.clone() } else { procs[at].command.clone() }, RowKind::Program),
        };
        rows.push(ProcRow {
            name,
            program: procs[at].name.clone(),
            folder: folder.map(|folder| crate::activity::cut_path(&folder, FOLDER_LONGEST)),
            state: RowState::Running,
            memory: members.iter().map(|member| procs[*member].rss_bytes).sum(),
            kind,
            pid: procs[at].pid,
            members: members.iter().map(|member| procs[*member].pid).collect(),
            helper: helped.contains(&at),
            since: None,
        });
    }
    // The agents first; each kind oldest first.
    rows.sort_by_key(|row| (!row.is_agent(), row.pid));
    rows
}

/// What the window remembers of the rows of one pane between one look and the next, which is what turns a list of what runs into what a
/// person sees happen: a program that ended by itself says Done for `DONE_FOR`, one that was told to stop says Stopping until it is gone
/// (and then is not there, as it was asked), and says that it did not stop when it is still there `STOP_WAIT` after, or when the system refused to end it.
#[derive(Debug, Default)]
pub(super) struct Roster {
    /// The rows of the last look, as the sample had them.
    last: Vec<ProcRow>,
    /// Programs that ended by themselves, and when the window saw that they had.
    done: Vec<(ProcRow, Instant)>,
    /// Programs that were told to stop, and when.
    told: Vec<(u32, Instant)>,
    /// Programs that the system would not end, each with the reason it gave: the row says it under its name until the person tries again or the program is gone.
    refused: Vec<(u32, String)>,
    /// The window was asked to draw again at this time, for a row that is to go.
    woken: Option<Instant>,
}

impl Roster {
    /// The program with this pid was told to stop (again, when it is Stop anyway: the wait begins anew).
    pub(super) fn told_to_stop(&mut self, pid: u32, now: Instant) {
        self.told.retain(|(told, _)| *told != pid);
        self.refused.retain(|(refused, _)| *refused != pid);
        self.told.push((pid, now));
    }

    /// The system would not end the program with this pid, and said why: its row says that it did not stop, with the reason, and offers to try again.
    pub(super) fn refused_to_stop(&mut self, pid: u32, why: String) {
        self.told.retain(|(told, _)| *told != pid);
        self.refused.retain(|(refused, _)| *refused != pid);
        self.refused.push((pid, why));
    }

    /// What the system said when it would not end the program with this pid, while the program is there and has not been told again.
    pub(super) fn refusal_of(&self, pid: u32) -> Option<&str> {
        self.refused.iter().find(|(refused, _)| *refused == pid).map(|(_, why)| why.as_str())
    }

    /// Everything that the row of the program with this pid stood for at the last look.
    pub(super) fn members_of(&self, pid: u32) -> Option<Vec<u32>> {
        self.last.iter().find(|row| row.pid == pid).map(|row| row.members.clone())
    }

    /// When the program was told to stop, if it was and is still there.
    pub(super) fn told_at(&self, pid: u32) -> Option<Instant> {
        self.told.iter().find(|(told, _)| *told == pid).map(|(_, at)| *at)
    }

    /// The rows as a person sees them now, from the rows that the sample has (`rows_of`: all Running): what is in the sample first, in its
    /// order, each in the state its pid has been put in, and after them the programs that ended by themselves a moment ago, saying Done.
    pub(super) fn settle(&mut self, rows: Vec<ProcRow>, now: Instant) -> Vec<ProcRow> {
        let there = |pid: u32, rows: &[ProcRow]| rows.iter().any(|row| row.pid == pid);
        for gone in self.last.iter().filter(|old| !there(old.pid, &rows)) {
            // A program that was told to stop is gone as it was asked: nothing is said of it. Any other ended by itself.
            if self.told.iter().all(|(told, _)| *told != gone.pid) {
                self.done.retain(|(row, _)| row.pid != gone.pid);
                self.done.push((ProcRow { state: RowState::Done, ..gone.clone() }, now));
            }
        }
        self.told.retain(|(pid, _)| there(*pid, &rows));
        self.refused.retain(|(pid, _)| there(*pid, &rows));
        self.done.retain(|(row, at)| now.saturating_duration_since(*at) < DONE_FOR && !there(row.pid, &rows));
        if self.done.len() > DONE_MOST {
            self.done.drain(..self.done.len() - DONE_MOST);
        }
        self.last = rows.clone();
        let mut shown: Vec<ProcRow> = rows
            .into_iter()
            .map(|row| match self.told_at(row.pid) {
                _ if self.refusal_of(row.pid).is_some() => ProcRow { state: RowState::DidNotStop, ..row },
                Some(at) if now.saturating_duration_since(at) >= STOP_WAIT => ProcRow { state: RowState::DidNotStop, ..row },
                Some(_) => ProcRow { state: RowState::Stopping, ..row },
                None => row,
            })
            .collect();
        shown.extend(self.done.iter().map(|(row, _)| row.clone()));
        shown
    }

    /// How long until the last look is out of date for what a person sees (a Done row that is to go), and the window is to draw again;
    /// none when nothing is about to change or it was asked for already.
    pub(super) fn wake_in(&mut self, now: Instant) -> Option<Duration> {
        if self.woken.is_some_and(|at| at > now) {
            return None;
        }
        let soonest = self.done.iter().map(|(_, at)| (*at + DONE_FOR).saturating_duration_since(now)).min()?;
        let after = soonest + Duration::from_millis(50);
        self.woken = Some(now + after);
        Some(after)
    }
}

#[cfg(test)]
mod shells_tests {
    use super::*;

    #[test]
    fn the_shells_of_the_rows_are_the_shells_that_the_program_knows_and_no_other_program() {
        for shell in ["zsh", "-zsh", "bash", "-bash", "fish", "sh", "dash", "ksh", "tcsh", "csh", "nu", "pwsh", "xonsh", "elvish", "login"] {
            assert!(is_a_shell(shell), "{shell} is a shell");
        }
        for program in ["node", "python3", "claude", "git", "cursio", "npx", "bun", "codex-acp"] {
            assert!(!is_a_shell(program), "{program} is no shell");
        }
    }
}
