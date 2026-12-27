use super::*;
use crate::gitops::return_edits::Target;
use std::fs;

fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = std::process::Command::new(crate::disk::git().unwrap());
    crate::testkit::git::hermetic(&mut command);
    let output = command.current_dir(dir).args(args).output().unwrap();
    assert!(output.status.success(), "{args:?} {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap().trim_end().to_owned()
}

struct Pair {
    _scratch: crate::testkit::scratch::Scratch,
    project: PathBuf,
    worker: PathBuf,
    base: String,
}

impl Pair {
    fn new() -> Self {
        let scratch = crate::testkit::scratch::Scratch::new("checkout-delivery");
        let root = scratch.create().canonicalize().unwrap();
        let project = root.join("source");
        fs::create_dir(&project).unwrap();
        git(&project, &["init", "-qb", "main"]);
        for name in ["draft", "discard", "local", "edit"] {
            fs::write(project.join(name), name).unwrap();
        }
        git(&project, &["add", "."]);
        git(&project, &["-c", "user.name=Test", "-c", "user.email=t@example.invalid", "commit", "--no-gpg-sign", "-qm", "base"]);
        let base = git(&project, &["rev-parse", "HEAD"]);
        git(&project, &["worktree", "add", "-qb", "task", "../worker"]);
        let worker = root.join("worker");
        Self { _scratch: scratch, project, worker, base }
    }

    fn current(&self) -> bool {
        scoped(&self.project, &self.worker, &self.worker, "task", &self.base, false)
    }
}

#[test]
fn missing_or_redirected_index_cannot_supply_review_evidence() {
    let pair = Pair::new();
    let admin = pointer(&pair.worker.join(".git")).unwrap();
    let index = admin.join("index");
    let saved = admin.join("saved");
    assert!(pair.current());
    fs::rename(&index, &saved).unwrap();
    assert!(!pair.current());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(pair.project.join(".git/index"), &index).unwrap();
        assert!(!pair.current());
        fs::remove_file(&index).unwrap();
    }
    fs::rename(saved, index).unwrap();
    assert!(pair.current());
}

#[test]
fn a_late_checkout_change_rolls_back_only_our_writes_before_retry() {
    let pair = Pair::new();
    let project = &pair.project;
    let worker = &pair.worker;
    git(worker, &["mv", "draft", "published"]);
    fs::remove_file(worker.join("discard")).unwrap();
    fs::write(worker.join("added"), "extra").unwrap();
    fs::write(worker.join("edit"), "revision").unwrap();
    fs::write(project.join("local"), "my staging").unwrap();
    git(project, &["add", "local"]);
    fs::write(project.join("local"), "my buffer").unwrap();
    let paths = ["published", "added", "edit", "discard", "draft"].map(String::from);
    let target = Target { project, worker, branch: "main", base: &pair.base, paths: &paths };
    let press = target.review().unwrap().fingerprint;
    assert!(!target.apply(&press, || false));
    assert!(!project.join("added").exists());
    fs::write(project.join("edit"), "conflict").unwrap();
    assert!(target.review().is_err());
    assert!(!target.apply(&press, || pair.current()));
    assert_eq!(fs::read(project.join("edit")).unwrap(), b"conflict");
    fs::write(project.join("edit"), "edit").unwrap();
    // A name outside the reviewed set does not affect the writer's
    // fingerprint. The caller checks the full evidence at both boundaries.
    let omitted = worker.join("unreviewed");
    assert!(!target.apply(&press, || {
        if project.join("added").exists() {
            fs::write(&omitted, "later work").unwrap();
        }
        pair.current() && !omitted.exists()
    }));
    assert_eq!(fs::read(&omitted).unwrap(), b"later work");
    assert!(!project.join("unreviewed").exists());
    assert!(!project.join("added").exists());
    assert_eq!(fs::read(project.join("edit")).unwrap(), b"edit");
    fs::remove_file(omitted).unwrap();
    // Simulate an editor save and a second assistant taking over the
    // checkout at the final grant check, before backups are discarded.
    assert!(!target.apply(&press, || {
        if project.join("published").exists() {
            assert!(!project.join("draft").exists());
            assert!(!project.join("discard").exists());
            fs::write(project.join("edit"), "concurrent").unwrap();
            git(worker, &["switch", "-qc", "peer"]);
        }
        pair.current()
    }));
    assert_eq!(fs::read(project.join("edit")).unwrap(), b"concurrent");
    assert_eq!(fs::read(project.join("draft")).unwrap(), b"draft");
    assert_eq!(fs::read(project.join("discard")).unwrap(), b"discard");
    assert!(!project.join("published").exists());
    assert!(!project.join("added").exists());
    fs::write(project.join("edit"), "edit").unwrap();
    assert!(!target.apply(&press, || pair.current()));
    git(worker, &["switch", "-q", "task"]);
    let next = target.review().unwrap().fingerprint;
    assert!(target.apply(&next, || pair.current()));
    assert!(target.review().unwrap().present());
    for name in paths.iter() {
        assert_eq!(fs::read(project.join(name)).ok(), fs::read(worker.join(name)).ok());
    }
    assert_eq!(git(project, &["show", ":local"]), "my staging");
    assert_eq!(fs::read(project.join("local")).unwrap(), b"my buffer");
    assert_eq!(git(project, &["diff", "--cached", "--name-only"]), "local");
}

