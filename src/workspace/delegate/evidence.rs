//! What the task of a helper changed and which checks were seen to end, looked at from the window and told to the Thread of the assistant that handed the work out, under the row of the result
//! (`chat_ui/evidence.rs` draws it; `assistant_tasks/evidence` is what makes it).
//!
//! WHEN IT LOOKS: once, when the result is told in the Thread (`delegate_tell_here`), and again when a person opens the details of the line. Never on a timer, never at a draw, and never because the
//! same result came again: a notice that comes with the key of one that was shown is that row and makes no look (`delegate_tell_here`), and a look that makes the same result again changes nothing
//! (`Ledger`). What is looked at is read only: git in the Worktree of the task, in a bounded time and off the thread that draws, and the commands of the helper's own Thread as that Thread holds
//! them. No check is started, no model is asked, and nothing is run in the Worktree.
//!
//! WHOSE RESULT IT IS. Everything is kept for a pair: the Thread that was told (the assistant's) and the Thread of the helper that did the work. The row that was told says which task it is of
//! and what it said. The Thread of the helper is taken in only where it is the conversation that the task was begun in (`Binding::owns_thread`), so rows of another Thread are no checks of this
//! task; a look that comes back late, or after another look was asked for the same row, is let go of; and the line stands under that row only (`chat_ui::EvidenceAct`). What a press on a line asks
//! for is done only for a link that the result of that very row holds, only while the assistant may still be used in the folder of the task (asked again at the press, for a file and for a command), and a
//! file is opened only inside the Worktree of the task, and only while the folder at its place is the one that the result is of: the folder that the task ended in where its record kept it, and else the
//! one that the result was first looked at in (`WorktreeId`: a Worktree that was taken away and made again at the same path is another folder, whatever its path says).
//!
//! WHEN THE ALLOWANCE CHANGES. An assistant that is put away, or a Project that is taken back from it, has the lines under its results held back there and then (`delegate_hold_lines`): the line is
//! made again from the record of the task with the answer of the allowances, and no disk is read for it. When the assistant may be used again each line that was held back is looked at anew. Neither
//! touches what the first look kept of the result (`base`, `folders`, `reported`, `roots`): the result is its own, and an allowance only says whether it may be shown. What another window, or the command
//! line, does to the allowances is found out by the look that the window takes of the file of the assistants at every frame, and the lines follow it after that frame (`delegate_follow_people`): a line is
//! never given back from before, whatever order the file was written in, for it is held to the file as it stands. Where no frame asks for that look the file is not found written, and the line stands
//! until one does; a press asks the allowances again.
//!
//! A restart keeps only scoped names, counts and fingerprints alongside the report.
//! Task history compares that snapshot with a fresh look before marking any checks current.

use super::*;
use crate::assistant_tasks::evidence::{Assessment, Facts as Told, Gap, GitWitness, Ledger, Link as Spot, Reach, Stamp, Standing, Tally, Taken, WorktreeId, assess};
use crate::chat_ui::{EvidenceAct, Evidenced, Evidences};
use std::collections::BTreeMap;

#[path = "evidence_scope.rs"]
mod scope;
#[path = "receipt.rs"]
mod receipt;

use crate::gitops::return_edits;

use crate::assistant_tasks::evidence::{Found as Observation, Look, Witness, Why, look};
use crate::assistant_tasks::record::{AskState, FollowState, Operation, Place};

// Delivery changes the phase and the report. Bind the observation to the
// launch fields that must survive that transition, including the caller's grant.
fn launch_key(task: &Operation) -> Option<String> {
    let child = task.child.as_ref()?;
    let fields = (
        (&task.id, &task.owner, &task.project, &task.folder, &task.host, &task.account, &task.caller, &task.executor),
        (&task.place, child, task.round, task.attempt, &task.digest, task.made, &task.access, &task.grant),
    );
    Some(crate::sha256::hex(&serde_json::to_vec(&fields).ok()?))
}

pub(super) struct Capture {
    launch: String,
    cwd: String,
    calls: Vec<chat::Item>,
}

/// Keep the observation made before delivery. A parent can open the report
/// while the dispatcher is returning, or edit the tree immediately afterwards.
pub(super) struct Snapshot {
    launch: String,
    folder: WorktreeId,
    found: Observation,
}

impl Witness for Snapshot {
    fn look(&self, _: &Place) -> Result<Observation, Why> {
        Ok(self.found.clone())
    }
}

fn belongs(task: &Operation, place: &Place) -> bool {
    crate::assistant_tasks::checkout::belongs(
        Path::new(&task.folder), Path::new(&place.path), Path::new(&place.cwd), &place.branch,
    ).is_some()
}

use crate::assistant_tasks::evidence::saved::ProjectTree;

fn inspect(stores: &Stores, task: &Operation) -> Option<Snapshot> {
    let place = task.place.as_ref()?;
    let folder = WorktreeId::of_task(task)?;
    let Look::Seen(seen) = look(task, stores.tasks.now(), &stores.people, &ProjectTree(task)) else { return None };
    let allowed = |name: &str| scope::attributable(Path::new(&place.path), Path::new(&place.cwd), name);
    if seen.changes.partly || seen.changes.totals.odd > 0 || seen.anchor.dirty.partly || !seen.patch.whole
        || seen.changes.files.iter().any(|file| !allowed(&file.path) || file.was.as_deref().is_some_and(|old| !allowed(old)))
        || WorktreeId::of_task(task) != Some(folder)
    {
        return None;
    }
    Some(Snapshot { launch: launch_key(task)?, folder, found: Observation {
        anchor: seen.anchor, changes: seen.changes, patch: seen.patch,
    } })
}

/// Run on the reporting worker, before the parent can receive a success.
pub(super) fn handoff(stores: &Stores, link: &Link, how: Ending, words: String, captured: Option<&Capture>) -> (Ending, String, Option<Snapshot>) {
    if how != Ending::Done {
        return (how, words, None);
    }
    let book = stores.tasks.read();
    let Some(task) = book.child_of_thread(&link.host, &link.agent, &link.thread)
        .filter(|task| task.is_active() && task.stopping.is_none() && permitted(&stores.people, task))
    else {
        return (Ending::Blocked, tr!("The assistant may not be used in that folder now").to_string(), None);
    };
    // A withdrawn interactive request can also mean it was answered in the
    // helper pane. Only a recorded expiry or a still-live question blocks here.
    let resumed = task.follows.iter().filter_map(|follow| match follow.state {
        FollowState::Sent { at } => Some(at),
        _ => None,
    }).max();
    if task.asks.iter().any(|ask| {
        let expired = match ask.state {
            AskState::Expired { at } => Some(at),
            _ => None,
        };
        scope::waiting(ask.is_live(), expired, resumed)
    }) {
        return (Ending::Blocked, tr!("The assistant needs an answer before work can continue").to_string(), None);
    }
    let folder = task.place.as_ref().map_or(task.folder.as_str(), |place| place.cwd.as_str());
    let here = captured.is_some_and(|seen| launch_key(task).as_ref() == Some(&seen.launch)
        && scope::same_folder(Path::new(folder), Path::new(&seen.cwd)));
    if !here {
        return (Ending::Blocked, tr!("The helper finished in a different folder. Check its Thread and try again").to_string(), None);
    }
    if receipt::shared(task) && permitted(&stores.people, task) {
        return (how, words, None);
    }
    if task.access == Access::Edit
        && let Some(snapshot) = inspect(stores, task)
        && stores.tasks.read().get(&task.id) == Some(task)
        && permitted(&stores.people, task)
    {
        return (how, words, Some(snapshot));
    }
    (Ending::Blocked, tr!("Check the Worktree and the approved folder, then ask the helper to try again").to_string(), None)
}

/// Assess only the observation taken at handoff. A second look after
/// delivery could attach the helper's checks to somebody else's edits.
pub(super) fn capture_result(
    stores: &Stores, task: &Operation, captured: Option<&Capture>, snapshot: Option<&Snapshot>,
) -> Result<Option<Proof>, String> {
    let retry = || tr!("Check the Worktree and the approved folder, then ask the helper to try again").to_string();
    let launch = launch_key(task).ok_or_else(retry)?;
    let seen = captured.filter(|seen| seen.launch == launch).ok_or_else(retry)?;
    let report = task.report.as_ref().ok_or_else(retry)?;
    let facts = Told { thread: Some((&report.link.thread, &seen.calls)), folder: task.tree, ..Told::default() };
    let git = ProjectTree(task);
    let witness: &dyn Witness = match snapshot {
        Some(saved) if saved.launch == launch && Some(saved.folder) == task.tree => saved,
        None if receipt::shared(task) => &git,
        _ => return Err(retry()),
    };
    let result = assess(task, stores.tasks.now(), &stores.people, witness, &facts);
    let proof = Proof::collect(task, &result).filter(|_| permitted(&stores.people, task)).ok_or_else(retry)?;
    Ok(Some(proof))
}

