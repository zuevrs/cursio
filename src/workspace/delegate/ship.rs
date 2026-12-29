//! One instance per task. Refreshes can withdraw an offer but never accept it.
#![cfg(feature = "gui")]

use crate::assistant_tasks::merge_proof::MergeProof;
use crate::assistant_tasks::ship::{Authorized, Checkout, PrOfferState, Press, ShipPlan, ShipRefusal, Verification};
use gpui_kit::ClickEvent;

use crate::chat_ui::merge_proof_card::ShipState;
use crate::assistant_tasks::{evidence::{self, saved}, id::OperationId, merge_proof::{BaseState, LiveDiff},
    phase::Phase, record::{Access, Kind}, ship::{Action, TaskHead}, store::Tasks};
use std::path::{Path, PathBuf};
use serde_json::Value;
use ShipRefusal::{Diverged, StaleDiff, StaleHead, Unavailable};

impl ShipState {
    /// Pass only a successful lookup for the current task. Discard out-of-order reads in the caller.
    pub fn refresh(&mut self, now: &Checkout<'_>, proof: Option<&MergeProof>) {
        if self.pending { return; }
        self.checklist = proof.map(MergeProof::checklist);
        match ShipPlan::prepare(now, proof) {
            Ok(plan) => {
                self.offer = Some(plan.offer().clone());
                self.refusal = None;
            }
            Err(why) => {
                self.offer = None;
                self.refusal = Some(why);
            }
        }
    }

    pub fn press(&mut self, shown: &PrOfferState, _event: &ClickEvent) -> Option<Press> {
        if self.pending || !self.can_press() || self.offer.as_ref() != Some(shown) { return None; }
        self.pending = true;
        self.offer = None;
        Some(shown.press_from_button())
    }

    /// On the worker thread, after re-reading both the task book and repository.
    pub fn recheck(press: Press, now: &Checkout<'_>, proof: Option<&MergeProof>) -> Result<Authorized, ShipRefusal> {
        ShipPlan::prepare(now, proof)?.authorize(Some(press))
    }
}

struct Snapshot {
    root: PathBuf,
    task: TaskHead,
    branch: String,
    default: String,
    upstream: String,
    push: String,
    ahead: usize,
    original_base: String,
    dirty: bool,
    proof: Option<MergeProof>,
    watching: bool,
}

struct Tool<'a>(&'a Path, &'static str);

impl Tool<'_> {
    fn args(&self, args: &[&str]) -> Option<String> {
        let mut command = crate::os_exec::command(self.1);
        crate::gitops::forget_repository(&mut command);
        command.current_dir(self.0).args(args).env("GH_HOST", "github.com")
            .env("GIT_TERMINAL_PROMPT", "0").env("GH_PROMPT_DISABLED", "1").env("GIT_OPTIONAL_LOCKS", "0");
        let bytes = crate::sessions::codex::run_within(command, std::time::Duration::from_secs(25))?;
        String::from_utf8(bytes).ok().map(|s| s.trim_end().to_owned())
    }
}

fn repository(url: &str) -> Option<String> {
    let name = ["https://github.com/", "git@github.com:", "ssh://git@github.com/"].iter()
        .find_map(|prefix| url.strip_prefix(*prefix))?.trim_end_matches('/');
    let name = name.strip_suffix(".git").unwrap_or(name);
    let (owner, repo) = name.split_once('/')?;
    if [owner, repo].iter().any(|s| s.is_empty() || s.starts_with(['-', '.']) ||
        !s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))) { return None }
    Some(format!("github.com/{}", name.to_ascii_lowercase()))
}

fn api(root: &Path, repo: &str, path: &str) -> Option<Value> {
    let path = format!("repos/{}/{path}", repo.strip_prefix("github.com/")?).trim_end_matches('/').to_owned();
    serde_json::from_str(&Tool(root, "gh").args(&["api", &path])?).ok()
}

