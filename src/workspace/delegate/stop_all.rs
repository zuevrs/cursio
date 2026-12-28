//! Keep the confirmation snapshot until the dialog answers. Dismissing it
//! drops the plan without touching a Thread.
#![cfg(feature = "gui")]

use crate::assistant_tasks::Fault;
use crate::assistant_tasks::dispatch::Dispatcher;
use crate::assistant_tasks::stop_all::{PendingWork, StopAllPlan, StopResult};

pub(crate) struct ConfirmStopAll(StopAllPlan);

impl ConfirmStopAll {
    pub(crate) fn offer(dispatcher: &Dispatcher<'_>, live: &PendingWork) -> Option<Self> {
        let plan = StopAllPlan::gather(&dispatcher.tasks.read(), dispatcher.starter.computer(), live);
        (plan.counts() != (0, 0, 0, 0)).then_some(Self(plan))
    }

    pub(super) fn from_rows(dispatcher: &Dispatcher<'_>, owner: &crate::assistants::id::AssistantId, project: &crate::assistants::id::ProjectId, rows: &[String]) -> Option<Self> {
        let plan = StopAllPlan::in_project(&dispatcher.tasks.read(), dispatcher.starter.computer(), &PendingWork::default(), Some(owner), Some(project));
        plan.matches_rows(rows).then_some(Self(plan))
    }

    pub(crate) fn counts(&self) -> (usize, usize, usize, usize) {
        self.0.counts()
    }

    /// The bridge owns cancellation of turns, carries and recap receipts.
    /// Return its failures alongside task replies so the window can retry.
    pub(crate) fn answer<T>(self, confirmed: bool, dispatcher: &Dispatcher<'_>, live: &mut PendingWork,
        cancel: impl FnOnce(PendingWork) -> T) -> Result<Option<(T, Vec<StopResult>)>, Fault>
    {
        if !confirmed {
            return Ok(None);
        }
        self.0.execute(dispatcher, live, cancel).map(Some)
    }
}
