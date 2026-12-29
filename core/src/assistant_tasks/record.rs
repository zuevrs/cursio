//! What is kept of one task: plain data, with no behaviour that touches a disk, an agent or the network.
//!
//! A task holds the brief that it was given and who it is for, never a secret and never what an agent keeps of its own: no token, no login and no history of a Thread. The Thread that does
//! the work keeps its own history; the task keeps the id of that Thread (`Child::native`) and what the parent was told.

use super::evidence::WorktreeId;
use super::id::OperationId;
use super::phase::{Outcome, Phase, Reason};
use crate::assistants::id::{AssistantId, BindingId, ProjectId};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// What the work may do to the project's files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// It reads and answers; it changes nothing, so it may work where the project is.
    Read,
    /// It changes files, so it works in a Worktree of its own and never in the project's folder.
    Edit,
}

impl Access {
    pub fn words(self) -> &'static str {
        match self {
            Access::Read => "read only",
            Access::Edit => "may change files, in a Worktree of its own",
        }
    }
}

/// What made the task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Origin {
    /// A person asked, or an assistant on a person's turn: the press of the button that made it is what it is known by.
    OnDemand,
    /// An Automation's run made it: the Automation and the run are what it is known by, so that a run that is delivered twice is one task.
    Scheduled { automation: String, run: String },
}

impl Origin {
    /// What a scheduled run is known by; none for a task that a person asked for, which is known by its press.
    pub fn scheduled_key(&self) -> Option<String> {
        match self {
            Origin::OnDemand => None,
            Origin::Scheduled { automation, run } => Some(format!("scheduled:{automation}:{run}")),
        }
    }
}

/// The Thread that the task was handed out from, and the one that its result is owed to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caller {
    /// The Computer that Thread runs on (empty for this one).
    pub host: String,
    /// The agent of that Thread, by the key of its card.
    pub agent: String,
    /// The agent's own name for the conversation: the one thing of a Thread that is the same after a restart.
    pub thread: String,
    /// The binding of an assistant that the Thread is the conversation of, where it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<BindingId>,
}

/// Who does the work: the agent and model that were set up for the assistant's working part, as they were when the person said yes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Executor {
    pub agent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// The brief that the Thread is given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Packet {
    /// The brief exactly as it was previewed. It is kept until the Thread has started, so that a start that is asked for again sends what the person saw and no other, and let go of then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The digest of the brief: what a yes is bound to, and what is left of it when the text is let go of.
    pub digest: String,
    pub bytes: u64,
}

/// The Worktree that was made for a task that changes files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub branch: String,
    /// The Worktree's folder, and the folder inside it that the work starts in.
    pub path: String,
    pub cwd: String,
    /// What it was made from: the branch, and the commit.
    pub from: String,
    /// The whole name of the commit it began at, as git gave it when the Worktree was made: what the files of the task are counted against. A record that was
    /// written when only nine characters of it were kept still holds those, and is never read by them: the commit is not guessed from the start of its name.
    pub commit: String,
}

/// The Thread that does the work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Child {
    /// The agent's own name for the conversation: how it is found again, and what its link says.
    pub native: String,
    pub started: u64,
}

/// A try to start that was written down before it was made. It is cleared when what became of it is proven.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub attempt: u32,
    /// What this try is known by (`OperationId::key`).
    pub key: String,
    /// The run of Cursio that made it: a mark from another run is one that nobody here is still making.
    pub run: String,
    pub at: u64,
}

/// What was asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AskKind {
    /// A question that can be answered in words, by the conversation that handed the task out or by a person.
    #[default]
    Question,
    /// A request for access (to run something, to change something, to reach something). A person approves it in the Thread that asked, on the approval path that Thread already has:
    /// it is never answered through the tasks, by anyone.
    Access,
}

/// What became of a question.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AskState {
    #[default]
    Open,
    /// The Thread has the answer: when, by whom (`person` or `assistant`), and the digest of the words, so that the same answer again is the same.
    Answered {
        at: u64,
        by: String,
        #[serde(default)]
        digest: String,
    },
    /// Its time ran out before it was answered.
    Expired { at: u64 },
    /// The Thread does not wait for it any more: it was stopped, is gone, or took the question back.
    Withdrawn { at: u64 },
    /// An answer was marked and is being sent now by `run`, or was when Cursio last stopped.
    Sending { at: u64, by: String, run: String, digest: String },
    /// An answer may or may not have reached the Thread: it is not sent again until a person says what became of it.
    Unproven { at: u64, by: String, why: String, digest: String },
}

