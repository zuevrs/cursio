//! What is kept of a trigger and of each time it was woken: plain data, with no behaviour that touches a disk, an agent or the network.
//!
//! A trigger holds the brief it hands out and what it waits for, never a secret and never what an agent keeps of its own. A RECEIPT is the line that says what became of one wake: the event that
//! caused it (by a key that makes the same event one line), the place it took in the limits, the task that came of it, and how it ended. Receipts are what the limits are counted from, what a
//! duplicate is told by and what a screen shows.

use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::record::{Access, Caller, Operation};
use crate::assistants::id::{AssistantId, ProjectId};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const WORD: &str = "trig-";
const DIGITS: usize = 32;

/// The id of one trigger, for as long as it is kept: `trig-` and 32 hexadecimal digits. It is random and never made of what the trigger says.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TriggerId(String);

fn shaped(text: &str) -> bool {
    text.strip_prefix(WORD).is_some_and(|rest| rest.len() == DIGITS && rest.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
}

/// Sixteen random bytes: the system's own generator where it has one, else the keys that every `RandomState` is made with and the moment (an id is no secret, it has only to be new).
fn random() -> [u8; 16] {
    let mut bytes = [0u8; 16];
    if crate::os_fs::random_bytes(&mut bytes).is_some() {
        return bytes;
    }
    use std::hash::{BuildHasher as _, Hasher as _};
    let moment = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    for half in bytes.chunks_mut(8) {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(moment);
        hasher.write_u32(std::process::id());
        half.copy_from_slice(&hasher.finish().to_le_bytes());
    }
    bytes
}

impl TriggerId {
    /// The id that `text` is, none for a text that has not the shape of one.
    pub fn parse(text: &str) -> Option<TriggerId> {
        shaped(text).then(|| TriggerId(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A new id that `taken` does not name. None when the system's generator gave sixteen ids that are taken (it is broken: no trigger is made on it).
    pub fn fresh(taken: impl Fn(&TriggerId) -> bool) -> Option<TriggerId> {
        (0..16)
            .map(|_| {
                let digits: String = random().iter().map(|byte| format!("{byte:02x}")).collect();
                TriggerId(format!("{WORD}{digits}"))
            })
            .find(|id| !taken(id))
    }

    /// What the tasks of this trigger are known by in the list of tasks: the `automation` of their origin, so that a task is traced back to the trigger that made it.
    pub fn automation(&self) -> String {
        format!("trigger:{}", self.0)
    }
}

impl TryFrom<String> for TriggerId {
    type Error = String;

    fn try_from(text: String) -> Result<TriggerId, String> {
        if shaped(&text) { Ok(TriggerId(text)) } else { Err(format!("`{text}` is not the id of a trigger")) }
    }
}

impl From<TriggerId> for String {
    fn from(id: TriggerId) -> String {
        id.0
    }
}

impl std::fmt::Display for TriggerId {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.0)
    }
}

/// The task that the run `n` of the trigger `id` is known by in the list of tasks (`Origin::Scheduled`, whose key it is): a start that is made twice is one task.
pub fn press_of(id: &TriggerId, n: u64) -> String {
    format!("scheduled:{}:{n}", id.automation())
}

pub const MOST_PER_DAY: u32 = 24;
pub const MOST_AT_ONCE: u32 = 3;
pub const MOST_MINUTES: u32 = 240;

/// How much one trigger may run: the runs in any 24 hours, the runs at once, and how long a run may go on while the computer is awake before it is called timed out. A person lowers these for
/// a trigger; none is ever above the most (`MOST_PER_DAY`, `MOST_AT_ONCE`, `MOST_MINUTES`), and the assistant's and the person's own caps (`limits::Caps`) hold over all of a trigger's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quota {
    pub per_day: u32,
    pub at_once: u32,
    pub minutes: u32,
}

impl Default for Quota {
    fn default() -> Quota {
        Quota { per_day: 4, at_once: 1, minutes: 30 }
    }
}

impl Quota {
    /// The same, if every number is between one and its most.
    pub fn checked(self) -> Result<Quota, super::Fault> {
        let ok = (1..=MOST_PER_DAY).contains(&self.per_day) && (1..=MOST_AT_ONCE).contains(&self.at_once) && (1..=MOST_MINUTES).contains(&self.minutes);
        if ok {
            Ok(self)
        } else {
            Err(super::Fault::Text(format!(
                "the limits are a number of runs a day from 1 to {MOST_PER_DAY}, runs at once from 1 to {MOST_AT_ONCE}, and minutes a run may take from 1 to {MOST_MINUTES}"
            )))
        }
    }
}

/// Why a trigger is paused, which tells what to do about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pause {
    /// A person paused it.
    Manual,
    /// Three runs in a row failed of their own accord.
    Failures,
    /// The assistant, or its allowance in this folder, is gone or was taken back.
    Scope,
    /// The agent, model, account or folder is not what it was switched on for.
    Changed,
    /// The files that its glob names are more than can be looked at.
    TooBroad,
}

