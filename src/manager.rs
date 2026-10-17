//! Multi-agent manager roster, shared ask queue, and team rig presets.
//!
//! This module sits between the session server's panes (`wire::PaneInfo`), the unified waiting queue
//! (`waiting::Queue`), and multi-agent rigs (`rigs`, `config::RigConfig`):
//! - `ManagerRoster` aggregates active agent panes across tabs, git worktrees, and machines into a
//!   single view with normalized status (`Working | Waiting | Idle | Failed`), branch/worktree context,
//!   and a shared ask queue so a user or lead agent can inspect and answer any worker's pending ask.
//! - `TeamPreset` provides built-in multi-agent team templates (`Starter: Builder + Reviewer` and
//!   `Lead + 2 Workers`) and generates `RigConfig` / `rigs::Plan` launch plans with coordinated
//!   role prompts (`dev-build`, `dev-review`, `dev-lead`).

use crate::config::{RigConfig, SeatConfig};
use crate::control::Args;
use crate::sessions::Product;
use crate::waiting::{Key, Place, Queue, Refused, Standing, Taken, Waiting};
use crate::wire::{AgentState, FeedEvent, FeedKind, PaneInfo};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant};

/// Role prompt identifier for an implementation / builder seat.
pub const ROLE_DEV_BUILD: &str = "dev-build";
/// Role prompt identifier for an adversarial code reviewer seat.
pub const ROLE_DEV_REVIEW: &str = "dev-review";
/// Role prompt identifier for a coordinator / lead seat.
pub const ROLE_DEV_LEAD: &str = "dev-lead";

// ---- The feed -----------------------------------------------------------------------------------

/// How many lines the server keeps of what the panes that a pane started did, for each pane that started any. They are kept in
/// memory only: nothing of them is written down, and a server that is started again has none.
pub const FEED_KEPT: usize = 50;

/// How many characters of what a pane asked, or why it failed, go into a line.
const FEED_SAID: usize = 160;

/// One line of a ring, as the server keeps it.
#[derive(Clone, Debug)]
struct Entry {
    n: u64,
    at: Instant,
    pane: u32,
    name: String,
    kind: FeedKind,
    took: Option<Duration>,
    said: Option<String>,
}

impl Entry {
    /// The line as it is told: how long ago it was by the clock the caller has now.
    fn event(&self, now: Instant) -> FeedEvent {
        FeedEvent {
            n: self.n,
            pane: self.pane,
            name: self.name.clone(),
            kind: self.kind,
            ago: now.saturating_duration_since(self.at).as_secs(),
            took: self.took.map(|took| took.as_secs()),
            said: self.said.clone(),
        }
    }
}

/// What the server remembers of the panes that one pane started: the last `FEED_KEPT` things that happened to them, and what each of
/// them did last, so that the same thing twice is told once. It does not read a clock: the moments are the caller's (`at`, `now`).
#[derive(Debug, Default)]
pub struct Ring {
    /// Oldest first.
    kept: VecDeque<Entry>,
    /// What each pane did last, as far as it was told. A pane that is at work has nothing standing.
    standing: HashMap<u32, FeedKind>,
    /// How many lines were ever kept: the number of the newest.
    count: u64,
}

impl Ring {
    /// A pane is at work. There is nothing to tell of that, but it is no longer what it last was, so that its next question, failure or
    /// finish is news again.
    pub fn working(&mut self, pane: u32) {
        self.standing.remove(&pane);
    }

    /// Keeps what happened to a pane, and says it as a line; none when the pane was in that state already (it asked twice in a row, or
    /// two ways of ending were seen). What it asked or why it failed is redacted and cut to one line.
    pub fn note(&mut self, at: Instant, pane: u32, name: &str, kind: FeedKind, took: Option<Duration>, said: Option<&str>) -> Option<FeedEvent> {
        if self.standing.get(&pane) == Some(&kind) {
            return None;
        }
        self.count += 1;
        let entry = Entry {
            n: self.count,
            at,
            pane,
            name: name.trim().to_string(),
            kind,
            took,
            said: said.map(one_line_of).filter(|said| !said.is_empty()),
        };
        let told = entry.event(at);
        self.kept.push_back(entry);
        while self.kept.len() > FEED_KEPT {
            self.kept.pop_front();
        }
        self.standing.insert(pane, kind);
        // The ring forgets panes as it forgets their lines: what stands for a pane that has none left is of no use.
        if self.standing.len() > 2 * FEED_KEPT {
            let kept = &self.kept;
            self.standing.retain(|pane, _| kept.iter().any(|entry| entry.pane == *pane));
        }
        Some(told)
    }

    /// What is kept, newest first, with how long ago each line was at `now`.
    pub fn events(&self, now: Instant) -> Vec<FeedEvent> {
        self.kept.iter().rev().map(|entry| entry.event(now)).collect()
    }
}

/// What a pane said, in one line: the first with something in it, with the secrets taken out, cut to `FEED_SAID` characters.
fn one_line_of(said: &str) -> String {
    let redacted = crate::report::redact(said.trim());
    let line = redacted.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    if line.chars().count() <= FEED_SAID {
        return line.to_string();
    }
    let mut cut: String = line.chars().take(FEED_SAID - 1).collect();
    cut.push('\u{2026}');
    cut
}

/// A span of time in the short words of a line of the feed: `40s`, `4m`, `2h`, `3d`.
fn span_words(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m", secs / 60),
        3600..=86_399 => format!("{}h", secs / 3600),
        _ => format!("{}d", secs / 86_400),
    }
}

/// How long ago a line was: `now` for the first few seconds, then the span.
pub fn ago_words(secs: u64) -> String {
    if secs < 5 { "now".to_string() } else { span_words(secs) }
}

/// What a line says happened, in the words of the feed: `started`, `finished in 4m`, `waiting for you`, `failed`, `ended`.
pub fn line_words(kind: FeedKind, took: Option<u64>) -> String {
    match (kind, took) {
        (FeedKind::Started, _) => "started".to_string(),
        (FeedKind::Finished, Some(secs)) if secs > 0 => format!("finished in {}", span_words(secs)),
        (FeedKind::Finished, _) => "finished".to_string(),
        (FeedKind::Waiting, _) => "waiting for you".to_string(),
        (FeedKind::Failed, _) => "failed".to_string(),
        (FeedKind::Ended, _) => "ended".to_string(),
    }
}

/// A line of a feed as a window keeps it: what the server told, and the moment it happened by this computer's clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub event: FeedEvent,
    pub at: Instant,
}