/// The most results that a window holds the line of: the oldest is let go of when a new one would be beyond that.
const MOST_ROWS: usize = 200;

/// The row that a result was told as, in the Thread of the assistant.
struct Row {
    task: OperationId,
    round: u32,
    /// What the row said when it was told: the line stands under a row that says this and under no other of the same helper.
    said: String,
    /// When it was told, counted by the window and not by a clock: the oldest rows go first.
    order: u64,
}

/// What the window holds of the looks it made. It is the window's own and is not kept anywhere: a Cursio that starts again looks at what the Threads tell it again.
#[derive(Default)]
pub(super) struct Looked {
    /// One result for each task, as taken in: a look that makes the same result again changes nothing.
    ledger: Ledger,
    // Preserve the first complete look across refreshes without a helper log.
    saved: Ledger,
    rounds: BTreeMap<String, u32>,
    /// The rows that results were told as, by the Thread that was told and the Thread of the helper that did the work.
    rows: BTreeMap<(PaneId, PaneId), Row>,
    /// Where each task stood when the result that is told now first came: a later look is told from it, so that a result that stood and stands no more does not stand again because it was looked at once
    /// more. Another result for the task (the answer to a follow-up) begins it anew; the same one told again does not (`reported`).
    base: BTreeMap<String, Stamp>,
    /// The report of each task that the stamp in `base` belongs to. A Thread that comes back from its history tells its rows again, and a result that is told again with the very report that it was told
    /// with is the same result: what it was seen to stand on is kept, and it is not made to stand again because it was told once more.
    reported: BTreeMap<String, crate::assistant_tasks::record::Report>,
    /// Where the Worktree of each task really was at its last look, with every link in its path followed: a press on a file is done only while that is still the folder, so that a Worktree that was
    /// taken away and put back as a link to another folder between the look and the press is not read as if nothing had changed.
    roots: BTreeMap<String, PathBuf>,
    /// Which folder the Worktree of each task was when the result that is told now came, as the disk tells it: the folder that the task ended in where its record kept it (`Operation::tree`), and else the
    /// one that was found at the first look. A later look and a press on a file are held to it, so that a Worktree that was taken away and made again at the same path, for another task, is not read for
    /// this result. Kept once, and not for a look that could not tell (`WorktreeId`). Another result begins it anew, as `base`.
    folders: BTreeMap<String, WorktreeId>,
    /// The look that was asked for last for a row: an older one that comes back after it is let go of.
    asked: BTreeMap<(PaneId, PaneId), u64>,
    /// What each Thread is told.
    told: BTreeMap<PaneId, Rc<Evidences>>,
    /// How many times the window had read the file of the assistants again (`Here::rereads`) when the lines were last held to the allowances because of it (`delegate_follow_people`).
    heard: std::cell::Cell<u64>,
    count: u64,
}

impl Looked {
    pub(super) fn has_row(&self, parent: PaneId, child: PaneId) -> bool {
        self.rows.contains_key(&(parent, child))
    }

    /// Whether the Thread `parent` is told something for the row of the helper `child` that said `said`.
    fn shows(&self, parent: PaneId, child: PaneId, said: &str) -> bool {
        let Some(row) = self.rows.get(&(parent, child)) else { return false };
        self.told.get(&parent).and_then(|told| told.by_pane.get(&child))
            .is_some_and(|one| one.said == said && one.key == row.task.report_key(row.round) && one.result.binding.task == row.task)
    }

    /// Lets go of the oldest rows (and of what was made of them) when there are more than the most.
    fn trim(&mut self) {
        while self.rows.len() > MOST_ROWS {
            let Some(oldest) = self.rows.iter().min_by_key(|(_, row)| row.order).map(|(key, _)| *key) else { break };
            if let Some(row) = self.rows.remove(&oldest) {
                self.ledger.forget(&row.task);
                self.saved.forget(&row.task);
                self.rounds.remove(row.task.as_str());
                self.base.remove(row.task.as_str());
                self.reported.remove(row.task.as_str());
                self.roots.remove(row.task.as_str());
                self.folders.remove(row.task.as_str());
            }
            self.asked.remove(&oldest);
            if let Some(told) = self.told.get(&oldest.0) {
                let mut kept = (**told).clone();
                kept.by_pane.remove(&oldest.1);
                self.told.insert(oldest.0, Rc::new(kept));
            }
        }
    }
}

#[cfg(test)]
fn calls_of(log: &chat::ChatLog) -> Vec<chat::Item> {
    calls_since(log, 0)
}

/// The rows of a Thread that matter to what the commands of a task are read from: each call that ran a command with all that it printed, and the kind and state of every other (an edit stands
/// between two checks and makes the first older). What the Thread said, and what the other calls printed, is not copied. A command that was stopped only because nobody told how it ended (its
/// Thread was cut short, or came back from a session that stopped short: `ChatLog::outcome_unknown`) is given as it was told, begun and not ended: it may have run to its end, and a check that a
/// person stopped is the only one that was not run.
fn calls_since(log: &chat::ChatLog, at: usize) -> Vec<chat::Item> {
    log.items[at..]
        .iter()
        .filter_map(|item| match item {
            chat::Item::Tool(tool) if tool.kind == "execute" => {
                let mut call = tool.clone();
                if call.state == chat::ToolState::Stopped && log.outcome_unknown(&call.id) {
                    call.state = chat::ToolState::Running;
                }
                Some(chat::Item::Tool(call))
            }
            chat::Item::Tool(tool) => Some(chat::Item::Tool(chat::Tool {
                id: tool.id.clone(),
                title: tool.title.clone(),
                kind: tool.kind.clone(),
                state: tool.state,
                details: Vec::new(),
                whole: Vec::new(),
                parent: tool.parent.clone(),
                agent: tool.agent.clone(),
                args: None,
                purpose: None,
            })),
            _ => None,
        })
        .collect()
}

/// Whether `spot` is one of the places that `result` itself names: a press on a line is done for those and for nothing else.
fn names(result: &Assessment, spot: &Spot) -> bool {
    let details = &result.details;
    details.files.rows.iter().any(|row| row.link == *spot)
        || details.checks.rows.iter().any(|row| row.output.as_ref() == Some(spot))
        || details.flags.rows.iter().any(|flag| flag.link == *spot)
}

// A replay or a later round can reuse an id. The card lookup spans the
// whole log, so even a duplicate outside this round makes the link ambiguous.
fn unique_call(items: &[chat::Item], call: &str) -> bool {
    !call.is_empty() && items.iter().filter(|item| matches!(item, chat::Item::Tool(tool) if tool.id == call)).take(2).count() == 1
}

fn current_output(result: &Assessment, thread: &str, call: &str, items: &[chat::Item]) -> bool {
    let spot = Spot::Output { thread: thread.to_owned(), call: call.to_owned() };
    let Some(row) = result.details.checks.rows.iter().find(|row| row.output.as_ref() == Some(&spot)) else { return false };
    crate::assistant_tasks::evidence::from_thread(items, thread, &result.binding)
        .is_ok_and(|seen| seen.checks.contains(&row.check.seen))
}

/// Whether the folder at `root` is another one than the one that the result was first looked at in (`was`): a Worktree that was taken away and made again at the same path holds the files of another
/// task, and its path says nothing of that. Where nothing was kept of the first, or the disk does not tell this one, nothing is claimed.
fn remade(was: Option<WorktreeId>, root: Option<&Path>) -> bool {
    matches!((was, root.and_then(WorktreeId::of)), (Some(was), Some(now)) if was != now)
}

/// The answer of the allowances as it was given, which is no: a line that is held back is made from it, so that no file and no disk is asked for it on the thread that draws.
struct Shut(String);

impl Reach for Shut {
    fn still(&self, _task: &crate::assistant_tasks::record::Operation) -> Result<(), String> {
        Err(self.0.clone())
    }
}

fn same_round(saved: Option<u32>, round: u32) -> bool {
    saved == Some(round)
}

// A stale snapshot cannot certify today's files. Preserve the observed
// outcomes separately, including failures and checks that never started.
fn saved_checks(checks: Tally, same_files: bool) -> String {
    let current = check_counts(checks.for_files(same_files));
    if same_files || checks.counted() == 0 {
        return current;
    }
    format!("{} · {} · {}", current, tr!("When the task ended"), check_counts(checks))
}

fn check_counts(checks: Tally) -> String {
    let mut parts: Vec<String> = Vec::new();
    if checks.failed > 0 {
        parts.push(tr_n!(checks.failed, "{n} check failed", "{n} checks failed").to_string());
    }
    if checks.passed > 0 {
        parts.push(tr_n!(checks.passed, "{n} check passed", "{n} checks passed").to_string());
    }
    if checks.stale > 0 {
        parts.push(tr_n!(checks.stale, "{n} stale or unverified check", "{n} stale or unverified checks").to_string());
    }
    if checks.skipped > 0 {
        parts.push(tr_n!(checks.skipped, "{n} check skipped", "{n} checks skipped").to_string());
    }
    if checks.not_run > 0 {
        parts.push(tr_n!(checks.not_run, "{n} check not run", "{n} checks not run").to_string());
    }
    if checks.unknown > 0 {
        parts.push(tr_n!(checks.unknown, "{n} check with no result told", "{n} checks with no result told").to_string());
    }
    if parts.is_empty() {
        return tr!("No checks recorded").to_string();
    }
    parts.join(" · ")
}

