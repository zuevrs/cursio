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
}

impl PatrolPolicy {
    /// Translate the whole input to a fixed action. No input is passed to a shell.
    pub fn parse(line: &str) -> Option<Self> {
        match line {
            "git status" | "git status --short" => Some(Self::Status),
            "git branch" | "git branch --list" => Some(Self::Branches),
            "git log --oneline" => Some(Self::RecentCommits),
            "git ls-files" => Some(Self::TrackedFiles),
            _ => None,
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
        };
        cmd.args(args);
        let text = String::from_utf8(gate_probes::run(cmd)?).ok()?;
        Some(text.lines().take(4096).map(str::to_owned).collect())
    }

    /// The enclosing trigger provides the next scheduled time. A retry may
    /// postpone it. Replaying a handled moment never runs the command twice.
    pub fn poll(self, file: &Path, project: &Path, roots: &[PathBuf], due: i64, now: i64) -> io::Result<Vec<String>> {
        SeenLedger::step(file, due, now, || self.read(project, roots))
    }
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
        for text in ["git status", "git branch --list", "git log --oneline", "git ls-files"] {
            assert!(PatrolPolicy::parse(text).is_some());
            for token in [";", "&&", "||", "|", ">", "<", "`", "$(", "\n", "\r", "&", "\0"] {
                assert!(PatrolPolicy::parse(&format!("{text}{token}id")).is_none());
            }
        }
        for text in ["git checkout a", "git clean -f", "git reset", "git branch -D a", "git log --output=x",
            "git -c x=y status", "sh -c 'git status'", "rm x", "touch x", "git ls-files ../../x"] {
            assert!(PatrolPolicy::parse(text).is_none());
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
