//! What is kept of a yes, of a standing rule and of what became of them: plain data, with no behaviour that touches a disk, an agent or the network.
//!
//! Nothing here is a secret and nothing here belongs to an agent. A yes holds ids, digests and the preview that was shown while it is still needed to check a start against; once the Thread is
//! there the words of the preview are let go of and the digests stay. The log holds ids and short codes and never a word that a person or an agent wrote.

use super::id::{GrantId, RuleId};
use super::packet::Preview;
use super::scope::{Actions, Class, Material};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::record::{Access, Executor};
use crate::assistants::id::{AssistantId, BindingId, ProjectId};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// How long a yes that nothing was started under stays good, in seconds: a day. A yes is about what a person saw then, and does not wait for ever.
pub const GRANT_LIFE: u64 = 24 * 60 * 60;
/// The longest a standing rule may last, in seconds: thirty days.
pub const RULE_LIFE_MOST: u64 = 30 * 24 * 60 * 60;
/// The most times one standing rule may be used.
pub const RULE_USES_MOST: u32 = 20;

/// Who said yes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum By {
    /// A person, to this very preview.
    Person,
    /// A standing rule that a person made earlier, which this task fits inside of.
    Rule { rule: RuleId },
}

/// Why a yes or a rule ended before it was used up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// A person took it back.
    Person,
    /// The assistant was changed after it was given: its role, its agent or model, or the Computer it is on.
    Owner,
    /// The places that the assistant may be used in are other than they were: one was added, or one that is not this task's was taken away.
    Scope,
    /// The project is not the assistant's any more.
    Project,
    /// The assistant is tied to another conversation, agent or account now.
    Binding,
    /// The task it was for is gone or is not the one it was for.
    Task,
    /// The rule that it came from was taken back or no longer holds.
    Rule,
    /// A newer preview was made for the same task, and the yes was to the one before it.
    Replaced,
}

impl Why {
    /// A short code that is kept in the log in place of words.
    pub fn code(self) -> &'static str {
        match self {
            Why::Person => "person",
            Why::Owner => "owner-changed",
            Why::Scope => "scope-changed",
            Why::Project => "project-lost",
            Why::Binding => "binding-changed",
            Why::Task => "task-changed",
            Why::Rule => "rule-ended",
            Why::Replaced => "replaced",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Why::Person => "you took it back",
            Why::Owner => "the assistant was changed after it was given (its role, agent, model or Computer)",
            Why::Scope => "the places that the assistant may be used in are not what they were when it was given",
            Why::Project => "the project is not the assistant's any more",
            Why::Binding => "the assistant is tied to another conversation, agent or account now",
            Why::Task => "the task it was for is gone or has changed",
            Why::Rule => "the rule that it came from was taken back or no longer holds",
            Why::Replaced => "a newer preview was made for the same task, and this was a yes to the one before it",
        }
    }
}

/// Where a yes stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum State {
    /// The preview waits for a person's yes.
    Offered,
    /// A yes was given, and nothing has been started under it.
    Given,
    /// A start is being made under it right now (by the try `key`, of the run `run`): a second start under the same yes is refused.
    Starting { key: String, run: String, at: u64 },
    /// The Thread is there. The yes covers messages to that Thread and nothing new.
    Started { native: String, at: u64 },
    /// A start may or may not have been made, and it cannot be told: nothing more is started under this yes.
    Uncertain { key: String, at: u64 },
    Declined { at: u64 },
    Revoked { at: u64, why: Why },
    Lapsed { at: u64 },
}

impl State {
    /// A short code that is kept in the log, and told to whoever asks why a start was refused.
    pub fn code(&self) -> &'static str {
        match self {
            State::Offered => "offered",
            State::Given => "given",
            State::Starting { .. } => "starting",
            State::Started { .. } => "started",
            State::Uncertain { .. } => "uncertain",
            State::Declined { .. } => "declined",
            State::Revoked { .. } => "revoked",
            State::Lapsed { .. } => "lapsed",
        }
    }

    /// Whether it is still a yes that can be used or looked at as one: it has not been declined, taken back or run out.
    pub fn is_live(&self) -> bool {
        !matches!(self, State::Declined { .. } | State::Revoked { .. } | State::Lapsed { .. })
    }
}