/// Takes lines that the server told into what a window keeps of one feed: a line that is there already (told as news, and again in the
/// ring that was asked for) stays as it was, the newest is first, and no more than `FEED_KEPT` are kept.
pub fn take_told(kept: &mut Vec<Told>, arrived: Vec<FeedEvent>, now: Instant) {
    for event in arrived {
        if kept.iter().any(|told| told.event.n == event.n) {
            continue;
        }
        let at = now.checked_sub(Duration::from_secs(event.ago)).unwrap_or(now);
        kept.push(Told { event, at });
    }
    kept.sort_by_key(|told| std::cmp::Reverse(told.event.n));
    kept.truncate(FEED_KEPT);
}

/// How the panes that a manager started stand now (from the family, not from the ring): the numbers that the line over the feed says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub working: usize,
    /// Waiting for the person.
    pub asking: usize,
    pub failed: usize,
    pub done: usize,
}

impl Count {
    /// How many panes are counted.
    pub fn panes(self) -> usize {
        self.working + self.asking + self.failed + self.done
    }

    /// `2 working, 1 needs you`: what works first, then what wants the person, what failed, and what is done.
    pub fn words(self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.working > 0 {
            parts.push(format!("{} working", self.working));
        }
        match self.asking {
            0 => {}
            1 => parts.push("1 needs you".to_string()),
            many => parts.push(format!("{many} need you")),
        }
        if self.failed > 0 {
            parts.push(format!("{} failed", self.failed));
        }
        if self.done > 0 {
            parts.push(format!("{} done", self.done));
        }
        if parts.is_empty() { "nothing running".to_string() } else { parts.join(", ") }
    }
}

/// A line of the feed as it is shown: who, what happened, how long ago.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub n: u64,
    pub pane: u32,
    /// What the pane is called now when the window has it, else what it was called then, else its number.
    pub name: String,
    pub kind: FeedKind,
    /// What happened: `finished in 4m`.
    pub words: String,
    /// How long ago: `now`, `40s`, `4m`.
    pub ago: String,
    /// What the pane asked or why it failed, for the line's tooltip.
    pub said: Option<String>,
    /// Whether the window has the pane, so that the line can open it.
    pub there: bool,
}

/// The lines of a feed, newest first, as they are shown at `now`. `name_of` is what the window calls a pane that it has; `is_there`
/// says whether it has it.
pub fn lines(told: &[Told], now: Instant, name_of: impl Fn(u32) -> Option<String>, is_there: impl Fn(u32) -> bool) -> Vec<Line> {
    told.iter()
        .map(|told| {
            let event = &told.event;
            let name = name_of(event.pane)
                .filter(|name| !name.trim().is_empty())
                .or_else(|| Some(event.name.clone()).filter(|name| !name.is_empty()))
                .unwrap_or_else(|| format!("agent {}", event.pane));
            Line {
                n: event.n,
                pane: event.pane,
                name,
                kind: event.kind,
                words: line_words(event.kind, event.took),
                ago: ago_words(now.saturating_duration_since(told.at).as_secs()),
                said: event.said.clone(),
                there: is_there(event.pane),
            }
        })
        .collect()
}

/// What the window tells a manager's two views of its feed (the Sessions row, the strip over its chat): how its panes stand, and what
/// they did lately.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Feed {
    pub count: Count,
    pub lines: Vec<Line>,
}

impl Feed {
    /// Whether there is nothing to show: no pane under the manager, and nothing that any did.
    pub fn is_empty(&self) -> bool {
        self.count.panes() == 0 && self.lines.is_empty()
    }
}

// ---- Worker Roster & Shared Ask Queue -----------------------------------------------------------

/// Normalized status of a worker pane in `ManagerRoster`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkerStatus {
    Working,
    Waiting,
    Idle,
    Failed,
}

impl WorkerStatus {
    pub fn word(self) -> &'static str {
        match self {
            WorkerStatus::Working => "working",
            WorkerStatus::Waiting => "waiting",
            WorkerStatus::Idle => "idle",
            WorkerStatus::Failed => "failed",
        }
    }
}

/// Summary of a pending approval, question, plan, or sign-in on a worker pane.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingAsk {
    pub id: String,
    pub kind: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    pub free_text: bool,
}

impl PendingAsk {
    pub fn from_waiting(waiting: &Waiting) -> Self {
        PendingAsk {
            id: waiting.id.as_str().to_string(),
            kind: waiting.kind.word().to_ascii_lowercase(),
            title: waiting.title.clone(),
            options: waiting.options.iter().map(|c| c.label.clone()).collect(),
            free_text: waiting.free_text,
        }
    }
}

/// An entry in the roster's shared ask queue across all workers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedAsk {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    pub pane: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<String>,
    pub agent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    pub ask: PendingAsk,
}

/// One worker pane in `ManagerRoster`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerEntry {
    pub pane: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// Full pane name or `<rig>/<seat>` identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Rig name when the worker is a seat of a rig.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rig: Option<String>,
    /// Seat name within the rig, or the pane's own name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<String>,
    /// Resolved coding agent `Product` when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<Product>,
    /// Short agent identifier (`claude`, `codex`, `cursor`, `omp`, `pi`, `opencode`, `gemini`, etc.).
    pub agent: String,
    /// Working directory of the worker pane.
    pub worktree: String,
    /// Git branch of `worktree`, when inside a git repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Current worker status (`Working | Waiting | Idle | Failed`).
    pub status: WorkerStatus,
    /// Current task or activity summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// Pending approval or question when `status == WorkerStatus::Waiting`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_ask: Option<PendingAsk>,
}

/// Aggregated roster of active agent workers across tabs, worktrees, and machines,
/// paired with a unified shared ask queue.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagerRoster {
    pub workers: Vec<WorkerEntry>,
    pub ask_queue: Vec<SharedAsk>,
}

impl ManagerRoster {
    /// Builds a `ManagerRoster` from local panes and the shared `waiting::Queue`, resolving git branches from disk.
    pub fn from_panes(panes: &[PaneInfo], queue: &Queue) -> Self {
        let grouped = [(None, panes.to_vec())];
        Self::from_machine_panes(&grouped, queue)
    }

    /// Builds a `ManagerRoster` across one or more machines, resolving local git branches via `handoff::branch_of`.
    pub fn from_machine_panes(panes: &[(Option<String>, Vec<PaneInfo>)], queue: &Queue) -> Self {
        Self::from_machine_panes_with_branches(panes, queue, |machine, cwd| {
            if machine.is_some() || cwd.trim().is_empty() {
                None
            } else {
                crate::handoff::branch_of(Path::new(cwd))
            }
        })
    }