impl Pause {
    pub fn words(self) -> &'static str {
        match self {
            Pause::Manual => "paused by you",
            Pause::Failures => "paused after three failed runs",
            Pause::Scope => "paused: the assistant may not work here any more",
            Pause::Changed => "paused: what it runs as has changed",
            Pause::TooBroad => "paused: too many files to look at",
        }
    }
}

/// Where a trigger stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum State {
    /// Made, or switched off by a person: nothing is looked at, no timer is armed and nothing runs. Where every trigger begins.
    Disabled,
    /// On, since this moment. Only a trigger that is on wakes by itself.
    Enabled { since: i64 },
    /// Stopped, and says why in a few words; a person resumes it, and it is looked at again then.
    Paused { why: Pause, note: String, at: i64 },
    /// A one-time trigger that has run (or that its moment passed): it is kept for its history.
    Done { at: i64 },
}

impl State {
    pub fn words(&self) -> &'static str {
        match self {
            State::Disabled => "switched off",
            State::Enabled { .. } => "on",
            State::Paused { .. } => "paused",
            State::Done { .. } => "done",
        }
    }
}

/// What a trigger was switched on for: who would run, as which account, where. A run whose present state is another is not made (it is paused for a person to look at), so that a change of
/// agent, account or folder is never taken for the person's yes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stand {
    /// The Computer (empty for this one) and the account of the agent that the work runs as.
    pub host: String,
    pub account: String,
    /// The agent that does the work, by the key of its card, and its model.
    pub agent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub project: ProjectId,
    /// The folder of the project as the system says it.
    pub folder: String,
}

impl Stand {
    /// The four things that `differs` names, as it says them: a window that gives them in another language knows them by these.
    pub const COMPUTER: &'static str = "the Computer";
    pub const ACCOUNT: &'static str = "the account the agent is signed in as";
    pub const AGENT: &'static str = "the agent or the model that does the work";
    pub const FOLDER: &'static str = "the project's folder";

    /// What of this is not what `now` says, in a few words, none where they are the same.
    pub fn differs(&self, now: &Stand) -> Option<&'static str> {
        if self.host != now.host {
            Some(Self::COMPUTER)
        } else if self.account != now.account {
            Some(Self::ACCOUNT)
        } else if self.agent != now.agent || self.model != now.model {
            Some(Self::AGENT)
        } else if self.project != now.project || self.folder != now.folder {
            Some(Self::FOLDER)
        } else {
            None
        }
    }
}

/// The run by hand that showed what the trigger does, and of which definition it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trial {
    /// `Trigger::digest` as it was at the trial: a trigger that is changed afterwards has another, and the trial no longer counts.
    pub digest: String,
    /// The receipt of the trial.
    pub n: u64,
    pub at: i64,
}

/// Moments that a trigger did not run at because the computer was off or asleep, kept as ONE line however many there were.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Missed {
    pub from: i64,
    pub to: i64,
    /// How many moments, or at least how many where there were too many to count.
    pub count: u32,
}

/// What a trigger has handled so far, so that nothing is handled twice.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cursor {
    /// The latest due moment that was handled, run or skipped: a moment at or before it is never handled again, whatever the clock says (a clock put back does not run it twice).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handled: Option<i64>,
    /// The fingerprint of the content of the files at the last event that was handled. What the files are now is compared with it, and nothing else, before anything is asked of a model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline: Option<String>,
    /// How many receipts the trigger has made: the next one is the number after it. It never goes down.
    pub seq: u64,
    /// Failures are counted from the receipts after this one: a resume starts the count again.
    pub counted_from: u64,
    /// Moments that were missed since the last run, offered once as one check now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missed: Option<Missed>,
    /// Whether the person has been told that the trigger paused.
    pub pause_told: bool,
}

