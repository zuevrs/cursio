//! Only relative file names and counters cross the restart boundary.
//! The existing report stays in its operation. No tool rows enter the file.
use super::*;
use crate::assistant_tasks::store::Tasks;
use std::path::Path;

mod project;
pub(crate) use project::ProjectTree;

pub(crate) const FIELD: &str = "result_evidence_v1";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Proof {
    key: String,
    #[serde(default)]
    round: Option<u32>,
    seal: String,
    anchor: Option<String>,
    pub files: usize,
    pub paths: Vec<String>,
    pub checks: Tally,
    // Older receipts kept only check totals. They cannot say which claims
    // were contradicted, since a build and a test are different evidence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claims: Option<super::assess::ClaimTally>,
    pub partial: bool,
}

fn digest(value: &impl Serialize) -> Option<String> {
    Some(crate::sha256::hex(&serde_json::to_vec(value).ok()?))
}

// Delivery and acknowledgement can change after the result is collected.
pub(crate) fn identity(task: &Operation) -> Option<String> {
    let report = task.report.as_ref()?;
    let child = task.child.as_ref()?;
    if !task.host.is_empty() || child.native.is_empty()
        || report.link.host != task.host || report.link.agent != task.executor.agent || report.link.thread != child.native {
        return None;
    }
    digest(&((&task.id, &task.owner, &task.project, &task.folder, &task.account, &task.caller, &task.executor),
        (&task.place, &task.tree, child, task.round, task.attempt, &task.digest, task.made, &task.access, &task.title, report)))
}

// Only compare a baseline recorded for this report. Older tasks may have
// no evidence, and a follow-up has its own round.
pub(crate) fn unchanged(task: &Operation) -> bool {
    if !task.other.contains_key(FIELD) || Proof::previous_round(task) {
        return true;
    }
    let Some(proof) = Proof::read(task) else { return false };
    let Some(place) = &task.place else { return false };
    let Ok(found) = ProjectTree(task).look(place) else { return false };
    proof.has_snapshot() && !proof.partial && found.patch.whole && !found.changes.partly
        && !proof.differs(&found.anchor, found.changes.totals.files)
}

mod relative;
use relative::plain;

pub(crate) fn saved_paths<'a>(root: &str, scope: Option<&crate::assistant_tasks::evidence::Agreed>, paths: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    paths.filter(|path| plain(root, path)
            && scope.is_none_or(|scope| scope.holds(path))
    ).collect()
}


fn paths<'a>(task: &Operation, names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let Some(place) = &task.place else { return Vec::new() };
    let scope = Agreed::of(place);
    if scope.is_none() && Path::new(&place.cwd) != Path::new(&place.path) {
        return Vec::new();
    }
    saved_paths(&place.path, scope.as_ref(), names).into_iter()
        .filter(|name| name.len() <= 512 && crate::report::redact(name) == *name)
        .take(200).map(str::to_owned).collect()
}

impl Proof {
    fn seal(&self) -> Option<String> {
        let fields = (&self.key, &self.anchor, self.files, &self.paths, self.checks, self.partial);
        match (self.round, self.claims) {
            (Some(round), Some(claims)) => digest(&(round, fields, claims)),
            (Some(round), None) => digest(&(round, fields)),
            (None, None) => digest(&fields),
            (None, Some(_)) => None,
        }
    }

    // A follow-up retains extension fields from the previous report. Only
    // a sealed, strictly earlier round may be ignored as a foreign baseline.
    pub(super) fn previous_round(task: &Operation) -> bool {
        let Some(value) = task.other.get(FIELD) else { return false };
        let Ok(proof) = serde_json::from_value::<Self>(value.clone()) else { return false };
        proof.round.is_some_and(|round| round < task.round) && proof.seal().as_ref() == Some(&proof.seal)
    }

    pub fn read(task: &Operation) -> Option<Self> {
        let proof: Self = serde_json::from_value(task.other.get(FIELD)?.clone()).ok()?;
        let counts = [proof.checks.passed, proof.checks.failed, proof.checks.stale, proof.checks.skipped, proof.checks.unknown, proof.checks.not_run];
        if proof.round.is_some_and(|round| round != task.round) || proof.seal != proof.seal()? || proof.files > 1_000_000 || proof.key != identity(task)?
            || counts.into_iter().any(|count| count > 1_000_000) {
            return None;
        }
        let safe = paths(task, proof.paths.iter().map(String::as_str));
        if safe != proof.paths || proof.files < safe.len() {
            return None;
        }
        Some(proof)
    }