use crate::assistant_tasks::evidence::saved::{Proof, identity, saved_paths};

/// A later round may reuse the same session and command names.
/// Without its user turn the previous calls cannot prove anything about it.
fn result_calls(log: &chat::ChatLog, round: u32) -> Option<Vec<chat::Item>> {
    let at = log.turn_start().min(log.items.len());
    if round > 0 && at == 0 {
        return None;
    }
    Some(calls_since(log, at))
}

fn permitted(people: &People, task: &crate::assistant_tasks::record::Operation) -> bool {
    permitted_for(people, task, false)
}

fn report_binding(ended: Option<crate::assistants::binding::Ended>, history: bool) -> bool {
    ended.is_none() || history && matches!(ended, Some(crate::assistants::binding::Ended::Closed))
}

// Closing a conversation retires its live route. A completed report remains readable
// by the same assistant identity while its original grant still holds.
fn permitted_for(people: &People, task: &crate::assistant_tasks::record::Operation, history: bool) -> bool {
    if !task.host.is_empty() || task.caller.host != task.host || people.still(task).is_err() {
        return false;
    }
    let people = people.read();
    if task.access == Access::Edit && (!task.account.is_empty()
        || !people.get(&task.owner).is_some_and(|one| crate::assistant_tasks::recover::current_agents(task, one))) {
        return false;
    }
    let Some(id) = &task.caller.binding else { return true };
    people.get(&task.owner).is_some_and(|one| one.bindings.iter().any(|binding| {
        binding.id == *id && report_binding(binding.retired.map(|r| r.why), history) && binding.project == task.project && binding.who.host == task.caller.host
            && binding.who.agent == task.caller.agent && binding.who.account == task.account
            && binding.conversation.as_deref() == Some(task.caller.thread.as_str())
    }))
}

fn scoped_path(place: &Place) -> impl Fn(&str) -> bool + '_ {
    let root = Path::new(&place.path);
    let cwd = Path::new(&place.cwd);
    let agreed = crate::assistant_tasks::evidence::Agreed::of(place);
    move |name: &str| {
        scope::attributable(root, cwd, name) && crate::report::redact(name) == name
            && !saved_paths(&place.path, agreed.as_ref(), std::iter::once(name)).is_empty()
    }
}

fn review_paths(task: &Operation, result: &Assessment) -> Vec<String> {
    let Some(place) = task.place.as_ref() else { return Vec::new() };
    let safe = scoped_path(place);
    result.details.files.rows.iter().filter_map(|row| {
        let change = &row.change;
        if !safe(&change.path) {
            return None;
        }
        let name = match &change.was {
            Some(old) if safe(old) => format!("{old} → {}", change.path),
            Some(_) => return None,
            None => change.path.clone(),
        };
        Some(match (change.added, change.removed) {
            (Some(added), Some(removed)) => format!("+{added} −{removed}  {name}"),
            _ => name,
        })
    }).collect()
}

// A review is local feedback on one completed edit. It grants no permission
// to run another turn or apply a patch. Reobserve on the worker at the press.
fn reviewable(task: &Operation, proof: &Proof, result: &Assessment, shown: usize) -> bool {
    task.access == Access::Edit && task.outcome == Some(crate::assistant_tasks::phase::Outcome::Done)
        && task.is_settled() && task.stopping.is_none() && task.tree.is_some()
        && task.tree == WorktreeId::of_task(task) && proof.files > 0 && shown == proof.files
        && proof.paths.len() == shown && proof.matches(result) && result.summary.files.odd == 0
        && result.details.files.rows.iter().all(|row| row.change.form == crate::assistant_tasks::evidence::Form::Text)
        && result.details.files.rows.iter().map(|row| &row.change.path).eq(proof.paths.iter())
        && crate::assistant_tasks::checkout::review_source(task).is_ok()
}

pub(super) fn record_review(stores: &Stores, task: &Operation, approve: bool) -> bool {
    decide(stores, task, Some(approve), None)
}

pub(super) struct Destination<'a> {
    project: &'a Path,
    worker: &'a Path,
    branch: &'a str,
    base: &'a str,
    paths: Vec<String>,
}

impl Destination<'_> {
    fn target(&self) -> return_edits::Target<'_> {
        return_edits::Target { project: self.project, worker: self.worker, branch: self.branch, base: self.base, paths: &self.paths }
    }

    #[cfg(test)]
    pub(super) fn plan(&self) -> Option<return_edits::Plan> {
        self.target().plan()
    }
}

pub(super) fn destination<'a>(task: &'a Operation, proof: &Proof, result: &Assessment) -> Option<Destination<'a>> {
    let place = task.place.as_ref()?;
    if !belongs(task, place) {
        return None;
    }
    let paths = result.transfer_paths(task, proof, scoped_path(place))?;
    let worker = Path::new(&place.path);
    let mut project = Path::new(&task.folder);
    if !project.is_absolute() || !worker.is_absolute() {
        return None;
    }
    for _ in Path::new(&place.cwd).strip_prefix(worker).ok()?.components() {
        project = project.parent()?;
    }
    let branch = place.from.split(' ').next()?;
    (return_edits::origin(project, &place.from, &place.commit)?.as_str() == branch).then_some(Destination {
        project, worker, branch, base: &place.commit, paths,
    })
}

#[derive(Clone, PartialEq)]
struct Conflict {
    name: String,
    project: PathBuf,
    before: String,
    after: String,
    head: String,
}

// Only ordinary text files can be replaced. A link, a staged edit, a missing
// file or a changed checkout still needs manual review.
fn plain(root: &Path, name: &str) -> Option<(PathBuf, String)> {
    let mut path = crate::os_fs::canonicalize(root).ok()?;
    for part in Path::new(name).components() {
        let std::path::Component::Normal(part) = part else { return None };
        path.push(part);
        let meta = path.symlink_metadata().ok()?;
        if meta.is_symlink() || meta.is_dir() && path.join(".git").symlink_metadata().is_ok() { return None }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 { return None }
        }
    }
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 1024 * 1024 || meta.permissions().readonly() { return None }
    let text = std::fs::read_to_string(&path).ok()?;
    (!text.contains('\0')).then_some((path, text))
}

impl Destination<'_> {
    fn conflict(&self, name: &str) -> Option<Conflict> {
        self.target().conflict_preview(name)?;
        let git = crate::disk::git()?;
        let read = |args: &[&str]| {
            let ran = crate::gitops::run(&git, self.project, args, &[], None, Duration::from_secs(5)).ok()?;
            (ran.ok() && !ran.cut).then(|| ran.out())
        };
        let head = crate::gitops::head_oid(self.project).ok()?;
        let index = read(&["--no-optional-locks", "--literal-pathspecs", "ls-files", "-v", "--stage", "-z", "--", name])?;
        if !index.starts_with("H 100") || !index.ends_with(&format!(" 0\t{name}\0")) || index.matches('\0').count() != 1 { return None }
        read(&["--no-optional-locks", "--literal-pathspecs", "diff", "--cached", "--quiet", "--no-ext-diff", &head, "--", name])?;
        let (project, before) = plain(self.project, name)?;
        let (_, after) = plain(self.worker, name)?;
        (before != after).then(|| Conflict { name: name.into(), project, before, after, head })
    }
}

impl Conflict {
    fn diff(&self) -> Vec<String> {
        let old = self.before.split_inclusive('\n').collect::<Vec<_>>();
        let new = self.after.split_inclusive('\n').collect::<Vec<_>>();
        let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let end = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(a, b)| a == b).count();
        let mut lines = vec![format!("{} · {}", self.name, start + 1)];
        for (sign, rows) in [("-", &old[start..old.len()-end]), ("+", &new[start..new.len()-end])] {
            for line in rows.iter().take(12) {
                lines.push(format!("{sign} {}", crate::graphemes::head(&crate::report::redact(line.trim_end_matches(['\r', '\n'])), 180)));
            }
            if rows.len() > 12 { lines.push("…".into()); }
        }
        lines
    }

    fn take(&self, stores: &Stores, task: &Operation) -> bool {
        let Some(proof) = Proof::read(task) else { return false };
        if proof.reviewed(task) != Some(true) || proof.returned(task) { return false }
        let current = || {
            if !permitted_for(&stores.people, task, true) || stores.tasks.read().get(&task.id) != Some(task) { return false }
            let facts = Told { folder: task.tree, ..Told::default() };
            let result = assess(task, stores.tasks.now(), &stores.people, &ProjectTree(task), &facts);
            reviewable(task, &proof, &result, review_paths(task, &result).len())
                && destination(task, &proof, &result).and_then(|d| d.conflict(&self.name)).as_ref() == Some(self)
        };
        if !current() { return false }
        let Ok(meta) = self.project.symlink_metadata() else { return false };
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            crate::atomic_file::Mode::Exact(meta.permissions().mode() & 0o777)
        };
        #[cfg(windows)]
        let mode = crate::atomic_file::Mode::Usual;
        // A single resolution never records the entire proposal as applied.
        crate::atomic_file::write_checked(&self.project, self.after.as_bytes(), mode, |path| {
            if path == self.project && current() && path.symlink_metadata()?.permissions() == meta.permissions()
                && std::fs::read(path)? == self.before.as_bytes() { Ok(()) }
            else { Err(std::io::ErrorKind::InvalidData.into()) }
        }).is_ok()
    }
}

