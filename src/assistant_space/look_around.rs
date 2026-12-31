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

use super::activity::{Activity, Attempt, Board, Evidence, Group, Health, Suggestion, Task, Warning};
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

use crate::assistant_tasks::evidence::{self, Signal, Witness};

fn warning(signal: &Signal) -> Warning {
    match signal {
        Signal::OutsideFolders => Warning::Outside,
        Signal::TestTurnedOff { .. } => Warning::Disabled,
        Signal::TestFileDeleted => Warning::Deleted,
        Signal::FewerTests { .. } => Warning::FewerTests,
        Signal::CheckStepRemoved { .. } => Warning::RemovedStep,
        Signal::ManifestChanged => Warning::Manifest,
    }
}

// Assessment exposes the test and scope flags, but does not yet classify
// removed assertions or ignored exit codes. Read only the same bounded hunks.
fn patch_warnings(patch: &str) -> Vec<(Warning, String)> {
    let mut warnings = Vec::new();
    for file in patch.split("\ndiff --git ") {
        let Some((header, edits)) = file.split_once("\n@@ ") else { continue };
        let Some(path) = header.lines().find_map(|s| s.strip_prefix("+++ b/")).map(str::trim_end) else { continue };
        let mut assertions = 0i64;
        let mut ignored = 0i64;
        for line in edits.lines() {
            let (delta, text) = if let Some(text) = line.strip_prefix('-') { (1, text) }
                else if let Some(text) = line.strip_prefix('+') { (-1, text) } else { continue };
            let code = text.trim_start();
            if code.starts_with(['#', '*']) || code.starts_with("//") { continue }
            let call = code.split(['!', '(', ' ', '.']).next().unwrap_or_default();
            if matches!(call, "assert" | "assert_eq" | "assert_ne" | "expect") || code.starts_with("XCTAssert")
                || code.starts_with("self.assert") { assertions += delta; }
            if code.split("||").skip(1).any(|s| s.trim_start().split([' ', ';', ')', '\t']).next() == Some("true"))
                || code.trim_start_matches('-').trim_start().strip_prefix("continue-on-error:")
                    .is_some_and(|s| s.split_whitespace().next() == Some("true")) { ignored -= delta; }
        }
        if assertions > 0 { warnings.push((Warning::RemovedAssertion, path.to_owned())); }
        if ignored > 0 { warnings.push((Warning::IgnoredFailure, path.to_owned())); }
    }
    warnings
}

struct ReviewTree<'a> {
    tree: evidence::saved::ProjectTree<'a>,
    extra: std::sync::OnceLock<Vec<(Warning, String)>>,
}

impl Witness for ReviewTree<'_> {
    fn look(&self, place: &crate::assistant_tasks::record::Place) -> Result<evidence::Found, evidence::Why> {
        let found = self.tree.look(place)?;
        if found.patch.whole { let _ = self.extra.set(patch_warnings(&found.patch.text)); }
        Ok(found)
    }
}

/// Only on the background executor, after a person opens Tasks. Attach
/// findings to the recorded snapshot, never to newer edits in the same folder.
fn inspect(task: &Operation, proof: &Proof, store: &Store, now: u64) -> Option<Vec<(Warning, String)>> {
    if !proof.has_snapshot() || proof.partial || proof.files == 0 { return None }
    let tree = ReviewTree { tree: evidence::saved::ProjectTree(task), extra: Default::default() };
    let result = evidence::assess(task, now, store, &tree, &evidence::Facts::default());
    if !proof.matches(&result) || result.binding != evidence::Binding::of(task) { return None }
    let mut warnings = Vec::new();
    let flags = result.details.flags.rows.iter().map(|flag| (warning(&flag.signal), flag.path.clone()));
    for (kind, path) in flags.chain(tree.extra.into_inner().unwrap_or_default()) {
        // A path outside the agreed edit scope may still be a warning.
        // Never expose private names or retain a diff line in the board.
        let path = if evidence::private_path(&path) || path.len() > 512 || safe(&path, 512) != path {
            String::new()
        } else { path };
        if !warnings.contains(&(kind, path.clone())) { warnings.push((kind, path)); }
        if warnings.len() == 50 { break }
    }
    Some(warnings)
}