/// The status rollup and both REST reads must all belong to this pull on this repository.
fn pull_base<'a>(detail: &'a Value, pr: &crate::gitops::Pr, task: &TaskHead) -> Result<&'a str, ShipRefusal> {
    let repo = task.repository.strip_prefix("github.com/").ok_or(ShipRefusal::WrongRepository)?;
    if detail["number"] != pr.number || ["head", "base"].iter().any(|&side|
        !detail[side]["repo"]["full_name"].as_str().is_some_and(|s| s.eq_ignore_ascii_case(repo))) {
        return Err(ShipRefusal::WrongRepository);
    }
    if detail["head"]["sha"] != pr.head_sha || detail["head"]["ref"] != task.branch || pr.head != task.branch {
        return Err(StaleHead);
    }
    if detail["base"]["ref"] != task.base || pr.base != task.base { return Err(StaleDiff) }
    if pr.state == crate::gitops::PrState::Open && (detail["state"] != "open" || detail["draft"] != pr.draft) {
        return Err(ShipRefusal::InvalidProof);
    }
    detail["base"]["sha"].as_str().filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or(Unavailable)
}

fn verify_pull(task: &TaskHead, pr: &crate::gitops::Pr, original: &str, expected_head: Option<&str>,
    mut get: impl FnMut(&str) -> Option<Value>, read: impl FnOnce(&str, &str) -> Option<LiveDiff>)
    -> Result<MergeProof, ShipRefusal> {
    if expected_head.is_some_and(|sha| sha != pr.head_sha) { return Err(StaleHead) }
    if pr.head_sha != task.head_sha { return Err(Diverged) }
    let path = format!("pulls/{}", pr.number);
    let before = get(&path).ok_or(Unavailable)?;
    let base_sha = pull_base(&before, pr, task)?;
    let base = if before["mergeable_state"] == "behind" { BaseState::Behind }
        else if original == base_sha { BaseState::Current }
        else {
            let comparison = get(&format!("compare/{base_sha}...{}", pr.head_sha)).ok_or(Unavailable)?;
            match comparison["behind_by"].as_u64().ok_or(Unavailable)? {
                0 => BaseState::Current,
                _ => BaseState::Behind,
            }
        };
    let diff = if base == BaseState::Current { read(base_sha, &pr.head_sha) } else { None };
    let base = match before["mergeable_state"].as_str() {
        Some("blocked" | "dirty" | "draft") if base == BaseState::Current => BaseState::Blocked,
        _ if before["mergeable"] == false => BaseState::Blocked,
        _ => base,
    };
    let policy = get(&format!("branches/{}/protection/required_status_checks", task.base.replace('/', "%2F")));
    let required = policy.as_ref().and_then(|v| v["contexts"].as_array())
        .and_then(|names| names.iter().map(Value::as_str).collect::<Option<Vec<_>>>());
    let proof = MergeProof::live(task, pr, &task.repository, base, base_sha, required.as_deref(), diff.as_ref());
    let after = get(&path).ok_or(Unavailable)?;
    if pull_base(&after, pr, task)? != base_sha || before["mergeable_state"] != after["mergeable_state"]
        || before["mergeable"] != after["mergeable"] {
        return Err(StaleDiff);
    }
    Ok(proof)
}

