//! Multi-agent manager roster, shared ask queue, OpenRig typing guard, and team rig presets.
//!
//! This module sits between the session server's panes (`wire::PaneInfo`), the unified waiting queue
//! (`waiting::Queue`), and multi-agent rigs (`rigs`, `config::RigConfig`):
//! - `ManagerRoster` aggregates active agent panes across tabs, git worktrees, and machines into a
//!   single view with normalized status (`Working | Waiting | Idle | Failed`), branch/worktree context,
//!   and a shared ask queue so a user or lead agent can inspect and answer any worker's pending ask.
//! - `TypingGuard` tracks the last human keystroke timestamp per pane and retains automated messages
//!   (MCP `pane_send`, handoffs, rig prompts) in a FIFO queue when a human typed within the cooldown
//!   window (5 seconds by default), flushing them once the cooldown expires or when the user flushes.
//! - `TeamPreset` provides built-in multi-agent team templates (`Starter: Builder + Reviewer` and
//!   `Lead + 2 Workers`) and generates `RigConfig` / `rigs::Plan` launch plans with coordinated
//!   role prompts (`dev-build`, `dev-review`, `dev-lead`).

use crate::config::{RigConfig, SeatConfig};
use crate::control::Args;
use crate::sessions::Product;
use crate::waiting::{Key, Place, Queue, Refused, Standing, Taken, Waiting};
use crate::wire::{AgentState, PaneInfo};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant};

/// Default human-typing cooldown during which automated messages to a pane are held back.
pub const DEFAULT_TYPING_COOLDOWN: Duration = Duration::from_secs(5);

/// Role prompt identifier for an implementation / builder seat.
pub const ROLE_DEV_BUILD: &str = "dev-build";
/// Role prompt identifier for an adversarial code reviewer seat.
pub const ROLE_DEV_REVIEW: &str = "dev-review";
/// Role prompt identifier for a coordinator / lead seat.
pub const ROLE_DEV_LEAD: &str = "dev-lead";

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

// ---- OpenRig Typing Guard -----------------------------------------------------------------------

/// Origin of an automated message gated by `TypingGuard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutomatedSource {
    McpSend,
    McpPrompt,
    Handoff,
    RigPrompt,
}

/// An automated message held in `TypingGuard`'s retained queue while a human is typing in the pane.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetainedMessage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    pub pane: u32,
    pub text: String,
    pub enter: bool,
    pub source: AutomatedSource,
    pub seq: u64,
}

/// Outcome of submitting an automated message through `TypingGuard::send_or_retain`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuardOutcome {
    /// No active human typing cooldown on this pane: deliver these messages in order (any previously
    /// retained messages for the pane whose cooldown has now expired, followed by the new message).
    Deliver(Vec<RetainedMessage>),
    /// A human typed in this pane within the cooldown window: the message was retained in the queue.
    Retained {
        remaining: Duration,
        retained_count: usize,
    },
}

/// Per-pane human keystroke tracker and automated-message retention queue.
///
/// Prevents automated handoffs, MCP `pane_send` / `agent_prompt` calls, and rig prompts from
/// interleaving with active human typing in a pane.
#[derive(Clone, Debug)]
pub struct TypingGuard {
    cooldown: Duration,
    last_human_input_at: HashMap<Key, Instant>,
    retained: HashMap<Key, VecDeque<RetainedMessage>>,
    seq: u64,
}

impl Default for TypingGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl TypingGuard {
    /// Creates a `TypingGuard` with the default 5-second cooldown (`DEFAULT_TYPING_COOLDOWN`).
    pub fn new() -> Self {
        Self::with_cooldown(DEFAULT_TYPING_COOLDOWN)
    }

    /// Creates a `TypingGuard` with a custom human-typing cooldown.
    pub fn with_cooldown(cooldown: Duration) -> Self {
        TypingGuard {
            cooldown,
            last_human_input_at: HashMap::new(),
            retained: HashMap::new(),
            seq: 0,
        }
    }

    /// Returns the configured human-typing cooldown duration.
    pub fn cooldown(&self) -> Duration {
        self.cooldown
    }