#[test]
fn retry_requires_the_projects_own_index_and_a_finished_git_operation() {
    let pair = Pair::new();
    git(&pair.project, &["worktree", "add", "-qb", "destination", "../destination"]);
    git(&pair.project, &["worktree", "add", "-qb", "peer", "../peer"]);
    let project = pair.project.with_file_name("destination");
    let peer = pair.project.with_file_name("peer");
    let dot = project.join(".git");
    let original = fs::read(&dot).unwrap();
    let admin = pointer(&dot).unwrap();
    let allowed = || scoped(&project, &pair.worker, &pair.worker, "task", &pair.base, false);
    fs::write(pair.worker.join("edit"), "proposed").unwrap();
    fs::write(peer.join("local"), "peer only").unwrap();
    git(&peer, &["add", "local"]);
    let paths = [String::from("edit")];
    let target = Target { project: &project, worker: &pair.worker, branch: "destination", base: &pair.base, paths: &paths };
    assert!(allowed());
    let press = target.review().unwrap().fingerprint;
    fs::copy(peer.join(".git"), &dot).unwrap();
    assert!(!allowed());
    fs::write(&dot, original).unwrap();
    assert!(allowed());
    let worker_lock = pointer(&pair.worker.join(".git")).unwrap().join("index.lock");
    fs::write(&worker_lock, "worker staging").unwrap();
    assert!(!target.apply(&press, allowed));
    assert_eq!(fs::read(project.join("edit")).unwrap(), b"edit");
    fs::remove_file(worker_lock).unwrap();
    let lock = admin.join("index.lock");
    assert!(!target.apply(&press, || {
        if fs::read(project.join("edit")).unwrap() == b"proposed" {
            fs::write(&lock, "pending index").unwrap();
        }
        allowed()
    }));
    assert_eq!(fs::read(project.join("edit")).unwrap(), b"edit");
    assert_eq!(fs::read(&lock).unwrap(), b"pending index");
    fs::remove_file(lock).unwrap();
    let next = target.review().unwrap().fingerprint;
    assert!(target.apply(&next, allowed));
    assert_eq!(git(&peer, &["show", ":local"]), "peer only");
    assert_eq!(git(&project, &["show", ":local"]), "local");
}

#[test]
fn retry_after_checkout_preserves_both_sides_until_the_worker_is_clean() {
    let pair = Pair::new();
    let project = &pair.project;
    let worker = &pair.worker;
    let from = format!("main at {}", &pair.base[..9]);
    let retry = || scoped(project, worker, worker, "task", &pair.base, true)
        && ready_to_start(project, worker, &from, &pair.base);
    let send = || before_prompt(project, worker, worker, "task", &from, &pair.base);
    fs::write(project.join("edit"), "staged original").unwrap();
    git(project, &["add", "edit"]);
    fs::write(project.join("edit"), "unsaved original").unwrap();
    assert!(retry());
    assert!(send());
    git(project, &["switch", "-qc", "alternate"]);
    assert!(!send());
    assert!(!retry());
    git(project, &["switch", "-q", "main"]);
    assert!(send());
    assert!(retry());

    fs::write(worker.join("edit"), "partial worker result").unwrap();
    assert!(!retry());
    git(worker, &["add", "edit"]);
    assert!(!retry());
    assert!(pair.current());
    assert_eq!(git(worker, &["show", ":edit"]), "partial worker result");
    assert_eq!(git(project, &["show", ":edit"]), "staged original");
    assert_eq!(fs::read(project.join("edit")).unwrap(), b"unsaved original");
    // Only the person moves the unfinished work aside.
    git(worker, &["-c", "user.name=Test", "-c", "user.email=t@example.invalid", "stash", "push", "-q"]);
    assert!(retry());
    assert_eq!(git(worker, &["show", "stash:edit"]), "partial worker result");
    let extra = worker.join("notes");
    fs::write(&extra, "private draft").unwrap();
    assert!(!retry());
    fs::write(project.join(".git/info/exclude"), "/notes\n").unwrap();
    assert!(!retry());
    assert_eq!(fs::read(&extra).unwrap(), b"private draft");
    fs::rename(extra, project.join("saved-notes")).unwrap();
    assert!(retry());
    assert!(retry());
    assert_eq!(git(project, &["rev-parse", "HEAD"]), pair.base);
    assert_eq!(git(worker, &["rev-parse", "HEAD"]), pair.base);
}