/// One trigger.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trigger {
    pub id: TriggerId,
    /// The assistant that is answerable for what it does, and the Project and folder it works in, as the system says them.
    pub assistant: AssistantId,
    pub project: ProjectId,
    pub folder: String,
    /// What the Thread of a run is called.
    pub name: String,
    /// What it waits for, in the words of an Automation (`daily 09:00`, `every 6h`, `at 2026-12-30 09:00`, `on file_changed "src/**/*.rs"`, `on github pr_opened`).
    pub when: String,
    /// The zone that a time is told in, for a time: none is this computer's, wherever it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz: Option<String>,
    /// What the assistant is told to do, exactly as the person saw it.
    pub brief: String,
    pub access: Access,
    /// The Thread of the assistant that the trigger was made in, and that every result is owed to.
    pub source: Caller,
    #[serde(default)]
    pub quota: Quota,
    pub state: State,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved: Option<Stand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial: Option<Trial>,
    #[serde(default)]
    pub cursor: Cursor,
    /// How many times it was changed: a form that was opened at one revision is refused at another.
    #[serde(default)]
    pub revision: u64,
    pub made: i64,
    pub changed: i64,
    /// Every key of the row that this build does not know.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

pub(super) const CHECK_IN_ORIGIN: &str = "four_hour_check_in";

impl Trigger {
    /// A typed or copied brief has no preset origin. Bind the policy to this
    /// rule and its trial, and still validate the actual task on every read.
    pub(crate) fn catches_up(&self) -> bool {
        self.other.get(CHECK_IN_ORIGIN).and_then(Value::as_str) == Some(self.id.as_str())
            && self.when == super::event::WHEN_FOUR_HOURS && self.tz.is_none()
            && self.access == Access::Read && (super::event::check_in_tasks().contains(&self.brief.as_str())
                || super::event::sweep_tasks().contains(&self.brief.as_str()))
    }

    /// One digest of everything that a person is shown and says yes to: who is answerable, where, what it is called, when, in which zone, what it is told and what it may do to the files, and the
    /// Thread its results go to. The limits are left out: they only ever hold a trigger back.
    pub fn digest(&self) -> String {
        let access = match self.access {
            Access::Read => "read",
            Access::Edit => "edit",
        };
        let mut text = String::from("assistant-trigger\0");
        let parts = [
            self.assistant.as_str(),
            self.project.as_str(),
            &self.folder,
            &self.name,
            &self.when,
            self.tz.as_deref().unwrap_or(""),
            &self.brief,
            access,
            &self.source.host,
            &self.source.agent,
            &self.source.thread,
        ];
        for part in parts {
            text.push_str(part);
            text.push('\0');
        }
        if self.catches_up() {
            text.push_str(CHECK_IN_ORIGIN);
            text.push_str(self.id.as_str());
        }
        crate::sha256::hex(text.as_bytes())
    }

    /// Whether the run by hand that was made was of this trigger as it is now.
    pub fn trial_current(&self) -> bool {
        self.trial.as_ref().is_some_and(|trial| trial.digest == self.digest())
    }

    pub fn is_enabled(&self) -> bool {
        matches!(self.state, State::Enabled { .. })
    }
}

/// What woke a trigger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cause", rename_all = "snake_case")]
pub enum Cause {
    /// A moment that was due.
    Time { due: i64 },
    /// The files that its glob names changed.
    Files,
    /// A pull request, by the word of the event (`pr_opened`) and its number.
    Github { event: String, number: u64 },
    /// A person ran it by hand to see what it does, before it was switched on.
    Trial,
    /// A person asked for one check now.
    Manual,
}

impl Cause {
    /// Whether a person asked for it: such a run is allowed while the trigger is switched off or paused (it still counts in every limit).
    pub fn by_hand(&self) -> bool {
        matches!(self, Cause::Trial | Cause::Manual)
    }
}

/// Where one wake stands, and how it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// A place in the limits was taken and the task is being made or started; nothing is known to have started.
    Claimed,
    /// The task is written down and waits for a person's yes. Nothing runs.
    Waiting,
    /// Its Thread is working.
    Running,
    /// Its Thread asked a question that is waiting for an answer.
    NeedsYou,
    /// Its Thread finished and said what it did. This says the Thread ended, nothing of whether what it was asked to check is well.
    Finished,
    /// Its Thread could not go on and said what it needs.
    Blocked,
    /// It ended with an error of its own.
    Failed,
    /// It went on longer than its time while the computer was awake.
    TimedOut,
    /// A person stopped it or said no to it.
    Stopped,
    /// Its Thread is gone (the computer or the agent went away) with what it did kept: not a failure.
    Interrupted,
    /// What became of the start cannot be told. It is never started again by itself.
    Unproven,
    /// It could not run for want of a network, which says nothing of whether it works.
    Offline,
    /// Nothing was started, for the reason in `skip`.
    Skipped,
}

impl Stage {
    /// A preview alone cannot show the work. A later failure also takes the trial back.
    pub(super) fn shows_trial(self) -> bool {
        matches!(self, Stage::Running | Stage::NeedsYou | Stage::Finished)
    }