    /// Updates the human-typing cooldown duration.
    pub fn set_cooldown(&mut self, cooldown: Duration) {
        self.cooldown = cooldown;
    }

    /// Whether any human input timestamps or retained messages are currently tracked.
    pub fn is_empty(&self) -> bool {
        self.last_human_input_at.is_empty() && self.retained.is_empty()
    }

    /// Records a human keystroke on `(machine, pane)` at `now`.
    pub fn record_human_input(&mut self, machine: Option<&str>, pane: u32, now: Instant) {
        let key = (machine.map(str::to_string), pane);
        self.last_human_input_at.insert(key, now);
    }

    /// Returns the last human keystroke timestamp recorded for `(machine, pane)`.
    pub fn last_human_input_at(&self, machine: Option<&str>, pane: u32) -> Option<Instant> {
        let key = (machine.map(str::to_string), pane);
        self.last_human_input_at.get(&key).copied()
    }

    /// Returns the remaining cooldown duration if a human typed in `(machine, pane)` within `self.cooldown` of `now`.
    pub fn remaining_cooldown(&self, machine: Option<&str>, pane: u32, now: Instant) -> Option<Duration> {
        let last = self.last_human_input_at(machine, pane)?;
        let elapsed = now.saturating_duration_since(last);
        (elapsed < self.cooldown).then(|| self.cooldown - elapsed)
    }

    /// Whether `(machine, pane)` is currently within the human-typing cooldown window at `now`.
    pub fn is_cooling_down(&self, machine: Option<&str>, pane: u32, now: Instant) -> bool {
        self.remaining_cooldown(machine, pane, now).is_some()
    }

    /// Submits an automated message for `(machine, pane)` at `now`.
    ///
    /// If a human typed in the target pane within `self.cooldown`, the message is appended to the
    /// pane's `retained` queue and `GuardOutcome::Retained` is returned. Otherwise, any previously
    /// retained messages for the pane are drained first, followed by the new message, and returned
    /// in `GuardOutcome::Deliver`.
    pub fn send_or_retain(
        &mut self,
        machine: Option<&str>,
        pane: u32,
        text: impl Into<String>,
        enter: bool,
        source: AutomatedSource,
        now: Instant,
    ) -> GuardOutcome {
        self.seq += 1;
        let msg = RetainedMessage {
            machine: machine.map(str::to_string),
            pane,
            text: text.into(),
            enter,
            source,
            seq: self.seq,
        };
        let key = (machine.map(str::to_string), pane);
        if let Some(remaining) = self.remaining_cooldown(machine, pane, now) {
            let queue = self.retained.entry(key).or_default();
            queue.push_back(msg);
            let retained_count = queue.len();
            return GuardOutcome::Retained { remaining, retained_count };
        }
        let mut ready: Vec<RetainedMessage> = self
            .retained
            .remove(&key)
            .map(|q| q.into_iter().collect())
            .unwrap_or_default();
        ready.push(msg);
        GuardOutcome::Deliver(ready)
    }

    /// Flushes and returns all retained messages across all panes whose typing cooldown has expired at `now`,
    /// ordered by their arrival sequence number.
    pub fn flush_expired(&mut self, now: Instant) -> Vec<RetainedMessage> {
        let expired_keys: Vec<Key> = self
            .retained
            .keys()
            .filter(|(machine, pane)| !self.is_cooling_down(machine.as_deref(), *pane, now))
            .cloned()
            .collect();
        let mut out = Vec::new();
        for key in expired_keys {
            if let Some(queue) = self.retained.remove(&key) {
                out.extend(queue);
            }
        }
        out.sort_by_key(|m| m.seq);
        out
    }

    /// Immediately flushes all retained messages for `(machine, pane)` (e.g. when triggered by the user)
    /// and clears the active cooldown for that pane.
    pub fn flush_pane(&mut self, machine: Option<&str>, pane: u32) -> Vec<RetainedMessage> {
        let key = (machine.map(str::to_string), pane);
        self.last_human_input_at.remove(&key);
        self.retained
            .remove(&key)
            .map(|q| q.into_iter().collect())
            .unwrap_or_default()
    }