/// One yes to one task.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grant {
    pub id: GrantId,
    /// The task it is for, and no other: two tasks that say the same words are two tasks, each with a yes of its own.
    pub operation: OperationId,
    pub owner: AssistantId,
    pub project: ProjectId,
    /// Older rows without a verified folder cannot authorize reuse across the project.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    pub host: String,
    pub account: String,
    pub executor: Executor,
    pub access: Access,
    pub class: Class,
    /// The most that the task may do, and what goes along with it, as the preview said.
    pub actions: Actions,
    pub material: Material,
    /// What the task is bound to (`Operation::digest`), and the digest of the preview that was shown.
    pub task: String,
    pub preview: String,
    /// The digest of the brief: the one thing of the preview that is still known when its words are let go of.
    pub brief: String,
    /// The preview as it was shown, kept until the Thread is there so that the start can be held to it; then let go of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<Preview>,
    /// What the assistant was when this was given (`rule::standing`): a yes is for that assistant and not for one that was changed since.
    pub standing: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<By>,
    pub state: State,
    /// How many times a start was tried under it and came to nothing, for certain.
    #[serde(default)]
    pub tries: u32,
    pub made: u64,
    pub changed: u64,
    /// When an unused yes runs out.
    pub until: u64,
    /// Every key of the row that this build does not know.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Grant {
    /// An interrupted start has no delivery receipt until the guarded
    /// launcher confirms the native Thread and its exact first turn.
    pub(crate) fn launch_receipt(&self) -> Option<(&str, u64, &str)> {
        let State::Started { native, at } = &self.state else { return None };
        Some((native, *at, self.other.get("launch_v1")?.as_str()?))
    }
}

/// Where a standing rule stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RuleState {
    Active,
    /// A person took it back.
    Revoked { at: u64 },
    /// It no longer holds, and the reason is the one thing that says so.
    Invalid { at: u64, why: Why },
    /// It was used as many times as it allowed.
    Spent { at: u64 },
    /// Its time ran out.
    Lapsed { at: u64 },
}

impl RuleState {
    pub fn code(&self) -> &'static str {
        match self {
            RuleState::Active => "active",
            RuleState::Revoked { .. } => "revoked",
            RuleState::Invalid { .. } => "invalid",
            RuleState::Spent { .. } => "spent",
            RuleState::Lapsed { .. } => "lapsed",
        }
    }
}

/// A rule that a person opted in to, for work of one kind that is handed over again and again. It is as narrow as the yes that it was made from: the same assistant, agent and account, the
/// same Computer and project, the same kind of asking, no more that the task may do and no more that goes along with it, for a few uses and a few days.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub id: RuleId,
    pub owner: AssistantId,
    /// The tie of the assistant's working part to this project, this agent and this account. Another binding is another identity: a rule is kept under the binding and never under the assistant.
    pub binding: BindingId,
    pub project: ProjectId,
    /// Older rows without a verified folder cannot authorize reuse across the project.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    pub host: String,
    pub account: String,
    pub executor: Executor,
    pub class: Class,
    pub actions: Actions,
    pub material: Material,
    /// What the assistant was when the rule was made.
    pub standing: String,
    /// The yes that it was made from.
    pub from: GrantId,
    pub made: u64,
    pub until: u64,
    pub uses: u32,
    #[serde(default)]
    pub used: u32,
    pub state: RuleState,
    /// Every key of the row that this build does not know.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Rule {
    pub fn is_active(&self) -> bool {
        self.state == RuleState::Active
    }
}

/// What the log says happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Offered,
    Approved,
    ApprovedByRule,
    Declined,
    Lapsed,
    Revoked,
    Started,
    StartRefused,
    StartUnproven,
    Refused,
    RuleMade,
    RuleUsed,
    RuleRevoked,
    RuleInvalid,
    RuleEnded,
    /// A yes that a rule gave was taken back before anything was started under it, and the use that it took went back to the rule.
    RuleGivenBack,
}

/// One line of the log: when, what, and which ids. A code says why where there is a why; no word of a task, a passage or a person is ever here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub at: u64,
    pub event: Event,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation: Option<OperationId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant: Option<GrantId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<RuleId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}
