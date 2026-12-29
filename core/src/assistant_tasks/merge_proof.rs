//! Evaluate one fresh GitHub snapshot. No text from a Thread participates.
use super::evidence::{self, Changes, Form, Held, Patch, Signal};
use super::ship::{Action, TaskHead, Verification, full_sha};
use crate::gitops::{CheckState, Mergeable, Pr, PrState, Summary};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BaseState {
    Current,
    Behind,
    Blocked,
    Unknown,
}

/// The required job list must come from the base policy, independently of the jobs that ran.
pub struct Evidence<'a> {
    pub pr: &'a Pr,
    pub head_repository: &'a str,
    pub base: BaseState,
    pub checks_sha: &'a str,
    pub required: &'a [&'a str],
    pub diff_sha: &'a str,
    pub changes: &'a Changes,
    pub patch: &'a Patch,
}

/// Only the bounded two-commit reader constructs this. The report's patch is a separate observation.
pub struct LiveDiff {
    pub(super) base_sha: String,
    pub(super) head_sha: String,
    pub(super) digest: String,
    pub(super) changes: Changes,
    pub(super) patch: Patch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckPolicy { Unavailable, Empty, Required }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestRisk { Deleted, Disabled, Fewer, StepRemoved }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checklist {
    pub open: bool,
    pub same_head: bool,
    pub checks: bool,
    pub policy: CheckPolicy,
    pub base: BaseState,
    pub readable: bool,
    pub tests_intact: bool,
    pub test_risk: Option<TestRisk>,
    pub no_ignored_failures: bool,
}

#[derive(Clone, Debug)]
pub struct MergeProof {
    task: TaskHead,
    number: u64,
    checklist: Checklist,
    verification: Option<Verification>,
}

impl MergeProof {
    /// A missing policy is different from a successful lookup with no required jobs.
    /// Neither is evidence that the required suite passed.
    pub fn live(task: &TaskHead, pr: &Pr, head_repository: &str, base: BaseState, base_sha: &str,
        required: Option<&[&str]>, diff: Option<&LiveDiff>) -> Self {
        let diff = diff.filter(|d| d.base_sha == base_sha && d.head_sha == pr.head_sha);
        let empty = (Changes::default(), Patch::default());
        let (changes, patch) = diff.map_or((&empty.0, &empty.1), |d| (&d.changes, &d.patch));
        let mut proof = Self::evaluate(task, &Evidence { pr, head_repository, base, checks_sha: &pr.head_sha,
            required: required.unwrap_or_default(), diff_sha: &pr.head_sha, changes, patch });
        if required.is_none() { proof.checklist.policy = CheckPolicy::Unavailable; }
        if let Some(diff) = diff && proof.checklist.readable {
            proof.verification = Some(Verification { repository: task.repository.clone(), number: pr.number,
                base_sha: diff.base_sha.clone(), head_sha: diff.head_sha.clone(), diff_digest: diff.digest.clone() });
        }
        proof
    }

    pub fn verification(&self) -> Option<&Verification> { self.verification.as_ref() }