    pub fn collect(task: &Operation, result: &Assessment) -> Option<Self> {
        if result.binding != Binding::of(task) || result.summary.gaps.contains(&Gap::Withheld)
            || result.summary.gaps.iter().any(|gap| matches!(gap, Gap::ThreadMismatch { .. })) {
            return None;
        }
        let current = matches!(result.summary.standing, Standing::Current) && task.tree.is_some() && task.tree == WorktreeId::of_task(task);
        let anchor = result.stamp.as_ref().filter(|_| current).and_then(|stamp| digest(&stamp.anchor));
        // An edit without a bound snapshot cannot survive a restart. Saving
        // an empty anchor would also invalidate the next live observation.
        let partial = result.summary.gaps.contains(&Gap::Partly);
        if !relative::can_keep(task.place.is_some(), anchor.as_deref(), partial) {
            return None;
        }
        let paths = if current {
            paths(task, result.details.files.rows.iter().map(|row| row.change.path.as_str()))
        } else {
            Vec::new()
        };
        let mut proof = Self { key: identity(task)?, round: Some(task.round), seal: String::new(), anchor, paths, files: result.summary.files.files,
            checks: result.summary.checks, claims: Some(result.summary.claims), partial };
        proof.seal = proof.seal()?;
        Some(proof)
    }

    pub fn has_snapshot(&self) -> bool {
        self.anchor.is_some()
    }

    pub(super) fn differs(&self, anchor: &Anchor, files: usize) -> bool {
        self.anchor.is_some() && (self.files != files || self.anchor != digest(anchor))
    }

    pub fn matches(&self, result: &Assessment) -> bool {
        let observed = result.stamp.as_ref().and_then(|stamp| digest(&stamp.anchor));
        self.files == result.summary.files.files && relative::same_snapshot(self.anchor.as_deref(), observed.as_deref(),
            self.partial || result.summary.gaps.contains(&Gap::Partly), matches!(result.summary.standing, Standing::Current))
    }

    // A person's review is a receipt only. Never change launch or delivery authority.
    pub(crate) fn record_review(&self, tasks: &Tasks, shown: &Operation, reach: &dyn Reach, approved: bool) -> bool {
        tasks.change(|book, _| {
            let at = book.slot(&shown.id)?;
            let Some(now) = book.get(&shown.id) else { return Ok(false) };
            if now != shown || reach.still(now).is_err() || !self.has_snapshot() || self.partial
                || Self::read(now).is_none_or(|current| current.seal != self.seal)
            {
                return Ok(false);
            }
            book.op_mut(at).other.insert("worktree_review_v1".into(), serde_json::json!([self.seal, approved]));
            Ok(true)
        }).unwrap_or(false)
    }

    pub(crate) fn reviewed(&self, task: &Operation) -> Option<bool> {
        let row = task.other.get("worktree_review_v1")?.as_array()?;
        (row.len() == 2 && row.first()?.as_str()? == self.seal).then(|| row[1].as_bool()).flatten()
    }

    pub(crate) fn transferable(&self) -> bool {
        !self.paths.iter().any(|name| super::blocks::private_path(name))
    }

    pub(crate) fn returned(&self, task: &Operation) -> bool {
        task.other.get("worktree_applied_v1").and_then(|row| row.as_str()) == Some(self.seal.as_str())
    }

    // Serialize a return with follow-ups, withdrawal and other windows. A crash
    // before the receipt is durable is recoverable by comparing the postimage.
    pub(crate) fn return_once(&self, tasks: &Tasks, shown: &Operation, reach: &dyn Reach, write: impl FnOnce() -> bool) -> bool {
        tasks.change(|book, _| {
            let at = book.slot(&shown.id)?;
            let Some(now) = book.get(&shown.id) else { return Ok(false) };
            if now != shown || reach.still(now).is_err() || self.reviewed(now) != Some(true) || self.returned(now)
                || Self::read(now).is_none_or(|current| current.seal != self.seal) || !write()
            {
                return Ok(false);
            }
            book.op_mut(at).other.insert("worktree_applied_v1".into(), serde_json::json!(self.seal));
            Ok(true)
        }).unwrap_or(false)
    }

    pub(in crate::assistant_tasks) fn put(self, task: &mut Operation) {
        if let Ok(value) = serde_json::to_value(self) {
            task.other.insert(FIELD.into(), value);
        }
    }

