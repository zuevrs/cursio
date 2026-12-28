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

// Never include a path in a draft. The allowance position disambiguates
// folders sharing a last component. Its revision is part of the preview.
fn project_name(one: &Assistant, project: &crate::assistants::id::ProjectId) -> Option<String> {
    let (index, place) = one.allowed.iter().enumerate().find(|(_, place)| &place.project == project)?;
    let name = std::path::Path::new(&place.root).file_name().and_then(|part| part.to_str()).and_then(|text| clean(text, 48));
    let number = index + 1;
    Some(match name {
        Some(name) => format!("{name} ({number})"),
        None => tr_f!("Project {number}", number = number),
    })
}

fn candidate(tie: &Of, one: &Assistant, task: &Operation) -> Option<Transfer> {
    let source = task.caller.binding.as_ref()?;
    let destination = tie.binding.as_ref()?;
    let report = task.report.as_ref()?;
    if task.project != tie.project && one.scope.project().is_some() { return None }
    if !crate::assistant_tasks::recover::current_agents(task, one) || task.account != tie.account
        || !matches!(task.delivery, Delivery::Delivered { .. }) { return None }
    if task.access == crate::assistant_tasks::record::Access::Edit {
        let proof = crate::assistant_tasks::evidence::saved::Proof::read(task)?;
        if task.project != tie.project || !proof.has_snapshot() || proof.partial || !proof.transferable()
            || proof.reviewed(task) == Some(false) { return None }
    }
    if source == destination || one.id != tie.assistant || !one.is_active()
        || task.owner != one.id || !matches!(task.origin, Origin::OnDemand)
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
    if from.project != task.project || to.project != tie.project || from.who != to.who
        || to.who.agent != tie.agent || to.who.account != tie.account || to.who.host != tie.host
        || from.conversation.as_deref() != Some(task.caller.thread.as_str())
        || from.conversation == to.conversation || !to.is_active()
        || to.conversation.as_deref().is_none_or(|id| id.trim().is_empty() || id == report.link.thread) {
        return None;
    }
    Some(Transfer {
        owner: one.id.as_str().into(),
        project: tie.project.to_string(),
        source_project: task.project.to_string(),
        origin: project_name(one, &task.project)?,
        target: project_name(one, &tie.project)?,
        target_number: to.generation,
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
    if tie.binding.is_none() || !super::assistant_computer::local_owner(snapshot, tie) || !crate::assistants::opening::readable(snapshot) { return }
    let allowed: std::collections::HashSet<_> = one.bindings.iter()
        .filter(|binding| crate::assistants::reopen::eligible(snapshot, &one.id, binding))
        .map(|binding| binding.id.as_str()).collect();
    for task in tasks {
        if task.owner == one.id && let Some(report) = task.report.as_ref()
            && (task.project != tie.project || space.reports.get(task.id.as_str()) == Some(&report.text))
            && let Some(row) = candidate(tie, one, task)
            && allowed.contains(row.source.as_str()) && allowed.contains(row.destination.as_str())
            && snapshot.held_for(&one.id, &task.project, &task.host, task.made).is_ok()
            && snapshot.clear(&one.id, &task.host, std::path::Path::new(&task.folder)).is_ok_and(|place| place.project == task.project) {
            space.transfers.insert(row.task.clone(), row);
        }
    }
}

impl Workspace {
    pub(super) fn transfer_result(&mut self, pane: PaneId, rows: Vec<Transfer>, window: &mut Window, cx: &mut Context<Self>) {
        let tasks = self.delegate.stores.tasks.read();
        let edits = rows.iter().filter_map(|row| tasks.get(&crate::assistant_tasks::id::OperationId::parse(&row.task)?))
            .filter(|task| task.access == crate::assistant_tasks::record::Access::Edit).cloned().collect::<Vec<_>>();
        if edits.is_empty() {
            return self.finish_transfer(pane, rows, edits, window, cx);
        }
        let people = self.assistants.store.clone();
        cx.spawn_in(window, async move |this, cx| {
            let checked = cx.background_executor().spawn(async move {
                for task in &edits {
                    people.still(task)?;
                    crate::assistant_tasks::checkout::review_source(task)?;
                    if !crate::assistant_tasks::evidence::saved::unchanged(task) {
                        return Err(tr!("The Worktree changed after review. Compare the current diff and request a fresh result before applying.").to_string());
                    }
                }
                Ok(edits)
            }).await;
            let _ = this.update_in(cx, |this, window, cx| match checked {
                Ok(edits) => this.finish_transfer(pane, rows, edits, window, cx),
                Err(why) => this.say_here(why, true, cx),
            });
        }).detach();
    }

    fn finish_transfer(&mut self, pane: PaneId, rows: Vec<Transfer>, edits: Vec<Operation>, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.get(self.active).is_none_or(|tab| tab.focused != pane) {
            return;
        }
        let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) else { return };
        let snapshot = self.assistants.store.read();
        let tie = self.tie_of_pane(pane, &snapshot, cx);
        let tasks = self.delegate.stores.tasks.read();
        let view = chat.read(cx);
        let history = view.space_is_up() && view.space_view().tab == Tab::History
            && rows.first().is_some_and(|row| view.space_owner() == Some(row.owner.as_str()))
            && tasks.unread().is_empty() && matches!(tasks.found(), crate::assistant_tasks::file::Found::Read)
            && view.transfer_pending(&rows) && crate::assistants::opening::readable(&snapshot);
        let accepted = Transfer::authorize(&rows, history, view.transfer_editing(), |row| {
            let tie = tie.as_ref()?;
            if !super::assistant_computer::local_owner(&snapshot, tie) { return None }
            let one = snapshot.get(&tie.assistant)?;
            let id = crate::assistant_tasks::id::OperationId::parse(&row.task)?;
            let task = tasks.get(&id)?;
            if tasks.checked_worker(task).is_err() || task.access == crate::assistant_tasks::record::Access::Edit && !edits.contains(task) {
                return None;
            }
            let source = one.bindings.iter().find(|b| b.id.as_str() == row.source)?;
            if self.assistants.store.still(task).is_err() || !crate::assistants::reopen::eligible(&snapshot, &one.id, source) {
                return None;
            }
            candidate(tie, one, task)
        });
        if !accepted {
            chat.update(cx, |chat, cx| chat.cancel_context(cx));
            self.assistants.forget();
            self.delegate.forget();
            self.say_here(tr!("Open History again to check the result and destination.").to_string(), true, cx);
            return;
        }
        if !chat.update(cx, |chat, cx| chat.append_transfer(&rows, window, cx)) {
            self.say_here(tr!("The draft did not save. Check the Thread and try again.").to_string(), true, cx);
        }
    }
}
