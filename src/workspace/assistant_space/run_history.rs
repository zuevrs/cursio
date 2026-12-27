//! Receipt details belong to the event, even after its Automation is changed or removed.
//! Only a current record may lead out of the journal.
use crate::assistant_memory::history::Row;
use crate::assistant_triggers::record::{Cause, Stage};
use crate::zone::Zone;

pub(in crate::workspace) fn timing(row: &Row, zone: &Zone) -> Option<String> {
    let (cause, _) = row.wake.as_ref()?;
    let time = |at: i64| {
        // A corrupt receipt must not overflow local time arithmetic.
        if !(-62_135_596_800..=253_402_300_799).contains(&at) {
            return tr!("Unknown time").to_owned();
        }
        crate::workspace::assistant_notes_background::precise_time(zone, at)
    };
    let at = time(row.at);
    let cause = match cause {
        Cause::Time { due } if *due != row.at => {
            return Some(tr_f!("Scheduled for {due} · Recorded at {at}", due = time(*due), at = at));
        }
        Cause::Time { .. } => tr!("Scheduled run").to_owned(),
        Cause::Files => tr!("File change").to_owned(),
        Cause::Github { number, .. } => format!("{} #{number}", tr!("Pull request")),
        Cause::Trial => tr!("Manual trial").to_owned(),
        Cause::Manual => tr!("Manual check").to_owned(),
    };
    Some(format!("{cause} · {at}"))
}

/// Several stages share one outcome for counting and sorting. Keep the distinction on the row.
pub(in crate::workspace) fn outcome(row: &Row) -> String {
    match row.wake.as_ref().map(|(_, stage)| *stage) {
        Some(Stage::Claimed) => tr!("Starting").to_owned(),
        Some(Stage::Waiting) => tr!("Needs approval").to_owned(),
        Some(Stage::NeedsYou) => tr!("Needs an answer").to_owned(),
        Some(Stage::Blocked) => tr!("Blocked").to_owned(),
        Some(Stage::Interrupted) => tr!("Interrupted").to_owned(),
        _ => crate::workspace::assistant_notes::outcome_words(row.outcome),
    }
}

/// A refresh can change spend or finish a run. It cannot change which conversation a press opens.
/// The caller reads the journal again for the owner captured by the button.
pub(in crate::workspace) fn current<'a>(seen: &Row, rows: &'a [Row]) -> Option<&'a Row> {
    let mut matching = rows.iter().filter(|row| row.id == seen.id);
    let row = matching.next()?;
    if matching.next().is_some() || row.at != seen.at || row.trigger != seen.trigger || row.wake.as_ref().map(|w| &w.0) != seen.wake.as_ref().map(|w| &w.0) {
        return None;
    }
    Some(row)
}

use crate::assistant_tasks::record::{Caller, Operation, Origin};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_triggers::{book::Book, history};
use crate::assistants::{id::{AssistantId, ProjectId}, snapshot::Snapshot};
use std::collections::HashMap;

/// Keep only the navigation context. Back re-reads the grants and journal.
pub(in crate::workspace) struct Return {
    pub pane: super::PaneId,
    pub owner: AssistantId,
    pub project: ProjectId,
    pub scroll: gpui_kit::ScrollHandle,
}

/// A queued operation has a caller but no child. Keep the two identities
/// independent of the display order and of the optional worker link.
#[derive(Clone, PartialEq, Eq)]
pub(in crate::workspace) struct Route {
    pub project: ProjectId,
    pub caller: Caller,
    pub task: Option<(OperationId, u64, u32)>,
}

#[derive(Default)]
pub(in crate::workspace) struct Journal {
    pub rows: Vec<Row>,
    pub routes: HashMap<String, Route>,
}

impl Journal {
    /// A recycled row id or a newly linked worker requires a fresh press.
    pub(super) fn resolve(&self, seen: &Row, route: &Route) -> Option<&Row> {
        let row = current(seen, &self.rows)?;
        (self.routes.get(&row.id) == Some(route) && row.source == seen.source).then_some(row)
    }
}