    /// Whether the wake still holds the trigger's place: a new event waits for it.
    pub fn is_open(self) -> bool {
        matches!(self, Stage::Claimed | Stage::Waiting | Stage::Running | Stage::NeedsYou)
    }

    pub fn words(self) -> &'static str {
        match self {
            Stage::Claimed => "starting",
            Stage::Waiting => "waiting for your yes",
            Stage::Running => "running",
            Stage::NeedsYou => "waiting for your answer",
            Stage::Finished => "finished",
            Stage::Blocked => "could not go on",
            Stage::Failed => "failed",
            Stage::TimedOut => "timed out",
            Stage::Stopped => "stopped",
            Stage::Interrupted => "interrupted",
            Stage::Unproven => "not sure it started",
            Stage::Offline => "offline",
            Stage::Skipped => "skipped",
        }
    }
}

/// Why nothing was started.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Skip {
    /// The last run of the trigger is going or waits for a yes.
    Busy,
    /// A limit of runs (the trigger's, the assistant's or the person's) is used.
    Limit,
    /// The computer was off or asleep when it was due.
    Missed,
    /// More came at one moment than one run covers, and the rest was left.
    Coalesced,
    /// The agent that does the work cannot be used now.
    Agent,
    /// The folder's budget is spent.
    Budget,
    /// Cursio could not do what was needed (the disk, the files, the tasks) and says what.
    Trouble,
    /// The assistant may not work here any more.
    Scope,
    /// What it would run as is not what it was switched on for.
    Changed,
}

impl Skip {
    pub fn words(self) -> &'static str {
        match self {
            Skip::Busy => "the last run is not over",
            Skip::Limit => "a limit of runs is used",
            Skip::Missed => "the computer was off or asleep",
            Skip::Coalesced => "more came than one run covers",
            Skip::Agent => "the agent cannot be used",
            Skip::Budget => "the budget is spent",
            Skip::Trouble => "Cursio could not look",
            Skip::Scope => "the assistant may not work here",
            Skip::Changed => "what it runs as has changed",
        }
    }
}

/// What a run cost, as far as it was reported: a figure that was not reported is none, and none is not nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    /// Millionths of a US dollar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub micro_usd: Option<u64>,
}

impl Spent {
    pub fn is_reported(&self) -> bool {
        self.tokens.is_some() || self.micro_usd.is_some()
    }
}

fn is_zero(count: &u32) -> bool {
    *count == 0
}

/// What became of one wake.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Receipt {
    pub trigger: TriggerId,
    pub assistant: AssistantId,
    /// The number of the receipt among the trigger's, from 1: also the run that the task is known by (`press_of`).
    pub n: u64,
    pub at: i64,
    pub cause: Cause,
    /// What makes the same event one line: a due moment, a content fingerprint, a pull request.
    pub key: String,
    pub stage: Stage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip: Option<Skip>,
    /// One line for a person: why it was skipped, why it failed, what it waits for.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<OperationId>,
    /// The Thread that was started, by the agent's own name for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spent: Option<Spent>,
    /// How many times the same event came again and was left.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub repeats: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub told_decision: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub told_result: bool,
    /// Every key of the row that this build does not know.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Receipt {
    /// After a restart a claim can lack a task id. Once recorded, it must agree with the run and its owner before we read a reply or offer a link.
    pub(crate) fn task_in<'a>(&self, tasks: &'a [Operation]) -> Option<&'a Operation> {
        let press = press_of(&self.trigger, self.n);
        tasks.iter().find(|task| {
            task.press == press
                && task.origin.scheduled_key().as_deref() == Some(press.as_str())
                && task.owner == self.assistant
                && self.task.as_ref().is_none_or(|id| id == &task.id)
                && self.native.as_ref().is_none_or(|native| task.child.as_ref().is_some_and(|child| &child.native == native))
        })
    }

    /// A person can continue an interrupted task in its original Thread.
    pub fn resumed(&self, tasks: &[Operation]) -> bool {
        self.stage == Stage::Interrupted && self.task.is_some() && self.native.is_some()
            && self.task_in(tasks).is_some_and(|task| task.phase != crate::assistant_tasks::phase::Phase::Interrupted)
    }

    /// Whether a model may have been asked for this wake: a place was taken, a Thread was started, or it cannot be told whether one was. A wake that was skipped, or that waits for a yes, asked none.
    pub fn invoked(&self) -> bool {
        matches!(self.stage, Stage::Claimed | Stage::Unproven) || self.native.is_some()
    }

    /// Whether it was a wake that made or tried to make a task, and not a line that says one was skipped.
    pub fn is_run(&self) -> bool {
        self.stage != Stage::Skipped
    }
}