/// A question that the Thread of a task asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    /// The id the agent gave the request: the one thing that an answer is matched on, exactly. Agents number their requests from the start in every Thread, so it is only ever read together with
    /// the task.
    pub request: String,
    /// How many questions the task had before this one, so that an id that an agent uses again is a new question.
    pub seq: u32,
    pub text: String,
    pub at: u64,
    /// When the question is no longer open, where it has a time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
    #[serde(default)]
    pub state: AskState,
    #[serde(default)]
    pub kind: AskKind,
}

impl Asked {
    /// Whether the Thread still waits for this: it is open, or an answer is on its way or cannot be told.
    pub fn is_live(&self) -> bool {
        matches!(self.state, AskState::Open | AskState::Sending { .. } | AskState::Unproven { .. })
    }
}

/// What a result is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// What the Thread did.
    Result,
    /// What stops it, and what it needs.
    Blocker,
}

/// Where the whole of the work is: the Thread of the task, which keeps its logs and its history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub host: String,
    pub agent: String,
    pub thread: String,
}

/// What the parent is told when the task is over: the Thread's own last words, cut to a bounded size, and the way to the rest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub kind: Kind,
    pub text: String,
    pub at: u64,
    pub link: Link,
    /// Whether the words were cut: the whole of them is in the Thread.
    #[serde(default, skip_serializing_if = "is_false")]
    pub cut: bool,
}

fn is_false(flag: &bool) -> bool {
    !*flag
}

/// Whether the parent has been told.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Delivery {
    /// Not yet: it is owed, and stays owed through a restart and a parent that is closed.
    #[default]
    Owed,
    /// The parent has it, once: the moment, and what the parent's side said to acknowledge it.
    Delivered { at: u64, receipt: String },
    /// It was marked and is being told now by `run`, or was when Cursio last stopped.
    Sending { at: u64, run: String },
    /// It may or may not have reached the parent: it is not told again until a person says what became of it, or the parent's side shows it has it.
    Unproven { at: u64, why: String },
    /// A person said that nobody needs it: nothing is owed for it any more.
    Dropped { at: u64 },
}

/// How far one follow-up message got.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum FollowState {
    /// Marked before anything was sent: the run that marked it is sending it, or was cut short.
    Claimed,
    /// The Thread has the message.
    Sent { at: u64 },
    /// The door refused it, for certain: nothing was sent, and the same press may try again.
    Refused { why: String },
    /// It cannot be told whether the message arrived: it is not sent again for the same press until a person says what became of it.
    Unproven { why: String },
}

/// One message that was sent to the Thread of a task after it had started, known by the press that asked for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Follow {
    pub press: String,
    /// The digest of the message: the same press with another message is another request, and is refused.
    pub digest: String,
    /// The number of this try among the task's follow-ups, and the key it is known by to the door (`OperationId::follow_key`).
    pub seq: u32,
    pub key: String,
    /// The run of Cursio that marked it.
    pub run: String,
    pub at: u64,
    /// The message, kept until the Thread has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Only a message claimed against a settled round can resume it. Old records
    /// without this proof can acknowledge a send but cannot reopen work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_round: Option<u32>,
    pub state: FollowState,
}

fn is_zero(count: &u32) -> bool {
    *count == 0
}

/// One task.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Operation {
    pub id: OperationId,
    /// What one press, one event or one scheduled run is known by: a second one that comes with the same key is the same task.
    pub press: String,
    pub origin: Origin,
    /// The assistant that is answerable for the task.
    pub owner: AssistantId,
    pub caller: Caller,
    pub executor: Executor,
    /// The Computer it runs on (empty for this one), and the account of the executor's agent that it was approved for.
    pub host: String,
    pub account: String,
    pub project: ProjectId,
    /// The folder of the project that the work is about, as the system says it.
    pub folder: String,
    pub access: Access,
    pub title: String,
    pub packet: Packet,
    /// What a yes is bound to (`Basis::digest`).
    pub digest: String,
    /// 1 for a task that a Thread of an assistant handed out; one more for a task that a task's own Thread handed out.
    pub depth: u32,
    pub phase: Phase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Outcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
    /// One line, for a person: why a try was refused, or what is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// A preview edited before it started keeps its own final status. Only a fresh offer can replace it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<OperationId>,
    /// How many tries to start were made: each had its own key.
    #[serde(default)]
    pub attempt: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Start>,
    /// The grant or rule that covered the task when it was last asked, by its id only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child: Option<Child>,
    /// Whether the assistant's binding has the task written in it.
    #[serde(default)]
    pub linked: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<Asked>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<Report>,
    /// Which folder the Worktree was when the task ended, as the disk names it (`WorktreeId`), kept with the result: a folder that was taken away and made again at the same path, even in the same second
    /// and after Cursio started again, is another folder, and what is in it is not what this task did. None for a task with no Worktree, for one that another Computer runs, where the disk says nothing
    /// that tells one folder from another, and for a result that was written before this was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tree: Option<WorktreeId>,
    #[serde(default)]
    pub delivery: Delivery,
    /// The messages that were sent to its Thread after it started, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub follows: Vec<Follow>,
    /// How many times the task was taken up again after it had ended, by a follow-up.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub round: u32,
    /// How many stops were tried, and the one that is being made now (its key is `OperationId::stop_key`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stops: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopping: Option<Start>,
    pub made: u64,
    pub changed: u64,
    /// Every key of the row that this build does not know.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