    /// Builds a `ManagerRoster` using a custom branch resolver `(machine, cwd) -> Option<String>`.
    pub fn from_machine_panes_with_branches<F>(
        panes: &[(Option<String>, Vec<PaneInfo>)],
        queue: &Queue,
        mut branch_of: F,
    ) -> Self
    where
        F: FnMut(Option<&str>, &str) -> Option<String>,
    {
        let standings = queue.standings();
        let mut workers = Vec::new();
        for (machine, list) in panes {
            for pane in list {
                let key: Key = (machine.clone(), pane.id);
                let waiting = queue.of_pane(&key);
                let standing = standings.get(&key);
                let product = detect_pane_product(pane);
                let rig_seat = parse_rig_seat(pane.name.as_deref());
                let state = pane.status.as_ref().map(|s| s.state);
                let is_worker = state.is_some()
                    || waiting.is_some()
                    || standing.is_some()
                    || product.is_some()
                    || rig_seat.is_some()
                    || is_agent_command(&pane.process);
                if !is_worker {
                    continue;
                }

                let (rig, seat, role) = match rig_seat {
                    Some((r, s)) => (Some(r), Some(s), pane.name.clone()),
                    None => {
                        let clean = pane.name.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
                        (None, clean.clone(), clean)
                    }
                };

                let status = resolve_worker_status(state, waiting, standing);
                let pending_ask = waiting.map(PendingAsk::from_waiting);
                let task = pane
                    .status
                    .as_ref()
                    .and_then(|s| s.activity.as_deref().or(s.message.as_deref()).or(s.task.as_deref()))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .or_else(|| pending_ask.as_ref().map(|ask| ask.title.clone()))
                    .or_else(|| {
                        pane.title
                            .as_deref()
                            .map(str::trim)
                            .filter(|t| !t.is_empty())
                            .map(str::to_string)
                    });
                let agent = product
                    .map(|p| crate::accounts::product_slug(p).to_string())
                    .or_else(|| waiting.map(|w| w.agent.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()))
                    .or_else(|| {
                        pane.status
                            .as_ref()
                            .and_then(|s| s.agent.as_deref())
                            .map(|a| a.trim().to_ascii_lowercase())
                            .filter(|s| !s.is_empty())
                    })
                    .unwrap_or_else(|| command_slug(&pane.process));
                let worktree = pane.cwd.clone().unwrap_or_default();
                let branch = branch_of(machine.as_deref(), &worktree);

                workers.push(WorkerEntry {
                    pane: pane.id,
                    machine: machine.clone(),
                    role,
                    rig,
                    seat,
                    product,
                    agent,
                    worktree,
                    branch,
                    status,
                    task,
                    pending_ask,
                });
            }
        }

        // Build the shared ask queue in `waiting::Queue::ordered()` priority order.
        let mut ask_queue = Vec::new();
        for waiting in queue.ordered() {
            let worker = workers
                .iter()
                .find(|w| w.machine.as_deref() == waiting.machine() && w.pane == waiting.pane());
            let ask = PendingAsk::from_waiting(waiting);
            ask_queue.push(SharedAsk {
                machine: waiting.machine().map(str::to_string),
                pane: waiting.pane(),
                role: worker.and_then(|w| w.role.clone()).or_else(|| waiting.place.clone()),
                seat: worker.and_then(|w| w.seat.clone()),
                agent: worker
                    .map(|w| w.agent.clone())
                    .unwrap_or_else(|| waiting.agent.to_ascii_lowercase()),
                branch: worker.and_then(|w| w.branch.clone()),
                ask,
            });
        }

        ManagerRoster { workers, ask_queue }
    }

    /// Number of workers currently in `WorkerStatus::Working`.
    pub fn working_count(&self) -> usize {
        self.workers.iter().filter(|w| w.status == WorkerStatus::Working).count()
    }

    /// Number of workers currently in `WorkerStatus::Waiting`.
    pub fn waiting_count(&self) -> usize {
        self.workers.iter().filter(|w| w.status == WorkerStatus::Waiting).count()
    }

    /// Number of workers currently in `WorkerStatus::Idle`.
    pub fn idle_count(&self) -> usize {
        self.workers.iter().filter(|w| w.status == WorkerStatus::Idle).count()
    }

    /// Number of workers currently in `WorkerStatus::Failed`.
    pub fn failed_count(&self) -> usize {
        self.workers.iter().filter(|w| w.status == WorkerStatus::Failed).count()
    }

    /// The highest-priority pending ask across all workers, if any.
    pub fn next_ask(&self) -> Option<&SharedAsk> {
        self.ask_queue.first()
    }

    /// Looks up a worker by pane ID (`"3"`), full role (`"team/builder"`), or unique seat/role prefix.
    pub fn find_worker(&self, target: &str) -> Option<&WorkerEntry> {
        let wanted = target.trim();
        if wanted.is_empty() {
            return None;
        }
        if let Ok(id) = wanted.parse::<u32>()
            && let Some(found) = self.workers.iter().find(|w| w.machine.is_none() && w.pane == id)
        {
            return Some(found);
        }
        if let Some((machine, rest)) = wanted.split_once(':')
            && let Ok(id) = rest.parse::<u32>()
            && let Some(found) = self
                .workers
                .iter()
                .find(|w| w.machine.as_deref() == Some(machine) && w.pane == id)
        {
            return Some(found);
        }
        let lower = wanted.to_ascii_lowercase();
        if let Some(exact) = self.workers.iter().find(|w| {
            w.role.as_deref().is_some_and(|r| r.eq_ignore_ascii_case(wanted))
                || w.seat.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(wanted))
        }) {
            return Some(exact);
        }
        let matches: Vec<&WorkerEntry> = self
            .workers
            .iter()
            .filter(|w| {
                w.role.as_deref().is_some_and(|r| r.to_ascii_lowercase().starts_with(&lower))
                    || w.seat.as_deref().is_some_and(|s| s.to_ascii_lowercase().starts_with(&lower))
            })
            .collect();
        (matches.len() == 1).then(|| matches[0])
    }

    /// Finds a pending ask by worker target (pane ID, role/seat name) or ask ID (`:3#1`).
    pub fn find_ask(&self, target: &str) -> Option<&SharedAsk> {
        let wanted = target.trim();
        if let Some(by_id) = self.ask_queue.iter().find(|a| a.ask.id == wanted) {
            return Some(by_id);
        }
        let worker = self.find_worker(wanted)?;
        self.ask_queue
            .iter()
            .find(|a| a.machine == worker.machine && a.pane == worker.pane)
    }

    /// Answers a worker's pending ask through the shared `waiting::Queue`.
    /// `target` may be a pane number (`"3"`), a role/seat name (`"builder"`, `"team/builder"`), or an ask ID (`":3#1"`).
    /// `choice` may be a 1-based option index (`"1"`), an option label (`"Allow"`), `"skip"`, or free text.
    pub fn answer_worker(
        &self,
        queue: &mut Queue,
        target: &str,
        choice: &str,
        now: Instant,
    ) -> Result<Taken, Refused> {
        let key = if let Some(shared) = self.find_ask(target) {
            (shared.machine.clone(), shared.pane)
        } else if let Some(worker) = self.find_worker(target) {
            (worker.machine.clone(), worker.pane)
        } else if let Ok(pane) = target.trim().parse::<u32>() {
            (None, pane)
        } else {
            return Err(Refused::Gone);
        };
        queue.answer_choice(&key, Place::Rail, choice, now)
    }
}

