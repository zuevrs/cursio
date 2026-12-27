//! Navigation only. A receipt can open the current controls, never submit a request.
use super::run_history::{Return, Route, current};
use super::*;
use crate::assistant_tasks::evidence::Reach;
use std::rc::Rc;
use crate::assistant_memory::history::Row;
use crate::assistant_memory::source::{Way, way_of};
use crate::assistant_triggers::record::TriggerId;
use crate::workspace::assistant_notes::{Card, View as NotesView};

impl Workspace {
    pub(in crate::workspace) fn history_rule(&self, card: &Card, row: &Row, at: usize, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let id = TriggerId::parse(row.trigger.as_deref()?)?;
        row.wake.as_ref()?;
        let owner = card.id.clone();
        let wake = card.wakes.iter().find(|wake| wake.status.id == id && wake.status.assistant == owner)?;
        let project = card.project()?.clone();
        let revision = wake.status.revision;
        let seen = row.clone();
        Some(self.notes_button(format!("assistant-notes-history-rule-{at}"), tr!("View Automation"), widgets::Kind::Quiet, cx, move |this, window, cx| {
            let Some(card) = this.assistants.notes.card.as_ref() else { return };
            if card.id != owner || card.project() != Some(&project) || card.view != NotesView::History || this.machine.is_some() {
                return;
            }
            this.wake_look(&owner);
            let engine = this.assistants.notes.wake.clone();
            let base = this.assistants.store.read();
            let moment = this.notes_now();
            let mut wakes = engine.inspect(&owner, moment);
            let found = wakes.iter().position(|wake| wake.status.assistant == owner && wake.status.id == id && wake.status.revision == revision);
            if let Some(index) = found
                && current(&seen, &engine.journal(&owner, &project).rows).is_some()
                && let Some(rule) = engine.original(&id)
                && rule.project == project && rule.id == id && rule.assistant == owner && rule.revision == revision
                && base.get(&owner).is_some_and(|one| one.is_active() && one.allowed.iter().any(|place| place.project == rule.project))
                && let Some(card) = this.assistants.notes.card.as_mut()
            {
                wakes[..=index].rotate_right(1);
                card.wakes = wakes;
                card.base = Rc::new(base);
                card.expanded_wake = Some(id.clone());
                card.inspected_rule = Some(rule);
                card.fault = None;
                this.notes_pick_view(NotesView::Background, window, cx);
            } else {
                this.history_unavailable(cx);
            }
        }))
    }

    pub(in crate::workspace) fn history_threads(&self, card: &Card, row: &Row, at: usize, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let mut buttons = Vec::new();
        let route = card.history.routes.get(&row.id);
        if let Some(route) = route && !self.local_task_origin(&card.base, &card.id, &route.project, &route.caller) {
            buttons.push(Self::notes_line(tr!("The original Thread is no longer linked. Check this assistant’s Threads in this Project.").to_string(), self.theme.warn));
        }
        if let Some(route) = route && route.caller.binding.is_some() {
            let owner = card.id.clone();
            let seen = row.clone();
            let target = route.clone();
            buttons.push(self.notes_button(
                format!("assistant-notes-history-source-{at}"), tr!("Source Thread").to_string(), widgets::Kind::Quiet, cx,
                move |this, window, cx| this.history_result(&owner, &seen, &target, true, window, cx),
            ));
        }
        if let Way::Open { message, .. } = way_of(&card.base, &card.id, row.source.as_ref(), "") {
            let owner = card.id.clone();
            let seen = row.clone();
            let Some(target) = route.cloned() else { return buttons };
            buttons.push(self.notes_button(
                format!("assistant-notes-history-thread-{at}"),
                message.map_or_else(|| tr!("Open its Thread").to_string(), |number| tr_f!("Open message {n}", n = number)),
                widgets::Kind::Quiet, cx,
                move |this, window, cx| this.history_result(&owner, &seen, &target, false, window, cx),
            ));
        }
        buttons
    }