    pub fn evaluate(task: &TaskHead, facts: &Evidence<'_>) -> Self {
        let pr = facts.pr;
        let open = pr.number > 0 && pr.state == PrState::Open && !pr.draft;
        let same_head = full_sha(&task.head_sha) && task.head_sha == pr.head_sha && task.branch == pr.head
            && task.base == pr.base && facts.head_repository == task.repository;
        let checks = same_head && facts.checks_sha == pr.head_sha && !facts.required.is_empty()
            && pr.checks.summary == Summary::Passing
            && facts.required.iter().all(|name| {
                // A passing namesake cannot vouch for a failed or skipped required job.
                let mut matches = pr.checks.items.iter().filter(|job| job.name == *name);
                !name.trim().is_empty() && matches.next().is_some_and(|job| job.state == CheckState::Passed)
                    && matches.all(|job| job.state == CheckState::Passed)
            });
        let base = match (facts.base, pr.mergeable) {
            (_, Mergeable::Conflicting) => BaseState::Blocked,
            (BaseState::Current, Mergeable::Unknown) => BaseState::Unknown,
            (BaseState::Current, _) if !pr.holds().is_empty() => BaseState::Blocked,
            (state, _) => state,
        };
        let changes = facts.changes;
        let patch = facts.patch;
        let readable = same_head && facts.diff_sha == pr.head_sha && patch.whole && !changes.partly
            && changes.totals.odd == 0 && !changes.files.is_empty() && changes.files.len() == changes.totals.files
            && changes.files.iter().all(|file| file.form == Form::Text && file.held == Held::Committed)
            && patch.text.starts_with("diff --git ") && patch.text.contains("\n@@ ")
            && patch.text.lines().filter(|line| line.starts_with("diff --git ")).count() == changes.files.len()
            && !patch.text.contains(['\0', '\u{fffd}']);
        let test_risk = if readable {
            evidence::flag::read(changes, patch, None).iter().find_map(|flag| match flag.signal {
                Signal::TestFileDeleted => Some(TestRisk::Deleted),
                Signal::TestTurnedOff { .. } => Some(TestRisk::Disabled),
                Signal::FewerTests { .. } => Some(TestRisk::Fewer),
                Signal::CheckStepRemoved { .. } => Some(TestRisk::StepRemoved),
                _ => None,
            })
        } else { None };
        let tests_intact = readable && test_risk.is_none();
        let no_ignored_failures = readable && !ignores_failure(&patch.text);
        let policy = if facts.required.is_empty() { CheckPolicy::Empty } else { CheckPolicy::Required };
        let checklist = Checklist { open, same_head, checks, policy, base, readable, tests_intact, test_risk, no_ignored_failures };
        Self { task: task.clone(), number: pr.number, checklist, verification: None }
    }

    pub fn checklist(&self) -> Checklist { self.checklist }