// Use the record's versioned extension slot so old task rows and callers
// constructing text-only Packets keep their exact representation.
pub(super) const IMAGE: &str = "attachment_v1";

impl Operation {
    pub fn image(&self) -> Result<Option<crate::assistant_grants::packet::Attachment>, &'static str> {
        self.other.get(IMAGE).map(|value| serde_json::from_value(value.clone())
            .map_err(|_| crate::assistant_grants::packet::REATTACH)).transpose()
    }

    /// The launch receipt survives after the brief and source path are released.
    pub fn delivered_image_digest(&self) -> Option<&str> {
        self.child.as_ref()?;
        let digest = self.other.get("delivered_image_sha256")?.as_str()?;
        (digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(digest)
    }

    pub(super) fn packet_intact(&self) -> bool {
        let (Some(text), Ok(image)) = (&self.packet.text, self.image()) else { return false };
        self.packet.digest == crate::assistant_grants::packet::brief_digest(text, image.as_ref())
    }

    /// Whether the task is using a place: it is running, waiting for an answer, not sure what became of it, or being started now. Only these count against the caps.
    pub fn is_active(&self) -> bool {
        matches!(self.phase, Phase::Running | Phase::NeedsAnswer | Phase::Uncertain) || (self.phase == Phase::Waiting && self.start.is_some())
    }

    /// Whether the parent is still to be told what became of it.
    pub fn owes_delivery(&self) -> bool {
        self.report.is_some() && !matches!(self.delivery, Delivery::Delivered { .. } | Delivery::Dropped { .. })
    }

    /// Whether nothing is left to do for it: it has ended and the parent has what it was owed. Only such a task is ever let go of to make room.
    pub fn is_settled(&self) -> bool {
        self.phase.is_ended() && !self.owes_delivery()
    }

    /// What a yes to this task is bound to.
    pub fn basis(&self) -> Basis<'_> {
        Basis {
            owner: &self.owner,
            caller: &self.caller,
            executor: &self.executor,
            host: &self.host,
            account: &self.account,
            project: &self.project,
            folder: &self.folder,
            access: self.access,
            title: &self.title,
            packet: &self.packet.digest,
        }
    }

    /// The newest question with this request id, where there is one: an id that an agent uses again is a newer question.
    pub fn ask_named(&self, request: &str) -> Option<&Asked> {
        self.asks.iter().filter(|ask| ask.request == request).max_by_key(|ask| ask.seq)
    }

    /// The question with this request id that the Thread still waits for, where there is one.
    pub fn live_ask(&self, request: &str) -> Option<&Asked> {
        self.ask_named(request).filter(|ask| ask.is_live())
    }
}

/// Everything that a person is shown before they say yes, and that a yes is therefore about: who is answerable, where it was handed out from, who does it and as which account, on which
/// Computer, in which folder of which project, with what access, under what title and with which brief. Anything of this that is different at the time of a start is another task.
#[derive(Clone, Copy, Debug)]
pub struct Basis<'a> {
    pub owner: &'a AssistantId,
    pub caller: &'a Caller,
    pub executor: &'a Executor,
    pub host: &'a str,
    pub account: &'a str,
    pub project: &'a ProjectId,
    pub folder: &'a str,
    pub access: Access,
    pub title: &'a str,
    /// The digest of the brief.
    pub packet: &'a str,
}

impl Basis<'_> {
    /// One digest of all of it. Each part is followed by a character that no part holds, so that two parts cannot be moved against each other to make the same text.
    pub fn digest(&self) -> String {
        let mut text = String::from("assistant-task\0");
        let access = match self.access {
            Access::Read => "read",
            Access::Edit => "edit",
        };
        let parts = [
            self.owner.as_str(),
            &self.caller.host,
            &self.caller.agent,
            &self.caller.thread,
            &self.executor.agent,
            self.executor.model.as_deref().unwrap_or(""),
            self.host,
            self.account,
            self.project.as_str(),
            self.folder,
            access,
            self.title,
            self.packet,
        ];
        for part in parts {
            text.push_str(part);
            text.push('\0');
        }
        crate::sha256::hex(text.as_bytes())
    }
}
