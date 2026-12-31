//! A patrol runs one approved read at a scheduled moment. The scheduler
//! supplies Unix seconds and holds the patrol's turn while updating its file.
use super::gate_probes;
use serde::{Deserialize, Serialize};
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
        Some(text.lines().map(str::to_owned).collect())
    }

    /// Rebuild the payload from the current approved read. Only identities go on disk.
    pub(super) fn sample(self, project: &Path) -> Option<Vec<(String, String)>> {
        let roots = &[project.to_owned()];
        if let Self::PrReactions(number) = self {
            let probe = Github { project, roots };
            return classify(number, &probe.fetch(number)?)?.into_iter()
                .map(|draft| Some((draft.key(), serde_json::to_string(&draft).ok()?))).collect()
        }
        self.read(project, roots)?.into_iter().filter(|line| !line.is_empty()).map(|line| {
            let safe = crate::report::redact(&line);
            let text = crate::graphemes::head_bytes(crate::graphemes::head(&safe, 100), 400);
            Some((line, serde_json::to_string(text).ok()?))
        }).collect()
    }
}

/// Fixed local reads only. A non-repository can still have task suggestions.
/// Never discover an ancestor repository or follow a redirected gitdir.
#[derive(Default)]
pub struct LocalSignals {
    pub dirty: Vec<String>,
    pub commits: Vec<String>,
    pub ahead: Option<Ahead>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Ahead {
    pub branch: String,
    pub head: String,
    pub count: usize,
}

// Read all the branch fields from the same porcelain snapshot. An unborn,
// detached or untracked branch cannot supply a meaningful comparison.
fn ahead(status: &str) -> Option<Ahead> {
    let field = |key: &str| status.split('\0').find_map(|line| line.strip_prefix(key));
    let branch = field("# branch.head ")?;
    let head = field("# branch.oid ")?;
    field("# branch.upstream ").filter(|s| !s.is_empty())?;
    let count = field("# branch.ab +")?.split_once(" -")?.0.parse().ok()?;
    if count == 0 || !crate::assistant_tasks::ship::full_sha(head)
        || !super::gate::WatchGateKind::BranchHead(branch.into()).valid()
        || crate::assistant_grants::scrub::text(branch) != branch { return None }
    Some(Ahead { branch: branch.into(), head: head.into(), count })
}

pub fn look_in(grant: &crate::assistants::boundary::Cleared, focus: &str) -> Option<LocalSignals> {
    let root = &grant.root;
    if root != &grant.folder || crate::os_fs::canonical(root).ok()? != *root { return None }
    let marker = root.join(".git");
    match marker.symlink_metadata() {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Some(LocalSignals::default()),
        Ok(meta) if meta.is_dir() => {}
        _ => return None,
    }
    for file in ["config", "HEAD", "index", "objects", "objects/info", "refs", "packed-refs", "commondir", "objects/info/alternates"] {
        let path = marker.join(file);
        match path.symlink_metadata() {
            Ok(meta) if !meta.is_symlink() && !matches!(file, "objects/info/alternates" | "commondir") => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return None,
        }
    }
    let read = |args: &[&str]| {
        let mut cmd = gate_probes::project_command("git", root, std::slice::from_ref(root))?;
        cmd.env("GIT_NO_REPLACE_OBJECTS", "1").env("GIT_ALLOW_PROTOCOL", "")
            .env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
            .args(["--no-pager", "-c", "core.fsmonitor=false", "-c", "core.untrackedCache=false",
                "-c", "core.hooksPath=/dev/null", "-c", "log.showSignature=false"]).args(args);
        String::from_utf8(gate_probes::run(cmd)?).ok()
    };
    // A clean filter could run a program even in git status. Do not
    // evaluate includes, external helpers or repository-specific filters.
    let keys = read(&["config", "--file", ".git/config", "--no-includes", "--name-only", "--list"])?;
    if keys.lines().any(|key| ["filter.", "include.", "includeif.", "core.attributesfile", "core.excludesfile",
        "core.worktree", "extensions.worktreeconfig", "diff.external"].iter().any(|name| key.to_lowercase().starts_with(name))) {
        return None;
    }
    let status = read(&["status", "--porcelain=v2", "--branch", "--ahead-behind", "--no-renames", "-z", "--ignore-submodules=all"])?;
    let dirty = status.split('\0').filter_map(|row| match row.as_bytes().first()? {
        b'?' => row.strip_prefix("? "),
        b'1' => row.splitn(9, ' ').nth(8),
        b'u' => row.splitn(11, ' ').nth(10),
        _ => None,
    }).filter(|path| {
        !path.is_empty() && path.len() <= 512 && !path.chars().any(|c| c.is_control() || crate::wire::is_turning(c))
            && Path::new(path).components().all(|c| matches!(c, std::path::Component::Normal(_)))
            && !crate::assistant_tasks::evidence::private_path(path) && crate::report::redact(path) == *path
    }).take(100).map(str::to_owned).collect();
    let mut commits = Vec::new();
    if !focus.trim().is_empty() {
        let words = focus.to_lowercase();
        let log = read(&["log", "-30", "--no-show-signature", "--format=%H %s"]).unwrap_or_default();
        for row in log.lines() {
            if let Some((hash, title)) = row.split_once(' ') && crate::assistant_tasks::ship::full_sha(hash)
                && words.split_whitespace().any(|word| title.to_lowercase().contains(word)) {
                commits.push(hash.to_owned());
            }
        }
    }
    Some(LocalSignals { dirty, commits, ahead: ahead(&status) })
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
                    state contexts(first:100) { nodes { ... on CheckRun {
                        id
                        conclusion annotations(first:2) { nodes { annotationLevel message } }
                    } ... on StatusContext { id state } } }
                } } } }
                reviewThreads(last:100) { pageInfo { hasPreviousPage } nodes { id isResolved isOutdated } }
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
        let _ = self.roots;
        serde_json::from_slice(&std::fs::read(self.project.join("fake-gh.json")).ok()?).ok()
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    pub suggestion: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<String>,
}

