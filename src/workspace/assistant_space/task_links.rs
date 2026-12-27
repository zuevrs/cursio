//! Resolve a task link before dismissing its page or moving the keyboard.
//! A saved report is still useful when either pane has gone away.
use super::*;
use crate::chat_ui::ChatView;
use super::task_route::{Scope, Session, sole_claim};
use crate::assistant_tasks::record::Operation;
use crate::assistant_tasks::evidence::Reach;
use std::path::Path;

impl Workspace {
    pub(in crate::workspace) fn task_way_back(&self, cx: &gpui_kit::App) -> Option<Entity<ChatView>> {
        let pane = self.tabs.get(self.active)?.focused;
        let held = self.panes.get(&pane)?;
        let chat = held.chat.as_ref()?;
        if !held.shows_chat() || !chat.read(cx).task_returns() {
            return None;
        }
        let tie = self.space_tie(pane, cx)?;
        (chat.read(cx).space_owner() == Some(tie.assistant.as_str())).then(|| chat.clone())
    }

    // Delivery and draft actions can run after replay, without a press on
    // the task page. Resolve the live folder and unique session there too.
    pub(in crate::workspace) fn task_recipient(&self, people: &crate::assistants::snapshot::Snapshot,
        task: &Operation, cx: &gpui_kit::App) -> Option<PaneId>
    {
        if !task.host.is_empty() || !task.account.is_empty() || self.delegate.stores.people.still(task).is_err() {
            return None;
        }
        self.caller_pane(people, &task.owner, &task.project, &task.caller, cx)
    }

    pub(super) fn assistant_task_destination(&self, task: &Operation, source: bool, cx: &gpui_kit::App) -> Option<PaneId> {
        if self.machine.is_some() || !task.host.is_empty() || !task.account.is_empty() || !task.caller.host.is_empty() {
            return None;
        }
        let people = self.assistants.store.read();
        let book = self.delegate.stores.tasks.read();
        // Apply the same read grant as report files to this exact operation.
        if book.get(&task.id) != Some(task) {
            return None;
        }
        if source {
            return self.task_recipient(&people, task, cx);
        }
        if !source_is_current(&people, &task.owner, &task.project, &task.caller)
            || self.delegate.stores.people.still(task).is_err() {
            return None;
        }
        let session = self.task_worker_session(task)?;
        let agent = task.executor.agent.as_str();
        let pane = self.assistant_holder(session, agent, cx).ok()??;
        if !self.single_local_session(session, true, cx) || self.tab_of_pane(pane).is_none() {
            return None;
        }
        let held = self.panes.get(&pane).filter(|held| held.shows_chat() && held.chat.is_some())?;
        let terminal = held.terminal.read(cx);
        let folder = terminal.chat()?.folder()?;
        let past = self.assistant_session_row(agent, session);
        if self.thread_marks(agent, session, past.map(|row| row.at)).1 {
            return None;
        }
        if !self.is_a_task_thread(pane) {
            return None;
        }
        let expected = task.place.as_ref().map_or(task.folder.as_str(), |place| place.cwd.as_str());
        let target = Session { agent, thread: session, folder: Path::new(expected) };
        let live = Session { agent: Self::assistant_provider(terminal)?, thread: terminal.session()?, folder: &folder };
        if !target.matches(live, past.map(|row| (row.archived, row.cwd.as_path()))) {
            return None;
        }
        Some(pane)
    }