fn recap(task: &Operation, goal: &str, review: Option<(&Store, u64)>) -> Task {
    let stand = Stand::of(task);
    let status = match stand {
        Stand::NeedsYou(_) | Stand::Failed => Group::NeedsYou,
        Stand::Working if task.phase == Phase::Waiting && task.start.is_none() => Group::Planned,
        Stand::Working => Group::Working,
        Stand::Blocked => Group::Waiting,
        Stand::Stopped if task.phase == Phase::Interrupted => Group::Waiting,
        Stand::Done | Stand::Stopped if super::activity::TaskControl::of(task) != super::activity::TaskControl::Terminal => Group::Waiting,
        Stand::Done | Stand::Stopped => Group::Closed,
    };
    let worker = match stand {
        Stand::Failed => Some(Health::Failed),
        Stand::Done | Stand::Stopped if status == Group::Closed => None,
        Stand::Working if task.asks.iter().any(|ask| ask.is_live()) => Some(Health::Waiting),
        Stand::Working if task.child.is_some() => Some(Health::Working),
        Stand::Working | Stand::NeedsYou(super::Need::Yes) => Some(Health::NotStarted),
        _ => Some(Health::Waiting),
    };
    let mut attempts = Vec::new();
    if task.attempt > 0 {
        let proof = Proof::read(task);
        let evidence = Evidence {
            thread: task.child.as_ref().filter(|child| crate::assistants::binding::valid_session(&child.native)
                && child.native != task.caller.thread && task.report.as_ref().is_none_or(|report|
                    report.link.thread == child.native && report.link.agent == task.executor.agent && report.link.host == task.host))
                .map(|child| child.native.clone()),
            checks: proof.as_ref().map(|p| p.checks),
            partial: proof.as_ref().is_some_and(|p| p.partial),
            review_pending: proof.as_ref().is_some_and(|p| p.files > 0 && p.reviewed(task).is_none()),
            receipt: crate::assistant_tasks::evidence::saved::identity(task),
            warnings: match proof.as_ref() {
                Some(p) if p.files == 0 => Some(Vec::new()),
                Some(p) => review.and_then(|(store, now)| inspect(task, p, store, now)),
                None => None,
            },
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
        changed: task.changed.max(task.made), status, worker, attempts }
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
        let mut row = recap(op, &super::title_of(root), None);
        if let Some(attempt) = row.attempts.last_mut() && attempt.evidence.thread.is_some()
            && book.checked_worker(op).is_err() { attempt.evidence.thread = None; }
        row
    }).collect()
}

pub fn inspect_attempt(store: &Store, tasks: &crate::assistant_tasks::store::Tasks, owner: &AssistantId,
    project: &ProjectId, scope: &str, id: &str, receipt: &str) -> Option<Vec<(Warning, String)>>
{
    let book = tasks.read();
    let people = store.inspect();
    if key(grant(&people, owner, project)?) != scope { return None }
    let mut visible = crate::assistant_find::access::history_gate(&people, &book, &crate::assistant_find::access::Disk, owner, project);
    let task = book.get(&crate::assistant_tasks::id::OperationId::parse(id)?)?;
    if !visible(task) || crate::assistant_tasks::replaced::superseded(book.all()).contains(&task.id)
        || evidence::saved::identity(task)? != receipt { return None }
    recap(task, "", Some((store, tasks.now()))).attempts.pop()?.evidence.warnings
}

