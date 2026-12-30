//! Read only the scoped, replacement-filtered Home snapshot. The Tasks tab
//! keeps its usual order. A quiet worker may still be running.
use super::{Go, Item, Stand};

pub(crate) fn quiet(item: &Item, now: u64, occupied: bool) -> bool {
    !occupied && item.stand == Stand::Working && item.at != 0 && now.saturating_sub(item.at) >= 5 * 86_400
}

/// Preserve Home's open requests (including the memory sheet), then fill
/// from both pages before falling back to ordinary progress. A task can
/// appear in several feeds, but its destination is independent of its title.
pub(crate) fn suggestions<'a>(
    home: Vec<&'a Item>,
    tasks: impl Iterator<Item = &'a Item>,
    quiet_tasks: &std::collections::HashSet<String>,
    limit: usize,
) -> Vec<&'a Item> {
    // Defer the history scan until open requests leave a free slot.
    let candidates = std::iter::once_with(|| {
        let mut candidates = tasks.filter(|item| {
            matches!(item.stand, Stand::Blocked | Stand::Failed) || quiet_tasks.contains(&item.key)
        }).collect::<Vec<_>>();
        candidates.sort_by_key(|item| (item.stand == Stand::Working, std::cmp::Reverse(item.at), &item.key));
        candidates
    }).flatten();

    let mut seen = std::collections::HashSet::new();
    home.iter().copied().filter(|item| item.stand.asks_you())
        .chain(candidates)
        .chain(home.iter().copied().filter(|item| !item.stand.asks_you()))
        .filter(|item| match &item.go {
            Go::Decisions => true,
            Go::Task(key) => !key.trim().is_empty() && key == &item.key && seen.insert(key),
            _ => false,
        })
        .take(limit)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_space::Need;

    fn row(key: &str, stand: Stand, at: u64) -> Item {
        Item {
            title: "Shared title".into(),
            key: key.into(),
            caller: Some(format!("thread-{key}")),
            executor: String::new(),
            go: Go::Task(key.into()),
            stand,
            at,
        }
    }

    #[test]
    fn refill_across_threads_by_destination_and_recover_on_refresh() {
        let question = row("q", Stand::NeedsYou(Need::Answer), 11);
        let progress = row("p", Stand::Working, 900);
        let idle = row("i", Stand::Working, 32);
        let mut failure = row("f", Stand::Failed, 67);
        let blocked = row("b", Stand::Blocked, 53);
        let mut invalid = row("x", Stand::Failed, 89);
        invalid.go = Go::Task(question.key.clone());
        let quiet_tasks = [idle.key.clone()].into_iter().collect();
        let home = vec![&question, &progress, &question];
        for _ in 0..2 {
            let history = [&invalid, &idle, &blocked, &failure, &failure];
            let rows = suggestions(home.clone(), history.into_iter(), &quiet_tasks, 4);
            assert_eq!(rows, [&question, &failure, &blocked, &idle]);
            assert_eq!(suggestions(home.clone(), history.into_iter(), &quiet_tasks, 1), [&question]);
        }
        failure.stand = Stand::Done;
        assert_eq!(suggestions(home, [&failure, &blocked].into_iter(), &quiet_tasks, 3), [&question, &blocked, &progress]);
    }

    #[test]
    fn inactivity_never_overrides_a_worker_or_an_invalid_clock() {
        let item = row("work", Stand::Working, 113);
        let threshold = item.at + 5 * 86_400;
        assert!(quiet(&item, threshold, false));
        assert!(!quiet(&item, threshold - 1, false));
        assert!(!quiet(&item, threshold, true));
        assert!(!quiet(&item, 0, false));
        assert!(!quiet(&row("unknown", Stand::Working, 0), threshold, false));
        assert!(!quiet(&row("finished", Stand::Done, 1), threshold, false));
    }
}

use super::activity::{Activity, Attempt, Board, Evidence, Group, Suggestion, Task};
use crate::assistant_tasks::{evidence::saved::Proof, phase::Phase, record::Operation};
use crate::assistants::{id::{AssistantId, ProjectId}, record::Allowed, snapshot::Snapshot, store::Store};
use crate::assistant_triggers::gate_probes::{Observation, Watch};
use std::path::{Path, PathBuf};

pub fn path(id: &AssistantId) -> PathBuf {
    crate::config::data_dir().join("bot-activity").join(format!("{}.json", crate::sha256::hex(id.as_str().as_bytes())))
}

pub fn key(grant: &Allowed) -> String {
    format!("{}:{}", grant.project, grant.since)
}

pub fn grant<'a>(people: &'a Snapshot, owner: &AssistantId, project: &ProjectId) -> Option<&'a Allowed> {
    let one = people.get(owner).filter(|one| one.is_active() && one.host.is_empty() && crate::assistants::opening::readable(people))?;
    one.allowed.iter().find(|place| &place.project == project && one.check_use("", Path::new(&place.root))
        .is_ok_and(|clear| &clear.project == project && clear.folder == clear.root))
}

