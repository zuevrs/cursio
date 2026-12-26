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
        match self.round {
            Some(round) => digest(&(round, fields)),
            None => digest(&fields),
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
            checks: result.summary.checks, partial };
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

    fn put(self, task: &mut Operation) {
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
