//! The one way from a trigger to a run: a task of the assistant, through the same grant-checked dispatcher that every other task of an assistant goes through.
//!
//! A trigger starts nothing of its own. A run is a TASK (`assistant_tasks`): written down with who is answerable, who does it as which account, where, and with what brief; said yes to by whoever owns the
//! grants (`Authority`); then started once, through the door that a person's own Thread start goes through. Where no grant covers it the task is left WAITING FOR A YES, which is a decision that a person
//! sees and takes, and nothing runs. With the default authority, which covers nothing, that is every run.
//!
//! The door is a trait so that what a trigger decides (when, how often, what to skip) is tested without a task layer, and what the task layer decides is tested through the real one with stand-ins
//! (`fixtures`). `stand` asks everything that can be asked WITHOUT writing anything (the assistant, the folder, the agent, the account, the budget), so that a run that cannot be made leaves no task
//! behind.

use super::one_line;
use super::record::{Stand, Trigger};
use crate::assistant_tasks::dispatch::{Dispatched, Dispatcher, Here};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::propose::Proposal;
use crate::assistant_tasks::record::{Operation, Origin};
use crate::assistant_tasks::refusal::Refused;
use crate::assistants::agent::Part;
use crate::assistants::binding::Identity;
use crate::assistants::boundary::Denied;
use crate::assistants::permit::{Ask, Refused as PermitRefused};
use std::path::Path;

/// Why nothing was started, and what a trigger does about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Barred {
    /// The assistant, or its allowance in the folder, is gone: the trigger is paused, for a person to look at.
    Scope(String),
    /// The agent, model, account, Computer or folder is not what the trigger was switched on for: it is paused, and never goes on as another.
    Changed(String),
    /// The agent that does the work cannot be used now (signed out, switched off, not installed).
    Agent(String),
    /// The folder's budget is spent.
    Budget(String),
    /// The task layer's own caps hold it back.
    Limit(String),
    /// Something that is not the trigger's fault: the disk, the tasks' file.
    Trouble(String),
    /// A start was refused at the door, for certain: nothing was started. It counts as a failure of the run.
    NotStarted(String),
}

impl Barred {
    /// A run that is not what the trigger was switched on for: `what` is the part of the stand that is another (`Stand::differs`).
    pub fn not_switched_on_for(what: &str) -> Barred {
        Barred::Changed(format!("{what} is not what it was switched on for"))
    }

    pub fn words(&self) -> &str {
        match self {
            Barred::Scope(words)
            | Barred::Changed(words)
            | Barred::Agent(words)
            | Barred::Budget(words)
            | Barred::Limit(words)
            | Barred::Trouble(words)
            | Barred::NotStarted(words) => words,
        }
    }
}

/// What a launch came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Launched {
    /// The Thread was started: this is its task, and the agent's own name for it.
    Started { task: OperationId, native: String },
    /// The task is written down and waits for a person's yes (no grant covers it): nothing runs.
    Waiting { task: OperationId, why: String },
    /// A start may have been made and it cannot be told: nothing is sent again.
    Unproven { task: Option<OperationId>, why: String },
    /// Nothing was started, for certain.
    Refused(Barred),
}

/// What is handed out for one run.
#[derive(Clone, Copy, Debug)]
pub struct Shot<'a> {
    /// The number of the run, with which the task is known in the task layer: a launch that is made twice is one task.
    pub run: u64,
    /// The persisted switch observed before preflight, bound to this owner.
    pub(crate) period: crate::assistants::holder::Activation<'a>,
    /// The brief, with the line that says what happened where something did: exactly what the Thread is told.
    pub packet: &'a str,
    /// What the trigger was switched on for, where the run comes by itself and is held to it; none for a run that a person asked for. The task that is written for the run has to be for this (`drifted`):
    /// the task layer takes who does the work from the assistant at the moment it writes the task, which is not what `Door::stand` said a moment before if the assistant was changed between the two.
    pub held_to: Option<&'a Stand>,
}

impl Shot<'_> {
    /// A pause belongs to the assistant. Reporting it as a scope loss would
    /// also pause the schedule and require an unrelated approval on resume.
    pub(crate) fn check(&self, trigger: &Trigger) -> Result<(), Barred> {
        if self.period.holds(trigger.assistant.as_str()) {
            Ok(())
        } else {
            Err(Barred::Trouble(super::claim::CHANGED_SINCE.to_string()))
        }
    }
}