fn safe(text: &str, limit: usize) -> String {
    let text = crate::assistant_grants::scrub::text(text);
    crate::graphemes::head(&crate::graphemes::on_one_line(&text), limit).to_string()
}

fn recap(task: &Operation, goal: &str) -> Task {
    let stand = Stand::of(task);
    let status = match stand {
        Stand::NeedsYou(_) | Stand::Failed => Group::NeedsYou,
        Stand::Working if task.phase == Phase::Waiting && task.start.is_none() => Group::Planned,
        Stand::Working => Group::Working,
        Stand::Blocked => Group::Waiting,
        Stand::Stopped if task.phase == Phase::Interrupted => Group::Waiting,
        Stand::Done | Stand::Stopped => Group::Closed,
    };
    let mut attempts = Vec::new();
    if task.attempt > 0 {
        let proof = Proof::read(task);
        let evidence = Evidence {
            thread: task.child.as_ref().map(|child| child.native.clone()),
            checks: proof.as_ref().map(|p| p.checks),
            partial: proof.as_ref().is_some_and(|p| p.partial),
            review_pending: proof.as_ref().is_some_and(|p| p.files > 0 && p.reviewed(task).is_none()),
            receipt: crate::assistant_tasks::evidence::saved::identity(task),
            paths: proof.map(|p| p.paths).unwrap_or_default(),
        };
        let report = task.report.as_ref();
        attempts.push(Attempt {
            number: task.attempt, round: task.round,
            at: report.map(|r| r.at).or_else(|| task.start.as_ref().map(|s| s.at))
                .or_else(|| task.child.as_ref().map(|c| c.started)).unwrap_or(task.changed),
            outcome: stand.words().to_owned(),
            summary: safe(report.map(|r| r.text.as_str()).or(task.note.as_deref()).unwrap_or_default(), 400),
            evidence,
        });
    }
    Task { id: task.id.to_string(), goal: safe(goal, 160), title: safe(&super::title_of(task), 160),
        changed: task.changed.max(task.made), status, attempts }
}

pub fn rows(people: &Snapshot, book: &crate::assistant_tasks::book::Book, owner: &AssistantId, project: &ProjectId) -> Vec<Task> {
    let replaced = crate::assistant_tasks::replaced::superseded(book.all());
    let mut gate = crate::assistant_find::access::history_gate(people, book, &crate::assistant_find::access::Disk, owner, project);
    let mut visible: Vec<_> = book.all().iter().filter(|op| !replaced.contains(&op.id) && gate(op)).collect();
    visible.sort_by_key(|op| std::cmp::Reverse(op.changed));
    visible.iter().map(|&op| {
        // Only a unique, visible parent supplies a broader goal.
        let mut root = op;
        while root.depth > 1 {
            let mut parents = visible.iter().copied().filter(|p| p.depth < root.depth && p.executor.agent == root.caller.agent
                && p.child.as_ref().is_some_and(|child| child.native == root.caller.thread));
            let Some(parent) = parents.next().filter(|_| parents.next().is_none()) else { break };
            root = parent;
        }
        recap(op, &super::title_of(root))
    }).collect()
}

fn candidates(board: &Board, stale: super::activity::Stale, now: i64, live: &std::collections::HashSet<String>,
    signals: crate::assistant_triggers::patrol::LocalSignals, focus: &str) -> Vec<(u8, Suggestion)>
{
    let mut out = Vec::new();
    for task in &board.tasks {
        let mark = board.marks.get(&task.id).cloned().unwrap_or_default();
        let group = mark.group(task, stale, now.max(0) as u64, task.live(live));
        if group == Group::Snoozed || mark.closed == Some(true) || mark.cleared { continue }
        let proof = task.attempts.last().map(|a| &a.evidence);
        let failed = proof.and_then(|e| e.checks).is_some_and(|c| c.failed > 0);
        let (rank, why) = if failed { (0, tr!("Checks failed in the recorded result.")) }
        else if proof.is_some_and(|e| e.review_pending) { (2, tr!("Changes are waiting for review.")) }
        else {
            match group {
                Group::NeedsYou => (1, tr!("This task needs your attention.")),
                Group::Waiting => (2, tr!("Work is waiting to continue.")),
                Group::Stale => (3, tr!("No recent task activity.")),
                _ => continue,
            }
        };
        let id = &task.id;
        out.push((rank, Suggestion::new("task", &format!("{id}:{}", task.changed), task.title.clone(), why.into(),
            id.clone(), tr_f!("Review task {id} and suggest the next step.", id = id), now)));
    }
    let focus = focus.to_lowercase();
    for path in signals.dirty {
        let priority = if focus.split_whitespace().any(|w| path.to_lowercase().contains(w)) { 2 } else { 5 };
        out.push((priority, Suggestion::new("dirty", &path, tr!("Review local changes").into(),
            tr!("Git reports uncommitted changes.").into(), path.clone(),
            tr_f!("Review the local changes in {path} and flag risks before committing.", path = path), now)));
    }
    for hash in signals.commits {
        out.push((4, Suggestion::new("commit", &hash, tr!("Review a recent commit").into(),
            tr!("The commit subject matches your focus.").into(), hash[..12].to_owned(),
            tr_f!("Review commit {hash} and summarize any follow-up work.", hash = hash), now)));
    }
    out
}