impl ReactionDraft {
    fn key(&self) -> String {
        // Provider wording, excerpts and list order do not identify a transition.
        serde_json::json!([self.number, self.head, self.kind, self.source_id, self.state]).to_string()
    }
}

fn failure_excerpt(check: &serde_json::Value) -> Option<String> {
    check.pointer("/annotations/nodes")?.as_array()?.iter().take(2)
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
    let mut unresolved = Vec::new();
    for row in pr.pointer("/reviewThreads/nodes")?.as_array()? {
        if !row["isResolved"].as_bool()? && !row["isOutdated"].as_bool()? {
            unresolved.push(row);
        }
    }
    let mut drafts = Vec::new();
    let mut add = |kind, suggestion, source_id, state, excerpt| drafts.push(ReactionDraft {
        number, head: head.to_ascii_lowercase(), kind, suggestion, source_id, state, excerpt,
    });
    let id = |row: &serde_json::Value| row["id"].as_str().filter(|s| !s.is_empty() && s.len() <= 256).map(str::to_owned);
    let mut failures = false;
    for check in rollup.pointer("/contexts/nodes").and_then(|v| v.as_array()).into_iter().flatten() {
        let state = check["conclusion"].as_str().or_else(|| check["state"].as_str());
        if let Some(state @ ("FAILURE" | "ERROR" | "TIMED_OUT" | "ACTION_REQUIRED" | "STARTUP_FAILURE")) = state {
            failures = true;
            add(CiFailed, "Inspect the failed check and propose a fix.", id(check), Some(state.into()), failure_excerpt(check));
        }
    }
    if !failures && let Some(state @ ("FAILURE" | "ERROR")) = rollup["state"].as_str() {
        add(CiFailed, "Inspect the failed check and propose a fix.", None, Some(state.into()), None);
    }
    if pr["mergeable"] == "CONFLICTING" || pr["mergeStateStatus"] == "DIRTY" {
        add(MergeConflict, "Review conflicting changes against the base.", None, None, None);
    } else if pr["mergeStateStatus"] == "BEHIND" {
        add(BaseBehind, "Review the base update.", None, None, None);
    }
    if pr["reviewDecision"] == "CHANGES_REQUESTED" {
        add(ChangesRequested, "Review requested changes and draft a response.", None, None, None);
    }
    for thread in &unresolved {
        add(UnresolvedReview, "Check unresolved review threads.", id(thread), None, None);
    }
    if pr["reviewDecision"] == "APPROVED" && pr["isDraft"] == false && unresolved.is_empty()
        && pr["reviewThreads"]["pageInfo"]["hasPreviousPage"] == false
        && rollup["state"] == "SUCCESS" && pr["mergeable"] == "MERGEABLE" && pr["mergeStateStatus"] == "CLEAN"
    {
        add(ApprovedReady, "Verify merge evidence and ask for human approval.", None, None, None);
    }
    Some(drafts)
}

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct PatrolBackoff {
    failures: u8,
    pub(super) retry_at: i64,
}