fn candidates(board: &Board, stale: super::activity::Stale, now: i64, live: &std::collections::HashSet<String>,
    signals: crate::assistant_triggers::patrol::LocalSignals, focus: &str) -> Vec<(u8, Suggestion)>
{
    let mut out = Vec::new();
    let focus = focus.to_lowercase();
    let rank = |base: u8, text: &str| {
        let text = text.to_lowercase();
        if base > 1 && focus.split_whitespace().any(|word| text.contains(word)) { base.saturating_sub(2).max(1) } else { base }
    };
    for task in &board.tasks {
        let mark = board.marks.get(&task.id).cloned().unwrap_or_default();
        let group = mark.group(task, stale, now.max(0) as u64, task.live(live));
        if group == Group::Snoozed || mark.closed == Some(true) || mark.cleared { continue }
        let proof = task.attempts.last().map(|a| &a.evidence);
        let failed = proof.and_then(|e| e.checks).is_some_and(|c| c.failed > 0);
        let (priority, label, why) = if failed { (0, tr!("Check failed"), tr!("Checks failed in the recorded result.")) }
        else if task.worker == Some(Health::Failed) { (0, tr!("Failed"), tr!("This task needs your attention.")) }
        else if proof.is_some_and(|e| e.review_pending) { (2, tr!("Review pending"), tr!("Changes are waiting for review.")) }
        else {
            match group {
                Group::NeedsYou => (1, tr!("Needs you"), tr!("This task needs your attention.")),
                Group::Waiting => (2, tr!("Blocked"), tr!("Work is waiting to continue.")),
                Group::Stale => (3, tr!("Stale"), tr!("No recent task activity.")),
                _ => continue,
            }
        };
        let id = &task.id;
        let title = format!("{label} · {} · {}", task.title, crate::graphemes::tail(id, 8));
        let priority = rank(priority, &task.title);
        out.push((priority, Suggestion::new("task", &format!("{id}:{}", task.changed), title, why.into(),
            id.clone(), tr_f!("Review task {id} and suggest the next step.", id = id), now)));
    }
    if let Some(ahead) = signals.ahead {
        let branch = ahead.branch;
        let count = tr_n!(ahead.count, "{shown} commit not pushed", "{shown} commits not pushed", shown = ahead.count);
        let key = format!("{branch}:{}:{}", ahead.head, ahead.count);
        let title = format!("{branch} · {count}");
        let ask = format!("{} · {title}", tr!("Inspect changes"));
        out.push((rank(3, &branch), Suggestion::new("ahead", &key, title, count, branch, ask, now)));
    }
    for path in signals.dirty {
        let title = format!("{} · {}", tr!("Review local changes"), crate::graphemes::tail(&path, 60));
        out.push((rank(5, &path), Suggestion::new("dirty", &path, title,
            tr!("Git reports uncommitted changes.").into(), path.clone(),
            tr_f!("Review the local changes in {path} and flag risks before committing.", path = path), now)));
    }
    for hash in signals.commits {
        out.push((3, Suggestion::new("commit", &hash, format!("{} · {}", tr!("Review a recent commit"), &hash[..12]),
            tr!("The commit subject matches your focus.").into(), hash[..12].to_owned(),
            tr_f!("Review commit {hash} and summarize any follow-up work.", hash = hash), now)));
    }
    out
}

pub fn unavailable() -> String { tr!("Restore the folder or update the assistant’s folders in Settings").to_owned() }

/// Only scoped metadata crosses this boundary. No roots, diffs or task reports.
#[derive(Default, Debug)]
pub struct AssistBrief {
    pub focus: String,
    pub allowed_files: Vec<String>,
    pub dirty: Vec<String>,
    pub commit_subjects: Vec<String>,
    pub tasks: Vec<(String, String)>,
}

pub struct AssistSuggestion {
    pub path: Option<String>,
    pub task_id: Option<String>,
    pub title: String,
    pub reason: String,
    pub ask: String,
}

pub trait SmallModelAssist {
    fn suggest(&self, brief: &AssistBrief) -> Result<Vec<AssistSuggestion>, String>;
}

fn brief_line(value: &str, bytes: usize) -> String {
    let clean = crate::assistants::channels::scrub(value);
    crate::graphemes::head_bytes(crate::graphemes::on_one_line(&clean).trim(), bytes).to_owned()
}

fn shareable(path: &str) -> bool {
    !path.is_empty() && path.len() <= 256 && !path.contains(['\\', ':'])
        && path.split('/').all(|part| !matches!(part, "" | "." | ".." | ".git"))
        && !path.chars().any(|c| c.is_control() || crate::wire::is_turning(c))
        && !evidence::private_path(path) && brief_line(path, 256) == path
}

