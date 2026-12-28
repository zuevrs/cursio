//! A local recap for one named conversation. Never put a sibling's brief,
//! approval prompt, file list or session identifier in another Thread.
use super::Book;
use crate::assistant_tasks::{deliver::worker_report, phase::Phase, recover::supervised_by,
    record::{Access, Caller, Delivery, Operation, Origin}};
use crate::assistants::{agent::Part, id::AssistantId, snapshot::Snapshot};
use std::path::Path;

pub(crate) struct SiblingWork {
    pub receipt: String,
    pub text: String,
}

fn excerpt(text: &str) -> String {
    let line = crate::report::redact(text).replace(char::is_control, " ");
    crate::graphemes::head_bytes(crate::graphemes::head(line.trim(), 160), 320).to_owned()
}

fn summary(task: &Operation, now: u64) -> Option<(u8, u64, String)> {
    let title = excerpt(&task.title);
    if title.is_empty() { return None }
    match task.phase {
        Phase::NeedsAnswer => {
            let questions = task.pending_questions(now).map(|(_, text)| excerpt(&text)).take(2).collect::<Vec<_>>();
            Some((0, task.changed, format!("{title} · {} {}", task.phase.words(), questions.join(" "))))
        }
        Phase::Ended if task.access == Access::Edit && task.place.is_some() && task.tree.is_some()
            && matches!(task.delivery, Delivery::Delivered { .. }) => {
            let report = worker_report(task)?;
            Some((2, report.at, format!("{title} · Worktree · {} · {}", task.outcome?.words(), excerpt(&report.text))))
        }
        _ if task.is_active() => Some((1, task.changed, format!("{title} · {}", task.phase.words()))),
        _ => None,
    }
}

impl Book {
    pub(crate) fn sibling_work(&self, people: &Snapshot, owner: &AssistantId, caller: &Caller, now: u64) -> Option<SiblingWork> {
        if self.found().forbids_writing().is_some() || !self.unread().is_empty() || !crate::assistants::opening::readable(people) {
            return None;
        }
        let (one, destination) = people.sole_holder_of(&caller.thread)?;
        let who = &destination.who;
        if &one.id != owner || !one.is_active() || destination.part != Part::Talks || !destination.is_active()
            || caller.binding.as_ref() != Some(&destination.id) || caller.host != who.host || caller.agent != who.agent
            || one.host != who.host || one.talks.agent != who.agent {
            return None;
        }
        let mut rows = Vec::new();
        for task in self.all() {
            if task.owner != *owner || task.project != destination.project || task.account != who.account
                || task.host != who.host || task.caller.thread == caller.thread || task.caller.binding == caller.binding
                || task.depth != 1 || task.origin != Origin::OnDemand || task.replaced_by.is_some()
                || !crate::assistant_tasks::recover::current_agents(task, one)
                || !people.sole_holder_of(&task.caller.thread).is_some_and(|(source, binding)|
                    binding.who == *who && supervised_by(task, &source.id, binding))
                || (task.child.is_some() && self.checked_worker(task).is_err())
                || people.held_for(owner, &task.project, &task.host, task.made).is_err()
                || !people.clear(owner, &task.host, Path::new(&task.folder)).is_ok_and(|clear| clear.project == task.project) {
                continue;
            }
            if let Some((group, at, line)) = summary(task, now) {
                rows.push((group, std::cmp::Reverse(at), task.id.report_key(task.round), line));
            }
        }
        rows.sort();
        let mut counts = [0; 3];
        rows.retain(|(group, ..)| {
            let n = &mut counts[*group as usize];
            *n += 1;
            *n <= 3
        });
        if rows.is_empty() { return None }
        let text = rows.iter().map(|row| row.3.as_str()).collect::<Vec<_>>().join("\n");
        let text = crate::graphemes::head_bytes(&text, 4000).to_owned();
        let bytes = serde_json::to_vec(&(owner, &destination.id, &destination.project, who, &rows)).ok()?;
        Some(SiblingWork { receipt: format!("siblings-{}", crate::sha256::hex(&bytes)), text })
    }
}