pub(super) fn decide(stores: &Stores, task: &Operation, decision: Option<bool>, expected: Option<&str>) -> bool {
    if !permitted_for(&stores.people, task, true) || stores.tasks.read().get(&task.id) != Some(task) {
        return false;
    }
    let Some(proof) = Proof::read(task) else { return false };
    let facts = Told { folder: task.tree, ..Told::default() };
    let result = assess(task, stores.tasks.now(), &stores.people, &ProjectTree(task), &facts);
    if !reviewable(task, &proof, &result, review_paths(task, &result).len()) || proof.returned(task)
        || !permitted_for(&stores.people, task, true) {
        return false;
    }
    if let Some(approve) = decision {
        return proof.record_review(&stores.tasks, task, &stores.people, approve);
    }
    let Some(batch) = destination(task, &proof, &result) else { return false };
    let Some(expected) = expected else { return false };
    proof.return_once(&stores.tasks, task, &stores.people, || {
        batch.target().apply(expected, || {
            let fresh = assess(task, stores.tasks.now(), &stores.people, &ProjectTree(task), &facts);
            permitted_for(&stores.people, task, true) && WorktreeId::of_task(task) == task.tree
                && destination(task, &proof, &fresh).is_some_and(|now| now.paths == batch.paths)
        })
    })
}

/// A stored count describes the completed round. The detailed view checks
/// the snapshot again before offering any names from the Worktree.
fn recorded_result(task: &Operation) -> Option<String> {
    let report = task.report.as_ref()?;
    let (_, said) = row_words(report.kind, &report.text, report.cut);
    if report.kind != ReportKind::Result {
        return Some(said);
    }
    let Some(proof) = Proof::read(task) else {
        return Some(format!("{} · {}\n{said}", tr!("Changes unverified"), tr!("No checks recorded")));
    };
    let checks = check_counts(proof.checks);
    let changes = receipt::changes(task, &proof, false);
    let mut line = format!("{} · {changes} · {checks}", tr!("When the task ended"));
    if proof.returned(task) {
        line.push_str(&format!("\n{} · {}", tr!("Earlier result"), tr!("Applied to Project")));
    }
    Some(format!("{line}\n{said}"))
}

impl Workspace {
    pub(in crate::workspace) fn home_report(&self, task: &crate::assistant_tasks::record::Operation) -> Option<String> {
        identity(task)?;
        permitted_for(&self.delegate.stores.people, task, true).then_some(())?;
        recorded_result(task)
    }

    /// Links and observations must use the same provider, session and turn.
    fn report_thread(&self, child: PaneId, task: &Operation, output: Option<&str>, cx: &gpui_kit::App) -> Option<(String, Vec<chat::Item>)> {
        let pane = self.panes.get(&child)?;
        let terminal = pane.terminal.read(cx);
        if self.assistant_waits_for_tie(child) || !Self::assistant_agent_matches(terminal, &task.executor.agent) {
            return None;
        }
        let log = terminal.chat()?;
        let session = terminal.session()?;
        if session != task.child.as_ref()?.native.as_str() {
            // Assessment distinguishes a recycled pane from a missing one.
            // Supply only its identity. Never copy foreign calls or resolve a link.
            return output.is_none().then(|| (session.to_owned(), Vec::new()));
        }
        if log.working.is_some() || log.asked().is_some()
            || task.tree.is_some() && task.place.as_ref().is_none_or(|place| Path::new(&log.cwd) != Path::new(&place.cwd))
        {
            return None;
        }
        if let Some(call) = output && !unique_call(&log.items, call) {
            return None;
        }
        Some((session.to_owned(), result_calls(log, task.round)?))
    }

    /// Capture the last turn even if the caller has already been closed.
    pub(super) fn delegate_capture(&self, link: &Link, cx: &gpui_kit::App) -> Option<Capture> {
        let stores = &self.delegate.stores;
        let book = stores.tasks.read();
        let task = book.child_of_thread(&link.host, &link.agent, &link.thread)?;
        if !link.host.is_empty() || !task.account.is_empty() || !permitted(&stores.people, task) {
            return None;
        }
        let pane = self.delegate_pane_of(&link.thread, &link.agent, cx)?;
        let terminal = self.panes.get(&pane)?.terminal.read(cx);
        if self.assistant_waits_for_tie(pane) || !Self::assistant_agent_matches(terminal, &task.executor.agent) {
            return None;
        }
        let log = terminal.chat()?;
        if log.working.is_some() || log.asked().is_some() || terminal.session()? != task.child.as_ref()?.native.as_str() {
            return None;
        }
        let calls = result_calls(log, task.round)?;
        Some(Capture { launch: launch_key(task)?, cwd: log.cwd.clone(), calls })
    }

