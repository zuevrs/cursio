//! One instance per task. Refreshes can withdraw an offer but never accept it.
#![cfg(feature = "gui")]

use crate::assistant_tasks::merge_proof::MergeProof;
use crate::assistant_tasks::ship::{Authorized, Checkout, PrOfferState, Press, ShipPlan, ShipRefusal};
use gpui_kit::ClickEvent;

use crate::chat_ui::merge_proof_card::ShipState;
use crate::assistant_tasks::{evidence::{self, saved}, id::OperationId, merge_proof::{BaseState, Evidence},
    phase::Phase, record::{Access, Kind}, ship::{Action, TaskHead}, store::Tasks};
use std::path::{Path, PathBuf};
use serde_json::Value;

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
        if self.pending || self.offer.as_ref() != Some(shown) { return None; }
        self.pending = true;
        self.offer = None;
        Some(shown.press_from_button())
    }

    /// On the worker thread, after re-reading both the task book and repository.
    pub fn recheck(press: Press, now: &Checkout<'_>, proof: Option<&MergeProof>) -> Result<Authorized, ShipRefusal> {
        ShipPlan::prepare(now, proof)?.authorize(Some(press))
    }

    /// Also used after cancellation, a failed read or a timeout. Recovery needs a new lookup.
    pub fn finish(&mut self) { *self = Self::default(); }
}

struct Snapshot {
    root: PathBuf,
    task: TaskHead,
    branch: String,
    default: String,
    upstream: String,
    push: String,
    ahead: usize,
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

impl Snapshot {
    fn checkout(&self) -> Checkout<'_> {
        Checkout { task: &self.task, branch: Some(&self.branch), default_branch: &self.default,
            dirty: self.dirty, remote: "origin", push_repository: &self.push,
            upstream: (!self.upstream.is_empty()).then_some(self.upstream.as_str()), authenticated: true, ahead_of_base: self.ahead }
    }

