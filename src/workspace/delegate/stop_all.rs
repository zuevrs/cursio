//! Keep the confirmation snapshot until the dialog answers. Dismissing it
//! drops the plan without touching a Thread.
#![cfg(feature = "gui")]

use crate::assistant_tasks::{Fault, book::Book, file::Found, id::OperationId};
use crate::assistant_space::{activity::TaskControl, look_around as look};
use crate::workspace::assistant_notes::BoardStop;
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

    pub(in crate::workspace) fn stop_board_worker(&mut self, owner: AssistantId, project: ProjectId, key: String,
        revision: u64, window: &mut Window, cx: &mut Context<Self>)
    {
        let book = self.delegate.stores.tasks.read();
        let Ok(live) = self.pending_work(&owner, &project, cx) else { return self.board_stop_stale(cx) };
        let plan = StopAllPlan::in_project(&book, "", &live, Some(&owner), Some(&project));
        if book.revision() != revision || !plan.matches_rows(&[key]) || live != PendingWork::default() {
            return self.board_stop_stale(cx);
        }
        self.run_stop_plan(owner, project, ConfirmStopAll(plan), window, cx);
    }

    fn board_plan(&self, board: &BoardStop, rows: &[(String, TaskControl, String)], cx: &gpui_kit::App)
        -> Option<(Book, PendingWork, StopAllPlan)>
    {
        if !self.board_stop_current(board) { return None }
        let people = self.delegate.stores.people.inspect();
        let (owner, project) = (&board.owner, &board.project);
        if look::key(look::grant(&people, owner, project)?) != board.scope { return None }
        let book = self.delegate.stores.tasks.read();
        if book.revision() != board.revision || !matches!(book.found(), Found::Read) || !book.unread().is_empty() { return None }
        let visible = look::rows(&people, &book, owner, project);
        let current = visible.iter().filter_map(|row| {
            let op = book.get(&OperationId::parse(&row.id)?)?;
            (op.owner == *owner && op.project == *project && op.host.is_empty()).then_some((row.id.as_str(), TaskControl::of(op)))
        });
        if !same_active(rows, current) { return None }
        let live = self.pending_work(owner, project, cx).ok()?;
        let plan = StopAllPlan::in_project(&book, "", &live, Some(owner), Some(project));
        let workers: Vec<_> = rows.iter().filter(|r| r.1 == TaskControl::Stop).map(|r| r.0.clone()).collect();
        if !plan.matches_rows(&workers) && !(workers.is_empty() && plan.counts().1 == 0) { return None }
        Some((book, live, plan))
    }

    pub(in crate::workspace) fn confirm_board_stop(&mut self, board: BoardStop, rows: &[(String, TaskControl, String)],
        window: &mut Window, cx: &mut Context<Self>)
    {
        let Some((_, _, offered)) = self.board_plan(&board, rows, cx) else { return self.board_stop_stale(cx) };
        let (turns, _, messages, recaps) = offered.counts();
        let rows = rows.to_vec();
        let people = self.delegate.stores.people.inspect();
        let Some(one) = people.get(&board.owner) else { return self.board_stop_stale(cx) };
        let Some(place) = one.bound_folder(&board.project) else { return self.board_stop_stale(cx) };
        let folder = if crate::assistants::store::is_home(&place.root) { tr!("Its own folder").to_owned() }
            else { self.config.project_label(std::path::Path::new(&place.root)) };
        let titles = rows.iter().map(|r| r.2.as_str()).collect::<Vec<_>>().join("\n");
        let mut detail = format!("{} · {folder}\n{titles}", one.name);
        if (turns, messages, recaps) != (0, 0, 0) {
            detail.push('\n');
            detail.push_str(&tr_f!("Also stop {turns} turns, {messages} queued messages and {recaps} summaries?",
                turns = turns, messages = messages, recaps = recaps));
        }
        let answer = window.prompt(PromptLevel::Warning, tr!("Stop all tasks"), Some(&detail),
            &[PromptButton::cancel(tr!("Cancel")), PromptButton::new(tr!("Stop all"))], cx);
        cx.spawn_in(window, async move |this, cx| {
            if !matches!(answer.await, Ok(1)) { return }
            let _ = this.update_in(cx, |this, window, cx| {
                let Some((before, live, mut plan)) = this.board_plan(&board, &rows, cx) else { return this.board_stop_stale(cx) };
                if offered != plan { return this.board_stop_stale(cx) }
                let (owner, project) = (board.owner, board.project);
                // Withdraw unstarted approvals separately. They have no worker to interrupt.
                let mut withdrew = false;
                for (id, _, _) in rows.iter().filter(|r| r.1 == TaskControl::Withdraw) {
                    let Some(key) = OperationId::parse(id) else { return this.board_stop_stale(cx) };
                    if this.delegate.stores.tasks.read().get(&key) != before.get(&key) { return this.board_stop_stale(cx) }
                    this.delegate_decline(id, cx);
                    withdrew = true;
                }
                if withdrew {
                    let book = this.delegate.stores.tasks.read();
                    this.refresh_activity();
                    cx.notify();
                    // Own withdrawals advance the ledger revision. Never adopt another
                    // worker generation, a new sibling or additional queued work.
                    if !book.unread().is_empty() || !matches!(book.found(), Found::Read)
                        || this.pending_work(&owner, &project, cx).ok().as_ref() != Some(&live)
                        || rows.iter().any(|(id, control, _)| OperationId::parse(id).is_none_or(|key| match control {
                            TaskControl::Stop => book.get(&key) != before.get(&key),
                            _ => !book.get(&key).is_some_and(|op| op.phase.is_ended()),
                        })) { return this.board_stop_stale(cx) }
                    let next = StopAllPlan::in_project(&book, "", &live, Some(&owner), Some(&project));
                    if next.counts() != plan.counts() { return this.board_stop_stale(cx) }
                    plan = next;
                }
                if plan.counts() != (0, 0, 0, 0) {
                    this.run_stop_plan(owner, project, ConfirmStopAll(plan), window, cx);
                }
            });
        }).detach();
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
        let detail = if (turns, messages, recaps) == (0, 0, 0) { rows.join("\n") } else {
            tr_f!("Also stop {turns} turns, {messages} queued messages and {recaps} summaries?",
                turns = turns, messages = messages, recaps = recaps)
        };
        let answer = window.prompt(PromptLevel::Warning, tr!("Stop all tasks"), Some(&detail),
            &[PromptButton::cancel(tr!("Cancel")), PromptButton::new(tr!("Stop all"))], cx);
        cx.spawn_in(window, async move |this, cx| {
            if matches!(answer.await, Ok(1)) {
                let _ = this.update_in(cx, |this, window, cx| {
                    let people = this.delegate.stores.people.inspect();
                    if this.tabs.get(this.active).and_then(|tab| this.tie_of_pane(tab.focused, &people, cx))
                        .is_some_and(|tie| tie.assistant == owner && tie.project == project && tie.host.is_empty())
                        && look::grant(&people, &owner, &project).is_some() {
                        this.run_stop_plan(owner, project, plan, window, cx);
                    } else { this.say_plain_here(tr!("Review the current tasks and try again").to_string(), cx); }
                });
            }
        }).detach();
    }
}

fn same_active<'a>(shown: &[(String, TaskControl, String)], current: impl Iterator<Item = (&'a str, TaskControl)>) -> bool {
    let active: std::collections::BTreeMap<_, _> = current.filter(|(_, control)|
        matches!(control, TaskControl::Stop | TaskControl::Withdraw)).collect();
    let expected: std::collections::BTreeMap<_, _> = shown.iter().map(|(id, control, _)| (id.as_str(), *control)).collect();
    !shown.is_empty() && expected.len() == shown.len() && expected == active
}

#[test]
fn confirmation_covers_exactly_the_displayed_workers_and_unstarted_approvals() {
    use TaskControl::*;
    let rows = vec![("a".into(), Stop, String::new()), ("b".into(), Withdraw, String::new())];
    let matches = |now: &[(&str, TaskControl)]| same_active(&rows, now.iter().copied());
    assert!(matches(&[("b", Withdraw), ("a", Stop), ("c", Terminal), ("d", Pending)]));
    assert!(!matches(&[("a", Stop), ("b", Stop)]));
    assert!(!matches(&[("a", Terminal), ("b", Withdraw)]));
    assert!(!matches(&[("a", Stop), ("b", Withdraw), ("c", Stop)]));
}