    pub(in crate::workspace) fn delegate_saved_result(&mut self, pane: PaneId, task: crate::assistant_tasks::record::Operation, cx: &mut Context<Self>) {
        if !permitted_for(&self.delegate.stores.people, &task, true) {
            self.say_here(tr!("The assistant may not be used in that folder now").to_string(), true, cx);
            return;
        }
        let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.clone()) else { return };
        let ticket = chat.update(cx, |chat, cx| chat.begin_proof(cx));
        let workspace = cx.entity().downgrade();
        let stores = self.delegate.stores.clone();
        let original = task.clone();
        cx.spawn(async move |this, cx| {
            let details = cx.background_executor().spawn(async move {
                identity(&task)?;
                permitted_for(&stores.people, &task, true).then_some(())?;
                let report = task.report.as_ref()?;
                let (_, said) = row_words(report.kind, &report.text, report.cut);
                let Some(proof) = Proof::read(&task) else {
                    return Some((vec![saved_checks(Tally::default(), false), tr!("Changes unverified").to_string(), said], false, None, false, None));
                };
                // A read-only task never had a private checkout to revalidate.
                // Its recorded checks are historical and confer no review actions.
                if receipt::shared(&task) {
                    let lines = vec![saved_checks(proof.checks, false), receipt::changes(&task, &proof, false), said];
                    return Some((lines, false, None, false, None));
                }
                let facts = Told { folder: task.tree, ..Told::default() };
                let result = assess(&task, stores.tasks.now(), &stores.people, &ProjectTree(&task), &facts);
                if result.summary.gaps.contains(&Gap::Withheld) {
                    return None;
                }
                let original_tree = task.tree.is_some() && WorktreeId::of_task(&task) == task.tree;
                let same = original_tree && proof.matches(&result);
                let files = proof.files;
                let mut lines = vec![saved_checks(proof.checks, same), receipt::changes(&task, &proof, !same)];
                // A missing checkout prevents a live comparison. Keep the
                // historical count, without exposing saved names or actions.
                match &result.summary.standing {
                    Standing::Unavailable { .. } => lines.push(tr!("Changed files unavailable").to_string()),
                    Standing::Unproven if proof.has_snapshot() => lines.push(tr!("Changes unverified").to_string()),
                    _ => {}
                }
                lines.push(said);
                let paths = review_paths(&task, &result);
                if files != proof.paths.len() || proof.partial || paths.len() != result.summary.files.files
                    || result.summary.gaps.contains(&Gap::Partly) {
                    lines.push(tr!("Changes unverified").to_string());
                }
                let can_review = !proof.returned(&task) && same && reviewable(&task, &proof, &result, paths.len());
                if !can_review && !proof.returned(&task) && let Err(why) = crate::assistant_tasks::checkout::review_source(&task) {
                    lines.push(why);
                }
                if can_review {
                    if proof.checks.failed > 0 {
                        lines.push(tr!("Inspect failed checks in the task Thread before applying.").to_string());
                    } else if proof.checks.passed == 0 {
                        lines.push(tr!("Verify the Worktree before applying. No passing check was recorded for these changes.").to_string());
                    } else if !crate::assistant_tasks::report::checks_complete(proof.checks) {
                        lines.push(tr!("Some checks are incomplete or out of date. Review them before applying.").to_string());
                    }
                }
                if same {
                    lines.extend(paths);
                } else if original_tree && proof.has_snapshot() && !proof.partial
                    && let Standing::Stale { causes } = &result.summary.standing
                    && !causes.iter().any(|cause| matches!(cause, crate::assistant_tasks::evidence::Cause::Other { .. }))
                {
                    lines.push(tr!("The Worktree changed after review. Compare the current diff and request a fresh result before applying.").to_string());
                    lines.push(tr!("Current Worktree changes").to_string());
                    lines.extend(paths);
                }
                if original_tree && let Some(place) = &task.place
                    && matches!(place.commit.len(), 40 | 64) && place.commit.bytes().all(|byte| byte.is_ascii_hexdigit())
                {
                    lines.push(tr_f!("Worktree base · {revision}", revision = place.commit.as_str()));
                }
                if original_tree && let Some(revision) = result.summary.revision.as_deref()
                    && matches!(revision.len(), 40 | 64) && revision.bytes().all(|byte| byte.is_ascii_hexdigit())
                {
                    lines.push(tr_f!("Worktree HEAD · {revision}", revision = revision));
                }
                if (can_review || !same) && let Some(approved) = proof.reviewed(&task) {
                    let decision = if approved { tr!("Review approved").to_string() } else { tr!("Review declined").to_string() };
                    lines.push(if can_review { decision } else { format!("{} · {decision}", tr!("Earlier result")) });
                }
                let mut patch = None;
                let mut conflict = None;
                if proof.returned(&task) {
                    let applied = tr!("Applied to Project");
                    lines.push(if same { applied.to_string() } else { format!("{} · {applied}", tr!("Earlier result")) });
                } else if can_review && proof.reviewed(&task) == Some(true) {
                    if let Some(place) = &task.place {
                        let origin = crate::report::redact(&place.from);
                        lines.push(tr_f!("Project · {origin}", origin = origin));
                    }
                    let batch = destination(&task, &proof, &result);
                    let target = batch.as_ref().map(Destination::target);
                    match target.as_ref().ok_or(None).and_then(|target| target.review()) {
                        Ok(plan) => {
                            if plan.present() {
                                lines.push(tr!("The Project already contains these changes.").to_string());
                            }
                            lines.extend(plan.preview.iter().map(|line| crate::report::redact(line)));
                            patch = Some(plan.fingerprint);
                        }
                        Err(Some(path)) => {
                            if let Some(batch) = batch.as_ref() {
                                let mut names = vec![path.to_string()];
                                for name in batch.paths.iter().filter(|name| name.as_str() != path) {
                                    let single = return_edits::Target { paths: std::slice::from_ref(name), ..batch.target() };
                                    if matches!(single.review(), Err(Some(_))) { names.push(name.clone()); }
                                }
                                lines.push(tr!("Conflicting files").to_string());
                                lines.extend(names.iter().map(|name| crate::report::redact(name)));
                                conflict = Some((names, batch.conflict(path)));
                            }
                            let preview = target.as_ref().and_then(|target| target.conflict_preview(path));
                            let path = crate::report::redact(path);
                            lines.push(tr_f!("Check {path} in both folders for local or staged edits, links and file permissions, then refresh.", path = path));
                            if let Some(preview) = preview {
                                lines.push(tr!("Worktree changes since the original commit").to_string());
                                lines.extend(preview.iter().map(|line| crate::report::redact(line)));
                            }
                        }
                        Err(None) => {
                            lines.push(tr!("Check the original branch, commit and local edits, then refresh. Files stay in the Worktree.").to_string());
                        }
                    }
                } else if can_review && proof.reviewed(&task) == Some(false) {
                    lines.push(tr!("Your decision is saved with the task. Files stay in the Worktree.").to_string());
                } else if can_review {
                    lines.push(tr!("Decline to discard the proposal. Files stay in the Worktree.").to_string());
                }
                Some((lines, can_review, patch, same && !proof.partial && !proof.paths.is_empty(), conflict))
            }).await;
            let _ = this.update(cx, |this, cx| {
                let here = this.tabs.get(this.active).is_some_and(|tab| tab.focused == pane)
                    && this.space_tie(pane, cx).is_some_and(|tie| tie.assistant == original.owner && tie.project == original.project
                        && tie.host == original.host && tie.agent == original.caller.agent && tie.account == original.account);
                let tasks = this.delegate.stores.tasks.read();
                let valid = here && identity(&original).is_some() && tasks.get(&original.id).is_some_and(|now| now == &original
                    && permitted_for(&this.delegate.stores.people, now, true));
                let (lines, can_review, patch, files, conflict) = details.filter(|_| valid)
                    .unwrap_or_else(|| (vec![tr!("That task is not there any more").to_string()], false, None, false, None));
                let key = original.id.as_str().to_string();
                let stamp = valid.then(|| identity(&original)).flatten();
                let title = if valid { crate::report::redact(&original.title) } else { String::new() };
                let rereads = this.assistants.rereads();
                let revision = this.delegate.task_revision.get();
                let review_window = workspace.clone();
                let shown = original.clone();
                let allowed = std::rc::Rc::new(move |cx: &gpui_kit::App| {
                    workspace.upgrade().is_some_and(|handle| {
                        let this = handle.read(cx);
                        this.assistants.rereads() == rereads && this.delegate.task_revision.get() == revision
                            && this.space_tie(pane, cx).is_some_and(|tie| tie.assistant == original.owner && tie.project == original.project
                                && tie.host == original.host && tie.agent == original.caller.agent && tie.account == original.account)
                    })
                });
                let can_apply = patch.is_some();
                let take = conflict.as_ref().and_then(|(_, file)| file.clone());
                let review = can_review.then(|| {
                    let allowed = allowed.clone();
                    std::rc::Rc::new(move |approve: Option<bool>, cx: &mut gpui_kit::App| {
                        if !allowed(cx) {
                            return;
                        }
                        let resolution = take.clone();
                        let Some(handle) = review_window.upgrade() else { return };
                        handle.update(cx, |view, cx| {
                            if !view.tabs.get(view.active).is_some_and(|tab| tab.focused == pane) {
                                return;
                            }
                            let stores = view.delegate.stores.clone();
                            let task = shown.clone();
                            let receipt = shown.clone();
                            let expected = patch.clone();
                            cx.spawn(async move |this, cx| {
                                let saved = cx.background_executor().spawn(async move {
                                    match approve {
                                        Some(value) => record_review(&stores, &task, value),
                                        None if resolution.is_some() => resolution.is_some_and(|file| file.take(&stores, &task)),
                                        None => decide(&stores, &task, None, expected.as_deref()),
                                    }
                                }).await;
                                let _ = this.update(cx, |view, cx| {
                                    if !view.tabs.get(view.active).is_some_and(|tab| tab.focused == pane) {
                                        return;
                                    }
                                    if !saved {
                                        if approve.is_none() {
                                            view.say_here(tr!("Compare the Project with the Worktree before retrying. Check for .cursio-* backups next to edited files, then refresh.").to_string(), true, cx);
                                        } else {
                                            view.say_here(tr!("Review could not be saved. Refresh the result and try again.").to_string(), true, cx);
                                        }
                                        if approve.is_some() { return }
                                    }
                                    let task = view.delegate.stores.tasks.read().get(&receipt.id).cloned();
                                    if let Some(task) = task.filter(|now| identity(now) == identity(&receipt))
                                        && view.space_tie(pane, cx).is_some_and(|tie| tie.assistant == task.owner && tie.project == task.project
                                            && tie.host == task.host && tie.agent == task.caller.agent && tie.account == task.account)
                                    {
                                        view.delegate_saved_result(pane, task, cx);
                                    }
                                });
                            }).detach();
                        });
                    }) as std::rc::Rc<dyn Fn(Option<bool>, &mut gpui_kit::App)>
                });
                chat.update(cx, |chat, cx| {
                    chat.finish_proof(ticket, key, stamp, title, lines, files, allowed, review.map(|act| (can_apply, act)), cx);
                    if let Some((names, file)) = conflict {
                        chat.show_conflicts(ticket, names, file.map(|file| file.diff()));
                    }
                });
            });
        }).detach();
    }

    /// What the Thread at `parent` is told of the results that were told to it: nothing where none was looked at.
    pub(in crate::workspace) fn delegate_evidences(&self, parent: PaneId) -> Rc<Evidences> {
        self.delegate.evidence.told.get(&parent).cloned().unwrap_or_default()
    }

    /// The result of the task `task` was told in the Thread `parent` as the row that said `said`, and the helper that did it has the Thread `child`: the task is looked at, off the thread that draws.
    /// A helper that has no pane here is looked at by no one: its Thread is where the checks are read, and a Worktree alone does not say which task it was for.
    pub(super) fn delegate_note_result(&mut self, parent: PaneId, child: PaneId, task: &OperationId, said: &str, cx: &mut Context<Self>) {
        let held = self.delegate.stores.tasks.read().get(task).map(|held| (held.report.clone(), held.tree, held.round));
        let Some((Some(report), tree, round)) = held else { return };
        if child == 0 {
            return;
        }
        let looked = &mut self.delegate.evidence;
        looked.count += 1;
        let order = looked.count;
        // A follow-up can have exactly the same text. Retire the old
        // projection before the asynchronous look at its replacement.
        if looked.rows.get(&(parent, child)).is_some_and(|row| row.task != *task || row.round != round || row.said != said)
            && let Some(lines) = looked.told.get_mut(&parent)
        {
            Rc::make_mut(lines).by_pane.remove(&child);
        }
        looked.rows.insert((parent, child), Row { task: task.clone(), round, said: said.to_string(), order });
        // Another result for the same task is the answer to a follow-up, after the helper worked on: it stands from its own first look and not from where the round before it stood, which the helper was
        // asked to move on from. The same result told again (the Thread of the assistant came back from its history and tells its rows) is not another: it keeps what it was seen to stand on, so that a
        // result that is out of date is not made current by being told once more.
        if looked.reported.get(task.as_str()) != Some(&report) || looked.rounds.get(task.as_str()).is_some_and(|old| *old != round) {
            looked.saved.forget(task);
            looked.ledger.forget(task);
            looked.base.remove(task.as_str());
            looked.folders.remove(task.as_str());
            // The folder that the Worktree was when the task ended, where its record kept it, is the one that every look and every press is held to from the start: a result that this window gets to
            // only after Cursio started again, or long after it was written, is not read from whatever was made at the place of the Worktree meanwhile.
            if let Some(tree) = tree {
                looked.folders.insert(task.as_str().to_string(), tree);
            }
            looked.reported.insert(task.as_str().to_string(), report);
        }
        looked.rounds.insert(task.as_str().to_string(), round);
        looked.trim();
        self.delegate_look_at(parent, child, cx);
    }

    /// Asks for a look at the task of the row of the helper `child` in the Thread `parent`: what the window holds is gathered here, and git is read in the background.
    fn delegate_look_at(&mut self, parent: PaneId, child: PaneId, cx: &mut Context<Self>) {
        let Some(row) = self.delegate.evidence.rows.get(&(parent, child)) else { return };
        let task_id = row.task.clone();
        let Some(task) = self.delegate.stores.tasks.read().get(&task_id).cloned() else { return };
        let Some(sent) = self.delegate.evidence.reported.get(task_id.as_str()) else { return };
        let Some(report) = task.report.as_ref() else { return };
        // A corrected timestamp is a reason to check the original Worktree again.
        // Never reuse the previous verdict merely because the timestamp changed.
        if task.round != row.round || sent.link != report.link || sent.kind != report.kind
            || sent.text != report.text || sent.cut != report.cut {
            return;
        }
        let Some(origin) = identity(&task) else { return };
        if let Some((held, words)) = self.delegate_refused(&task_id) {
            // Denial needs no Git read and supersedes any pending observation.
            let said = row.said.clone();
            self.delegate.evidence.asked.remove(&(parent, child));
            let hidden = assess(&held, self.delegate.stores.tasks.now(), &Shut(words), &GitWitness::default(), &Told::default());
            self.delegate_put_line(parent, child, said, hidden, cx);
            return;
        }
        if self.delegate_parent_of(&task.caller, cx) != Some(parent) {
            return;
        }
        // The Thread that is in the pane of the helper now: its conversation, and what it holds of the calls. Whether it is the one that did the task is for the look to say.
        let thread = self.report_thread(child, &task, None, cx);
        let kept = self.delegate.evidence.base.get(task_id.as_str()).cloned();
        let round = task.round;
        let tasks = self.delegate.stores.tasks.clone();
        let was = self.delegate.evidence.folders.get(task_id.as_str()).copied();
        let (now, reach) = (self.delegate.stores.tasks.now(), self.delegate.stores.people.clone());
        let looked = &mut self.delegate.evidence;
        looked.count += 1;
        let ticket = looked.count;
        looked.asked.insert((parent, child), ticket);
        cx.spawn(async move |this, cx| {
            let (result, root, folder) = cx
                .background_executor()
                .spawn(async move {
                    let facts = Told { thread: thread.as_ref().map(|(name, items)| (name.as_str(), items.as_slice())), kept: kept.as_ref(), folder: was, ..Told::default() };
                    let mut result = if permitted(&reach, &task) {
                        assess(&task, now, &reach, &ProjectTree(&task), &facts)
                    } else {
                        let denied = Shut(tr!("The assistant may not be used in that folder now").to_string());
                        assess(&task, now, &denied, &GitWitness::default(), &Told::default())
                    };
                    // A reopened Worktree can already contain later edits. Never turn
                    // that look into a missing completion snapshot or a review grant.
                    if !receipt::shared(&task) {
                        result.restore_counts(&task);
                    } else if let Some(proof) = Proof::read(&task) {
                        let summary = &mut result.summary;
                        if let Some(checks) = receipt::shared_counts(&summary.standing, &summary.gaps, proof.checks) {
                            summary.checks = checks;
                            summary.gaps.retain(|gap| *gap != Gap::NoChecks);
                        }
                    } else if let Some(proof) = Proof::collect(&task, &result).filter(|_| permitted(&reach, &task))
                    {
                        proof.save(&tasks, &task, &reach);
                    }
                    // Where the folder really is at this look, and which folder it is, asked here and not at a press: the press compares with them.
                    let root = Some(result.binding.path.as_str()).filter(|_| !result.summary.gaps.contains(&Gap::Withheld)).filter(|path| !path.is_empty()).and_then(|path| crate::os_fs::canonical(Path::new(path)).ok());
                    let folder = root.as_deref().and_then(WorktreeId::of);
                    (result, root, folder)
                })
                .await;
            let _ = this.update(cx, |this, cx| this.delegate_looked(parent, child, ticket, round, origin, (result, root, folder), cx));
        })
        .detach();
    }

    /// A look came back, with the folder of the Worktree as it was found. It is let go of when the row is gone, when another look was asked for the row after it, or when it is not of the task that the
    /// row was told for. Otherwise it is taken in, and the Thread is told only when that changes what it was told.
    fn delegate_looked(&mut self, parent: PaneId, child: PaneId, ticket: u64, round: u32, origin: String, (result, root, folder): (Assessment, Option<PathBuf>, Option<WorktreeId>), cx: &mut Context<Self>) {
        let looked = &self.delegate.evidence;
        if looked.asked.get(&(parent, child)) != Some(&ticket) {
            return;
        }
        let Some((task, said)) = looked.rows.get(&(parent, child)).map(|row| (row.task.clone(), row.said.clone())) else { return };
        let book = self.delegate.stores.tasks.read();
        let Some(current) = book.get(&task) else { return };
        if result.binding.task != task || current.round != round || identity(current).as_ref() != Some(&origin) {
            return;
        }
        // A missing tie forbids publishing. It can also be the result of
        // revocation, so recheck existing lines for withdrawal before returning.
        if self.delegate_parent_of(&current.caller, cx) != Some(parent) {
            self.delegate_hold_lines(cx);
            return;
        }
        // The look was made under the answer of its own moment, and the allowances may have said no since (the assistant was put away while git was read): what it read is not put under the row then. Where
        // it was the first look it is still where the result stood when it came, which holds no file name and no text of a file, and is kept as it was.
        let stamp = result.stamp.clone();
        let result = match self.delegate_refused(&task) {
            Some((held, words)) if !result.summary.gaps.contains(&Gap::Withheld) => assess(&held, result.at, &Shut(words), &GitWitness::default(), &Told::default()),
            _ => result,
        };
        let looked = &mut self.delegate.evidence;
        if let Some(stamp) = &stamp {
            looked.base.entry(task.as_str().to_string()).or_insert_with(|| stamp.clone());
        }
        // The folder that stood at the place of the Worktree when the result was first looked at is the one that every later look and every press is held to: it is kept once, and a folder that was made
        // again at the same path does not take its place.
        if let Some(folder) = folder {
            looked.folders.entry(task.as_str().to_string()).or_insert(folder);
        }
        // The folder of the latest look is the one that a press is held to, whether or not this look said anything new.
        match root {
            Some(root) => looked.roots.insert(task.as_str().to_string(), root),
            None => looked.roots.remove(task.as_str()),
        };
        if matches!(result.summary.standing, Standing::Current)
            && !result.summary.gaps.contains(&Gap::Withheld)
            && !result.summary.gaps.contains(&Gap::NoThread)
            && !result.summary.gaps.iter().any(|gap| matches!(gap, Gap::ThreadMismatch { .. }))
            && looked.saved.get(&task).is_none_or(|old| old.summary.checks == Tally::default())
        {
            looked.saved.take(result.clone());
        }
        let taken = looked.ledger.take(result);
        if taken == Taken::Same && looked.shows(parent, child, &said) {
            return;
        }
        let Some(held) = looked.ledger.get(&task) else { return };
        let mut told = looked.told.get(&parent).map(|told| (**told).clone()).unwrap_or_default();
        told.by_pane.insert(child, Evidenced { key: task.report_key(round), said, result: Rc::new(held.clone()) });
        looked.told.insert(parent, Rc::new(told));
        if let Some(chat) = self.panes.get(&parent).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.evidence_changed(child, cx));
        }
        cx.notify();
    }

    /// Why the assistant that answers for the task `task` may not be used in the folder of the task now, in the words of the allowances, with the record that they were asked about: none where it may be
    /// used, none for a task that another Computer runs (what is told of it is no file of this one), and none for a record that is not held any more.
    fn delegate_refused(&self, task: &OperationId) -> Option<(crate::assistant_tasks::record::Operation, String)> {
        let held = self.delegate.stores.tasks.read().get(task).cloned()?;
        if permitted(&self.delegate.stores.people, &held) {
            return None;
        }
        let words = self.delegate.stores.people.still(&held).err().unwrap_or_else(|| tr!("The assistant may not be used in that folder now").to_string());
        Some((held, words))
    }

    /// Puts `result` as the line under the row of the helper `child` in the Thread `parent` that said `said`, in the ledger and in what the Thread is told, and has the Thread draw it again.
    fn delegate_put_line(&mut self, parent: PaneId, child: PaneId, said: String, result: Assessment, cx: &mut Context<Self>) {
        let looked = &mut self.delegate.evidence;
        let Some(row) = looked.rows.get(&(parent, child)) else { return };
        if row.task != result.binding.task {
            return;
        }
        let key = row.task.report_key(row.round);
        looked.ledger.take(result.clone());
        let mut told = looked.told.get(&parent).map(|told| (**told).clone()).unwrap_or_default();
        told.by_pane.insert(child, Evidenced { key, said, result: Rc::new(result) });
        looked.told.insert(parent, Rc::new(told));
        if let Some(chat) = self.panes.get(&parent).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.evidence_changed(child, cx));
        }
        cx.notify();
    }

    /// The allowances changed (an assistant was put away or brought back, or a Project was taken back or allowed again): each line that stands under a result is held to them as they say it now. A line of a
    /// task that the assistant may not be used for is made again with the answer of the allowances, and nothing is read: the files and the checks that it showed go, and the line says that it is held back. A
    /// line that was held back and may be shown now is looked at anew, off the thread that draws, and never given back from before. What the first look kept of the result is not touched, so that a result
    /// that went stale while it was held back is told so when it comes back.
    pub(in crate::workspace) fn delegate_hold_lines(&mut self, cx: &mut Context<Self>) {
        let rows: Vec<((PaneId, PaneId), OperationId)> = self.delegate.evidence.rows.iter().map(|(key, row)| (*key, row.task.clone())).collect();
        let now = self.delegate.stores.tasks.now();
        for ((parent, child), task) in rows {
            let Some(shown) = self.delegate.evidence.told.get(&parent).and_then(|told| told.by_pane.get(&child)).cloned() else { continue };
            let held_back = shown.result.summary.gaps.contains(&Gap::Withheld);
            match self.delegate_refused(&task) {
                Some((held, words)) if !held_back => {
                    let result = assess(&held, now, &Shut(words), &GitWitness::default(), &Told::default());
                    self.delegate_put_line(parent, child, shown.said, result, cx);
                }
                None if held_back => self.delegate_look_at(parent, child, cx),
                _ => {}
            }
        }
    }

    /// The window read the file of the assistants again since the lines were last held to it (`Here::rereads` moved): another window or the command line wrote it, or this window did. The lines are held to the
    /// allowances as they stand then (`delegate_hold_lines`), after the frame that found it out and not in it, for that reads the allowances from the disk. Nothing is read or waited for here, no timer runs and
    /// nothing is asked where no result has a line: it follows the look that the list of the assistants takes at every frame, which is the only way that the file is found out to have been written. Where no frame
    /// draws the list the file is not looked at and nothing follows until one does; a press asks the allowances again either way.
    pub(in crate::workspace) fn delegate_follow_people(&self, cx: &mut Context<Self>) {
        let rereads = self.assistants.rereads();
        if self.delegate.evidence.heard.replace(rereads) == rereads || self.delegate.evidence.rows.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let _ = this.update(cx, |this, cx| this.delegate_hold_lines(cx));
        })
        .detach();
    }

    /// A press on the line under a result in the Thread `parent`: its details were opened (the task is looked at again, so that they say what is true now), or a file or a command of them was
    /// pressed (it is shown where it can be read). Only for a row that this window told in that Thread, and only for a place that the result of that row names.
    pub(in crate::workspace) fn delegate_evidence_act(&mut self, parent: PaneId, act: EvidenceAct, window: &mut Window, cx: &mut Context<Self>) {
        let (child, spot) = match act {
            EvidenceAct::Look(child) => {
                self.delegate_look_at(parent, child, cx);
                return;
            }
            EvidenceAct::Go { pane, spot } => (pane, spot),
        };
        // A page is a web address that a service named: nothing here opens an address.
        if matches!(spot, Spot::Page { .. }) {
            return;
        }
        let (bound, looked_at, was, task) = {
            let looked = &self.delegate.evidence;
            let Some(row) = looked.rows.get(&(parent, child)) else { return };
            if !looked.shows(parent, child, &row.said) {
                return;
            }
            let Some(result) = looked.ledger.get(&row.task) else { return };
            if !same_round(looked.rounds.get(row.task.as_str()).copied(), row.round) || !names(result, &spot) {
                return;
            }
            (result.binding.clone(), looked.roots.get(row.task.as_str()).cloned(), looked.folders.get(row.task.as_str()).copied(), row.task.clone())
        };
        // The person pressed in this Thread, so it is the pane that the way back from the place that the press leads to comes to, and its field has the keyboard when what was opened is put away. A press
        // that comes to nothing leaves the keyboard, and what was typed, where it was.
        self.focus_pane(parent, window, cx);
        // The details may have stood open while the assistant was put away or its Project was taken back, and a look is made under the answer of its own moment: what a press leads to (a file of the
        // Worktree, or the card of a command in the Thread that ran it) is given only while the assistant may still be used in the folder of the task, asked of the files and the disk again here as the look
        // asks it (`Reach`).
        let Some(held) = self.delegate.stores.tasks.read().get(&task).cloned() else { return };
        let allowed = {
            same_round(self.delegate.evidence.rounds.get(task.as_str()).copied(), held.round)
                && self.delegate.evidence.reported.get(task.as_str()) == held.report.as_ref()
                && self.delegate_parent_of(&held.caller, cx) == Some(parent)
                && crate::assistant_tasks::evidence::Binding::of(&held) == bound
                && permitted(&self.delegate.stores.people, &held)
        };
        if !allowed {
            self.say_here(tr!("The assistant may not be used in that folder now").to_string(), true, cx);
            return;
        }
        match spot {
            Spot::Diff { path, line } => {
                // The folder at the place of the Worktree is the one that was looked at, as the disk tells it and not by its path alone: a Worktree that was taken away and made again at the same path, between
                // the look and the press, holds the files of another task, and a file of the same name in it is not the one that the result names.
                let Some(place) = held.place.as_ref() else { return };
                if was.is_none() || remade(was, looked_at.as_deref()) || !belongs(&held, place) {
                    self.say_here(tr!("That file is not in its Worktree any more").to_string(), true, cx);
                    return;
                }
                self.delegate_show_file(place, looked_at.as_deref(), &path, line, window, cx)
            }
            Spot::Output { thread: said, call } => {
                // The card of a command is in the Thread that the task was begun in, and that Thread is the one in the pane of the helper: another is not where this command ran.
                let here = bound.thread == said && self.delegate_pane_of(&said, &held.executor.agent, cx) == Some(child);
                let chat = self.panes.get(&child).and_then(|pane| pane.chat.clone()).filter(|_| here);
                let Some(chat) = chat else {
                    self.say_here(tr!("The Thread that ran it is not open here").to_string(), true, cx);
                    return;
                };
                // Replays and follow-ups may recycle call ids in the same session.
                // Compare the observed check again before switching panes.
                let current = self.report_thread(child, &held, Some(&call), cx).is_some_and(|(thread, items)| {
                    self.delegate.evidence.ledger.get(&task).is_some_and(|result| {
                        current_output(result, &thread, &call, &items)
                    })
                });
                if !current {
                    self.say_here(tr!("That command is not in its Thread any more").to_string(), true, cx);
                    return;
                }
                if !self.reveal(child, window, cx) {
                    self.say_here(tr!("The Thread that ran it is not open here").to_string(), true, cx);
                    return;
                }
                if !chat.update(cx, |chat, cx| chat.show_call(&call, cx)) {
                    self.say_here(tr!("That command is not in its Thread any more").to_string(), true, cx);
                }
            }
            Spot::Page { .. } => {}
        }
    }

    /// Whether the assistant that answers for the task `task` may be used in the folder of the task now, as the files of the assistants and the disk say it at this moment (the answer of `Reach`, never
    /// one from before). A task that its record no longer holds is not one that a file is read for. A press on a line of a result asks it for a file and for a command, and the way back from the History of
    /// an assistant to the Thread of a task asks it too (`notes_open_place`).
    pub(in crate::workspace) fn delegate_may_read(&self, task: &OperationId) -> bool {
        let held = self.delegate.stores.tasks.read().get(task).cloned();
        held.is_some_and(|task| self.delegate.stores.people.still(&task).is_ok())
    }

    /// Shows a file that a task changed, at the line where its change begins: the viewer of the Files panel opens it from the Worktree of the task, whichever project the panel shows. The path is the
    /// one that the result names, below the Worktree and nowhere else, and the Worktree is the folder that was looked at: what is opened is the file that was found there, with every link followed.
    fn delegate_show_file(&mut self, place: &Place, looked_at: Option<&Path>, path: &str, line: Option<u32>, window: &mut Window, cx: &mut Context<Self>) {
        let worktree = place.path.as_str();
        // A link that leads out of the Worktree is not followed, a folder that is another one now (taken away and put back as a link) is not read in the place of the one that was looked at, and a file
        // that is gone is said to be.
        let held = crate::os_fs::canonical(Path::new(worktree)).ok()
            .zip(scope::review(Path::new(worktree), Path::new(&place.cwd), path));
        let Some((root, found)) = held.filter(|(root, found)| looked_at == Some(root.as_path()) && found.starts_with(root) && found.is_file()) else {
            self.say_here(tr!("That file is not in its Worktree any more").to_string(), true, cx);
            return;
        };
        self.preview_open_in_tree(&root, &found, line.map(|line| line as usize), window, cx);
    }

    /// What the Thread at `parent` is told for the row of the helper `child`, for a test: the row it said and what was seen.
    #[cfg(test)]
    pub(super) fn delegate_evidence_of(&self, parent: PaneId, child: PaneId) -> Option<Evidenced> {
        self.delegate.evidence.told.get(&parent)?.by_pane.get(&child).cloned()
    }

    /// How many results the ledger of this window holds, for a test.
    #[cfg(test)]
    pub(super) fn delegate_evidence_held(&self) -> usize {
        self.delegate.evidence.ledger.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_normal_close_leaves_a_historical_report_readable() {
        use crate::assistants::binding::Ended::*;
        assert!(report_binding(None, false));
        assert!(report_binding(Some(Closed), true));
        assert!(!report_binding(Some(Closed), false));
        for why in [Replaced, AccountGone, ProjectTakenBack, AgentChanged] {
            assert!(!report_binding(Some(why), true));
        }
    }

    #[test]
    fn saved_paths_are_plain_and_scoped() {
        let scope = crate::assistant_tasks::evidence::Agreed::named(&["src"]).unwrap();
        let paths = ["src/a.rs", "src2/b", "src/../b", "src/.git/config", "src/a\nb", "src/a:b", "src/./b", "src/a\\b", "/src/b"];
        assert_eq!(saved_paths("/tree", Some(&scope), paths.into_iter()), ["src/a.rs"]);
    }

    #[test]
    fn a_follow_up_with_identical_words_cannot_reuse_the_previous_round() {
        assert!(!same_round(None, 0));
        assert!(!same_round(Some(0), 1));
        assert!(same_round(Some(1), 1));
    }

    #[test]
    fn stale_receipts_keep_historical_failures_separate_from_the_current_verdict() {
        let checks = Tally { failed: 2, passed: 3, not_run: 1, unknown: 1, stale: 1, ..Tally::default() };
        let current = checks.for_files(false);
        assert_eq!(current.counted(), 0);
        assert_eq!(current.stale, 8);
        let history = saved_checks(checks, false);
        assert!(history.contains(&check_counts(current)));
        assert!(history.contains(&check_counts(checks)));
        assert_eq!(saved_checks(checks, true), check_counts(checks));
        assert_eq!(saved_checks(current, false), check_counts(current));
    }

    #[test]
    fn output_links_reject_another_thread_or_a_replaced_check() {
        use crate::assistant_tasks::evidence::{Binding, from_thread};
        let binding = Binding {
            task: OperationId::parse(&format!("task-{}", "a".repeat(32))).unwrap(),
            thread: "child".into(), worktree: String::new(), branch: String::new(), path: String::new(), base: String::new(),
        };
        let row = |name: &str| chat::Item::Tool(chat::Tool {
            id: "shared".into(), title: name.into(), kind: "execute".into(), state: chat::ToolState::Done,
            details: vec![chat::Detail::Exit(0)], whole: vec![], parent: None, agent: None, args: None, purpose: None,
        });
        let rows = [row("cargo test")];
        let saved = from_thread(&rows, "child", &binding).unwrap().checks;
        assert_eq!(saved.len(), 1);
        assert!(from_thread(&rows, "other", &binding).is_err());
        let next = [row("cargo check")];
        assert!(!from_thread(&next, "child", &binding).unwrap().checks.contains(&saved[0]));
        assert!(unique_call(&rows, "shared"));
        assert!(!unique_call(&rows, "missing"));
        assert!(!unique_call(&[row("cargo test"), row("cargo check")], "shared"));
        assert!(unique_call(&rows, "shared"));
    }

    #[test]
    fn missing_checks_and_old_passes_do_not_say_that_the_files_passed() {
        assert_eq!(Tally::default().for_files(true).counted(), 0);
        let checks = Tally { passed: 2, failed: 1, stale: 1, ..Tally::default() };
        assert_eq!(checks.for_files(true), checks);
        assert_eq!(checks.for_files(false), Tally { stale: 4, ..Tally::default() });
    }

    #[test]
    fn unrun_and_unknown_checks_are_never_passes() {
        let checks = Tally { not_run: 1, unknown: 1, ..Tally::default() };
        assert_eq!(checks.for_files(true), checks);
        assert_eq!(checks.for_files(false).passed, 0);
    }

    #[test]
    fn a_path_that_a_result_names_is_below_the_worktree_or_it_is_none() {
        let root = std::env::temp_dir();
        assert!(scope::contains(&root, &root, "src/a.rs"));
        for bad in ["", "/etc/passwd", "../outside.txt", "src/../../outside.txt", "./a.rs"] {
            assert!(!scope::contains(&root, &root, bad), "{bad:?} leads out of the Worktree or is no file of it");
        }
        assert!(!scope::contains(Path::new(""), Path::new(""), "a.rs"), "a task with no Worktree has no place to name");
    }

    #[test]
    fn a_command_that_nobody_told_the_end_of_is_given_as_not_ended_and_one_that_a_person_stopped_as_stopped() {
        use crate::chat::{Event, ToolState};
        let begin = |id: &str| Event::ToolBegan { id: id.into(), title: format!("cargo test {id}"), kind: "execute".into(), parent: None, agent: None, args: None };
        let log = crate::testkit::small::log_of(vec![
            Event::Hello { who: "Codex".into(), cwd: "/work".into(), ready: true, session: None },
            crate::testkit::small::user("test it"),
            Event::Started,
            begin("a"),
            // The session was told again from its history and stopped short: nobody said how the call `a` ended.
            Event::Resumed { loaded: true, told: 3 },
            begin("b"),
            Event::ToolEnded { id: "b".into(), title: String::new(), ok: false, details: Vec::new(), stopped: true },
        ]);
        assert!(log.outcome_unknown("a") && !log.outcome_unknown("b"), "the Thread tells the two apart");
        let states: Vec<ToolState> = calls_of(&log).iter().filter_map(|item| if let chat::Item::Tool(tool) = item { Some(tool.state) } else { None }).collect();
        assert_eq!(states, [ToolState::Running, ToolState::Stopped], "the one that was cut short is not ended, and the one that was stopped is");
    }

    #[test]
    fn a_folder_that_was_made_again_at_its_path_is_not_the_one_that_was_looked_at_and_nothing_is_claimed_where_nothing_was_kept() {
        let folder = crate::testkit::scratch::fresh("evidence-remade").join("tree");
        std::fs::create_dir(&folder).expect("a folder");
        let was = WorktreeId::of(&folder);
        assert!(!remade(was, Some(&folder)), "the folder that was looked at is the one that stands there");
        assert!(!remade(None, Some(&folder)) && !remade(was, None), "nothing is claimed where nothing was kept, or where nothing stands at the place");
        std::fs::remove_dir(&folder).expect("the folder is taken away");
        assert!(!remade(was, Some(&folder)), "a place where nothing stands holds no other folder: the file is not found there, and that says so");
        std::fs::create_dir(&folder).expect("a folder is made again at its place");
        match (was, WorktreeId::of(&folder)) {
            (Some(was), Some(now)) if was != now => assert!(remade(Some(was), Some(&folder)), "another folder at the same path is not the one that was looked at"),
            _ => println!("SKIPPED: this disk does not tell a folder that was made again from the one before it"),
        }
    }
}
