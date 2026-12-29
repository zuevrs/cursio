//! Keep the confirmation snapshot until the dialog answers. Dismissing it
//! drops the plan without touching a Thread.
#![cfg(feature = "gui")]

use crate::assistant_tasks::Fault;
use crate::assistant_tasks::dispatch::Dispatcher;
use crate::assistant_tasks::stop_all::{PendingWork, StopAllPlan, StopResult};

pub(crate) struct ConfirmStopAll(StopAllPlan);

impl ConfirmStopAll {
    pub(super) fn offer(dispatcher: &Dispatcher<'_>, owner: &AssistantId, project: &ProjectId,
        rows: &[String], live: &PendingWork) -> Option<Self>
    {
        let plan = StopAllPlan::in_project(&dispatcher.tasks.read(), dispatcher.starter.computer(), live, Some(owner), Some(project));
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

use super::{AssistantId, ProjectId, PaneId, Workspace, Context, Window, Idle, chat};
use gpui_kit::{PromptLevel, PromptButton};

impl Workspace {
    fn active_turns(&self, owner: &AssistantId, project: &ProjectId, cx: &gpui_kit::App) -> Vec<(String, PaneId)> {
        let people = self.delegate.stores.people.read();
        self.panes.iter().filter_map(|(&pane, held)| {
            let terminal = held.terminal.read(cx);
            let log = terminal.chat()?;
            log.working.as_ref()?;
            if terminal.assistant_worker.is_some() { return None }
            let tie = self.tie_of_pane(pane, &people, cx)?;
            if &tie.assistant != owner || &tie.project != project || !tie.host.is_empty() { return None }
            let turn = log.items.iter().rposition(|row| matches!(row, chat::Item::User { queued: false, .. }))?;
            Some((format!("{pane}:{}:{}:{turn}", tie.binding?, log.replays), pane))
        }).collect()
    }

    pub(super) fn pending_work(&self, owner: &AssistantId, project: &ProjectId, cx: &gpui_kit::App) -> Result<PendingWork, Fault> {
        let mut work = PendingWork {
            turns: self.active_turns(owner, project, cx).into_iter().map(|(key, _)| key).collect(),
            recaps: self.delegate.recaps.iter().filter(|r| &r.owner == owner && &r.project == project)
                .map(|r| r.batch.key().to_owned()).collect(),
            carries: Default::default(),
        };
        work.collect_carries(&self.notice_tasks(), "", owner, project)?;
        Ok(work)
    }

    pub(super) fn cancel_pending(&mut self, owner: &AssistantId, project: &ProjectId, mut work: PendingWork,
        cx: &mut Context<Self>) -> bool
    {
        let mut ok = true;
        for (key, pane) in self.active_turns(owner, project, cx) {
            if work.turns.remove(&key) {
                ok &= self.panes.get(&pane).is_some_and(|p| p.terminal.read(cx).send_chat(&chat::Input::Cancel));
            }
        }
        let now = self.delegate.stores.tasks.now();
        self.delegate.recaps.retain(|r| {
            if &r.owner != owner || &r.project != project || !work.recaps.contains(r.batch.key()) { return true }
            let stopped = r.stop(now);
            ok &= stopped;
            !stopped
        });
        ok
    }

    pub(in crate::workspace) fn stop_assistant_tasks(&mut self, owner: AssistantId, project: ProjectId, rows: Vec<String>,
        window: &mut Window, cx: &mut Context<Self>)
    {
        let stores = &self.delegate.stores;
        let door = Dispatcher::new(&stores.tasks, &stores.people, &Idle, &Idle, &self.delegate.run);
        let plan = self.pending_work(&owner, &project, cx).ok().and_then(|work| ConfirmStopAll::offer(&door, &owner, &project, &rows, &work));
        let Some(plan) = plan else {
            self.say_plain_here(tr!("Review the current tasks and try again").to_string(), cx);
            return;
        };
        let (turns, _, messages, recaps) = plan.counts();
        // The task list already confirms the worker rows. Ask separately only
        // when stopping them would also cancel work outside that list.
        if (turns, messages, recaps) == (0, 0, 0) {
            self.run_stop_plan(owner, project, plan, window, cx);
            return;
        }
        let detail = tr_f!("Also stop {turns} turns, {messages} queued messages and {recaps} summaries?",
            turns = turns, messages = messages, recaps = recaps);
        let answer = window.prompt(PromptLevel::Warning, tr!("Stop all tasks"), Some(&detail),
            &[PromptButton::cancel(tr!("Cancel")), PromptButton::new(tr!("Stop all"))], cx);
        cx.spawn_in(window, async move |this, cx| {
            if matches!(answer.await, Ok(1)) {
                let _ = this.update_in(cx, |this, window, cx| this.run_stop_plan(owner, project, plan, window, cx));
            }
        }).detach();
    }
}
