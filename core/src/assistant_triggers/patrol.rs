//! A patrol runs one approved read at a scheduled moment. The scheduler
//! supplies Unix seconds and holds the patrol's turn while updating its file.
use super::{gate, gate_probes};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum PatrolPolicy {
    Status,
    Branches,
    RecentCommits,
    TrackedFiles,
    PrReactions(u32),
}

impl PatrolPolicy {
    /// Translate the whole input to a fixed action. No input is passed to a shell.
    pub fn parse(line: &str) -> Option<Self> {
        match line {
            "git status" | "git status --short" => Some(Self::Status),
            "git branch" | "git branch --list" => Some(Self::Branches),
            "git log --oneline" => Some(Self::RecentCommits),
            "git ls-files" => Some(Self::TrackedFiles),
            _ => {
                let digits = line.strip_prefix("pr-reactions ")?;
                let number = digits.parse::<u32>().ok()?;
                (number > 0 && number <= i32::MAX as u32 && number.to_string() == digits).then_some(Self::PrReactions(number))
            }
        }
    }

    fn read(self, project: &Path, roots: &[PathBuf]) -> Option<Vec<String>> {
        let mut cmd = gate_probes::project_command("git", project, roots)?;
        cmd.args(["--no-pager", "-c", "color.ui=false", "-c", "core.quotePath=true"]);
        let args: &[&str] = match self {
            Self::Status => &["status", "--porcelain=v1", "--ignore-submodules=all"],
            Self::Branches => &["branch", "--list", "--format=%(refname:short)"],
            Self::RecentCommits => &["log", "-30", "--no-show-signature", "--format=%H %s"],
            Self::TrackedFiles => &["ls-files"],
            Self::PrReactions(_) => return None,
        };
        cmd.args(args);
        let text = String::from_utf8(gate_probes::run(cmd)?).ok()?;
        Some(text.lines().take(4096).map(str::to_owned).collect())
    }

    /// The enclosing trigger provides the next scheduled time. A retry may
    /// postpone it. Replaying a handled moment never runs the command twice.
    pub fn poll(self, file: &Path, project: &Path, roots: &[PathBuf], due: i64, now: i64) -> io::Result<Vec<String>> {
        if let Self::PrReactions(number) = self {
            let probe = Github { project, roots };
            return Ok(match reactions(file, due, now, number, &probe)? {
                gate::GateDecision::WakeDelta { new, .. } => new.lines().map(str::to_owned).collect(),
                _ => Vec::new(),
            })
        }
        SeenLedger::step(file, due, now, || self.read(project, roots))
    }
}

trait PrProbe {
    fn fetch(&self, number: u32) -> Option<serde_json::Value>;
}

struct Github<'a> {
    project: &'a Path,
    roots: &'a [PathBuf],
}

impl PrProbe for Github<'_> {
    #[cfg(not(test))]
    fn fetch(&self, number: u32) -> Option<serde_json::Value> {
        // Sample only a few check annotations, never job logs, review bodies or author names.
        let query = "query($owner:String!,$repo:String!,$number:Int!) {
            repository(owner:$owner,name:$repo) { pullRequest(number:$number) {
                number state headRefOid mergeStateStatus mergeable reviewDecision isDraft
                commits(last:1) { nodes { commit { oid statusCheckRollup {
                    state contexts(first:20) { nodes { ... on CheckRun {
                        conclusion annotations(first:2) { nodes { annotationLevel message } }
                    } } }
                } } } }
                reviewThreads(last:100) { pageInfo { hasPreviousPage } nodes { isResolved isOutdated } }
            } }
        }";
        let mut cmd = gate_probes::project_command("gh", self.project, self.roots)?;
        cmd.args(["api", "graphql", "-F", "owner={owner}", "-F", "repo={repo}",
            "-F", &format!("number={number}"), "-f", &format!("query={query}")]);
        let result: serde_json::Value = serde_json::from_slice(&gate_probes::run(cmd)?).ok()?;
        if result.get("errors").is_some() { return None }
        result.pointer("/data/repository/pullRequest").cloned()
    }

    #[cfg(test)]
    fn fetch(&self, _: u32) -> Option<serde_json::Value> {
        let _ = (self.project, self.roots);
        None
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum Reaction {
    CiFailed,
    ChangesRequested,
    UnresolvedReview,
    MergeConflict,
    BaseBehind,
    ApprovedReady,
}

/// Data for a human review. Deliberately has no conversion to a ship offer, proof or press.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ReactionDraft {
    pub number: u32,
    pub head: String,
    pub kind: Reaction,
    pub suggestion: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<String>,
}

