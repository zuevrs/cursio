//! History paints a candidate from the page snapshot. Only the foreground
//! conversation can accept it, after reading both stores again.
use super::*;
use crate::assistant_tasks::evidence::Reach;
use super::assistants::Of;
use crate::assistant_space::{Space, Stand, Tab};
use crate::assistant_tasks::record::{Delivery, Kind, Operation, Origin};
use crate::assistants::{record::Assistant, snapshot::Snapshot};
use crate::chat_ui::Transfer;

fn clean(text: &str, limit: usize) -> Option<String> {
    let line = text.trim();
    if line.is_empty() || line.len() > 64 * 1024 { return None }
    if crate::acp::begins_with_the_note(line) || crate::typeahead::looks_secret(line)
        || crate::elicit::says_secret(line) || crate::report::redact(line) != line {
        return None;
    }
    crate::chat_ui::transfer_excerpt(line, limit, crate::graphemes::head)
}

fn candidate(tie: &Of, one: &Assistant, task: &Operation) -> Option<Transfer> {
    let source = task.caller.binding.as_ref()?;
    let destination = tie.binding.as_ref()?;
    let report = task.report.as_ref()?;
    if source == destination || one.id != tie.assistant || !one.is_active()
        || task.owner != one.id || task.project != tie.project || !matches!(task.origin, Origin::OnDemand)
        || !task.caller.host.is_empty() || !tie.host.is_empty() || !tie.account.is_empty()
        || task.caller.agent != tie.agent || task.depth != 1 || task.replaced_by.is_some()
        || task.title.trim() == task.id.as_str()
        || task.title.trim() == task.caller.thread || task.title.trim() == report.link.thread
        || Stand::of(task) != Stand::Done || matches!(task.delivery, Delivery::Dropped { .. })
        || report.kind != Kind::Result || !super::delegate::current_report(task, &report.link)
        || report.link.thread.trim().is_empty() || report.link.thread == task.caller.thread
    {
        return None;
    }
    let from = one.bindings.iter().find(|b| b.id == *source)?;
    let to = one.bindings.iter().find(|b| b.id == *destination)?;
    if from.project != tie.project || to.project != tie.project || from.who != to.who
        || to.who.agent != tie.agent || to.who.account != tie.account || to.who.host != tie.host
        || from.conversation.as_deref() != Some(task.caller.thread.as_str())
        || from.conversation == to.conversation || !to.is_active()
        || to.conversation.as_deref().is_none_or(|id| id.trim().is_empty() || id == report.link.thread) {
        return None;
    }
    Some(Transfer {
        owner: one.id.as_str().into(),
        project: tie.project.to_string(),
        source: source.as_str().into(),
        destination: destination.as_str().into(),
        revision: one.revision,
        number: from.generation,
        task: task.id.as_str().into(),
        round: task.round,
        changed: task.changed,
        title: clean(crate::chat_restart::displayed_user_text(task.title.trim()), 80)?,
        summary: clean(&report.text, 180)?,
    })
}

pub(super) fn populate(space: &mut Space, tie: &Of, one: &Assistant, snapshot: &Snapshot, tasks: &[Operation]) {
    if tie.binding.is_none() { return }
    let allowed: std::collections::HashSet<_> = one.bindings.iter()
        .filter(|binding| binding.project == tie.project && crate::assistants::reopen::eligible(snapshot, &one.id, binding))
        .map(|binding| binding.id.as_str()).collect();
    for task in tasks {
        if let Some(report) = task.report.as_ref()
            && space.reports.get(task.id.as_str()) == Some(&report.text)
            && let Some(row) = candidate(tie, one, task)
            && allowed.contains(row.source.as_str()) && allowed.contains(row.destination.as_str())
            && snapshot.held_for(&one.id, &tie.project, &task.host, task.made).is_ok() {
            space.transfers.insert(row.task.clone(), row);
        }
    }
}

impl Workspace {
    pub(super) fn transfer_result(&mut self, pane: PaneId, row: Transfer, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.get(self.active).is_none_or(|tab| tab.focused != pane) {
            return;
        }
        let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) else { return };
        let snapshot = self.assistants.store.read();
        let current = self.tie_of_pane(pane, &snapshot, cx).and_then(|tie| {
            let one = snapshot.get(&tie.assistant)?;
            let id = crate::assistant_tasks::id::OperationId::parse(&row.task)?;
            let tasks = self.delegate.stores.tasks.read();
            let task = tasks.get(&id)?;
            let source = one.bindings.iter().find(|b| b.id.as_str() == row.source)?;
            if self.assistants.store.still(task).is_err() || !crate::assistants::reopen::eligible(&snapshot, &one.id, source) {
                return None;
            }
            candidate(&tie, one, task)
        });
        let view = chat.read(cx);
        let history = view.space_is_up() && view.space_view().tab == Tab::History && view.space_owner() == Some(row.owner.as_str());
        if !row.accepts(current.as_ref(), history, view.transfer_editing()) {
            self.assistants.forget();
            self.delegate.forget();
            self.say_here(tr!("Open History again to check the result and destination.").to_string(), true, cx);
            return;
        }
        chat.update(cx, |chat, cx| chat.append_transfer(&row, window, cx));
    }
}
