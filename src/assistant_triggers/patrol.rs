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
        // One bounded request. Never retrieve review bodies, check logs or author names.
        let query = "query($owner:String!,$repo:String!,$number:Int!) {
            repository(owner:$owner,name:$repo) { pullRequest(number:$number) {
                number state headRefOid mergeStateStatus mergeable
                commits(last:1) { nodes { commit { oid statusCheckRollup { state } } } }
                reviewThreads(last:100) { nodes { isResolved isOutdated } }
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

fn reaction_items(number: u32, pr: &serde_json::Value) -> Option<Vec<String>> {
    if pr["number"].as_u64()? != u64::from(number) { return None }
    match pr["state"].as_str()? {
        "CLOSED" | "MERGED" => return Some(Vec::new()),
        "OPEN" => {}
        _ => return None,
    }
    let head = pr["headRefOid"].as_str()?;
    if !matches!(head.len(), 40 | 64) || !head.bytes().all(|b| b.is_ascii_hexdigit()) { return None }
    let commit = pr.pointer("/commits/nodes/0/commit")?;
    if commit["oid"].as_str()? != head { return None }
    let mut items = Vec::new();
    let mut add = |kind: &str| items.push(format!("PR #{number} at {head}: {kind}"));
    if matches!(commit["statusCheckRollup"]["state"].as_str(), Some("FAILURE" | "ERROR")) {
        add("CI failed");
    }
    if pr["mergeable"] == "CONFLICTING" || matches!(pr["mergeStateStatus"].as_str(), Some("BEHIND" | "DIRTY")) {
        add("check base and merge conflicts");
    }
    if pr.pointer("/reviewThreads/nodes")?.as_array()?.iter().any(|row| row["isResolved"] == false && row["isOutdated"] == false) {
        add("unresolved review");
    }
    Some(items)
}

/// Each canonical line is one (PR, full head, kind) key. Commit all simultaneous
/// reactions together before waking the scheduled Thread.
fn reactions(file: &Path, due: i64, now: i64, number: u32, probe: &dyn PrProbe) -> io::Result<gate::GateDecision> {
    let fresh = SeenLedger::step(file, due, now, || reaction_items(number, &probe.fetch(number)?))?;
    Ok(if fresh.is_empty() { gate::GateDecision::Unchanged } else {
        gate::GateDecision::WakeDelta { old: String::new(), new: fresh.join("\n") }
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
                let key = crate::sha256::hex(item.as_bytes());
                if !item.is_empty() && known.insert(key.clone()) {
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
        assert!(matches!(tick(4, 7, &review), WakeDelta { new, .. } if new.lines().count() == 1));
        assert_eq!(tick(5, 7, &review), Unchanged);
        for (due, number) in [(6, 7), (7, 8)] {
            let next = sample(number, &b, "ERROR", "DIRTY", false, false);
            assert!(matches!(tick(due, number, &next), WakeDelta { new, .. } if new.lines().count() == 3));
        }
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