impl ReactionDraft {
    fn key(&self) -> String {
        // Preserve existing ledger keys across upgrades. Exclude changing logs and wording.
        let tag = match self.kind {
            Reaction::CiFailed => "CI failed",
            Reaction::ChangesRequested => "changes requested",
            Reaction::UnresolvedReview => "unresolved review",
            Reaction::MergeConflict => "check base and merge conflicts",
            Reaction::BaseBehind => "base behind",
            Reaction::ApprovedReady => "approved ready",
        };
        format!("PR #{} at {}: {tag}", self.number, self.head)
    }
}

fn failure_excerpt(rollup: &serde_json::Value) -> Option<String> {
    let checks = rollup.pointer("/contexts/nodes")?.as_array()?;
    checks.iter().take(20).filter(|check| matches!(check["conclusion"].as_str(), Some("FAILURE" | "TIMED_OUT")))
        .filter_map(|check| check.pointer("/annotations/nodes")?.as_array())
        .flat_map(|annotations| annotations.iter().take(2))
        .filter(|note| note["annotationLevel"] == "FAILURE")
        .filter_map(|note| note["message"].as_str())
        .find_map(|message| {
            // Mask the complete diagnostic before cutting it. Never cut through a credential.
            if message.len() > 16384 { return None }
            let safe = crate::report::redact(message);
            let line = safe.lines().map(str::trim).find(|line| !line.is_empty())?;
            if line.chars().any(|c| c.is_control() || crate::wire::is_turning(c) || matches!(c, '\u{2028}' | '\u{2029}')) {
                return None
            }
            Some(crate::graphemes::head_bytes(line, 192).to_owned())
        })
}

pub fn classify(number: u32, pr: &serde_json::Value) -> Option<Vec<ReactionDraft>> {
    use Reaction::*;
    if number == 0 || pr["number"].as_u64()? != u64::from(number) { return None }
    match pr["state"].as_str()? {
        "CLOSED" | "MERGED" => return Some(Vec::new()),
        "OPEN" => {}
        _ => return None,
    }
    let head = pr["headRefOid"].as_str()?;
    if !crate::assistant_tasks::ship::full_sha(head) { return None }
    let commit = pr.pointer("/commits/nodes/0/commit")?;
    if commit["oid"].as_str()? != head { return None }
    let rollup = &commit["statusCheckRollup"];
    let mut unresolved = false;
    for row in pr.pointer("/reviewThreads/nodes")?.as_array()? {
        unresolved |= !row["isResolved"].as_bool()? && !row["isOutdated"].as_bool()?;
    }
    let mut drafts = Vec::new();
    let mut add = |kind, suggestion, excerpt| drafts.push(ReactionDraft {
        number, head: head.to_ascii_lowercase(), kind, suggestion, excerpt,
    });
    if matches!(rollup["state"].as_str(), Some("FAILURE" | "ERROR")) {
        add(CiFailed, "Inspect the failed check and propose a fix.", failure_excerpt(rollup));
    }
    if pr["mergeable"] == "CONFLICTING" || pr["mergeStateStatus"] == "DIRTY" {
        add(MergeConflict, "Review conflicting changes against the base.", None);
    } else if pr["mergeStateStatus"] == "BEHIND" {
        add(BaseBehind, "Review the base update.", None);
    }
    if pr["reviewDecision"] == "CHANGES_REQUESTED" {
        add(ChangesRequested, "Review requested changes and draft a response.", None);
    } else if unresolved {
        add(UnresolvedReview, "Check unresolved review threads.", None);
    }
    if pr["reviewDecision"] == "APPROVED" && pr["isDraft"] == false && !unresolved
        && pr["reviewThreads"]["pageInfo"]["hasPreviousPage"] == false
        && rollup["state"] == "SUCCESS" && pr["mergeable"] == "MERGEABLE" && pr["mergeStateStatus"] == "CLEAN"
    {
        add(ApprovedReady, "Verify merge evidence and ask for human approval.", None);
    }
    Some(drafts)
}