    fn history_result(&mut self, owner: &AssistantId, seen: &Row, route: &Route, caller: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.assistants.notes.card.as_ref() else { return };
        let Some(project) = card.project().cloned() else { return };
        if &card.id != owner || card.view != NotesView::History || self.machine.is_some()
            || route.project != project {
            return;
        }
        let scroll = card.history_scroll.clone();
        let fresh = self.assistants.notes.wake.journal(owner, &project);
        let base = self.assistants.store.read();
        let Some(row) = fresh.resolve(seen, route) else {
            return self.history_unavailable(cx);
        };
        let mut reopen = None;
        let mut report = None;
        let mut question = None;
        let destination = (|| {
            base.get(owner).filter(|one| one.is_active())?;
            if let Some((id, made, round)) = route.task.as_ref() {
                let book = self.delegate.stores.tasks.read();
                let task = book.get(id)?;
                if task.owner != *owner || task.project != project || task.made != *made || task.round != *round
                    || !task.host.is_empty() || !task.account.is_empty() || task.caller != route.caller || self.delegate.stores.people.still(task).is_err() {
                    return None;
                }
                if !caller {
                    let source = row.source.as_ref()?;
                    let child = task.child.as_ref()?;
                    if source.task.as_deref() != Some(id.as_str()) || task.host != source.host || task.executor.agent != source.agent
                        || child.native != source.thread || child.started != source.at
                        || !matches!(way_of(&base, owner, Some(source), ""), Way::Open { .. }) {
                        return None;
                    }
                    let helper = self.assistant_task_destination(task, false, cx);
                    // A question can outlive its pane. Only the original parent
                    // can request a resume through the normal grant checks.
                    if Stand::of(task) == Stand::NeedsYou(Need::Answer) {
                        if seen.outcome != crate::assistant_memory::history::Outcome::Waiting {
                            return None;
                        }
                        let parent = self.assistant_task_destination(task, true, cx)?;
                        question = Some((parent, task.clone(), helper));
                    }
                    return helper;
                }
                report = Some(task.clone());
                if let Some(pane) = self.assistant_task_destination(task, true, cx) {
                    return Some(pane);
                }
            } else if !caller {
                return None;
            }
            let source = &route.caller;
            if route.task.is_none() && let Some(pane) = self.caller_pane(&base, owner, &project, source, cx) {
                return Some(pane);
            }
            reopen = self.closed_caller(&base, owner, &project, source, cx);
            None
        })();
        let to = if let Some((parent, task, helper)) = question {
            if !self.open_task_question(parent, &task, helper, window, cx) {
                return self.history_unavailable(cx);
            }
            self.set_notes_aside(cx);
            let Some(tab) = self.tabs.get(self.active) else { return };
            tab.focused
        } else if let Some(to) = destination {
            self.set_notes_aside(cx);
            self.task_jump(to, window, cx);
            to
        } else if let Some(binding) = reopen {
            self.open_bound_thread(owner, &project, binding.as_str(), window, cx);
            let Some(to) = self.tabs.get(self.active).map(|tab| tab.focused)
                .filter(|pane| self.assistant_holder(&route.caller.thread, &route.caller.agent, cx) == Ok(Some(*pane))) else {
                return self.history_unavailable(cx);
            };
            self.set_notes_aside(cx);
            to
        } else if caller && self.task_archive_menu(owner, &project, &route.caller, window, cx) {
            return;
        } else {
            return self.history_unavailable(cx);
        };
        self.nav.journal_return = Some(Return { pane: to, owner: owner.clone(), project, scroll });
        if let Some(task) = report {
            self.reveal_task_return(to, &task, window, cx);
        }
        cx.notify();
    }

    pub(in crate::workspace) fn history_back_here(&self) -> bool {
        self.machine.is_none() && self.assistants.notes.card.is_none()
            && self.nav.journal_return.as_ref().is_some_and(|back| self.tabs.get(self.active).is_some_and(|tab| tab.focused == back.pane))
    }

    pub(in crate::workspace) fn return_to_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(back) = self.nav.journal_return.take() {
            self.open_assistant_notes_in(back.owner.clone(), NotesView::History, Some(&back.project), window, cx);
            if let Some(card) = self.assistants.notes.card.as_mut()
                && card.id == back.owner && card.project() == Some(&back.project) && card.view == NotesView::History {
                card.history_scroll = back.scroll;
            }
        }
    }

    fn history_unavailable(&mut self, cx: &mut Context<Self>) {
        let now = self.notes_now();
        let wake = self.assistants.notes.wake.clone();
        if let Some(card) = self.assistants.notes.card.as_mut() {
            card.history = card.project().map(|project| wake.journal(&card.id, project)).unwrap_or_default();
            card.wakes = wake.inspect(&card.id, now);
            card.base = Rc::new(self.assistants.store.read());
            card.expanded_wake = None;
            card.inspected_rule = None;
            card.fault = Some(tr!("History refreshed. Check the original Thread in this Project and try again.").to_string());
        }
        cx.notify();
    }
}