    pub fn action_for(&self, task: &TaskHead) -> Option<Action> {
        let c = self.checklist;
        if task != &self.task || !c.open || !c.same_head { return None; }
        match c.base {
            BaseState::Behind => Some(Action::UpdateBranch(self.number)),
            BaseState::Current if c.checks && c.readable && c.tests_intact && c.no_ignored_failures =>
                Some(Action::MergePr(self.number)),
            _ => None,
        }
    }
}

fn ignores_failure(diff: &str) -> bool {
    diff.lines().filter_map(|line| line.strip_prefix('+')).any(|line| {
        let code = line.trim_start();
        if code.starts_with('#') || code.starts_with("//") { return false; }
        let code = code.to_ascii_lowercase();
        let value = code.trim_start_matches('-').trim_start().strip_prefix("continue-on-error")
            .and_then(|s| s.trim_start().strip_prefix(':')).and_then(|s| s.split_whitespace().next());
        value == Some("true") || code.split("||").skip(1).any(|s| {
            let tail = s.trim_start();
            matches!(tail.split([' ', '\t', ';', ')', '&']).next(), Some("true" | ":"))
                || tail.split_whitespace().take(2).eq(["exit", "0"])
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::ship::example;
    use crate::gitops::{Check, Checks, Kind};
    use evidence::Change;

    fn pull(task: &TaskHead) -> Pr {
        let job = Check { name: "suite".into(), state: CheckState::Passed, workflow: None, url: None };
        Pr { number: 8, state: PrState::Open, url: String::new(), title: String::new(), draft: false,
            mergeable: Mergeable::Yes, review: None, head: task.branch.clone(), base: task.base.clone(),
            head_sha: task.head_sha.clone(), checks: Checks { summary: Summary::Passing, items: vec![job] } }
    }

    fn evaluate(pr: &Pr, lines: &str, change: impl FnOnce(&mut Evidence<'_>)) -> MergeProof {
        with_patch(pr, lines, true, change)
    }

    fn with_patch(pr: &Pr, lines: &str, whole: bool, change: impl FnOnce(&mut Evidence<'_>)) -> MergeProof {
        let task = example();
        let mut files = Changes::default();
        files.totals.files = 1;
        files.files.push(Change { path: "tests/unit.rs".into(), was: None, kind: Kind::Modified,
            form: Form::Text, held: Held::Committed, added: None, removed: None });
        let patch = Patch { whole, text: format!(
            "diff --git a/tests/unit.rs b/tests/unit.rs\n--- a/tests/unit.rs\n+++ b/tests/unit.rs\n@@ -1 +1 @@\n{lines}\n") };
        let mut facts = Evidence { pr, head_repository: &task.repository, base: BaseState::Current,
            checks_sha: &task.head_sha, required: &["suite"], diff_sha: &task.head_sha, changes: &files, patch: &patch };
        change(&mut facts);
        MergeProof::evaluate(&task, &facts)
    }

    #[test]
    fn only_a_current_open_pull_can_merge_and_updating_requires_another_press() {
        let task = example();
        let pr = pull(&task);
        let proof = evaluate(&pr, "+fn helper() {}", |_| {});
        assert_eq!(proof.action_for(&task), Some(Action::MergePr(8)));
        assert_eq!(proof.action_for(&TaskHead { revision: 5, ..example() }), None);
        let behind = evaluate(&pr, "+x", |f| f.base = BaseState::Behind);
        assert_eq!(behind.action_for(&task), Some(Action::UpdateBranch(8)));
        for state in [BaseState::Unknown, BaseState::Blocked] {
            assert_eq!(evaluate(&pr, "+x", |f| f.base = state).action_for(&task), None);
        }
        for changed in [Pr { draft: true, ..pull(&task) }, Pr { state: PrState::Closed, ..pull(&task) },
            Pr { state: PrState::Merged, ..pull(&task) }, Pr { head_sha: "b".repeat(40), ..pull(&task) },
            Pr { base: "other".into(), ..pull(&task) }, Pr { head: "other".into(), ..pull(&task) },
            Pr { mergeable: Mergeable::Conflicting, ..pull(&task) }] {
            assert_eq!(evaluate(&changed, "+x", |_| {}).action_for(&task), None);
            assert_eq!(evaluate(&changed, "+x", |f| f.base = BaseState::Behind).action_for(&task), None);
        }
    }

    #[test]
    fn missing_stale_and_incomplete_evidence_never_passes() {
        let task = example();
        let mut pr = pull(&task);
        assert_eq!(with_patch(&pr, "+x", false, |_| {}).action_for(&task), None);
        for proof in [evaluate(&pr, "+x", |f| f.required = &[]), evaluate(&pr, "+x", |f| f.required = &["missing"]),
            evaluate(&pr, "+x", |f| f.checks_sha = "old"), evaluate(&pr, "+x", |f| f.diff_sha = "old"),
            evaluate(&pr, "+x", |f| f.head_repository = "fork")] {
            assert_eq!(proof.action_for(&task), None);
        }
        for state in [CheckState::Failed, CheckState::Skipped, CheckState::Cancelled, CheckState::Pending, CheckState::Unknown] {
            pr.checks.items[0].state = state;
            assert_eq!(evaluate(&pr, "+x", |_| {}).action_for(&task), None);
        }
    }

    #[test]
    fn even_an_approved_pull_needs_a_fresh_button_press_and_all_required_jobs() {
        use super::super::ship::{Checkout, ShipPlan, ShipRefusal};
        let task = example();
        let mut pr = pull(&task);
        pr.review = Some(crate::gitops::Review::Approved);
        let now = Checkout { task: &task, branch: Some(&task.branch), default_branch: "main", dirty: false,
            remote: "origin", push_repository: &task.repository, upstream: None, authenticated: true, ahead_of_base: 1 };
        let proof = evaluate(&pr, "+x", |_| {});
        let plan = ShipPlan::prepare(&now, Some(&proof)).unwrap();
        assert_eq!(plan.offer().action, Action::MergePr(8));
        assert_eq!(plan.authorize(None).unwrap_err(), ShipRefusal::MissingPress);
        let mut duplicate = pr.checks.items[0].clone();
        duplicate.state = CheckState::Skipped;
        pr.checks.items.push(duplicate);
        let stale = evaluate(&pr, "+x", |_| {});
        assert_eq!(ShipPlan::prepare(&now, Some(&stale)), Err(ShipRefusal::InvalidProof));
    }

    #[test]
    fn weakening_the_suite_or_ignoring_a_failure_blocks_merge() {
        let task = example();
        assert_eq!(evaluate(&pull(&task), "+#[ignore]", |_| {}).checklist().test_risk, Some(TestRisk::Disabled));
        for lines in ["+#[ignore]", "-#[test]\n-fn old() {}", "+run: test || true", "+continue-on-error: true"] {
            let proof = evaluate(&pull(&task), lines, |_| {});
            assert!(proof.checklist().readable);
            assert_eq!(proof.action_for(&task), None, "{lines}");
        }
    }
}