#[test]
fn detached_source_and_ignored_worker_files_survive_a_refused_launch() {
    let pair = Pair::new();
    let project = &pair.project;
    let worker = &pair.worker;
    git(project, &["switch", "-q", "--detach"]);
    let from = format!("the checked-out commit {}", &pair.base[..9]);
    let resume = || ready_to_start(project, worker, &from, &pair.base);
    let send = || before_prompt(project, worker, worker, "task", &from, &pair.base);
    assert!(resume() && send());
    fs::write(project.join(".git/info/exclude"), "/buffer/\n").unwrap();
    let folder = worker.join("buffer");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("part"), "pending").unwrap();
    assert!(git(worker, &["status", "--porcelain"]).is_empty());
    assert!(!resume());
    assert!(pair.current());
    fs::rename(&folder, project.join("buffer")).unwrap();
    assert!(resume());
    git(project, &["switch", "-q", "main"]);
    assert!(!resume() && !send());
    assert_eq!(fs::read(project.join("buffer/part")).unwrap(), b"pending");
}

#[test]
fn pending_merge_blocks_only_the_affected_checkout_until_resolved() {
    let pair = Pair::new();
    let project = &pair.project;
    let worker = &pair.worker;
    git(project, &["switch", "-qc", "topic"]);
    git(project, &["-c", "user.name=Test", "-c", "user.email=t@example.invalid", "commit", "--allow-empty", "-qm", "topic"]);
    git(project, &["switch", "-q", "main"]);
    git(project, &["worktree", "add", "-qb", "parallel", "../second"]);
    let second = project.parent().unwrap().join("second");
    let other = || scoped(project, &second, &second, "parallel", &pair.base, true);
    let from = format!("main at {}", &pair.base[..9]);
    let send = || before_prompt(project, worker, worker, "task", &from, &pair.base);
    for folder in [worker, project] {
        git(folder, &["-c", "user.name=Test", "-c", "user.email=t@example.invalid", "merge", "--no-ff", "--no-commit", "topic"]);
        assert!(git(folder, &["status", "--porcelain"]).is_empty());
        assert!(!pair.current() && !send());
        assert_eq!(other(), folder == worker);
        git(folder, &["merge", "--abort"]);
        assert!(pair.current() && send() && other());
    }
}

#[test]
fn cancelling_one_review_keeps_the_other_checkout_and_local_conflict() {
    let pair = Pair::new();
    let project = &pair.project;
    git(project, &["switch", "-qc", "integration"]);
    git(project, &["worktree", "add", "-qb", "independent", "../other", "integration"]);
    let other = project.parent().unwrap().join("other");
    let from = format!("integration at {}", &pair.base[..9]);
    for (folder, branch) in [(&pair.worker, "task"), (&other, "independent")] {
        assert!(scoped(project, folder, folder, branch, &pair.base, true));
        assert!(ready_to_start(project, folder, &from, &pair.base));
        assert!(before_prompt(project, folder, folder, branch, &from, &pair.base));
        fs::write(folder.join("edit"), branch).unwrap();
        fs::write(folder.join("extra"), branch).unwrap();
        assert!(!ready_to_start(project, folder, &from, &pair.base));
    }
    assert!(!scoped(project, &other, &other, "task", &pair.base, false));
    let paths = ["edit", "extra"].map(String::from);
    let target = Target { project, worker: &pair.worker, branch: "integration", base: &pair.base, paths: &paths };
    let reviewed = target.review().unwrap().fingerprint;
    assert!(!target.apply(&reviewed, || false));
    assert_eq!(fs::read(project.join("edit")).unwrap(), b"edit");
    fs::write(project.join("edit"), "local revision").unwrap();
    assert!(target.review().is_err());
    assert!(!target.apply(&reviewed, || pair.current()));
    assert_eq!(fs::read(project.join("edit")).unwrap(), b"local revision");
    assert!(!project.join("extra").exists());
    assert_eq!(fs::read(other.join("extra")).unwrap(), b"independent");
    assert_eq!(fs::read(pair.worker.join("extra")).unwrap(), b"task");
}
