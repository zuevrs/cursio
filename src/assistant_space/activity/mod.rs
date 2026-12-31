//! Per-bot preferences and per-grant observations. Closing a row never stops
//! a worker, approves a request or deletes the underlying run.
use crate::zone::{self, Zone};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cadence { Off, TwoHours, #[default] Weekdays, Twice, Morning }

impl Cadence {
    pub fn next(self, now: i64, zone: &Zone) -> Option<i64> {
        let hours: &[i64] = match self {
            Self::Off => return None,
            Self::TwoHours => &[8, 10, 12, 14, 16, 18, 20],
            Self::Weekdays => &[8, 12, 16, 20],
            Self::Twice => &[8, 13],
            Self::Morning => &[8],
        };
        let today = zone.local_of(now).div_euclid(zone::DAY);
        (today..=today + 7).filter(|day| self != Self::Weekdays || (1..=5).contains(&zone::weekday(*day)))
            .find_map(|day| hours.iter().find_map(|hour| zone::moment_of(zone, day, hour * 3600, now)))
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stale { Three, Five, #[default] Seven, Fourteen, Never }

impl Stale {
    pub fn days(self) -> Option<u64> {
        Some(match self {
            Self::Three => 3, Self::Five => 5, Self::Seven => 7, Self::Fourteen => 14, Self::Never => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Group { NeedsYou, Working, Waiting, Planned, Snoozed, Stale, Closed }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Health { Working, Waiting, Quiet, NotStarted, Failed }

impl Health {
    pub fn words(self) -> &'static str {
        match self {
            Self::Working => tr!("Working"),
            Self::Waiting => tr!("Waiting"),
            Self::Quiet => tr!("Quiet"),
            Self::NotStarted => tr!("Not started"),
            Self::Failed => tr!("Failed"),
        }
    }
}

/// Keep only classifications and safe relative paths. Diff excerpts and
/// command output belong to the live review.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Warning {
    Outside, Manifest, Disabled, Deleted, FewerTests, RemovedStep, RemovedAssertion, IgnoredFailure,
}

impl Warning {
    pub fn words(self) -> String {
        match self {
            Self::Outside => tr!("outside the folders that were agreed").into(),
            Self::Manifest => tr!("a project manifest changed").into(),
            Self::Disabled => tr!("Test disabled").into(),
            Self::Deleted => tr!("Test file deleted").into(),
            Self::FewerTests => tr!("Fewer tests").into(),
            Self::RemovedStep => tr!("Check step removed").into(),
            Self::RemovedAssertion => format!("{} · `assert()`", tr!("Removed")),
            Self::IgnoredFailure => format!("{} · `|| true` / `continue-on-error`", tr!("Warning")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub thread: Option<String>,
    pub paths: Vec<String>,
    pub checks: Option<crate::assistant_tasks::evidence::Tally>,
    pub partial: bool,
    pub review_pending: bool,
    pub receipt: Option<String>,
    #[serde(default)]
    pub warnings: Option<Vec<(Warning, String)>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attempt {
    pub number: u32,
    pub round: u32,
    pub at: u64,
    pub outcome: String,
    pub summary: String,
    pub evidence: Evidence,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub goal: String,
    pub title: String,
    pub changed: u64,
    pub status: Group,
    #[serde(default)]
    pub worker: Option<Health>,
    pub attempts: Vec<Attempt>,
}

impl Task {
    pub fn health(&self, now: u64, live: bool) -> Option<Health> {
        match self.worker {
            Some(Health::Working) if !live && self.changed > 0 && now.saturating_sub(self.changed) >= 600 => Some(Health::Quiet),
            other => other,
        }
    }

    pub fn live(&self, sessions: &HashSet<String>) -> bool {
        self.status == Group::Working && self.attempts.last().and_then(|a| a.evidence.thread.as_ref())
            .is_some_and(|session| sessions.contains(session))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub until: u64,
    pub closed: Option<bool>,
    pub cleared: bool,
    pub at: u64,
}

#[derive(Clone, Copy)]
pub enum Action { Snooze(u64), Wake, Close, Reopen, Clear }

/// Only the executor can say whether a task is safe to archive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TaskControl { Stop, Withdraw, Pending, Terminal }

impl TaskControl {
    pub(crate) fn of(op: &crate::assistant_tasks::record::Operation) -> Self {
        use crate::assistant_tasks::{phase::Phase, record::FollowState};
        if crate::assistant_tasks::stop_all::can_stop(op) { return Self::Stop }
        if matches!(op.phase, Phase::Proposed | Phase::Waiting) && op.start.is_none() { return Self::Withdraw }
        if op.phase.is_ended() && !op.queued() && op.stopping.is_none()
            && !op.follows.iter().any(|f| matches!(f.state, FollowState::Claimed | FollowState::Unproven { .. })) {
            return Self::Terminal;
        }
        Self::Pending
    }

    pub(crate) fn allows(self, action: Action) -> bool {
        self == Self::Terminal || matches!(action, Action::Snooze(_) | Action::Wake)
    }
}

impl Mark {
    /// Discard legacy display overrides when work resumes, even within the same second.
    fn reconcile(&mut self, control: TaskControl, status: Group) {
        if control != TaskControl::Terminal {
            self.closed = None;
            self.cleared = false;
        } else if status == Group::Closed {
            self.closed = None;
        }
    }

    pub fn apply(&mut self, action: Action, now: u64) {
        self.at = now;
        self.until = 0;
        match action {
            Action::Snooze(days) => self.until = now.saturating_add(days.saturating_mul(86400)),
            Action::Wake => {}
            Action::Close => self.closed = Some(true),
            Action::Reopen => { self.closed = Some(false); self.cleared = false; }
            Action::Clear => self.cleared = true,
        }
    }

    pub fn group(&self, task: &Task, threshold: Stale, now: u64, live: bool) -> Group {
        if self.closed.unwrap_or(task.status == Group::Closed) { return Group::Closed }
        if self.until > now { return Group::Snoozed }
        let status = if task.status == Group::Closed { Group::Planned } else { task.status };
        let last = task.changed.max(self.at).max(self.until);
        if !live && last > 0 && status != Group::NeedsYou
            && threshold.days().is_some_and(|days| now.saturating_sub(last) >= days * 86400) {
            Group::Stale
        } else { status }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestion {
    pub id: String,
    pub title: String,
    pub reason: String,
    pub source: String,
    pub ask: String,
    pub created_at: i64,
    pub seen: bool,
    pub dismissed: bool,
    pub started: bool,
}

impl Suggestion {
    fn fingerprint(kind: &str, fingerprint: &str) -> String {
        crate::sha256::hex(format!("{kind}\0{fingerprint}").as_bytes())
    }

    pub fn new(kind: &str, fingerprint: &str, title: String, reason: String, source: String, ask: String, now: i64) -> Self {
        Self { id: Self::fingerprint(kind, fingerprint), title, reason, source, ask,
            created_at: now, seen: false, dismissed: false, started: false }
    }

    pub fn visible(&self) -> bool { !self.dismissed && !self.started }
}

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    pub last: Option<i64>,
    pub next: Option<i64>,
    pub items: Vec<Suggestion>,
    pub hidden: Vec<String>,
    pub snoozed: BTreeMap<String, i64>,
    pub marks: BTreeMap<String, Mark>,
    pub tasks: Vec<Task>,
}

impl Board {
    pub(crate) fn observe_current(&mut self, tasks: Vec<Task>, book: &crate::assistant_tasks::book::Book, now: u64) {
        for row in &tasks {
            if let Some(mark) = self.marks.get_mut(&row.id) {
                let control = crate::assistant_tasks::id::OperationId::parse(&row.id).and_then(|id| book.get(&id))
                    .map(TaskControl::of).unwrap_or(TaskControl::Pending);
                mark.reconcile(control, row.status);
            }
        }
        self.observe(tasks, now);
    }

    pub fn observe(&mut self, mut tasks: Vec<Task>, now: u64) {
        let mut previous = HashSet::new();
        for task in &self.tasks {
            previous.insert(Suggestion::fingerprint("task", &format!("{}:{}", task.id, task.changed)));
        }
        let mut old: BTreeMap<_, _> = std::mem::take(&mut self.tasks).into_iter().map(|t| (t.id.clone(), t)).collect();
        for row in &mut tasks {
            if let Some(mut past) = old.remove(&row.id) {
                if past.changed < row.changed && past.status != row.status {
                    self.marks.remove(&row.id);
                }
                for mut attempt in row.attempts.drain(..) {
                    if attempt.evidence.warnings.is_none() && attempt.evidence.receipt.is_some()
                        && let Some(same) = past.attempts.iter_mut().find(|old| old.number == attempt.number
                            && old.round == attempt.round && old.evidence.thread == attempt.evidence.thread
                            && old.evidence.receipt == attempt.evidence.receipt) {
                        attempt.evidence.warnings = same.evidence.warnings.take();
                    }
                    past.attempts.retain(|a| (a.number, a.round) != (attempt.number, attempt.round));
                    past.attempts.push(attempt);
                }
                row.attempts = past.attempts;
            }
        }
        // A task that disappeared from the authorised snapshot must not
        // leave its title behind in an older suggestion.
        for task in &tasks {
            if !self.marks.get(&task.id).is_some_and(|m| m.closed == Some(true) || m.cleared || m.until > now) {
                previous.remove(&Suggestion::fingerprint("task", &format!("{}:{}", task.id, task.changed)));
            }
        }
        self.items.retain(|item| !previous.contains(&item.id));
        self.tasks = tasks;
    }

    pub fn unseen(&self) -> usize { self.items.iter().filter(|s| s.visible() && !s.seen).count() }

    pub fn refresh(&mut self, mut candidates: Vec<(u8, Suggestion)>, now: i64) {
        self.snoozed.retain(|_, until| *until > now);
        candidates.sort_by_key(|(rank, _)| *rank);
        let mut seen = HashSet::new();
        self.items = candidates.into_iter().filter_map(|(_, mut row)| {
            if !seen.insert(row.id.clone()) || self.hidden.contains(&row.id) || self.snoozed.contains_key(&row.id) { return None }
            if let Some(old) = self.items.iter().find(|old| old.id == row.id) {
                row.created_at = old.created_at;
                row.seen = old.seen;
            }
            Some(row)
        }).take(5).collect();
        self.last = Some(now);
    }

    pub fn mark_seen(&mut self, count: usize) {
        for item in self.items.iter_mut().filter(|s| s.visible()).take(count) { item.seen = true; }
    }

    pub fn draft(&self, id: &str, occupied: bool) -> Result<&str, String> {
        let item = self.items.iter().find(|s| s.id == id && s.visible())
            .ok_or_else(|| tr!("That suggestion is no longer listed.").to_owned())?;
        if occupied { return Err(tr!("Home has an unsent draft. Finish it before starting this suggestion.").to_owned()) }
        Ok(&item.ask)
    }

    pub fn snooze(&mut self, id: &str, now: i64) -> Result<(), String> {
        self.draft(id, false)?;
        self.snoozed.retain(|_, until| *until > now);
        self.snoozed.insert(id.to_owned(), now.saturating_add(86_400));
        self.items.retain(|item| item.id != id);
        Ok(())
    }

    pub fn hide(&mut self, id: &str, started: bool) -> Result<(), String> {
        self.draft(id, false)?;
        if let Some(item) = self.items.iter_mut().find(|s| s.id == id) {
            item.started = started;
            item.seen = true;
            item.dismissed = !started;
            self.hidden.push(id.to_owned());
            if self.hidden.len() > 256 { self.hidden.remove(0); }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Activity {
    #[serde(default)]
    pub llm_assist: bool,
    pub cadence: Cadence,
    pub focus: String,
    pub stale: Stale,
    pub projects: BTreeMap<String, Board>,
}

fn invalid() -> String { tr!("Bot activity did not load.").to_owned() }

impl Activity {
    pub fn read(path: &Path) -> Result<Self, String> {
        match path.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(crate::io_words::why(&e)),
            Ok(m) if m.is_file() && m.len() <= 16 * 1024 * 1024 => {
                let bytes = std::fs::read(path).map_err(|e| crate::io_words::why(&e))?;
                serde_json::from_slice(&bytes).map_err(|_| invalid())
            }
            _ => Err(invalid()),
        }
    }

    pub fn change(path: &Path, edit: impl FnOnce(&mut Self) -> Result<(), String>) -> Result<Self, String> {
        let dir = path.parent().ok_or_else(invalid)?;
        crate::atomic_file::make_private_folders(dir).map_err(|e| crate::io_words::why(&e))?;
        if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) { return Err(invalid()) }
        let turn = crate::install::hold_for(path, std::time::Duration::from_millis(40), |_| {});
        if turn.gave_up() { return Err(tr!("Bot activity is busy. Try again.").to_owned()) }
        let mut value = Self::read(path)?;
        let before = value.clone();
        edit(&mut value)?;
        if before != value {
            let bytes = serde_json::to_vec(&value).map_err(|_| invalid())?;
            if bytes.len() > 16 * 1024 * 1024 { return Err(invalid()) }
            crate::atomic_file::write(path, &bytes, crate::atomic_file::PRIVATE).map_err(|e| crate::io_words::why(&e))?;
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod task_actions {
    use super::*;

    #[test]
    fn only_a_terminal_receipt_allows_closing_or_clearing() {
        for control in [TaskControl::Stop, TaskControl::Withdraw, TaskControl::Pending] {
            for action in [Action::Close, Action::Reopen, Action::Clear] {
                assert!(!control.allows(action));
                assert!(TaskControl::Terminal.allows(action));
            }
            let mut legacy = Mark { closed: Some(true), cleared: true, ..Mark::default() };
            legacy.reconcile(control, Group::Working);
            assert!(!legacy.cleared && legacy.closed.is_none());
        }
        let mut reopened = Mark { closed: Some(false), ..Default::default() };
        reopened.reconcile(TaskControl::Terminal, Group::Closed);
        assert!(reopened.closed.is_none());
    }
}
