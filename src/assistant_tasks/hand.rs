//! One door for work that is handed out, whoever asks: a person's press on demand, an assistant on a person's turn, or an Automation's run with nobody there.
//!
//! The door adds no rule. Writing the task down (`Tasks::propose`) and every rule before a start (`Dispatcher::gate`) are the same for every origin, so what an Automation may hand out, where,
//! how deep, how many at once and for how long is what a person's press may, and what stops one stops the other. What the origin changes is only the key that makes a second try the same task (a
//! press, or an Automation and its run) and whether the door goes on by itself: `Go::IfCovered` says yes and starts the task where the owner of the grants says a grant covers it already, and
//! leaves it written down, waiting for a person's yes, where none does. Nothing here reaches round a refusal.
//!
//! A refusal before the task is written down is an `Err`: nothing was kept. A refusal after it is in `Handed::held`, beside the task that is kept and where it stands.

use super::dispatch::{Dispatcher, Here};
use super::id::OperationId;
use super::phase::Phase;
use super::propose::Proposal;
use super::refusal::Refused;

/// How far a handing out goes by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    /// The task is written down and nothing more: a person is shown what it is and says yes (`Dispatcher::approve`), then it is started (`Dispatcher::dispatch`).
    Propose,
    /// The task is written down, and where a grant covers it already it is said yes to and started right away. Where none does it waits for a person's yes, and says so.
    IfCovered,
}

/// What a handing out came to: the task, where it stands now, and what stopped it from going further where it was asked to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handed {
    pub id: OperationId,
    /// False where the press, or the Automation's run, had made the task already: the same task is answered and nothing was added.
    pub fresh: bool,
    pub phase: Phase,
    /// The Thread that does the work, once there is one.
    pub native: Option<String>,
    /// The rule that stopped it, where it was asked to go on and could not.
    pub held: Option<Refused>,
}

impl Dispatcher<'_> {
    /// Writes the task that `ask` says down and, as `go` says, goes on with it. A task that the same press or run made already is the one that is answered, and goes on from where it stands:
    /// a task that runs answers with its Thread and starts nothing, one that is over is left as it is.
    pub fn hand_out(&self, ask: &Proposal<'_>, here: &Here<'_>, go: Go) -> Result<Handed, Refused> {
        crate::assistant_availability::check(ask.owner.as_str()).map_err(Refused::NotStarted)?;
        let proposed = self.tasks.propose(&self.people.read(), &here.facts, &self.limits, ask)?;
        let id = proposed.id;
        let mut held = None;
        let before = self.task(&id)?;
        if go == Go::IfCovered && matches!(before.phase, Phase::Proposed | Phase::Waiting) {
            // A task whose start is marked was said yes to: the same press or run again finds out where the start stands, and says yes to nothing.
            let said_yes = if before.start.is_some() { Ok(()) } else { self.approve(&id, here) };
            held = said_yes.and_then(|()| self.dispatch(&id, here)).err();
        }
        let op = self.task(&id)?;
        Ok(Handed { id, fresh: proposed.fresh, phase: op.phase, native: op.child.map(|child| child.native), held })
    }
}