    pub(in crate::workspace) fn task_worker_session<'a>(&self, task: &'a Operation) -> Option<&'a str> {
        let people = self.assistants.store.read();
        let book = self.delegate.stores.tasks.read();
        if book.get(&task.id) != Some(task) {
            return None;
        }
        let session = {
            let child = task.child.as_ref()?;
            // A worker session cannot double as an assistant conversation.
            // Work bindings keep a bounded list, so check every surviving claim.
            if child.native == task.caller.thread || task.report.as_ref().is_some_and(|report| report.link.host != task.host
                || report.link.agent != task.executor.agent || report.link.thread != child.native) {
                return None;
            }
            for one in people.all() {
                for binding in &one.bindings {
                    if binding.conversation.as_deref() == Some(child.native.as_str()) {
                        return None;
                    }
                    for given in &binding.tasks {
                        if given.id != task.id.as_str() && given.native.as_deref() != Some(child.native.as_str()) {
                            continue;
                        }
                        if given.id != task.id.as_str() || given.native.as_deref() != Some(child.native.as_str())
                            || one.id != task.owner || binding.project != task.project || binding.part != Part::Works
                            || !binding.is_active() || binding.who.agent != task.executor.agent
                            || binding.who.account != task.account || binding.who.host != task.host {
                            return None;
                        }
                    }
                }
            }
            let claims = book.all().iter().filter(|other| other.host == task.host
                && other.child.as_ref().is_some_and(|held| held.native == child.native)).map(|other| &other.id);
            if !sole_claim(&task.id, claims) {
                return None;
            }
            child.native.as_str()
        };
        Some(session)
    }

    pub(super) fn caller_pane(&self, people: &crate::assistants::snapshot::Snapshot, owner: &AssistantId,
        project: &crate::assistants::id::ProjectId, caller: &crate::assistant_tasks::record::Caller, cx: &gpui_kit::App) -> Option<PaneId>
    {
        if self.machine.is_some() || !source_is_current(people, owner, project, caller) {
            return None;
        }
        let one = people.get(owner)?;
        let pane = self.assistant_holder(&caller.thread, &caller.agent, cx).ok()??;
        let tie = self.tie_of_pane(pane, people, cx)?;
        let past = self.assistant_session_row(&caller.agent, &caller.thread);
        if tie.assistant != *owner || tie.project != *project || tie.binding != caller.binding
            || !tie.account.is_empty() || tie.agent != caller.agent || !tie.host.is_empty()
            || !self.single_local_session(&caller.thread, true, cx) || self.tab_of_pane(pane).is_none()
            || self.thread_marks(&caller.agent, &caller.thread, past.map(|row| row.at)).1
            || past.is_some_and(|row| row.archived || !one.check_use("", &row.cwd).is_ok_and(|place| &place.project == project)) {
            return None;
        }
        let held = self.panes.get(&pane).filter(|held| held.shows_chat() && held.chat.is_some())?;
        let terminal = held.terminal.read(cx);
        let folder = terminal.chat()?.folder()?;
        (terminal.session()? == caller.thread && Self::assistant_provider(terminal)? == caller.agent
            && one.check_use("", &folder).is_ok_and(|place| &place.project == project)).then_some(pane)
    }

    pub(super) fn closed_caller(&self, people: &crate::assistants::snapshot::Snapshot, owner: &AssistantId,
        project: &crate::assistants::id::ProjectId, caller: &crate::assistant_tasks::record::Caller, cx: &gpui_kit::App)
        -> Option<crate::assistants::id::BindingId>
    {
        if self.machine.is_some() || !source_is_current(people, owner, project, caller) {
            return None;
        }
        let (_, binding) = people.sole_holder_of(&caller.thread)?;
        let past = self.assistant_session_row(&caller.agent, &caller.thread)?;
        if past.archived || self.thread_marks(&caller.agent, &caller.thread, Some(past.at)).1
            || !people.clear(owner, "", &past.cwd).is_ok_and(|clear| &clear.project == project)
            || !crate::assistants::reopen::eligible(people, owner, binding) {
            return None;
        }
        super::task_route::may_reconnect(&caller.thread, self.assistant_holder(&caller.thread, &caller.agent, cx),
            self.single_local_session(&caller.thread, false, cx)).then(|| binding.id.clone())
    }

    pub(in crate::workspace) fn task_jump(&mut self, to: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.tabs.get(self.active).map(|tab| (tab.id, tab.focused));
        if from.is_some_and(|(_, pane)| pane == to) {
            if let Some(chat) = self.panes.get(&to).and_then(|held| held.chat.clone()) {
                chat.update(cx, |chat, cx| chat.leave_for_task(cx));
            }
        } else {
            if let Some((_, origin)) = from
                && let Some(chat) = self.panes.get(&origin).and_then(|held| held.chat.clone()) {
                chat.update(cx, |chat, cx| chat.close_task_result(cx));
            }
            self.space_leave(to, cx);
        }
        self.space_go_to(to, window, cx);
        self.keep_the_way_back(from);
    }

    pub(super) fn receipt_task(&self, pane: PaneId, key: &str, stamp: &str, cx: &gpui_kit::App) -> Option<Operation> {
        let people = self.assistants.store.read();
        let tie = self.tie_of_pane(pane, &people, cx)?;
        let id = OperationId::parse(key)?;
        let book = self.delegate.stores.tasks.read();
        let task = book.get(&id)?;
        let page = Scope { owner: tie.assistant.as_str(), project: tie.project.as_str(), host: &tie.host, account: &tie.account };
        let record = Scope { owner: task.owner.as_str(), project: task.project.as_str(), host: &task.host, account: &task.account };
        if self.machine.is_some() || !page.admits(record) || tie.agent != task.caller.agent || self.tabs.get(self.active)?.focused != pane
            || !self.panes.get(&pane)?.chat.as_ref()?.read(cx).space_is_up()
            || self.delegate.stores.people.still(task).is_err()
            || crate::assistant_tasks::evidence::saved::identity(task)?.as_str() != stamp {
            return None;
        }
        Some(task.clone())
    }

    pub(super) fn result_thread(&mut self, pane: PaneId, key: &str, stamp: &str, source: Option<bool>, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.receipt_task(pane, key, stamp, cx);
        if let Some(task) = selected {
            let Some(caller) = source else {
                return self.delegate_saved_result(pane, task, cx);
            };
            if let Some(to) = self.assistant_task_destination(&task, caller, cx) {
                if caller && let Some(chat) = self.panes.get(&to).and_then(|held| held.chat.clone()) {
                    let report = task.id.report_key(task.round);
                    let _ = chat.update(cx, |chat, cx| chat.show_report(&report, cx));
                }
                return self.task_jump(to, window, cx);
            }
            if caller && let Some(binding) = self.closed_caller(&self.assistants.store.read(), &task.owner, &task.project, &task.caller, cx) {
                self.open_bound_thread(&task.owner, &task.project, binding.as_str(), window, cx);
                return;
            }
        }
        self.space_says(tr!("This Thread is unavailable. Reopen it and try again.").to_string(), cx);
    }
}