fn resolve_worker_status(
    agent: Option<AgentState>,
    waiting: Option<&Waiting>,
    standing: Option<&Standing>,
) -> WorkerStatus {
    if waiting.is_some() || matches!(standing, Some(Standing::Asks(_))) {
        return WorkerStatus::Waiting;
    }
    match agent {
        Some(AgentState::Waiting) => {
            if matches!(standing, Some(Standing::Answered)) {
                WorkerStatus::Working
            } else {
                WorkerStatus::Waiting
            }
        }
        Some(AgentState::Working) => WorkerStatus::Working,
        Some(AgentState::Error) => WorkerStatus::Failed,
        Some(AgentState::Done) | None => WorkerStatus::Idle,
    }
}

fn parse_rig_seat(name: Option<&str>) -> Option<(String, String)> {
    let name = name?.trim();
    let (rig, seat) = name.split_once('/')?;
    let rig = rig.trim();
    let seat = seat.trim();
    (!rig.is_empty() && !seat.is_empty()).then(|| (rig.to_string(), seat.to_string()))
}

fn detect_pane_product(pane: &PaneInfo) -> Option<Product> {
    let words: Vec<String> = pane
        .process
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let who = pane
        .status
        .as_ref()
        .and_then(|s| s.agent.as_deref())
        .or(pane.title.as_deref())
        .unwrap_or("");
    crate::accounts::product_for_command(&words, who)
}

fn is_agent_command(command: &str) -> bool {
    for word in command.split_whitespace() {
        let base = Path::new(word).file_name().and_then(|s| s.to_str()).unwrap_or(word);
        if crate::accounts::product_named(base).is_some() || base.eq_ignore_ascii_case("gemini") {
            return true;
        }
    }
    false
}

fn command_slug(command: &str) -> String {
    let first = command.split_whitespace().next().unwrap_or("shell");
    let base = Path::new(first).file_name().and_then(|s| s.to_str()).unwrap_or(first);
    base.to_ascii_lowercase()
}

// ---- Team Rig Presets ---------------------------------------------------------------------------

/// Built-in multi-agent team template kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PresetKind {
    /// 2 seats: implementation (`builder` in an isolated worktree) + adversarial code review (`reviewer`).
    BuilderReviewer,
    /// 3 seats: coordinator (`lead`) + 2 parallel builders (`worker-1`, `worker-2`) in isolated worktrees.
    LeadTwoWorkers,
}

impl PresetKind {
    pub const ALL: [PresetKind; 2] = [PresetKind::BuilderReviewer, PresetKind::LeadTwoWorkers];

    pub fn slug(self) -> &'static str {
        match self {
            PresetKind::BuilderReviewer => "builder-reviewer",
            PresetKind::LeadTwoWorkers => "lead-2-workers",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            PresetKind::BuilderReviewer => "Starter: Builder + Reviewer",
            PresetKind::LeadTwoWorkers => "Lead + 2 Workers",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            PresetKind::BuilderReviewer => {
                "2 seats: implementation in an isolated worktree + adversarial code review."
            }
            PresetKind::LeadTwoWorkers => {
                "3 seats: coordinator + 2 parallel builders in isolated worktrees."
            }
        }
    }

    pub fn from_name(name: &str) -> Option<PresetKind> {
        let norm = name.trim().to_ascii_lowercase();
        match norm.as_str() {
            "builder-reviewer"
            | "builder_reviewer"
            | "starter"
            | "starter: builder + reviewer"
            | "builder+reviewer" => Some(PresetKind::BuilderReviewer),
            "lead-2-workers"
            | "lead_2_workers"
            | "lead-workers"
            | "lead + 2 workers"
            | "lead+2workers"
            | "lead" => Some(PresetKind::LeadTwoWorkers),
            _ => None,
        }
    }
}

/// Template for one seat in a `TeamPreset`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetSeat {
    pub name: String,
    pub role_id: String,
    pub worktree: bool,
}

/// Built-in multi-agent team preset that generates a `RigConfig` and `rigs::Plan` launch plan
/// with coordinated role prompts (`dev-build`, `dev-review`, `dev-lead`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamPreset {
    pub kind: PresetKind,
    pub id: String,
    pub title: String,
    pub description: String,
    pub seats: Vec<PresetSeat>,
}

impl TeamPreset {
    /// Returns all built-in team rig presets.
    pub fn all() -> Vec<TeamPreset> {
        PresetKind::ALL.into_iter().map(TeamPreset::of).collect()
    }

    /// Looks up a built-in preset by slug or title (`"builder-reviewer"`, `"Starter: Builder + Reviewer"`,
    /// `"lead-2-workers"`, `"Lead + 2 Workers"`).
    pub fn by_name(name: &str) -> Option<TeamPreset> {
        PresetKind::from_name(name).map(TeamPreset::of)
    }

    /// Constructs the `TeamPreset` definition for `kind`.
    pub fn of(kind: PresetKind) -> Self {
        let seats = match kind {
            PresetKind::BuilderReviewer => vec![
                PresetSeat {
                    name: "builder".to_string(),
                    role_id: ROLE_DEV_BUILD.to_string(),
                    worktree: true,
                },
                PresetSeat {
                    name: "reviewer".to_string(),
                    role_id: ROLE_DEV_REVIEW.to_string(),
                    worktree: false,
                },
            ],
            PresetKind::LeadTwoWorkers => vec![
                PresetSeat {
                    name: "lead".to_string(),
                    role_id: ROLE_DEV_LEAD.to_string(),
                    worktree: false,
                },
                PresetSeat {
                    name: "worker-1".to_string(),
                    role_id: ROLE_DEV_BUILD.to_string(),
                    worktree: true,
                },
                PresetSeat {
                    name: "worker-2".to_string(),
                    role_id: ROLE_DEV_BUILD.to_string(),
                    worktree: true,
                },
            ],
        };
        TeamPreset {
            kind,
            id: kind.slug().to_string(),
            title: kind.title().to_string(),
            description: kind.description().to_string(),
            seats,
        }
    }

    /// Generates a `RigConfig` using `product` for every seat in the team and `project_dir` as the root folder.
    pub fn to_rig_config(&self, rig_name: &str, product: Product, project_dir: &str) -> RigConfig {
        self.to_rig_config_with_products(rig_name, &BTreeMap::new(), product, project_dir)
    }