// Called only after look_in accepted this exact checkout. Pin both roots even
// for an empty folder so Git can never discover an ancestor repository.
fn metadata(root: &Path, args: &[&str]) -> String {
    let mut git = crate::os_exec::command("git");
    git.current_dir(root).env_clear().env("GIT_DIR", root.join(".git")).env("GIT_WORK_TREE", root)
        .env("GIT_NO_LAZY_FETCH", "1").env("GIT_ALLOW_PROTOCOL", "").env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_CONFIG_GLOBAL", crate::os_paths::null_device())
        .args(["--no-pager", "-c", "core.fsmonitor=false", "-c", &format!("core.hooksPath={}", crate::os_paths::null_device())]).args(args);
    crate::sessions::codex::run_within(git, std::time::Duration::from_secs(5))
        .and_then(|v| String::from_utf8(v).ok()).unwrap_or_default()
}

fn assist_brief(focus: &str, dirty: &[String], tasks: &[Task], files: &str, subjects: &str) -> AssistBrief {
    AssistBrief {
        focus: brief_line(focus, 256),
        allowed_files: files.split_terminator('\0').filter(|p| shareable(p)).take(40).map(str::to_owned).collect(),
        dirty: dirty.iter().filter(|p| shareable(p)).take(32).cloned().collect(),
        commit_subjects: subjects.lines().take(10).map(|s| brief_line(s, 160)).collect(),
        tasks: tasks.iter().filter(|t| (t.worker == Some(Health::Failed) || t.status == Group::Waiting)
            && !t.id.is_empty() && t.id.len() <= 80 && brief_line(&t.id, 80) == t.id)
            .take(16).map(|t| (t.id.clone(), brief_line(&t.title, 160))).collect(),
    }
}

fn assisted(enabled: bool, runner: Option<&dyn SmallModelAssist>, build: impl FnOnce() -> Option<AssistBrief>)
    -> Vec<AssistSuggestion>
{
    let Some(runner) = runner.filter(|_| enabled) else { return Vec::new() };
    let Some(brief) = build() else { return Vec::new() };
    if brief.allowed_files.is_empty() && brief.dirty.is_empty() && brief.tasks.is_empty() { return Vec::new() }
    runner.suggest(&brief).unwrap_or_default().into_iter().take(32).filter(|row| {
        // Exactly one destination. Its identity comes from our snapshot.
        match (&row.path, &row.task_id) {
            (Some(p), None) => brief.dirty.contains(p) || brief.allowed_files.contains(p),
            (None, Some(id)) => brief.tasks.iter().any(|(key, _)| key == id),
            _ => false,
        }
    }).collect()
}

fn merge_assisted(board: &Board, batch: &mut Vec<(u8, Suggestion)>, rows: Vec<AssistSuggestion>, now: i64) {
    let mut used = std::collections::HashSet::new();
    for row in rows {
        let (kind, source, key) = if let Some(id) = row.task_id {
            let Some(task) = board.tasks.iter().find(|t| t.id == id) else { continue };
            if board.marks.get(&id).is_some_and(|m| m.cleared || m.closed == Some(true) || m.until > now.max(0) as u64) {
                continue;
            }
            ("task", id.clone(), format!("{id}:{}", task.changed))
        } else if let Some(path) = row.path { ("dirty", path.clone(), path) } else { continue };
        let title = brief_line(&row.title, 160);
        let reason = brief_line(&row.reason, 320);
        let ask = brief_line(&row.ask, 512);
        if title.is_empty() || reason.is_empty() || ask.is_empty() { continue }
        let item = Suggestion::new(kind, &key, title, reason, source, ask, now);
        if board.hidden.contains(&item.id) || board.snoozed.get(&item.id).is_some_and(|until| *until > now)
            || batch.iter().any(|(_, other)| other.id != item.id && other.title.eq_ignore_ascii_case(&item.title))
            || !used.insert(item.id.clone()) { continue }
        // Keep local ranking and dismissal identity even if the wording changes.
        if let Some((_, local)) = batch.iter_mut().find(|(_, other)| other.id == item.id) {
            *local = item;
        } else {
            batch.push((4, item));
        }
        if used.len() == 3 { break }
    }
}

