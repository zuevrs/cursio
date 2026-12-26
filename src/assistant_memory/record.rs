//! What is kept of one decision and of each time it was handed to a conversation: plain data, with no behaviour that touches a disk, an agent or the network.
//!
//! A decision is a few words that a person approved ("keep the ZIP"), under the assistant that they were approved for and the Project that they are about, with where they came from. It holds
//! no secret, no attachment and nothing of a Thread but the agent's own name for it and the number of one message: the Thread keeps what was said.

use super::id::DecisionId;
use crate::assistants::id::{AssistantId, ProjectId};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Where a decision stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Put forward and not said yes to. It is shown to the person and it is INERT: no conversation, task or preview is ever given it.
    Proposed,
    /// The person said yes to these words. Only these are given to new work.
    Accepted,
}

/// Who put the words forward.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Proposer {
    /// The person wrote or chose them.
    Person,
    /// The assistant (or an agent that works for it) suggested them: they are a proposal until the person says yes.
    Assistant,
}

/// Which work of the assistant in the Project takes a decision into account. A decision can be made narrower and never wider: to reach further it is written again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reach {
    /// All the assistant's new work in the Project.
    #[default]
    Project,
    /// Only the work that this agent does (by the key of its card).
    Agent { agent: String },
}

/// Where the words came from, so that the person can go back to it: the conversation and the message, never the message itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    /// The Computer the Thread is on (empty for this one).
    #[serde(default)]
    pub host: String,
    /// The agent of the Thread, by the key of its card.
    pub agent: String,
    /// The agent's own name for the conversation: the one thing of a Thread that is the same after a restart.
    pub thread: String,
    /// The person's N-th message of that Thread (from 1), the number that a link of a Thread (`cursio://thread?agent=..&session=..&message=N`) takes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<u32>,
    /// The task whose Thread this is, where the words came from the result of one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// What the Thread was called when the decision was made: for a person to read, never to find it by.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// When the decision was made from it, in seconds since 1970.
    #[serde(default)]
    pub at: u64,
}

/// How a decision was before a change, so that the change can be taken back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Earlier {
    /// The Thread for these words, before a correction replaced them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    pub text: String,
    #[serde(default)]
    pub reach: Reach,
    pub at: u64,
}

/// One decision.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub id: DecisionId,
    /// The assistant that it was approved for. It is never given to another assistant, the person's own included.
    pub owner: AssistantId,
    /// The Project that it is about: the Computer and the real place of its folder, and nothing of what it is called.
    pub project: ProjectId,
    #[serde(default)]
    pub reach: Reach,
    pub text: String,
    pub state: State,
    pub proposer: Proposer,
    /// A rule that must be kept: a hand-off tells it to the next agent whatever the person leaves out of that hand-off, where a note can be left out (`handoff::recall`). It says how the words bind and
    /// nothing else, and it is never a permission to do anything.
    #[serde(default, skip_serializing_if = "is_false")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    pub made: u64,
    /// When the words, the reach or the state last changed.
    #[serde(default)]
    pub changed: u64,
    /// How many times it was changed: a form that was opened at one number and is saved at another was made from an older view of it (`Fault::Stale`).
    #[serde(default)]
    pub revision: u64,
    /// The newest first, no more than `MOST_EARLIER`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<Earlier>,
    /// Every key of the row that this build does not know.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Decision {
    /// It is said yes to: only such a decision is given to new work.
    pub fn is_accepted(&self) -> bool {
        self.state == State::Accepted
    }
}

/// That a decision, at a revision, was given to one conversation or task. It is what keeps a conversation that is gone back to from being told the same words again, and what says, when a
/// decision is removed, that some of what was sent is already with a provider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub decision: DecisionId,
    pub revision: u64,
    /// What it was given to: the binding of a conversation, or a task.
    pub key: String,
    /// The agent that was told, by the key of its card.
    pub agent: String,
    pub at: u64,
}

fn is_false(value: &bool) -> bool {
    !*value
}