    /// Immediately flushes all retained messages across all panes and clears all cooldowns.
    pub fn flush_all(&mut self) -> Vec<RetainedMessage> {
        self.last_human_input_at.clear();
        let mut out: Vec<RetainedMessage> = self
            .retained
            .drain()
            .flat_map(|(_, q)| q.into_iter())
            .collect();
        out.sort_by_key(|m| m.seq);
        out
    }

    /// Returns the currently retained messages for `(machine, pane)` without removing them.
    pub fn retained_for(&self, machine: Option<&str>, pane: u32) -> Vec<&RetainedMessage> {
        let key = (machine.map(str::to_string), pane);
        self.retained
            .get(&key)
            .map(|q| q.iter().collect())
            .unwrap_or_default()
    }

    /// Total number of retained messages waiting across all panes.
    pub fn retained_count(&self) -> usize {
        self.retained.values().map(VecDeque::len).sum()
    }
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
        let second = roster.answer_worker(&mut queue, "2", "1", now + Duration::from_secs(2));
        assert!(matches!(second, Err(Refused::Already { .. })));
    }

    #[test]
    fn typing_guard_retains_automated_messages_during_5s_cooldown_and_flushes_in_order() {
        let mut guard = TypingGuard::new();
        assert_eq!(guard.cooldown(), Duration::from_secs(5));
        let t0 = Instant::now();

        // Without recent human input, automated messages deliver immediately.
        let immediate = guard.send_or_retain(
            None,
            7,
            "initial prompt",
            true,
            AutomatedSource::RigPrompt,
            t0,
        );
        assert!(matches!(immediate, GuardOutcome::Deliver(ref msgs) if msgs.len() == 1 && msgs[0].text == "initial prompt"));

        // Human types in pane 7 at t0 + 1s.
        let t_key = t0 + Duration::from_secs(1);
        guard.record_human_input(None, 7, t_key);
        assert!(guard.is_cooling_down(None, 7, t_key + Duration::from_secs(2)));
        assert!(!guard.is_cooling_down(None, 8, t_key + Duration::from_secs(2)));

        // Automated MCP send and handoff to pane 7 within 5s are retained in FIFO order.
        let held1 = guard.send_or_retain(
            None,
            7,
            "automated handoff 1",
            true,
            AutomatedSource::Handoff,
            t_key + Duration::from_secs(2),
        );
        assert_eq!(
            held1,
            GuardOutcome::Retained {
                remaining: Duration::from_secs(3),
                retained_count: 1,
            }
        );

        let held2 = guard.send_or_retain(
            None,
            7,
            "automated mcp send 2",
            true,
            AutomatedSource::McpSend,
            t_key + Duration::from_secs(4),
        );
        assert_eq!(
            held2,
            GuardOutcome::Retained {
                remaining: Duration::from_secs(1),
                retained_count: 2,
            }
        );
        assert_eq!(guard.retained_count(), 2);

        // Before 5s cooldown expires, flush_expired returns nothing.
        assert!(guard.flush_expired(t_key + Duration::from_millis(4999)).is_empty());
        assert_eq!(guard.retained_count(), 2);

        // At t_key + 5s, cooldown expires and flush_expired drains both retained messages in FIFO order.
        let flushed = guard.flush_expired(t_key + Duration::from_secs(5));
        assert_eq!(flushed.len(), 2);
        assert_eq!(flushed[0].text, "automated handoff 1");
        assert_eq!(flushed[1].text, "automated mcp send 2");
        assert_eq!(guard.retained_count(), 0);

        // Explicit user flush (`flush_pane`) releases retained messages immediately even mid-cooldown.
        let t_key2 = t0 + Duration::from_secs(10);
        guard.record_human_input(None, 7, t_key2);
        guard.send_or_retain(
            None,
            7,
            "urgent message",
            true,
            AutomatedSource::McpPrompt,
            t_key2 + Duration::from_secs(1),
        );
        assert_eq!(guard.retained_count(), 1);
        let user_flushed = guard.flush_pane(None, 7);
        assert_eq!(user_flushed.len(), 1);
        assert_eq!(user_flushed[0].text, "urgent message");
        assert!(!guard.is_cooling_down(None, 7, t_key2 + Duration::from_secs(1)));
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