    /// Generates a `RigConfig` allowing per-seat `Product` overrides (falling back to `default_product`).
    pub fn to_rig_config_with_products(
        &self,
        rig_name: &str,
        seat_products: &BTreeMap<String, Product>,
        default_product: Product,
        project_dir: &str,
    ) -> RigConfig {
        let clean_rig = if rig_name.trim().is_empty() {
            self.id.clone()
        } else {
            rig_name.trim().to_string()
        };
        let peer_names: Vec<String> = self.seats.iter().map(|s| format!("{clean_rig}/{}", s.name)).collect();
        let seats = self
            .seats
            .iter()
            .map(|seat| {
                let prod = seat_products.get(&seat.name).copied().unwrap_or(default_product);
                let run = Some(agent_command_for_product(prod).to_string());
                let prompt = Some(role_prompt(
                    &seat.role_id,
                    &clean_rig,
                    &seat.name,
                    &peer_names,
                    prod,
                    project_dir,
                ));
                SeatConfig {
                    name: seat.name.clone(),
                    run,
                    prompt,
                    cwd: None,
                    worktree: seat.worktree,
                    machine: None,
                }
            })
            .collect();

        RigConfig {
            name: clean_rig,
            cwd: Some(project_dir.to_string()),
            machine: None,
            seats,
        }
    }

    /// Generates both the `RigConfig` and the `rigs::Plan` launch steps for this team preset.
    pub fn launch_plan(
        &self,
        rig_name: &str,
        product: Product,
        project_dir: &str,
        _existing_panes: &[(Option<String>, Vec<PaneInfo>)],
    ) -> Result<(RigConfig, Vec<crate::rigs::Plan>), String> {
        let rig = self.to_rig_config(rig_name, product, project_dir);
        let plans = crate::rigs::plan(&rig, Some(project_dir), Some(Path::new(project_dir)));
        Ok((rig, plans))
    }
}

/// Builds the coordinated system/initial role prompt (`dev-build`, `dev-review`, `dev-lead`)
/// customized for the chosen agent `Product`, rig/seat topology, and project directory.
pub fn role_prompt(
    role_id: &str,
    rig_name: &str,
    seat_name: &str,
    peer_panes: &[String],
    product: Product,
    project_dir: &str,
) -> String {
    let agent_name = product.name();
    let peers = peer_panes.join(", ");
    match role_id {
        ROLE_DEV_BUILD => format!(
            "[{ROLE_DEV_BUILD}] You are `{rig_name}/{seat_name}` ({agent_name}) working on `{project_dir}` \
             in your own isolated git worktree (team panes: {peers}). Implement the assigned task with focused, \
             well-tested commits, run verification checks before finishing, and report your branch and diff \
             for review."
        ),
        ROLE_DEV_REVIEW => format!(
            "[{ROLE_DEV_REVIEW}] You are `{rig_name}/{seat_name}` ({agent_name}) reviewing changes in `{project_dir}` \
             (team panes: {peers}). Perform an adversarial two-axis review (Spec compliance and Code quality/regressions) \
             on the builder worktree branch, run tests to verify edge cases, and report concrete findings."
        ),
        ROLE_DEV_LEAD => format!(
            "[{ROLE_DEV_LEAD}] You are `{rig_name}/{seat_name}` ({agent_name}) coordinating the team in `{project_dir}` \
             (team panes: {peers}). Decompose the objective into independent vertical tasks for the parallel worker \
             seats (`{rig_name}/worker-1`, `{rig_name}/worker-2`), monitor their status and pending asks, and \
             verify and integrate their worktree branches."
        ),
        other => format!(
            "[{other}] You are `{rig_name}/{seat_name}` ({agent_name}) in `{project_dir}` (team panes: {peers})."
        ),
    }
}

/// What a manager is told when the person asks for it ("Brief This Manager"): where to read how an agent starts, waits for and hears from
/// other agents, which teams there are, and that it starts an agent only when it is asked to. One line, so that any program takes it as
/// one piece, and it does not end with Enter: the person reads it first.
pub fn brief_words() -> String {
    let teams: Vec<&str> = PresetKind::ALL.iter().map(|kind| kind.slug()).collect();
    format!(
        "You lead the agents you start from this pane. Read how with `cursio --skill`. Teams to start from: {} \
         (`cursio manager plan NAME` shows the seats). Start an agent only when I ask you to.",
        teams.join(", ")
    )
}

fn agent_command_for_product(product: Product) -> &'static str {
    match product {
        Product::Claude => "claude",
        Product::Codex => "codex",
        Product::Cursor => "cursor-agent",
        Product::Omp => "omp",
        Product::Pi => "pi",
        Product::OpenCode => "opencode",
    }
}

// ---- CLI (`cursio manager`) ---------------------------------------------------------------------

const USAGE: &str = "\
usage: cursio manager [roster|asks|presets|plan] [--json]
       cursio manager roster [--json]
       cursio manager asks [--json]
       cursio manager presets [--json]
       cursio manager plan <PRESET> [--name NAME] [--agent AGENT] [--cwd DIR] [--json]
";

pub fn command(args: &[String]) -> i32 {
    match run_cli(args) {
        Ok(text) => {
            print!("{text}");
            0
        }
        Err(message) => {
            eprintln!("cursio: {message}");
            2
        }
    }
}