impl Snapshot {
    fn checkout(&self) -> Checkout<'_> {
        Checkout { task: &self.task, branch: Some(&self.branch), default_branch: &self.default,
            dirty: self.dirty, remote: "origin", push_repository: &self.push,
            upstream: (!self.upstream.is_empty()).then_some(self.upstream.as_str()), authenticated: true, ahead_of_base: self.ahead }
    }

    fn read(key: &str, stamp: &str, press: Option<&Press>) -> Result<Self, ShipRefusal> {
        let tasks = Tasks::here();
        let book = tasks.read();
        let op = book.get(&OperationId::parse(key).ok_or(Unavailable)?).ok_or(Unavailable)?;
        let place = op.place.as_ref().ok_or(Unavailable)?;
        let report = op.report.as_ref().ok_or(Unavailable)?;
        let people = crate::assistants::store::Store::here();
        if op.phase != Phase::Ended || op.access != Access::Edit || op.replaced_by.is_some()
            || report.kind != Kind::Result || saved::identity(op).as_deref() != Some(stamp)
            || !super::current_report(op, &report.link) || !op.account.is_empty()
            || !super::super::assistant_space::source_is_current(&people.read(), &op.owner, &op.project, &op.caller)
            || saved::Proof::read(op).is_none_or(|proof| proof.reviewed(op) == Some(false) || proof.returned(op))
        { return Err(Unavailable) }
        crate::assistant_tasks::checkout::review_source(op).map_err(|_| Diverged)?;
        let evidence::Look::Seen(seen) = evidence::look(op, tasks.now(), &people, &saved::ProjectTree(op)) else { return Err(Diverged) };
        if seen.anchor.dirty.edited > 0 || seen.anchor.dirty.fresh > 0 { return Err(ShipRefusal::Dirty) }
        if !seen.patch.whole || seen.changes.partly || seen.anchor.dirty.partly { return Err(ShipRefusal::IncompleteDiff) }
        if !saved::unchanged(op) { return Err(ShipRefusal::ReportChanged) }
        let root = PathBuf::from(&place.path);
        let git = Tool(&root, "git");
        let branch = git.args(&["symbolic-ref", "--short", "HEAD"]).ok_or(Unavailable)?;
        let upstream = git.args(&["for-each-ref", "--format=%(upstream:short)", &format!("refs/heads/{branch}")]).ok_or(Unavailable)?;
        let repo = repository(&git.args(&["remote", "get-url", "--all", "origin"]).ok_or(Unavailable)?).ok_or(Unavailable)?;
        let push = repository(&git.args(&["remote", "get-url", "--push", "--all", "origin"]).ok_or(Unavailable)?).ok_or(Unavailable)?;
        let info = api(&root, &repo, "").ok_or(Unavailable)?;
        let default = info["default_branch"].as_str().ok_or(Unavailable)?.to_owned();
        if info["permissions"]["push"].as_bool() != Some(true) { return Err(Unavailable) }
        let from = place.from.strip_suffix(&format!(" at {}", place.commit.get(..9).ok_or(Unavailable)?)).unwrap_or(&place.from);
        let base = from.strip_prefix("origin/").unwrap_or(from).to_owned();
        if !crate::assistant_triggers::gate::WatchGateKind::BranchHead(base.clone()).valid()
            || !crate::assistant_triggers::gate::WatchGateKind::BranchHead(branch.clone()).valid() { return Err(Unavailable) }
        let task = TaskHead { operation_id: op.id.clone(), revision: op.changed, head_sha: seen.anchor.revision.clone(),
            branch: place.branch.clone(), base, repository: repo.clone() };
        let ahead = git.args(&["rev-list", "--count", &format!("{}..{}", place.commit, task.head_sha)])
            .ok_or(Unavailable)?.parse().map_err(|_| Unavailable)?;
        let mut watching = false;
        let proof = match crate::gitops::pr_for_branch(&root).map_err(|_| Unavailable)? {
            None => {
                // Check the explicit repository too. gh may default to an upstream fork.
                let pulls = Tool(&root, "gh").args(&["pr", "list", "--repo", &repo, "--head", &branch,
                    "--state", "open", "--json", "number"]).ok_or(Unavailable)?;
                let pulls = serde_json::from_str::<Value>(&pulls).map_err(|_| Unavailable)?;
                if !pulls.as_array().ok_or(Unavailable)?.is_empty() { return Err(Unavailable) }
                None
            }
            Some(pr) => {
                if !pr.url.eq_ignore_ascii_case(&format!("https://{repo}/pull/{}", pr.number)) { return Err(Unavailable) }
                watching = pr.state == crate::gitops::PrState::Open
                    && (pr.mergeable == crate::gitops::Mergeable::Unknown
                        || matches!(pr.checks.summary, crate::gitops::Summary::Pending(_) | crate::gitops::Summary::Unknown)
                        || pr.checks.items.iter().any(|check| check.state == crate::gitops::CheckState::Pending));
                Some(verify_pull(&task, &pr, &place.commit, press.map(Press::expected_head),
                    |path| api(&root, &repo, path),
                    |base, head| evidence::GitWitness::default().committed(&root, base, head))?)
            }
        };
        if tasks.read().get(&op.id) != Some(op)
            || !super::super::assistant_space::source_is_current(&people.read(), &op.owner, &op.project, &op.caller) {
            return Err(ShipRefusal::StaleRevision);
        }
        if repository(&git.args(&["remote", "get-url", "--push", "--all", "origin"]).ok_or(Unavailable)?).as_ref() != Some(&push) {
            return Err(ShipRefusal::WrongRepository);
        }
        if git.args(&["symbolic-ref", "--short", "HEAD"]).as_ref() != Some(&branch)
            || git.args(&["rev-parse", "HEAD"]).as_ref() != Some(&task.head_sha)
            || evidence::WorktreeId::of_task(op) != op.tree { return Err(Diverged) }
        check_clean(&root)?;
        Ok(Self { root, task, branch, default, upstream, push, ahead, original_base: place.commit.clone(),
            dirty: !seen.anchor.dirty.is_clean(), proof, watching })
    }

    fn execute(&self, press: Press) -> Result<(), ShipRefusal> {
        let (offer, remote) = ShipState::recheck(press, &self.checkout(), self.proof.as_ref())?.into_request();
        let task = offer.task;
        let repo = &task.repository;
        let path = repo.strip_prefix("github.com/").ok_or(ShipRefusal::WrongRepository)?;
        let sha = &task.head_sha;
        let gh = Tool(&self.root, "gh");
        match offer.action {
            Action::OpenPr => {
                Tool(&self.root, "git").args(&["push", "--", &remote, &format!("{sha}:refs/heads/{}", task.branch)])
                    .ok_or(Unavailable)?;
                gh.args(&["pr", "create", "--repo", repo, "--base", &task.base, "--head", &task.branch, "--fill"])
                    .ok_or(Unavailable)?;
            }
            Action::UpdateBranch(number) => {
                gh.args(&["api", "--method", "PUT", &format!("repos/{path}/pulls/{number}/update-branch"),
                    "-f", &format!("expected_head_sha={sha}")]).ok_or(Unavailable)?;
            }
            Action::MergePr(_) => {
                let proof = offer.verification.ok_or(ShipRefusal::IncompleteDiff)?;
                merge_once(&proof, |args| gh.args(args))?;
            }
        }
        Ok(())
    }
}