/// How a run is made.
pub trait Door: Sync {
    /// Check the saved destination before watching files, without probing an agent.
    fn place(&self, trigger: &Trigger) -> Result<(), Barred>;

    /// What the trigger would run as now, asked of what is in hand and writing nothing, or why it could not run.
    fn stand(&self, trigger: &Trigger) -> Result<Stand, Barred>;

    /// Hands the run out as a task and starts it, once. A run that is held to what the trigger was switched on for (`Shot::held_to`) is handed out only as that: the task that is written is compared with it
    /// (`drifted`) before anything is said yes to, and one that is for another is taken back.
    fn launch(&self, trigger: &Trigger, shot: &Shot<'_>) -> Launched;
}

/// Whether the task that was written for a run is for what the trigger was switched on for (`Shot::held_to`): the Computer, the account, the agent and model, the Project and the folder that the task layer took
/// from the assistant when it wrote the task, which is the one look at the assistant that the run goes on from. None where it is, and the refusal where it is not.
pub fn drifted(task: &Operation, held_to: &Stand) -> Option<Barred> {
    let written = Stand {
        host: task.host.clone(),
        account: task.account.clone(),
        agent: task.executor.agent.clone(),
        model: task.executor.model.clone(),
        project: task.project.clone(),
        folder: task.folder.clone(),
    };
    held_to.differs(&written).map(Barred::not_switched_on_for)
}

/// The words of an assistant's refusal, as the trigger acts on it.
fn barred(refused: PermitRefused) -> Barred {
    let words = one_line(&refused.to_string());
    match refused {
        PermitRefused::Place(Denied::Unreadable(_)) => Barred::Trouble(words),
        PermitRefused::Assistant(_) | PermitRefused::Place(_) => Barred::Scope(words),
        PermitRefused::OtherAgent { .. } | PermitRefused::Binding(_) => Barred::Changed(words),
        PermitRefused::Agent(_) => Barred::Agent(words),
    }
}

/// What the task layer said, as what became of the launch. `task` is the task that was written down, where one was.
pub(crate) fn land(refused: Refused, task: Option<OperationId>) -> Launched {
    let words = one_line(&refused.to_string());
    match refused {
        Refused::Grant(_) => match task {
            Some(task) => Launched::Waiting { task, why: words },
            None => Launched::Refused(Barred::Trouble(words)),
        },
        Refused::Assistant(permit) => Launched::Refused(barred(permit)),
        Refused::ForeignThread | Refused::Account { .. } | Refused::Elsewhere { .. } | Refused::Changed(_) => Launched::Refused(Barred::Changed(words)),
        Refused::Fault(crate::assistant_tasks::Fault::Limit(_)) => Launched::Refused(Barred::Limit(words)),
        Refused::Fault(_) | Refused::NoBrief => Launched::Refused(Barred::Trouble(words)),
        Refused::Budget(_) => Launched::Refused(Barred::Budget(words)),
        Refused::Isolation(_) | Refused::NotStarted(_) => Launched::Refused(Barred::NotStarted(words)),
        Refused::Unproven(_) => Launched::Unproven { task, why: words },
        // A start never says these: they are what a message to a task's Thread, a stop or an answer says. They are named so that a refusal that
        // is added later is decided here; a delivery that cannot be told is never sent again, and the rest is a trouble to look at.
        Refused::StopUnproven(_) | Refused::SendUnproven(_) => Launched::Unproven { task, why: words },
        #[cfg(any(test, not(feature = "gui")))]
        Refused::AnswerUnproven(_) => Launched::Unproven { task, why: words },
        Refused::NotStopped(_) | Refused::NotATasksThread | Refused::Unasked | Refused::NotSent(_) => {
            Launched::Refused(Barred::Trouble(words))
        }
        #[cfg(any(test, not(feature = "gui")))]
        Refused::NoThread | Refused::NotAnswered(_) => {
            Launched::Refused(Barred::Trouble(words))
        }
    }
}

/// The door that goes through the task layer: the dispatcher, with the grants, the starter and the budget that it was given, and what is in hand about the agent now.
pub struct TaskDoor<'a> {
    pub dispatcher: &'a Dispatcher<'a>,
    pub here: Here<'a>,
}