/// Filter before truncation. An orphaned receipt needs either a matching
/// operation or a surviving rule to establish which Project can see it.
pub(in crate::workspace) fn journal(book: &Book, tasks: &[Operation], people: &Snapshot, owner: &AssistantId, project: &ProjectId) -> Journal {
    let mut result = Journal::default();
    let allowed = |made| people.held_for(owner, project, "", made).is_ok();
    let page = super::task_route::Scope { owner: owner.as_str(), project: project.as_str(), host: "", account: "" };
    let folder_allowed = |folder: &str| people.clear(owner, "", std::path::Path::new(folder)).is_ok_and(|place| &place.project == project);
    // A caller can outlive its binding. Missing ties keep the receipt
    // readable, but a conflicting surviving claim must hide the whole row.
    let caller_allowed = |caller: &Caller| {
        let source = super::task_route::Origin {
            scope: page, agent: &caller.agent, binding: caller.binding.as_ref().map(|id| id.as_str()), thread: Some(&caller.thread),
        };
        caller.host.is_empty() && people.all().iter().all(|one| one.bindings.iter().all(|binding| {
            let scope = super::task_route::Scope {
                owner: one.id.as_str(), project: binding.project.as_str(), host: &binding.who.host, account: &binding.who.account,
            };
            source.compatible(super::task_route::Origin {
                scope, agent: &binding.who.agent, binding: Some(binding.id.as_str()), thread: binding.conversation.as_deref(),
            })
        }))
    };
    let belongs = |task: &Operation| {
        let record = super::task_route::Scope {
            owner: task.owner.as_str(), project: task.project.as_str(), host: &task.host, account: &task.account,
        };
        page.admits(record) && allowed(task.made) && caller_allowed(&task.caller) && folder_allowed(&task.folder)
    };
    let mut add = |row: Row, caller: &Caller, task: Option<&Operation>| {
        let route = Route {
            project: project.clone(),
            caller: caller.clone(),
            task: task.map(|task| (task.id.clone(), task.made, task.round)),
        };
        result.routes.insert(row.id.clone(), route);
        result.rows.push(row);
    };
    for receipt in book.receipts().iter().filter(|receipt| &receipt.assistant == owner) {
        let rule = book.get(&receipt.trigger);
        if rule.is_some_and(|rule| &rule.assistant != owner || &rule.project != project)
            || !u64::try_from(receipt.at).is_ok_and(allowed) {
            continue;
        }
        let task = receipt.task_in(tasks);
        if let Some(task) = task && !super::task_route::sole_claim(&task.id, tasks.iter()
            .filter(|other| other.press == task.press).map(|other| &other.id)) {
            continue;
        }
        let caller = match task {
            Some(task) if belongs(task) => &task.caller,
            None if receipt.task.is_none() && receipt.native.is_none() => {
                let Some(rule) = rule else { continue };
                if !caller_allowed(&rule.source) || !folder_allowed(&rule.folder) || !u64::try_from(rule.made).is_ok_and(allowed) {
                    continue;
                }
                &rule.source
            }
            _ => continue,
        };
        add(history::row_of_receipt(receipt, rule, task, people), caller, task);
    }
    // A restart can leave an operation on disk before its receipt is
    // written. A surviving receipt owns that slot even if its link went stale.
    let recorded: std::collections::HashSet<_> = book.receipts().iter()
        .map(|receipt| crate::assistant_triggers::record::press_of(&receipt.trigger, receipt.n)).collect();
    let local: Vec<_> = tasks.iter().filter(|task| {
        if &task.owner != owner || &task.project != project {
            return false;
        }
        let independent = match &task.origin {
            Origin::OnDemand => true,
            Origin::Scheduled { .. } => task.origin.scheduled_key().as_deref() == Some(task.press.as_str())
                && !recorded.contains(&task.press)
                && super::task_route::sole_claim(&task.id, tasks.iter().filter(|other| other.press == task.press).map(|other| &other.id)),
        };
        independent && belongs(task)
    }).collect();
    let replaced = crate::assistant_tasks::replaced::superseded(local.iter().copied());
    for task in local.into_iter().filter(|task| !replaced.contains(&task.id)) {
        add(history::row_of_task(task, people), &task.caller, Some(task));
    }
    result.rows = history::newest(result.rows, history::MOST_ROWS);
    let visible: std::collections::HashSet<_> = result.rows.iter().map(|row| row.id.as_str()).collect();
    result.routes.retain(|id, _| visible.contains(id.as_str()));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_memory::history::{Outcome, Spend};

    fn event(at: i64, cause: Cause) -> Row {
        Row {
            id: format!("event-{at}"),
            at,
            what: String::new(),
            outcome: Outcome::Running,
            wake: Some((cause, Stage::Running)),
            because: String::new(),
            repeats: 0,
            spend: Spend::Unknown,
            source: None,
            trigger: Some("rule".into()),
        }
    }

    #[test]
    fn a_queued_run_keeps_its_source_but_not_a_reassigned_binding_or_project() {
        let seen = event(958, Cause::Manual);
        let project = ProjectId::of("", &std::env::temp_dir());
        let route = Route {
            project: project.clone(),
            caller: Caller { host: String::new(), agent: "local".into(), thread: "caller".into(), binding: None },
            task: None,
        };
        let mut book = Journal::default();
        book.rows.push(seen.clone());
        book.routes.insert(seen.id.clone(), route.clone());
        for _ in 0..2 {
            assert!(book.resolve(&seen, &route).is_some());
            let mut other = route.clone();
            other.caller.thread.push_str("-other");
            assert!(book.resolve(&seen, &other).is_none());
            other = route.clone();
            other.project = ProjectId::of("", &std::env::temp_dir().join("sibling"));
            assert!(book.resolve(&seen, &other).is_none());
            book.rows.push(seen.clone());
            assert!(book.resolve(&seen, &route).is_none());
            book.rows.pop();
        }
    }

    #[test]
    fn refresh_tracks_the_event_across_completion_and_rejects_reuse_or_ambiguity() {
        let seen = event(817, Cause::Files);
        let mut finished = seen.clone();
        finished.wake = Some((Cause::Files, Stage::Finished));
        finished.outcome = Outcome::Finished;
        finished.spend = Spend::Reported { tokens: Some(87), micro_usd: None };
        let latest = [event(910, Cause::Manual), finished.clone()];
        for _ in 0..2 {
            assert_eq!(current(&seen, &latest), Some(&finished));
        }
        assert!(current(&seen, &[]).is_none());
        assert!(current(&seen, &[seen.clone(), finished.clone()]).is_none());
        let mut changed = finished.clone();
        changed.trigger = None;
        assert!(current(&seen, &[changed]).is_none());
        finished.wake = Some((Cause::Trial, Stage::Finished));
        assert!(current(&seen, &[finished]).is_none());
    }

    #[test]
    fn a_late_check_keeps_both_instants_and_a_task_has_no_invented_schedule() {
        let zone = Zone::fixed("offset", -16200);
        let mut row = event(1738231, Cause::Time { due: 1738210 });
        let both = timing(&row, &zone);
        row.at -= 21;
        assert_ne!(timing(&row, &zone), both);
        row.at = i64::MAX;
        assert!(timing(&row, &zone).is_some());
        row.wake = None;
        assert!(timing(&row, &zone).is_none());
    }
}