impl PatrolBackoff {
    pub fn ready(&self, now: i64) -> bool {
        now >= self.retry_at
    }

    pub(super) fn failed(&mut self, now: i64) {
        let delay = (60_i64 << self.failures.min(6)).min(3600);
        self.failures = self.failures.saturating_add(1);
        self.retry_at = now.saturating_add(delay);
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
        use serde_json::json;
        let dir = crate::testkit::scratch::fresh("pr-reactions");
        let sample = |number, head: &str, ci: &str, merge: &str, resolved, outdated| json!({
            "number":number,"state":"OPEN","headRefOid":head,"mergeStateStatus":merge,
            "commits":{"nodes":[{"commit":{"oid":head,"statusCheckRollup":{"state":ci}}}]},
            "reviewThreads":{"nodes":[{"isResolved":resolved,"isOutdated":outdated}]}
        });
        let a = "a".repeat(40);
        let b = "b".repeat(40);
        let tick = |number, pr: &serde_json::Value| {
            crate::atomic_file::write(&dir.join("fake-gh.json"), &serde_json::to_vec(pr).unwrap(), crate::atomic_file::PRIVATE).unwrap();
            PatrolPolicy::PrReactions(number).sample(&dir).unwrap().into_iter().map(|(key, _)| key).collect::<std::collections::HashSet<_>>()
        };
        assert!(tick(7, &sample(7, &a, "SUCCESS", "CLEAN", false, true)).is_empty());
        let failure = tick(7, &sample(7, &a, "FAILURE", "BEHIND", true, false));
        assert_eq!(failure.len(), 2);
        let review = tick(7, &sample(7, &a, "FAILURE", "DIRTY", false, false));
        assert_eq!(review.difference(&failure).count(), 2);
        let other = tick(7, &sample(7, &b, "ERROR", "DIRTY", false, false));
        assert_eq!(other.difference(&review).count(), 3);
        assert!(other.is_disjoint(&tick(8, &sample(8, &b, "ERROR", "DIRTY", false, false))));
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
        // A requested change and an open discussion are independent findings.
        assert_eq!(kinds, [Reaction::MergeConflict, Reaction::ChangesRequested, Reaction::UnresolvedReview]);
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
        let draft = |message| classify(7, &Failed(message).fetch(7).unwrap()).unwrap().remove(0);
        let first = draft(format!("build failed token=hiddenvalue {}\nsecond line", "é".repeat(300)));
        assert_eq!(first.kind, Reaction::CiFailed);
        let excerpt = first.excerpt.as_deref().unwrap();
        assert!(excerpt.starts_with("build failed") && excerpt.len() <= 192 && !excerpt.contains("hiddenvalue"));
        assert!(!first.key().contains("build failed"));
        assert_eq!(first.key(), draft("different".into()).key());
        assert!(draft("x".repeat(20_000)).excerpt.is_none());
    }

    #[test]
    fn backoff_survives_restart() {
        let file = crate::testkit::scratch::fresh("patrol-due").join("retry");
        for (now, next) in [(10, 70), (70, 190)] {
            let mut state: PatrolBackoff = super::super::gate::load(&file).unwrap();
            assert!(state.ready(now));
            state.failed(now);
            super::super::gate::save(&file, &state).unwrap();
            assert!(!state.ready(next - 1));
            assert!(state.ready(next));
        }
    }

    #[test]
    fn repeated_failures_stop_growing_at_an_hour() {
        let mut backoff = PatrolBackoff::default();
        for _ in 0..300 { backoff.failed(100); }
        assert!(!backoff.ready(3699));
        assert!(backoff.ready(3700));
    }
}