fn check_clean(root: &Path) -> Result<(), ShipRefusal> {
    let changes = Tool(root, "git").args(&["status", "--porcelain=v1", "--untracked-files=normal"]).ok_or(Unavailable)?;
    if changes.is_empty() { Ok(()) } else { Err(ShipRefusal::Dirty) }
}

/// A lost reply can mean the server already merged. Only a read may follow this call.
fn merge_once(proof: &Verification, run: impl FnOnce(&[&str]) -> Option<String>) -> Result<(), ShipRefusal> {
    run(&["pr", "merge", &proof.number.to_string(), "--repo", &proof.repository, "--merge",
        "--match-head-commit", &proof.head_sha]).map(|_| ()).ok_or(ShipRefusal::UncertainMerge)
}

impl ShipState {
    pub(crate) fn load(key: &str, stamp: &str, press: Option<Press>) -> (Option<Self>, bool) {
        let mut state = Self::default();
        let mut result = Snapshot::read(key, stamp, press.as_ref());
        if let Some(press) = press && let Ok(snapshot) = &result {
            match snapshot.execute(press) {
                Ok(()) => result = Snapshot::read(key, stamp, None),
                Err(ShipRefusal::InvalidProof) => {} // Show the fresh checklist that withdrew the offer.
                Err(why) => {
                    state.refusal = Some(why);
                    return (Some(state), true);
                }
            }
        }
        match result {
            Ok(snapshot) => {
                state.watching = snapshot.watching;
                state.refresh(&snapshot.checkout(), snapshot.proof.as_ref());
                state.review = snapshot.proof.as_ref().and_then(MergeProof::verification)
                    .filter(|v| v.base_sha != snapshot.original_base).cloned();
            }
            Err(Unavailable) => return (None, false),
            Err(why) => state.refusal = Some(why),
        }
        (Some(state), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn push_target_must_be_one_unambiguous_repository() {
        assert_eq!(repository("git@github.com:Owner/Repo.git").as_deref(), Some("github.com/owner/repo"));
        for url in ["https://github.com/a/b\nhttps://github.com/c/d", "https://github.com.evil/a/b", "git@github.com:../b"] {
            assert!(repository(url).is_none());
        }
    }

    use crate::assistant_tasks::merge_proof::{CheckPolicy, TestRisk};
    use crate::gitops::{Check, CheckState, Checks, Mergeable, Pr, PrState};
    use serde_json::json;

    fn pull(head: &str) -> (TaskHead, Pr) {
        let task = TaskHead { operation_id: OperationId::parse(&format!("task-{}", "1".repeat(32))).unwrap(),
            revision: 1, head_sha: head.into(), branch: "topic".into(), base: "main".into(), repository: "github.com/team/project".into() };
        let pr = Pr { number: 7, state: PrState::Open, draft: false, mergeable: Mergeable::Yes, review: None,
            head: task.branch.clone(), base: task.base.clone(), head_sha: task.head_sha.clone(), url: String::new(),
            title: String::new(), checks: Checks::of(vec![Check { name: "suite".into(), state: CheckState::Passed,
                workflow: None, url: None }]) };
        (task, pr)
    }

    fn detail(base: &str, head: &str) -> Value {
        json!({"number": 7, "state": "open", "draft": false, "mergeable_state": "clean",
            "head": {"ref": "topic", "sha": head, "repo": {"full_name":"team/project"}},
            "base": {"ref": "main", "sha": base, "repo": {"full_name":"team/project"}}})
    }

    #[test]
    fn contained_base_refreshes_the_actual_patch_and_invalidates_the_old_press() {
        let folder = crate::testkit::scratch::Scratch::new("merge-proof");
        let root = folder.create();
        let git = |args: &[&str]| {
            let mut command = std::process::Command::new("git");
            crate::testkit::git::hermetic(&mut command);
            let output = command.current_dir(root).args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
                .args(args).output().unwrap();
            assert!(output.status.success());
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        };
        let commit = |name| {
            git(&["add", "-A"]);
            git(&["commit", "--allow-empty", "-m", name]);
            git(&["rev-parse", "HEAD"])
        };
        git(&["init", "-q"]);
        let original = commit("start");
        let write = |path: &str, body: &[u8]| crate::atomic_file::write(&root.join(path), body, crate::atomic_file::PRIVATE).unwrap();
        std::fs::create_dir(root.join("tests")).unwrap();
        write("tests/unit.rs", b"#[test] fn works() {}
");
        let moved = commit("base adds a test");
        write("lib.rs", b"fn helper() {}
");
        let head = commit("change");
        let witness = evidence::GitWitness::default();
        let verify = |base: &str, head: &str, policy: Option<Value>| {
            let (task, pr) = pull(head);
            verify_pull(&task, &pr, &original, None, |path| {
                if path == "pulls/7" { Some(detail(base, head)) }
                else if path == format!("compare/{base}...{head}") { Some(json!({"behind_by": 0})) }
                else { policy.clone() }
            }, |from, to| witness.committed(root, from, to)).unwrap()
        };
        let policy = || Some(json!({"contexts": ["suite"]}));
        let first = verify(&original, &head, policy());
        let next = verify(&moved, &head, policy());
        let (task, _) = pull(&head);
        let now = Checkout { task: &task, branch: Some(&task.branch), default_branch: "main", dirty: false,
            remote: "origin", push_repository: &task.repository, upstream: None, authenticated: true, ahead_of_base: 1 };
        let plan = |proof| ShipPlan::prepare(&now, Some(proof)).unwrap();
        let key = next.verification().unwrap();
        assert_eq!(key.base_sha, moved);
        assert_eq!(first.verification().unwrap().base_sha, original);
        assert_ne!(key.diff_digest, first.verification().unwrap().diff_digest);
        assert_eq!(next.action_for(&task), Some(Action::MergePr(7)));
        assert_eq!(plan(&next).authorize(Some(plan(&first).offer().press_from_button())).unwrap_err(), StaleDiff);
        let mut old = plan(&next).offer().clone();
        old.verification.as_mut().unwrap().diff_digest = "0".repeat(64);
        assert_eq!(plan(&next).authorize(Some(old.press_from_button())).unwrap_err(), StaleDiff);
        assert!(plan(&next).authorize(Some(plan(&next).offer().press_from_button())).is_ok());
        for (policy, expected) in [(None, CheckPolicy::Unavailable), (Some(json!({"contexts": []})), CheckPolicy::Empty)] {
            let proof = verify(&moved, &head, policy);
            assert_eq!(proof.checklist().policy, expected);
            assert_eq!(proof.action_for(&task), None);
        }
        write("lib.rs", b"local edit
");
        assert_eq!(check_clean(root), Err(ShipRefusal::Dirty));
        assert_eq!(verify(&moved, &head, policy()).verification(), Some(key));
        assert_eq!(std::fs::read(root.join("lib.rs")).unwrap(), b"local edit
");
        git(&["rm", "tests/unit.rs"]);
        let deleted = commit("remove the test");
        // This deletion is invisible in the original comparison because the test arrived in B1.
        let proof = verify(&moved, &deleted, policy());
        assert_eq!(proof.checklist().test_risk, Some(TestRisk::Deleted));
        assert_eq!(proof.action_for(&pull(&deleted).0), None);

        write("large.rs", &vec![b'x'; crate::gitops::look::Bounds::default().patch + 1]);
        let large = commit("exceed the patch budget");
        let truncated = verify(&moved, &large, policy());
        assert!(!truncated.checklist().readable);
        assert!(truncated.verification().is_none());
        assert_eq!(truncated.action_for(&pull(&large).0), None);
    }

    #[test]
    fn remote_movement_is_distinct_from_a_diverged_worktree_or_incomplete_patch() {
        let (base, head, other) = ("a".repeat(40), "b".repeat(40), "c".repeat(40));
        let (task, pr) = pull(&head);
        let verify = |pr: &Pr, expected, last: Value| {
            let mut replies = [detail(&base, &head), json!({"contexts":["suite"]}), last].into_iter();
            verify_pull(&task, pr, &base, expected, |_| replies.next(), |_, _| None)
        };
        let moved = pull(&other).1;
        assert_eq!(verify(&moved, Some(&head), Value::Null).unwrap_err(), StaleHead);
        assert_eq!(verify(&moved, None, Value::Null).unwrap_err(), Diverged);
        assert_eq!(verify(&pr, None, detail(&base, &other)).unwrap_err(), StaleHead);
        assert_eq!(verify(&pr, None, detail(&other, &head)).unwrap_err(), StaleDiff);
        let truncated = verify(&pr, None, detail(&base, &head)).unwrap();
        assert!(!truncated.checklist().readable);
        assert!(truncated.verification().is_none());
        assert_eq!(truncated.action_for(&task), None);
    }

    #[test]
    fn uncertain_merge_response_never_repeats_the_write() {
        let key = Verification { repository: "github.com/team/project".into(), number: 7, base_sha: "a".repeat(40),
            head_sha: "b".repeat(40), diff_digest: "c".repeat(64) };
        let mut writes = 0;
        let result = merge_once(&key, |args| {
            assert!(args.ends_with(&["--match-head-commit", key.head_sha.as_str()]));
            writes += 1;
            None
        });
        assert_eq!(result, Err(ShipRefusal::UncertainMerge));
        assert_eq!(writes, 1);
    }
}