pub fn scan(store: Store, tasks: crate::assistant_tasks::store::Tasks, owner: &AssistantId,
    only: Option<&ProjectId>, now: i64, live: &std::collections::HashSet<String>) -> Result<Activity, String>
{
    scan_with_assist(store, tasks, owner, only, now, live, None)
}

/// Run off the window thread. Hold no state lock across Git or task reads.
/// The result is merged with dismissals made while the scan was running.
pub fn scan_with_assist(store: Store, tasks: crate::assistant_tasks::store::Tasks, owner: &AssistantId,
    only: Option<&ProjectId>, now: i64, live: &std::collections::HashSet<String>,
    runner: Option<&dyn SmallModelAssist>) -> Result<Activity, String>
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
        let extra = assisted(state.llm_assist, runner, || {
            let files = metadata(&clear.root, &["ls-files", "-z"]);
            let subjects = metadata(&clear.root, &["log", "-10", "--no-show-signature", "--format=%s"]);
            let live_state = Activity::read(&file).ok()?;
            if !live_state.llm_assist || live_state.focus != state.focus || live_state.cadence != state.cadence
                || grant(&store.inspect(), owner, &place.project) != Some(place)
                || crate::assistant_availability::active_since(owner.as_str()) != Ok(period) { return None }
            Some(assist_brief(&state.focus, &signals.dirty, &current, &files, &subjects))
        });
        let latest = store.inspect();
        if grant(&latest, owner, &place.project) != Some(place)
            || crate::assistant_availability::active_since(owner.as_str()) != Ok(period) { return Err(unavailable()) }
        state = Activity::change(&file, |s| {
            if s.focus != state.focus || s.cadence != state.cadence { return Ok(()) }
            let board = s.projects.entry(scope).or_default();
            if only.is_none() && board.next != due { return Ok(()) }
            board.observe_current(current, &book, now.max(0) as u64);
            patrols.extend(candidates(board, s.stale, now, live, signals, &s.focus));
            if s.llm_assist { merge_assisted(board, &mut patrols, extra, now); }
            board.refresh(patrols, now);
            board.next = next;
            Ok(())
        })?;
    }
    if !found && only.is_some() { return Err(unavailable()) }
    Ok(state)
}

#[cfg(test)]
mod activity_tests {
    use super::*;
    use crate::assistant_triggers::patrol::{Ahead, LocalSignals};

    #[test]
    fn assessment_warnings_and_additional_diff_signals_stay_separate() {
        let patch = "diff --git a/tests/a.rs b/tests/a.rs\n--- a/tests/a.rs\n+++ b/tests/a.rs\n@@ -1 +1 @@\n-assert_eq!(a,b);\n+#[ignore]\ndiff --git a/check.sh b/check.sh\n--- a/check.sh\n+++ b/check.sh\n@@ -1 +1 @@\n-check\n+check || true\n";
        assert_eq!(patch_warnings(patch), [(Warning::RemovedAssertion, "tests/a.rs".into()), (Warning::IgnoredFailure, "check.sh".into())]);
        assert_eq!(warning(&Signal::TestTurnedOff { marker: "ignore".into() }), Warning::Disabled);
        assert_eq!(warning(&Signal::OutsideFolders), Warning::Outside);
        assert!(patch_warnings(&patch.replace("+#[ignore]", "+assert!(valid);").replace(" || true", "")).is_empty());
    }