pub fn run_cli(args: &[String]) -> Result<String, String> {
    if args.iter().any(|arg| matches!(arg.as_str(), "--help" | "-h" | "help")) {
        return Ok(USAGE.to_string());
    }
    let parsed = Args::read(args, &["--json"], &["--name", "--agent", "--cwd"])?;
    let json = parsed.flag(&["--json"]);
    let sub = parsed.words.first().map(String::as_str).unwrap_or("presets");

    match sub {
        "presets" => {
            let presets = TeamPreset::all();
            if json {
                return serde_json::to_string_pretty(&presets)
                    .map(|s| format!("{s}\n"))
                    .map_err(|e| e.to_string());
            }
            let mut out = String::new();
            for p in presets {
                let seats: Vec<String> = p
                    .seats
                    .iter()
                    .map(|s| format!("{}({})", s.name, s.role_id))
                    .collect();
                out.push_str(&format!("{:<18} {:<28} [{}]\n", p.id, p.title, seats.join(", ")));
            }
            Ok(out)
        }
        "plan" => {
            let Some(preset_word) = parsed.words.get(1) else {
                return Err(format!("`cursio manager plan` needs a preset name\n\n{USAGE}"));
            };
            let preset = TeamPreset::by_name(preset_word).ok_or_else(|| {
                format!("unknown team preset `{preset_word}` (expected builder-reviewer or lead-2-workers)")
            })?;
            let rig_name = parsed.option(&["--name"]).unwrap_or(&preset.id);
            let product = match parsed.option(&["--agent"]) {
                Some(word) => crate::accounts::product_named(word)
                    .ok_or_else(|| format!("unknown agent `{word}`"))?,
                None => Product::Claude,
            };
            let cwd = parsed
                .option(&["--cwd"])
                .map(str::to_string)
                .or_else(|| std::env::current_dir().ok().map(|p| p.display().to_string()))
                .unwrap_or_else(|| ".".to_string());
            let (rig, plans) = preset.launch_plan(rig_name, product, &cwd, &[])?;
            if json {
                let payload = serde_json::json!({
                    "preset": preset.id,
                    "title": preset.title,
                    "rig": rig.name,
                    "cwd": rig.cwd,
                    "seats": rig.seats.iter().zip(plans.iter()).map(|(seat, plan)| serde_json::json!({
                        "name": seat.name,
                        "pane_name": plan.name,
                        "run": seat.run,
                        "prompt": seat.prompt,
                        "worktree": seat.worktree,
                        "cwd": plan.cwd,
                    })).collect::<Vec<_>>(),
                });
                return serde_json::to_string_pretty(&payload)
                    .map(|s| format!("{s}\n"))
                    .map_err(|e| e.to_string());
            }
            let mut out = format!("{} ({})\n", preset.title, rig.name);
            for (seat, plan) in rig.seats.iter().zip(plans.iter()) {
                out.push_str(&format!(
                    "  {} -> {} (worktree: {})\n",
                    plan.name,
                    seat.run.as_deref().unwrap_or("shell"),
                    seat.worktree
                ));
            }
            Ok(out)
        }
        "roster" | "asks" => {
            let panes = crate::control::connect(false)
                .and_then(|mut line| crate::control::panes_of(&mut line))
                .unwrap_or_default();
            let queue = Queue::default();
            let roster = ManagerRoster::from_panes(&panes, &queue);
            if json {
                if sub == "asks" {
                    return serde_json::to_string_pretty(&roster.ask_queue)
                        .map(|s| format!("{s}\n"))
                        .map_err(|e| e.to_string());
                }
                return serde_json::to_string_pretty(&roster)
                    .map(|s| format!("{s}\n"))
                    .map_err(|e| e.to_string());
            }
            let mut out = String::new();
            for w in &roster.workers {
                out.push_str(&format!(
                    "pane {:<3} {:<16} {:<10} {:<8} {}\n",
                    w.pane,
                    w.role.as_deref().unwrap_or("-"),
                    w.agent,
                    w.status.word(),
                    w.branch.as_deref().unwrap_or("-")
                ));
            }
            Ok(out)
        }
        other => Err(format!("unknown manager subcommand `{other}`\n\n{USAGE}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waiting::{self, Item, Kind, Pick, Route, Source};
    use crate::wire::PaneStatus;
    use std::time::Duration;

    #[test]
    fn the_brief_points_at_the_skill_names_the_presets_and_is_one_line_that_is_not_sent() {
        let words = brief_words();
        assert!(words.contains("`cursio --skill`"), "{words}");
        for kind in PresetKind::ALL {
            assert!(words.contains(kind.slug()), "{words} names {}", kind.slug());
        }
        // One piece for any program, which asks for the person's Enter, and says that nothing starts by itself.
        assert!(!words.contains('\n') && !words.ends_with('\n'), "{words}");
        assert!(words.contains("only when I ask you to"), "{words}");
        assert!(words.chars().count() < 400, "short enough to read before sending: {}", words.chars().count());
    }

    /// The clock of a test: `secs` after the moment the test began.
    fn at(base: Instant, secs: u64) -> Instant {
        base + Duration::from_secs(secs)
    }

    #[test]
    fn a_ring_keeps_the_last_fifty_lines_newest_first_and_counts_how_long_ago_by_the_clock_it_is_given() {
        let base = Instant::now();
        let mut ring = Ring::default();
        // Each line is of a pane of its own, so that none is the same word twice.
        for step in 0..60u64 {
            ring.note(at(base, step), step as u32, "", FeedKind::Started, None, None).expect("news");
        }
        let events = ring.events(at(base, 100));
        assert_eq!(events.len(), FEED_KEPT);
        assert_eq!(events[0].pane, 59, "newest first");
        assert_eq!(events[0].ago, 41);
        assert_eq!(events.last().map(|event| (event.pane, event.ago)), Some((10, 90)), "the ten oldest are gone");
        assert!(events.windows(2).all(|pair| pair[0].n > pair[1].n));
        // The ring reads no clock: the age moves when the caller says so, and a clock that is behind says none.
        assert_eq!(ring.events(at(base, 59))[0].ago, 0);
        assert_eq!(ring.events(base)[0].ago, 0);
    }

    #[test]
    fn the_same_word_twice_is_told_once_and_a_pane_that_worked_in_between_is_news_again() {
        let base = Instant::now();
        let mut ring = Ring::default();
        let note = |ring: &mut Ring, secs: u64, kind: FeedKind, took: Option<u64>| {
            ring.note(at(base, secs), 7, "builder", kind, took.map(Duration::from_secs), None)
        };
        assert!(note(&mut ring, 0, FeedKind::Started, None).is_some());
        ring.working(7);
        assert!(note(&mut ring, 10, FeedKind::Waiting, None).is_some());
        assert!(note(&mut ring, 11, FeedKind::Waiting, None).is_none(), "asked twice in a row");
        ring.working(7);
        let finished = note(&mut ring, 250, FeedKind::Finished, Some(252)).expect("finished");
        assert_eq!((finished.kind, finished.took), (FeedKind::Finished, Some(252)));
        assert!(note(&mut ring, 251, FeedKind::Finished, None).is_none());
        ring.working(7);
        assert!(note(&mut ring, 400, FeedKind::Finished, Some(20)).is_some(), "a second turn that ends is a second line");
        // Two ways of ending, the program and then the pane, are one line.
        assert!(note(&mut ring, 500, FeedKind::Ended, None).is_some());
        assert!(note(&mut ring, 501, FeedKind::Ended, None).is_none());
        let kinds: Vec<FeedKind> = ring.events(at(base, 501)).iter().map(|event| event.kind).collect();
        assert_eq!(kinds, [FeedKind::Ended, FeedKind::Finished, FeedKind::Finished, FeedKind::Waiting, FeedKind::Started]);
        assert_eq!(ring.events(at(base, 501))[0].name, "builder");
    }

    #[test]
    fn a_ring_does_not_remember_every_pane_there_ever_was() {
        let base = Instant::now();
        let mut ring = Ring::default();
        for pane in 0..500u32 {
            ring.note(at(base, u64::from(pane)), pane, "", FeedKind::Ended, None, None);
            assert!(ring.standing.len() <= 2 * FEED_KEPT, "{} panes stand after {pane}", ring.standing.len());
        }
        // A pane that is long forgotten is news when it speaks again, which is what a number that a window gave once more is.
        assert!(ring.note(at(base, 1000), 0, "", FeedKind::Ended, None, None).is_some());
        // One that is still in the ring is not.
        assert!(ring.note(at(base, 1001), 499, "", FeedKind::Ended, None, None).is_none());
    }

    #[test]
    fn what_a_pane_asked_is_one_line_with_the_secrets_taken_out_and_cut_short() {
        let base = Instant::now();
        let mut ring = Ring::default();
        let asked = "\n  Fetch https://me:hunter2@example.test/x now?\nsecond line";
        let said = ring.note(at(base, 0), 3, "", FeedKind::Waiting, None, Some(asked)).and_then(|event| event.said).expect("it said something");
        assert!(!said.contains("hunter2") && said.contains("Fetch https://me:"), "{said}");
        assert!(!said.contains('\n') && !said.contains("second line"), "{said}");
        let long = ring.note(at(base, 1), 4, "", FeedKind::Failed, None, Some(&"x".repeat(500))).and_then(|event| event.said).expect("long");
        assert_eq!(long.chars().count(), FEED_SAID);
        assert!(long.ends_with('\u{2026}'));
        // Nothing but white space is nothing said.
        assert_eq!(ring.note(at(base, 2), 5, "", FeedKind::Failed, None, Some("   \n ")).expect("failed").said, None);
    }

    #[test]
    fn a_line_says_what_happened_in_the_words_of_the_feed_and_how_long_ago() {
        assert_eq!(line_words(FeedKind::Started, None), "started");
        assert_eq!(line_words(FeedKind::Finished, Some(252)), "finished in 4m");
        assert_eq!(line_words(FeedKind::Finished, Some(45)), "finished in 45s");
        assert_eq!(line_words(FeedKind::Finished, Some(7200)), "finished in 2h");
        assert_eq!(line_words(FeedKind::Finished, Some(0)), "finished");
        assert_eq!(line_words(FeedKind::Finished, None), "finished");
        assert_eq!(line_words(FeedKind::Waiting, None), "waiting for you");
        assert_eq!(line_words(FeedKind::Failed, Some(30)), "failed");
        assert_eq!(line_words(FeedKind::Ended, None), "ended");
        assert_eq!([0, 4, 5, 59, 60, 3599, 3600, 86_400].map(ago_words), ["now", "now", "5s", "59s", "1m", "59m", "1h", "1d"]);
    }

    #[test]
    fn the_count_says_what_works_what_needs_the_person_what_failed_and_what_is_done() {
        let count = |working, asking, failed, done| Count { working, asking, failed, done }.words();
        assert_eq!(count(2, 1, 0, 0), "2 working, 1 needs you");
        assert_eq!(count(1, 2, 0, 0), "1 working, 2 need you");
        assert_eq!(count(0, 0, 1, 0), "1 failed");
        assert_eq!(count(3, 1, 2, 4), "3 working, 1 needs you, 2 failed, 4 done");
        assert_eq!(count(0, 0, 0, 3), "3 done");
        assert_eq!(count(0, 0, 0, 0), "nothing running");
        assert_eq!(Count { working: 2, asking: 1, failed: 0, done: 1 }.panes(), 4);
        assert!(Feed::default().is_empty());
        assert!(!Feed { count: Count { done: 1, ..Count::default() }, lines: Vec::new() }.is_empty());
    }

    #[test]
    fn the_lines_of_a_feed_are_named_by_the_window_when_it_has_the_pane_and_by_the_line_when_it_has_not() {
        let base = Instant::now();
        let event = |n: u64, pane: u32, name: &str, kind: FeedKind, ago: u64, took: Option<u64>| FeedEvent {
            n,
            pane,
            name: name.to_string(),
            kind,
            ago,
            took,
            said: (kind == FeedKind::Waiting).then(|| "Run the tests?".to_string()),
        };
        let mut told = Vec::new();
        // Told as they happened, the ring asked for after, and the oldest of it twice: each line is kept once, newest first.
        take_told(&mut told, vec![event(3, 9, "", FeedKind::Waiting, 0, None)], at(base, 1000));
        take_told(
            &mut told,
            vec![event(3, 9, "", FeedKind::Waiting, 30, None), event(2, 9, "builder", FeedKind::Finished, 330, Some(252)), event(1, 4, "", FeedKind::Ended, 900, None)],
            at(base, 1030),
        );
        assert_eq!(told.iter().map(|told| told.event.n).collect::<Vec<_>>(), [3, 2, 1]);
        let shown = lines(&told, at(base, 1060), |pane| (pane == 9).then(|| "reviewer".to_string()), |pane| pane == 9);
        assert_eq!(shown.len(), 3);
        // The first was told as news at 1000; the second telling of it did not move it.
        assert_eq!((shown[0].name.as_str(), shown[0].words.as_str(), shown[0].ago.as_str()), ("reviewer", "waiting for you", "1m"));
        assert_eq!(shown[0].said.as_deref(), Some("Run the tests?"));
        assert!(shown[0].there);
        assert_eq!((shown[1].name.as_str(), shown[1].words.as_str(), shown[1].ago.as_str()), ("reviewer", "finished in 4m", "6m"));
        // A pane that the window has not (it was closed) is called what the line says, or by its number, and cannot be opened.
        assert_eq!((shown[2].name.as_str(), shown[2].words.as_str(), shown[2].there), ("agent 4", "ended", false));
        let remembered = lines(&told[1..2], at(base, 1060), |_| None, |_| false);
        assert_eq!(remembered[0].name, "builder");
        // The ring that was told was cut at 50: so is what a window keeps.
        let many: Vec<FeedEvent> = (10..80).map(|n| event(n, n as u32, "", FeedKind::Started, 0, None)).collect();
        take_told(&mut told, many, at(base, 1100));
        assert_eq!(told.len(), FEED_KEPT);
        assert_eq!(told[0].event.n, 79);
    }

    fn sample_pane(
        id: u32,
        name: Option<&str>,
        command: &str,
        cwd: &str,
        agent: Option<AgentState>,
        activity: Option<&str>,
    ) -> PaneInfo {
        PaneInfo {
            id,
            pid: 1000 + id,
            cols: 80,
            rows: 24,
            scrollback: 0,
            process: command.to_string(),
            cwd: Some(cwd.to_string()),
            title: Some(command.to_string()),
            exited: None,
            status: agent.map(|state| PaneStatus {
                state,
                message: None,
                serial: 1,
                task: None,
                activity: activity.map(str::to_string),
                agent: None,
                subagents: Vec::new(),
                session: None,
                doing: None,
            }),
            name: name.map(str::to_string),
            ports: Vec::new(),
            parent: None,
            children: Vec::new(),
            manager: false,
        }
    }

    #[test]
    fn roster_aggregates_workers_statuses_branches_and_shared_ask_queue() {
        let now = Instant::now();
        let panes = vec![
            sample_pane(
                1,
                Some("core/lead"),
                "claude",
                "/repo/main",
                Some(AgentState::Working),
                Some("Planning tasks"),
            ),
            sample_pane(
                2,
                Some("core/worker-1"),
                "codex",
                "/repo/wt-1",
                Some(AgentState::Waiting),
                Some("Waiting for approval"),
            ),
            sample_pane(
                3,
                Some("core/worker-2"),
                "cursor-agent",
                "/repo/wt-2",
                Some(AgentState::Error),
                Some("cargo test failed"),
            ),
            sample_pane(
                4,
                Some("core/reviewer"),
                "omp",
                "/repo/main",
                Some(AgentState::Done),
                None,
            ),
            // Plain shell pane with no agent or rig role is ignored.
            sample_pane(5, None, "zsh", "/repo/main", None, None),
        ];

        let mut queue = Queue::default();
        let mut ask_item = Item::new(
            (None, 2),
            Source::Acp,
            Kind::Permission,
            "Run `cargo test` in /repo/wt-1?",
            Route::Acp { pane: (None, 2), ask: 42 },
        );
        ask_item.agent = "Codex".to_string();
        ask_item.options = waiting::choices(&["Allow once", "Always allow", "Reject"]);
        queue.sync(vec![ask_item], now);

        let grouped = [(None, panes)];
        let roster = ManagerRoster::from_machine_panes_with_branches(&grouped, &queue, |_, cwd| match cwd {
            "/repo/main" => Some("main".to_string()),
            "/repo/wt-1" => Some("cursio/worker-1".to_string()),
            "/repo/wt-2" => Some("cursio/worker-2".to_string()),
            _ => None,
        });

        assert_eq!(roster.workers.len(), 4);
        assert_eq!(roster.working_count(), 1);
        assert_eq!(roster.waiting_count(), 1);
        assert_eq!(roster.failed_count(), 1);
        assert_eq!(roster.idle_count(), 1);

        let lead = roster.find_worker("lead").unwrap();
        assert_eq!(lead.pane, 1);
        assert_eq!(lead.rig.as_deref(), Some("core"));
        assert_eq!(lead.seat.as_deref(), Some("lead"));
        assert_eq!(lead.product, Some(Product::Claude));
        assert_eq!(lead.branch.as_deref(), Some("main"));
        assert_eq!(lead.status, WorkerStatus::Working);

        let w1 = roster.find_worker("core/worker-1").unwrap();
        assert_eq!(w1.pane, 2);
        assert_eq!(w1.product, Some(Product::Codex));
        assert_eq!(w1.branch.as_deref(), Some("cursio/worker-1"));
        assert_eq!(w1.status, WorkerStatus::Waiting);
        assert_eq!(
            w1.pending_ask.as_ref().unwrap().title,
            "Run `cargo test` in /repo/wt-1?"
        );

        let w2 = roster.find_worker("3").unwrap();
        assert_eq!(w2.status, WorkerStatus::Failed);
        assert_eq!(w2.product, Some(Product::Cursor));

        let rev = roster.find_worker("reviewer").unwrap();
        assert_eq!(rev.status, WorkerStatus::Idle);
        assert_eq!(rev.product, Some(Product::Omp));

        // Shared ask queue exposes the pending ask and lets the lead/user answer it by role or pane.
        assert_eq!(roster.ask_queue.len(), 1);
        let next_ask = roster.next_ask().unwrap();
        assert_eq!(next_ask.pane, 2);
        assert_eq!(next_ask.seat.as_deref(), Some("worker-1"));
        assert_eq!(next_ask.ask.options, vec!["Allow once", "Always allow", "Reject"]);

        let taken = roster
            .answer_worker(&mut queue, "worker-1", "Allow once", now + Duration::from_secs(1))
            .expect("answer succeeds");
        assert_eq!(taken.carry.pick, Pick::Option(0));
        assert_eq!(taken.carry.label, "Allow once");

        // A second answer to the same ask is refused by the shared queue.
        let second = roster.answer_worker(&mut queue, "2", "1", now + std::time::Duration::from_secs(2));
        assert!(matches!(second, Err(Refused::Already { .. })));
    }

    #[test]
    fn team_rig_presets_build_starter_and_lead_workers_configs_and_launch_plans() {
        let all = TeamPreset::all();
        assert_eq!(all.len(), 2);

        // 1. Starter: Builder + Reviewer (2 seats)
        let starter = TeamPreset::by_name("Starter: Builder + Reviewer").unwrap();
        assert_eq!(starter.kind, PresetKind::BuilderReviewer);
        assert_eq!(starter.seats.len(), 2);
        let (rig1, plans1) = starter
            .launch_plan("pair", Product::Claude, "/tmp/proj", &[])
            .unwrap();
        assert_eq!(rig1.name, "pair");
        assert_eq!(rig1.seats.len(), 2);
        assert_eq!(rig1.seats[0].name, "builder");
        assert!(rig1.seats[0].worktree);
        assert!(rig1.seats[0].prompt.as_deref().unwrap().contains(ROLE_DEV_BUILD));
        assert_eq!(rig1.seats[1].name, "reviewer");
        assert!(!rig1.seats[1].worktree);
        assert!(rig1.seats[1].prompt.as_deref().unwrap().contains(ROLE_DEV_REVIEW));
        assert_eq!(plans1.len(), 2);
        assert_eq!(plans1[0].name, "pair/builder");
        assert_eq!(plans1[1].name, "pair/reviewer");

        // 2. Lead + 2 Workers (3 seats) with mixed agent products
        let squad = TeamPreset::by_name("Lead + 2 Workers").unwrap();
        assert_eq!(squad.kind, PresetKind::LeadTwoWorkers);
        assert_eq!(squad.seats.len(), 3);
        let mut seat_products = BTreeMap::new();
        seat_products.insert("lead".to_string(), Product::Claude);
        seat_products.insert("worker-1".to_string(), Product::Codex);
        seat_products.insert("worker-2".to_string(), Product::Cursor);
        let rig2 = squad.to_rig_config_with_products("squad", &seat_products, Product::Claude, "/tmp/proj");
        assert_eq!(rig2.seats.len(), 3);
        assert_eq!(rig2.seats[0].name, "lead");
        assert_eq!(rig2.seats[0].run.as_deref(), Some("claude"));
        assert!(!rig2.seats[0].worktree);
        assert!(rig2.seats[0].prompt.as_deref().unwrap().contains(ROLE_DEV_LEAD));

        assert_eq!(rig2.seats[1].name, "worker-1");
        assert_eq!(rig2.seats[1].run.as_deref(), Some("codex"));
        assert!(rig2.seats[1].worktree);
        assert!(rig2.seats[1].prompt.as_deref().unwrap().contains(ROLE_DEV_BUILD));

        assert_eq!(rig2.seats[2].name, "worker-2");
        assert_eq!(rig2.seats[2].run.as_deref(), Some("cursor-agent"));
        assert!(rig2.seats[2].worktree);
        assert!(rig2.seats[2].prompt.as_deref().unwrap().contains(ROLE_DEV_BUILD));
    }
}
