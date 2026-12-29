//! The plan that the person has seen is not taken away while the agent works (b728). Cursor Agent tells its plan as a whole list each time it
//! changes, and while it works the count of its entries goes 1, 3, 1, 3 (an update that carries only the entries that changed is a list of its
//! own): the Thread's card replaces its rows by what comes, so it jumped in height with each update and its counter (`1 of 3`) went back.
//! What a turn tells a window of the plan that the agent sends as the ACP `plan` update is kept to one rule: a plan replaces the one that was told
//! only when it has at least as many entries and no fewer of them done. One that has fewer is held, and the newest one that was held is told when
//! the turn ends, so the plan that is left under a turn is always the agent's last. Outside a turn (a session that is loaded, a plan that is told
//! after the turn) nothing is held, and neither is a list that comes any other way (omp's todo tool, the call of a tool that says a list): those
//! are the agent's own lists and replace the plan as they come, as they always did.

use super::*;

/// What a turn has told of its plan, and the plan that came after it and was held back.
#[derive(Default)]
pub(super) struct PlanHold {
    /// The plan that a window was told in this turn.
    shown: Vec<Step>,
    /// The newest plan that was held back: it had fewer entries than `shown`, or fewer of them done.
    held: Option<Vec<Step>>,
    /// The update that is being shown is a `plan` update (`mark_plan_update`).
    by_plan_update: bool,
}

/// How many of the steps are done.
fn done_of(steps: &[Step]) -> usize {
    steps.iter().filter(|step| step.status == StepStatus::Done).count()
}

impl PlanHold {
    /// A turn begins, or the agent took its plan away: nothing of what was told before is kept.
    pub(super) fn begin(&mut self) {
        *self = PlanHold::default();
    }

    /// The draws of the update that is shown next come from a `plan` update, or from anything else. The engine says it around the draws of each
    /// update, so that a list that another update tells is not held, and is what the next `plan` update is measured against.
    pub(super) fn mark_plan_update(&mut self, on: bool) {
        self.by_plan_update = on;
    }

    /// A plan comes. It is what is told to the window now, or none where the person's plan is kept: the plan of a turn that is at work is replaced
    /// only by one that is no smaller and has no fewer steps done. A plan with no steps is the agent taking its plan away, and is told at once.
    pub(super) fn told(&mut self, steps: &[Step], at_work: bool) -> Option<Vec<Step>> {
        let nothing_to_keep = !self.by_plan_update || !at_work || steps.is_empty() || self.shown.is_empty();
        let no_smaller = steps.len() >= self.shown.len() && done_of(steps) >= done_of(&self.shown);
        if nothing_to_keep || no_smaller {
            self.held = None;
            self.shown = steps.to_vec();
            return Some(steps.to_vec());
        }
        self.held = Some(steps.to_vec());
        None
    }

    /// The turn ends: the plan that was held back is the agent's last, and is told.
    pub(super) fn ends(&mut self) -> Option<Vec<Step>> {
        let held = self.held.take()?;
        self.shown = held.clone();
        Some(held)
    }
}