fn reactions(file: &Path, due: i64, now: i64, number: u32, probe: &dyn PrProbe) -> io::Result<gate::GateDecision> {
    let fresh = SeenLedger::step_by(file, due, now, || classify(number, &probe.fetch(number)?), ReactionDraft::key)?;
    let lines = fresh.iter().map(serde_json::to_string).collect::<Result<Vec<_>, _>>()?;
    Ok(if lines.is_empty() { gate::GateDecision::Unchanged } else {
        gate::GateDecision::WakeDelta { old: String::new(), new: lines.join("\n") }
    })
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct PatrolBackoff {
    failures: u8,
    retry_at: i64,
}

impl PatrolBackoff {
    pub fn ready(&self, now: i64) -> bool {
        now >= self.retry_at
    }

    fn failed(&mut self, now: i64) {
        let delay = (60_i64 << self.failures.min(6)).min(3600);
        self.failures = self.failures.saturating_add(1);
        self.retry_at = now.saturating_add(delay);
    }
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct SeenLedger {
    seen: VecDeque<String>,
    handled: Option<i64>,
    backoff: PatrolBackoff,
}

impl SeenLedger {
    fn step(file: &Path, due: i64, now: i64, read: impl FnOnce() -> Option<Vec<String>>) -> io::Result<Vec<String>> {
        Self::step_by(file, due, now, read, String::clone)
    }

    fn step_by<T>(file: &Path, due: i64, now: i64, read: impl FnOnce() -> Option<Vec<T>>,
        identity: impl Fn(&T) -> String) -> io::Result<Vec<T>>
    {
        let mut ledger: Self = gate::load(file)?;
        if now < due || ledger.handled.is_some_and(|last| due <= last) || !ledger.backoff.ready(now) {
            return Ok(Vec::new())
        }
        let mut fresh = Vec::new();
        if let Some(items) = read() {
            ledger.handled = Some(due);
            ledger.backoff = PatrolBackoff::default();
            let mut known: std::collections::HashSet<_> = ledger.seen.iter().cloned().collect();
            for item in items {
                let id = identity(&item);
                let key = crate::sha256::hex(id.as_bytes());
                if !id.is_empty() && known.insert(key.clone()) {
                    ledger.seen.push_back(key);
                    fresh.push(item);
                }
            }
            while ledger.seen.len() > 8192 { ledger.seen.pop_front(); }
        } else {
            ledger.backoff.failed(now);
        }
        gate::save(file, &ledger)?;
        Ok(fresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_complete_reads_are_accepted() {
        for text in ["git status", "git branch --list", "git log --oneline", "git ls-files", "pr-reactions 42"] {
            assert!(PatrolPolicy::parse(text).is_some());
            for token in [";", "&&", "||", "|", ">", "<", "`", "$(", "\n", "\r", "&", "\0"] {
                assert!(PatrolPolicy::parse(&format!("{text}{token}id")).is_none());
            }
        }
        for text in ["pr-reactions 0", "pr-reactions -1", "pr-reactions 1 --help", "git checkout a", "git clean -f", "git reset", "git branch -D a", "git log --output=x",
            "git -c x=y status", "sh -c 'git status'", "rm x", "touch x", "git ls-files ../../x"] {
            assert!(PatrolPolicy::parse(text).is_none());
        }
    }

    #[test]
    fn pr_reactions_are_independent_durable_and_scoped_to_the_head() {
        use gate::GateDecision::{Unchanged, WakeDelta};
        use serde_json::json;
        struct Fake(serde_json::Value);
        impl PrProbe for Fake {
            fn fetch(&self, _: u32) -> Option<serde_json::Value> { Some(self.0.clone()) }
        }
        let file = crate::testkit::scratch::fresh("pr-reactions").join("seen");
        let sample = |number, head: &str, ci: &str, merge: &str, resolved, outdated| Fake(json!({
            "number":number,"state":"OPEN","headRefOid":head,"mergeStateStatus":merge,
            "commits":{"nodes":[{"commit":{"oid":head,"statusCheckRollup":{"state":ci}}}]},
            "reviewThreads":{"nodes":[{"isResolved":resolved,"isOutdated":outdated}]}
        }));
        let a = "a".repeat(40);
        let b = "b".repeat(40);
        let tick = |due, number, probe: &Fake| reactions(&file, due, due, number, probe).unwrap();
        assert_eq!(tick(1, 7, &sample(7, &a, "SUCCESS", "CLEAN", false, true)), Unchanged);
        let failure = sample(7, &a, "FAILURE", "BEHIND", true, false);
        assert!(matches!(tick(2, 7, &failure), WakeDelta { new, .. } if new.lines().count() == 2));
        assert_eq!(tick(3, 7, &failure), Unchanged);
        let review = sample(7, &a, "FAILURE", "DIRTY", false, false);
        // Becoming conflicted after falling behind is a distinct event, alongside the new review.
        assert!(matches!(tick(4, 7, &review), WakeDelta { new, .. } if new.lines().count() == 2));
        assert_eq!(tick(5, 7, &review), Unchanged);
        for (due, number) in [(6, 7), (7, 8)] {
            let next = sample(number, &b, "ERROR", "DIRTY", false, false);
            assert!(matches!(tick(due, number, &next), WakeDelta { new, .. } if new.lines().count() == 3));
        }
    }

    #[test]
    fn readiness_needs_complete_current_evidence_and_never_overrides_feedback() {
        use serde_json::json;
        let head = "b".repeat(40);
        let mut pr = json!({
            "number":7, "state":"OPEN", "headRefOid":head, "mergeStateStatus":"CLEAN", "mergeable":"MERGEABLE",
            "isDraft":false, "reviewDecision":"APPROVED",
            "commits":{"nodes":[{"commit":{"oid":head,"statusCheckRollup":{"state":"SUCCESS"}}}]},
            "reviewThreads":{"nodes":[],"pageInfo":{"hasPreviousPage":false}}
        });
        let drafts = classify(7, &pr).unwrap();
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].kind, Reaction::ApprovedReady);
        for path in ["/isDraft", "/reviewDecision", "/mergeable", "/mergeStateStatus",
            "/commits/nodes/0/commit/statusCheckRollup/state", "/reviewThreads/pageInfo/hasPreviousPage"] {
            let mut partial = pr.clone();
            *partial.pointer_mut(path).unwrap() = serde_json::Value::Null;
            assert!(classify(7, &partial).unwrap().is_empty());
        }
        pr["reviewThreads"]["nodes"] = json!([{"isResolved":false, "isOutdated":false}]);
        let open = classify(7, &pr).unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].kind, Reaction::UnresolvedReview);
        pr["reviewDecision"] = json!("CHANGES_REQUESTED");
        pr["mergeable"] = json!("CONFLICTING");
        let kinds = classify(7, &pr).unwrap().into_iter().map(|d| d.kind).collect::<Vec<_>>();
        assert_eq!(kinds, [Reaction::MergeConflict, Reaction::ChangesRequested]);
        pr["headRefOid"] = json!("c".repeat(40));
        assert!(classify(7, &pr).is_none());
    }

    #[test]
    fn annotation_text_is_scrubbed_bounded_and_excluded_from_the_durable_identity() {
        use serde_json::json;
        struct Failed(String);
        impl PrProbe for Failed {
            fn fetch(&self, number: u32) -> Option<serde_json::Value> {
                let head = "f".repeat(40);
                let check = json!({"conclusion":"FAILURE","annotations":{"nodes":[
                    {"annotationLevel":"FAILURE","message":self.0}
                ]}});
                let rollup = json!({"state":"FAILURE","contexts":{"nodes":[check]}});
                Some(json!({
                    "number":number,"state":"OPEN","headRefOid":head,
                    "commits":{"nodes":[{"commit":{"oid":head,"statusCheckRollup":rollup}}]},
                    "reviewThreads":{"nodes":[]}
                }))
            }
        }
        let file = crate::testkit::scratch::fresh("patrol-redact").join("seen");
        let first = Failed(format!("build failed token=hiddenvalue {}\nsecond line", "é".repeat(300)));
        let gate::GateDecision::WakeDelta { new, .. } = reactions(&file, 1, 1, 7, &first).unwrap() else { panic!() };
        let draft: serde_json::Value = serde_json::from_str(&new).unwrap();
        assert_eq!(draft["kind"], "CiFailed");
        let excerpt = draft["excerpt"].as_str().unwrap();
        assert!(excerpt.starts_with("build failed") && excerpt.len() <= 192 && !excerpt.contains("hiddenvalue"));
        assert!(!std::fs::read_to_string(&file).unwrap().contains("build failed"));
        assert_eq!(reactions(&file, 2, 2, 7, &Failed("different".into())).unwrap(), gate::GateDecision::Unchanged);
        let huge = Failed("x".repeat(20_000));
        assert!(classify(7, &huge.fetch(7).unwrap()).unwrap()[0].excerpt.is_none());
    }

    #[test]
    fn schedule_and_failed_attempts_survive_restart() {
        let dir = crate::atomic_file::kit::folder("patrol-due");
        let file = dir.join("seen");
        let step = |due, now, read: fn() -> Option<Vec<String>>| SeenLedger::step(&file, due, now, read).unwrap();
        assert!(step(10, 9, || unreachable!()).is_empty());
        assert!(step(10, 10, || None).is_empty());
        assert!(step(10, 69, || unreachable!()).is_empty());
        assert!(step(10, 70, || None).is_empty());
        assert!(step(10, 189, || unreachable!()).is_empty());
        assert_eq!(step(10, 190, || Some(vec!["a".into(), "a".into()])), ["a"]);
        assert!(step(10, 191, || unreachable!()).is_empty());
        assert!(step(11, 191, || None).is_empty());
        assert_eq!(step(11, 251, || Some(vec!["a".into(), "b".into()])), ["b"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn repeated_failures_stop_growing_at_an_hour() {
        let mut backoff = PatrolBackoff::default();
        for _ in 0..300 { backoff.failed(100); }
        assert!(!backoff.ready(3699));
        assert!(backoff.ready(3700));
    }
}