    fn read(key: &str, stamp: &str) -> Option<Self> {
        let tasks = Tasks::here();
        let book = tasks.read();
        let op = book.get(&OperationId::parse(key)?)?;
        let place = op.place.as_ref()?;
        let people = crate::assistants::store::Store::here();
        if op.phase != Phase::Ended || op.access != Access::Edit || op.replaced_by.is_some()
            || op.report.as_ref()?.kind != Kind::Result || saved::identity(op)?.as_str() != stamp
            || !super::current_report(op, &op.report.as_ref()?.link) || !op.account.is_empty()
            || !super::super::assistant_space::source_is_current(&people.read(), &op.owner, &op.project, &op.caller)
            || crate::assistant_tasks::checkout::review_source(op).is_err()
            || saved::Proof::read(op).is_none_or(|proof| proof.reviewed(op) == Some(false) || proof.returned(op))
            || !saved::unchanged(op) { return None }
        let evidence::Look::Seen(seen) = evidence::look(op, tasks.now(), &people, &saved::ProjectTree(op)) else { return None };
        let root = PathBuf::from(&place.path);
        let git = Tool(&root, "git");
        let branch = git.args(&["symbolic-ref", "--short", "HEAD"])?;
        let upstream = git.args(&["for-each-ref", "--format=%(upstream:short)", &format!("refs/heads/{branch}")])?;
        let repo = repository(&git.args(&["remote", "get-url", "--all", "origin"])?)?;
        let push = repository(&git.args(&["remote", "get-url", "--push", "--all", "origin"])?)?;
        let info = api(&root, &repo, "")?;
        let default = info["default_branch"].as_str()?.to_owned();
        if info["permissions"]["push"].as_bool() != Some(true) { return None }
        let from = place.from.strip_suffix(&format!(" at {}", place.commit.get(..9)?)).unwrap_or(&place.from);
        let base = from.strip_prefix("origin/").unwrap_or(from).to_owned();
        if !crate::assistant_triggers::gate::WatchGateKind::BranchHead(base.clone()).valid()
            || !crate::assistant_triggers::gate::WatchGateKind::BranchHead(branch.clone()).valid() { return None }
        let task = TaskHead { operation_id: op.id.clone(), revision: op.changed, head_sha: seen.anchor.revision.clone(),
            branch: place.branch.clone(), base, repository: repo.clone() };
        let ahead = git.args(&["rev-list", "--count", &format!("{}..{}", place.commit, task.head_sha)])?.parse().ok()?;
        let mut watching = false;
        let proof = match crate::gitops::pr_for_branch(&root).ok()? {
            None => {
                // Check the explicit repository too. gh may default to an upstream fork.
                let pulls = Tool(&root, "gh").args(&["pr", "list", "--repo", &repo, "--head", &branch, "--state", "open", "--json", "number"])?;
                if !serde_json::from_str::<Value>(&pulls).ok()?.as_array()?.is_empty() { return None }
                None
            }
            Some(pr) => {
                if !pr.url.eq_ignore_ascii_case(&format!("https://{repo}/pull/{}", pr.number)) { return None }
                watching = pr.state == crate::gitops::PrState::Open
                    && (pr.mergeable == crate::gitops::Mergeable::Unknown
                        || matches!(pr.checks.summary, crate::gitops::Summary::Pending(_) | crate::gitops::Summary::Unknown)
                        || pr.checks.items.iter().any(|check| check.state == crate::gitops::CheckState::Pending));
                let detail = api(&root, &repo, &format!("pulls/{}", pr.number))?;
                let head = format!("github.com/{}", detail["head"]["repo"]["full_name"].as_str()?.to_ascii_lowercase());
                if detail["head"]["sha"].as_str()? != pr.head_sha || detail["base"]["ref"].as_str()? != task.base { return None }
                let base_sha = detail["base"]["sha"].as_str()?;
                let base = if base_sha == place.commit { BaseState::Current }
                    else if detail["mergeable_state"] == "behind" { BaseState::Behind }
                    else if base_sha.len() == 40 && base_sha.bytes().all(|b| b.is_ascii_hexdigit()) {
                        let compared = api(&root, &repo, &format!("compare/{base_sha}...{}", task.head_sha))?;
                        match compared["behind_by"].as_u64()? {
                            0 => BaseState::Current,
                            _ => BaseState::Behind,
                        }
                    } else { BaseState::Unknown };
                let policy = api(&root, &repo, &format!("branches/{}/protection/required_status_checks", task.base.replace('/', "%2F")));
                let required = policy.as_ref().and_then(|v| v["contexts"].as_array())
                    .and_then(|names| names.iter().map(Value::as_str).collect::<Option<Vec<_>>>()).unwrap_or_default();
                let diff_sha = if base_sha == place.commit { task.head_sha.as_str() } else { "" };
                Some(MergeProof::evaluate(&task, &Evidence { pr: &pr, head_repository: &head, base, checks_sha: &pr.head_sha,
                    required: &required, diff_sha, changes: &seen.changes, patch: &seen.patch }))
            }
        };
        if git.args(&["rev-parse", "HEAD"])? != task.head_sha || tasks.read().get(&op.id) != Some(op)
            || !git.args(&["status", "--porcelain=v1", "--untracked-files=normal"])?.is_empty()
            || repository(&git.args(&["remote", "get-url", "--push", "--all", "origin"])?)? != push
            || !super::super::assistant_space::source_is_current(&people.read(), &op.owner, &op.project, &op.caller) { return None }
        Some(Self { root, task, branch, default, upstream, push, ahead, dirty: !seen.anchor.dirty.is_clean(), proof, watching })
    }

    fn execute(&self, press: Press) -> Option<()> {
        let (offer, remote) = ShipState::recheck(press, &self.checkout(), self.proof.as_ref()).ok()?.into_request();
        let task = offer.task;
        let repo = &task.repository;
        let path = repo.strip_prefix("github.com/")?;
        let sha = &task.head_sha;
        match offer.action {
            Action::OpenPr => {
                Tool(&self.root, "git").args(&["push", "--", &remote, &format!("{sha}:refs/heads/{}", task.branch)])?;
                Tool(&self.root, "gh").args(&["pr", "create", "--repo", repo, "--base", &task.base, "--head", &task.branch, "--fill"])?;
            }
            Action::UpdateBranch(number) => {
                Tool(&self.root, "gh").args(&["api", "--method", "PUT", &format!("repos/{path}/pulls/{number}/update-branch"),
                    "-f", &format!("expected_head_sha={sha}")])?;
            }
            Action::MergePr(number) => {
                Tool(&self.root, "gh").args(&["pr", "merge", &number.to_string(), "--repo", repo, "--merge", "--match-head-commit", sha])?;
            }
        }
        Some(())
    }
}

impl ShipState {
    /// Each worker owns a single request. A failed write is never retried.
    pub(crate) fn load(key: &str, stamp: &str, press: Option<Press>) -> (Option<Self>, bool) {
        let mut state = Self::default();
        let mut failed = false;
        if let Some(press) = press {
            failed = Snapshot::read(key, stamp).and_then(|snapshot| snapshot.execute(press)).is_none();
            state.finish();
        }
        let Some(snapshot) = Snapshot::read(key, stamp) else { return (None, failed) };
        state.watching = snapshot.watching;
        state.refresh(&snapshot.checkout(), snapshot.proof.as_ref());
        (Some(state), failed)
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
}