impl Door for TaskDoor<'_> {
    fn place(&self, trigger: &Trigger) -> Result<(), Barred> {
        crate::assistant_availability::trigger_place(&self.dispatcher.people.read(), self.dispatcher.starter.computer(), trigger)
    }

    fn stand(&self, trigger: &Trigger) -> Result<Stand, Barred> {
        let people = self.dispatcher.people.read();
        let assistant = people.get(&trigger.assistant).ok_or_else(|| Barred::Scope("the assistant is not there any more".to_string()))?;
        let host = self.dispatcher.starter.computer().to_string();
        crate::assistant_availability::trigger_place(&people, &host, trigger)?;
        let who = Identity { host: host.clone(), agent: assistant.seat_for(Part::Works).agent.clone(), account: self.here.account.to_string() };
        let ask = Ask { assistant: &trigger.assistant, part: Part::Works, folder: Path::new(&trigger.folder), who: &who, binding: None, facts: &self.here.facts };
        let permit = people.permit(&ask).map_err(barred)?;
        if permit.cleared.project != trigger.project || permit.cleared.folder.to_str() != Some(trigger.folder.as_str()) {
            return Err(Barred::not_switched_on_for(Stand::FOLDER));
        }
        if let Some(words) = self.dispatcher.spend.over(&permit.cleared.folder) {
            return Err(Barred::Budget(one_line(&words)));
        }
        Ok(Stand {
            host,
            account: who.account.clone(),
            agent: permit.ready.key.to_string(),
            model: permit.ready.model.clone(),
            project: permit.cleared.project.clone(),
            folder: permit.cleared.folder.to_string_lossy().into_owned(),
        })
    }

    fn launch(&self, trigger: &Trigger, shot: &Shot<'_>) -> Launched {
        let stand = match self.stand(trigger) {
            Ok(stand) => stand,
            Err(barred) => return Launched::Refused(barred),
        };
        if let Err(barred) = shot.check(trigger) {
            return Launched::Refused(barred);
        }
        let people = self.dispatcher.people.read();
        let origin = Origin::Scheduled { automation: trigger.id.automation(), run: shot.run.to_string() };
        let ask = Proposal {
            owner: &trigger.assistant,
            caller: &trigger.source,
            origin: &origin,
            press: None,
            host: &stand.host,
            account: &stand.account,
            folder: Path::new(&trigger.folder),
            access: trigger.access,
            title: &trigger.name,
            packet: shot.packet,
        };
        let id = match self.dispatcher.tasks.propose(&people, &self.here.facts, &self.dispatcher.limits, &ask) {
            Ok(proposed) => proposed.id,
            Err(refused) => return land(refused, None),
        };
        // The task says who does the work as the assistant was when it was written, which is not what `stand` said above if the assistant was changed between the two. A run that comes by itself goes on only if
        // the task that stands is for what the trigger was switched on for; one that is not is taken back before anything is said yes to or started, and the dispatcher refuses a later change at its own turn.
        let drift = shot.held_to.and_then(|held_to| self.dispatcher.tasks.read().get(&id).and_then(|task| drifted(task, held_to)));
        if let Some(barred) = shot.check(trigger).err().or(drift) {
            let _ = self.dispatcher.withdraw(&id);
            return Launched::Refused(barred);
        }
        if let Err(refused) = self.dispatcher.approve(&id, &self.here) {
            return self.after_refusal(refused, id);
        }
        match self.dispatcher.dispatch(&id, &self.here) {
            Ok(Dispatched::Started { native, .. } | Dispatched::Already { native }) => Launched::Started { task: id, native },
            Err(refused) => self.after_refusal(refused, id),
        }
    }
}

impl TaskDoor<'_> {
    /// A refusal that came after the task was written down. A task that waits for a person's yes (no grant covers it yet), or one whose start cannot be told, is left as it is. Any other refusal ends
    /// this run for certain, so the task is taken back: no proposal of a run that did not happen is left for someone to say yes to later, and a refused run holds no place in the task layer. A task
    /// that cannot be taken back (the task layer says it has gone on) is left to the task layer, which knows what it is.
    fn after_refusal(&self, refused: Refused, task: OperationId) -> Launched {
        // A pause between proposal and dispatch leaves the task available for a later start.
        if matches!(&refused, Refused::NotStarted(_))
            && self.dispatcher.tasks.read().get(&task).is_some_and(|op| crate::assistant_availability::paused(op.owner.as_str()))
        {
            return Launched::Waiting { task, why: refused.to_string() };
        }
        if !matches!(refused, Refused::Grant(_) | Refused::Unproven(_)) {
            let _ = self.dispatcher.withdraw(&task);
        }
        land(refused, Some(task))
    }
}