    pub fn save(self, tasks: &Tasks, task: &Operation, reach: &dyn Reach) -> bool {
        tasks.change(|book, _| {
            let at = book.slot(&task.id)?;
            let Some(now) = book.get(&task.id) else { return Ok(false) };
            if identity(now).as_ref() != Some(&self.key) || reach.still(now).is_err() {
                return Ok(false);
            }
            if let Some(old) = Self::read(now) {
                if old.anchor.is_some() && old.anchor != self.anchor {
                    return Ok(false);
                }
                // Late Thread checks change the seal. Once a person has
                // decided, keep the exact evidence and its retry receipts.
                if old.reviewed(now).is_some() || old.returned(now) {
                    return Ok(old.seal == self.seal);
                }
                if old.checks != Tally::default() || self.checks == Tally::default() && old.anchor.is_some() {
                    return Ok(true);
                }
            } else if now.other.contains_key(FIELD) && !Self::previous_round(now) {
                // A late observation must not replace an unreadable or foreign receipt.
                return Ok(false);
            }
            self.put(book.op_mut(at));
            Ok(true)
        }).unwrap_or(false)
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::super::scene::{git, write};
    use crate::assistant_tasks::deliver::Ending;
    use crate::assistant_tasks::fakes::{Reply, Rig, commit_repo};
    use crate::assistant_tasks::fixtures::{child, edits};
    use crate::assistant_tasks::record::Delivery;
    use crate::assistant_tasks::recover::Choice;
    use crate::assistant_tasks::refusal::Refused;
    use crate::assistant_tasks::report::End;
    use std::path::Path;

    #[test]
    fn interrupted_edit_returns_only_on_its_own_branch_after_reopen() {
        let rig = Rig::new("edit-return-branch");
        let project = &rig.world.root;
        if !commit_repo(project) {
            println!("SKIPPED: git is unavailable");
            return;
        }
        let original = git(project, &["rev-parse", "HEAD"]);
        write(project, "README.md", "local");
        let id = rig.waiting_as(&edits(&rig.world, "press"));
        rig.agents.script([Reply::LostAfter("disconnected")]);
        rig.dispatcher("first").dispatch(&id, &rig.here()).unwrap_err();
        let place = rig.op(&id).place.unwrap();
        let tree = Path::new(&place.path);
        assert_eq!(rig.agents.seen()[0].folder.as_path(), tree);
        write(tree, "README.md", "worker");
        git(tree, &["commit", "--no-gpg-sign", "-qam", "worker"]);
        let tip = git(tree, &["rev-parse", "HEAD"]);
        assert_ne!(tip, original);

        git(tree, &["switch", "-qc", "alternate"]);
        let next = rig.dispatcher("second");
        assert_eq!(next.restore_window().unwrap().unsure, vec![id.clone()]);
        assert!(rig.op(&id).child.is_none());
        assert!(next.dispatch(&id, &rig.here()).is_err());
        let adopt = Choice::Adopt { native: "unverified".into() };
        assert!(matches!(next.reconcile(&id, adopt), Err(Refused::Isolation(_))));
        assert!(rig.op(&id).child.is_none());
        git(tree, &["switch", "-q", &place.branch]);
        assert_eq!(next.restore_window().unwrap().adopted, vec![id.clone()]);
        let task = rig.op(&id);
        let link = child(&task.child.unwrap().native);
        let end = End { how: Ending::Done, words: "completed" };
        rig.parent.script([Reply::Nothing("closed")]);
        next.finished_for(&link, &id.report_key(task.round), &end).unwrap();
        assert_eq!(rig.op(&id).delivery, Delivery::Owed);

        git(tree, &["switch", "-q", "alternate"]);
        let reopened = rig.dispatcher("third");
        reopened.restore_window().unwrap();
        assert_eq!(reopened.deliver_owed().unwrap().waiting, vec![id.clone()]);
        assert!(matches!(reopened.deliver(&id), Err(Refused::Isolation(_))));
        assert!(rig.parent.heard().is_empty());
        git(tree, &["switch", "-q", &place.branch]);
        assert_eq!(reopened.deliver_owed().unwrap().delivered, vec![id.clone()]);
        assert!(reopened.deliver_owed().unwrap().delivered.is_empty());
        assert_eq!(rig.parent.heard().len(), 1);
        assert_eq!(rig.agents.seen().len(), 1);
        // The details window may save the files before completion's
        // checks arrive. A late capture cannot orphan a durable receipt.
        use super::{Facts, ProjectTree, Proof, assess};
        use super::super::scene::Open;
        let tasks = &rig.world.tasks;
        let reach = Open::default();
        // The fixture uses a logical clock for both the report and the file.
        let filed = std::time::UNIX_EPOCH + std::time::Duration::from_secs(tasks.now());
        std::fs::File::options().write(true).open(tree.join("README.md")).unwrap().set_modified(filed).unwrap();
        let done = rig.op(&id);
        let facts = Facts { folder: done.tree, ..Default::default() };
        let observed = assess(&done, tasks.now(), &reach, &ProjectTree(&done), &facts);
        let collect = || Proof::collect(&done, &observed).unwrap();
        assert!(collect().save(tasks, &done, &reach));
        let shown = rig.op(&id);
        let proof = Proof::read(&shown).unwrap();
        assert!(proof.record_review(tasks, &shown, &reach, true));
        let reviewed = rig.op(&id);
        let mut late = collect();
        late.checks.passed += 1;
        late.seal = late.seal().unwrap();
        assert!(!late.save(tasks, &done, &reach));
        assert_eq!(rig.op(&id), reviewed);
        assert_eq!(Proof::read(&reviewed).unwrap().reviewed(&reviewed), Some(true));
        assert_eq!(git(tree, &["rev-parse", "HEAD"]), tip);
        assert_eq!(git(project, &["rev-parse", "HEAD"]), original);
        assert_eq!(std::fs::read(project.join("README.md")).unwrap(), b"local");
    }
}