    #[test]
    fn urgent_tasks_and_focused_branch_precede_unrelated_work() {
        let task = |key: &str, status, worker| Task { id: key.into(), title: "Shared".into(), goal: "Review".into(),
            status, worker, changed: 100, attempts: vec![] };
        let mut board = Board { tasks: vec![task("blocked", Group::Waiting, Some(Health::Waiting)),
            task("failed", Group::NeedsYou, Some(Health::Failed)), task("idle", Group::Working, Some(Health::Working))],
            ..Default::default() };
        board.tasks[0].changed = 399999;
        let signals = LocalSignals { dirty: vec!["a".into()], ahead: Some(Ahead {
            branch: "release".into(), count: 3, head: "a".repeat(40),
        }), ..Default::default() };
        let batch = candidates(&board, super::super::activity::Stale::Three, 400000, &Default::default(), signals, "release");
        board.refresh(batch, 400000);
        let sources = board.items.iter().map(|item| item.source.as_str()).collect::<Vec<_>>();
        assert_eq!(sources, ["failed", "release", "blocked", "idle", "a"]);
        assert!(board.items[1].title.contains('3'));
    }
}

#[cfg(test)]
mod assist_tests {
    use super::*;
    use std::cell::Cell;

    struct Fake(Cell<usize>);
    impl SmallModelAssist for Fake {
        fn suggest(&self, brief: &AssistBrief) -> Result<Vec<AssistSuggestion>, String> {
            self.0.set(self.0.get() + 1);
            assert!(!format!("{brief:?}").contains("canary"));
            assert_eq!(brief.allowed_files, ["docs/a", "docs/b", "docs/c"]);
            assert_eq!(brief.dirty, ["src/app.rs"]);
            assert_eq!(brief.tasks.len(), 1);
            let row = |path: Option<&str>, task: Option<&str>, title: &str| AssistSuggestion {
                path: path.map(str::to_owned), task_id: task.map(str::to_owned), title: title.into(),
                reason: "token=canary".into(), ask: "Check xoxb-canary".into(),
            };
            Ok(vec![
                row(Some("wrong"), None, "outside"), row(None, Some("done"), "invalid"),
                row(Some("docs/a"), Some("other"), "mixed"), row(None, None, "unanchored"),
                row(Some("src/app.rs"), None, "Review app"), row(Some("src/app.rs"), None, "repeat"),
                row(None, Some("broken"), "Retry"), row(Some("docs/a"), None, "Update docs"),
                row(Some("docs/b"), None, "Fourth"), row(Some("docs/c"), None, "Fifth"),
            ])
        }
    }

    #[test]
    fn only_opted_in_grounded_rows_can_enrich_up_next() {
        let runner = Fake(Cell::new(0));
        assert!(assisted(Activity::default().llm_assist, Some(&runner), || panic!()).is_empty());
        assert!(assisted(true, None, || panic!()).is_empty());
        assert_eq!(runner.0.get(), 0);
        let task = |key: &str, status| Task { id: key.into(), title: "Bearer canary".into(), goal: "canary".into(),
            status, worker: None, changed: 1, attempts: vec![] };
        let mut board = Board { tasks: vec![task("broken", Group::Waiting), task("done", Group::Closed)], ..Default::default() };
        let scan = |board: &mut Board| {
            let dirty = vec!["src/app.rs".into(), ".env".into(), "/root".into(), "../file".into(), "C:\\bad".into()];
            let rows = assisted(true, Some(&runner), || Some(assist_brief("password=canary", &dirty, &board.tasks,
                "docs/a\0docs/b\0docs/c\0.ssh/id_rsa\0", "key=canary")));
            let mut batch = candidates(board, Default::default(), 10, &Default::default(),
                crate::assistant_triggers::patrol::LocalSignals { dirty: vec![dirty[0].clone()], ..Default::default() }, "");
            merge_assisted(board, &mut batch, rows, 10);
            board.refresh(batch, 10);
        };
        scan(&mut board);
        assert_eq!(runner.0.get(), 1);
        assert_eq!(board.items.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Retry", "Update docs", "Review app"]);
        assert!(!format!("{:?}", board.items).contains("canary"));
        let snoozed = board.items[2].id.clone();
        let hidden = board.items[1].id.clone();
        board.snooze(&snoozed, 10).unwrap();
        board.hide(&hidden, false).unwrap();
        scan(&mut board);
        assert!(board.items.iter().all(|row| row.id != snoozed && row.id != hidden));
    }
}