pub fn unavailable() -> String { tr!("Restore the folder or update the assistant’s folders in Settings").to_owned() }

/// Run off the window thread. Hold no state lock across Git or task reads.
/// The result is merged with dismissals made while the scan was running.
pub fn scan(store: Store, tasks: crate::assistant_tasks::store::Tasks, owner: &AssistantId,
    only: Option<&ProjectId>, now: i64, live: &std::collections::HashSet<String>) -> Result<Activity, String>
{
    let file = path(owner);
    let people = store.inspect();
    let one = people.get(owner).filter(|o| o.is_active() && o.host.is_empty() && crate::assistants::opening::readable(&people))
        .ok_or_else(unavailable)?;
    let period = crate::assistant_availability::active_since(owner.as_str()).map_err(|_| tr!("This assistant is paused").to_owned())?;
    let zone = crate::zone::Zone::local();
    let mut state = Activity::read(&file)?;
    let mut found = false;
    for place in one.allowed.iter().filter(|p| only.is_none_or(|id| id == &p.project)) {
        found = true;
        let scope = key(place);
        let due = state.projects.get(&scope).and_then(|b| b.next);
        let next = state.cadence.next(now, &zone);
        if only.is_none() && (next.is_none() || due.is_none_or(|at| at > now || period.is_some_and(|since| at <= since))) {
            if next.is_some() && (due.is_none() || due <= period) {
                state = Activity::change(&file, |s| {
                    let board = s.projects.entry(scope.clone()).or_default();
                    if board.next == due { board.next = s.cadence.next(now, &zone); }
                    Ok(())
                })?;
            }
            continue;
        }
        let fresh = store.inspect();
        if grant(&fresh, owner, &place.project) != Some(place)
            || crate::assistant_availability::active_since(owner.as_str()) != Ok(period) {
            if only.is_some() { return Err(unavailable()) }
            continue;
        }
        let clear = one.check_use("", Path::new(&place.root)).map_err(|_| unavailable())?;
        let Some(signals) = crate::assistant_triggers::patrol::look_in(&clear, &state.focus) else {
            if only.is_some() { return Err(tr!("This repository is unavailable for safe local checks.").to_owned()) }
            continue;
        };
        let book = tasks.read();
        if !book.unread().is_empty() || !matches!(book.found(), crate::assistant_tasks::file::Found::Read | crate::assistant_tasks::file::Found::Nothing) {
            return Err(tr!("Bot activity did not load.").to_owned());
        }
        let current = rows(&fresh, &book, owner, &place.project);
        let mut patrols = Vec::new();
        let triggers = crate::assistant_triggers::store::Triggers::here().read();
        for rule in triggers.of_assistant(owner).filter(|rule| rule.project == place.project && rule.folder == place.root) {
            if let Ok((Some(Watch::Patrol(_)), _)) = Watch::split(&rule.brief)
                && let Some(last) = Observation::load(rule).filter(|last| last.queued > 0 && last.at >= place.since as i64) {
                let id = rule.id.as_str();
                patrols.push((1, Suggestion::new("patrol", &format!("{id}:{}", last.token), tr!("Review patrol findings").into(),
                    tr_f!("{n} queued", n = last.queued), id.into(), tr_f!("Review the queued findings for {id}.", id = id), now)));
            }
        }
        let latest = store.inspect();
        if grant(&latest, owner, &place.project) != Some(place)
            || crate::assistant_availability::active_since(owner.as_str()) != Ok(period) { return Err(unavailable()) }
        state = Activity::change(&file, |s| {
            if s.focus != state.focus || s.cadence != state.cadence { return Ok(()) }
            let board = s.projects.entry(scope).or_default();
            if only.is_none() && board.next != due { return Ok(()) }
            board.observe(current, now.max(0) as u64);
            patrols.extend(candidates(board, s.stale, now, live, signals, &s.focus));
            board.refresh(patrols, now);
            board.next = next;
            Ok(())
        })?;
    }
    if !found && only.is_some() { return Err(unavailable()) }
    Ok(state)
}
