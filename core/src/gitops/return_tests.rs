use super::*;

fn git(dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let mut command = std::process::Command::new(crate::disk::git()?);
    crate::testkit::git::hermetic(&mut command);
    let output = command.current_dir(dir).args(args).output().ok()?;
    output.status.success().then_some(output.stdout)
}


fn repo() -> (std::path::PathBuf, String) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = loop {
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("edit-return-{}-{n}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => break path,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("{error}"),
        }
    };
    let dir = dir.canonicalize().unwrap();
    let project = dir.join("home");
    fs::create_dir(&project).unwrap();
    let run = |args: &[&str]| git(&project, args).unwrap();
    run(&["init", "-q", "-b", "trunk"]);
    for name in ["notes", "old", "other"] {
        fs::write(project.join(name), "original").unwrap();
    }
    fs::write(project.join(".gitattributes"), "*.cmd text eol=crlf\n").unwrap();
    fs::write(project.join("steps.cmd"), b"one\r\ntwo\r\n").unwrap();
    run(&["add", "."]);
    run(&["-c", "user.name=Test", "-c", "user.email=t@example.invalid", "commit", "--no-gpg-sign", "-qm", "start"]);
    run(&["worktree", "add", "-qb", "worker", "../worker"]);
    let head = String::from_utf8(run(&["rev-parse", "HEAD"])).unwrap();
    (dir, head.trim().into())
}

#[test]
fn conflict_restart_and_repeat_preserve_local_work() {
    let (dir, base) = repo();
    let project = dir.join("home");
    let worker = dir.join("worker");
    let paths = ["notes", "old", "new file"].map(String::from);
    let target = Target { project: &project, worker: &worker, branch: "trunk", base: &base, paths: &paths };
    fs::write(worker.join("notes"), "updated\n").unwrap();
    fs::remove_file(worker.join("old")).unwrap();
    fs::write(worker.join("new file"), "another").unwrap();
    fs::write(project.join("other"), "mine").unwrap();
    let key = target.plan().unwrap().fingerprint;
    fs::write(project.join("old"), "precious").unwrap();
    assert!(!target.apply(&key, || true));
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"original");
    assert_eq!(fs::read(project.join("old")).unwrap(), b"precious");
    fs::write(project.join("old"), "original").unwrap();
    fs::write(project.join("new file"), "untracked").unwrap();
    assert!(target.plan().is_none());
    fs::remove_file(project.join("new file")).unwrap();
    assert!(!target.apply(&key, || false));
    assert!(!target.apply("another review", || true));
    git(&project, &["switch", "-qc", "alternate"]).unwrap();
    assert!(target.plan().is_none());
    git(&project, &["switch", "-q", "trunk"]).unwrap();
    // A previous attempt stopped after writing just one complete file.
    fs::copy(worker.join("notes"), project.join("notes")).unwrap();
    let resumed = target.plan().unwrap();
    assert_eq!(resumed.fingerprint, key);
    assert!(!resumed.present());
    assert!(resumed.preview.iter().any(|line| line.contains("another")));
    assert!(target.apply(&key, || true));
    assert!(target.apply(&key, || true));
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"updated\n");
    assert_eq!(fs::read(project.join("other")).unwrap(), b"mine");
    assert_eq!(fs::read(project.join("new file")).unwrap(), b"another");
    assert!(!project.join("old").exists());
    assert!(git(&project, &["diff", "--cached", "--quiet"]).is_some());
    fs::write(worker.join("notes"), "revised").unwrap();
    assert!(!target.apply(&key, || true));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn staged_and_redirected_files_are_never_overwritten() {
    let (dir, base) = repo();
    let project = dir.join("home");
    let worker = dir.join("worker");
    let paths = [String::from("notes")];
    let target = Target { project: &project, worker: &worker, branch: "trunk", base: &base, paths: &paths };
    fs::write(worker.join("notes"), "worker").unwrap();
    let key = target.plan().unwrap().fingerprint;
    fs::write(project.join("notes"), "staged").unwrap();
    git(&project, &["add", "notes"]).unwrap();
    fs::write(project.join("notes"), "original").unwrap();
    assert!(!target.apply(&key, || true));
    assert_eq!(git(&project, &["show", ":notes"]).unwrap(), b"staged");
    for name in ["../outside", ".GiT/hooks/post-checkout", "a/.git/x", "a\\b", "a\nb"] {
        assert!(read(&worker, name).is_none());
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&project, worker.join("redirect")).unwrap();
        assert!(read(&worker, "redirect/notes").is_none());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn edits_between_confirmation_and_write_and_stale_origins() {
    let (dir, base) = repo();
    let project = dir.join("home");
    let worker = dir.join("worker");
    let paths = [String::from("notes")];
    let target = Target { project: &project, worker: &worker, branch: "trunk", base: &base, paths: &paths };
    assert_eq!(origin(&project, &format!("trunk at {}", &base[..9]), &base).as_deref(), Some("trunk"));
    assert!(origin(&project, "trunk-other", &base).is_none());
    fs::write(worker.join("notes"), "worker").unwrap();
    let key = target.plan().unwrap().fingerprint;
    assert!(!target.apply(&key, || {
        fs::write(project.join("notes"), "original\nmore").unwrap();
        true
    }));
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"original\nmore");
    fs::write(project.join("notes"), "original").unwrap();
    assert!(!target.apply(&key, || {
        git(&project, &["-c", "user.name=Test", "-c", "user.email=t@example.invalid", "commit", "--allow-empty", "--no-gpg-sign", "-qm", "advance"]).unwrap();
        true
    }));
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"original");
    assert!(target.plan().is_none());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn another_linked_worker_cannot_supply_the_approved_bytes() {
    let (dir, base) = repo();
    let project = dir.join("home");
    let worker = dir.join("worker");
    let other = dir.join("second");
    git(&project, &["worktree", "add", "-qb", "second", "../second"]).unwrap();
    let paths = [String::from("notes")];
    let task = Target { project: &project, worker: &worker, branch: "trunk", base: &base, paths: &paths };
    fs::write(worker.join("notes"), "first edit").unwrap();
    fs::write(other.join("notes"), "unrelated edit").unwrap();
    let expected = task.plan().unwrap().fingerprint;
    let sibling = Target { worker: &other, ..task };
    assert!(!sibling.apply(&expected, || true));
    fs::copy(worker.join("notes"), other.join("notes")).unwrap();
    assert!(!sibling.apply(&expected, || true));
    fs::write(other.join("notes"), "unrelated edit").unwrap();
    assert!(crate::assistant_tasks::checkout::belongs(&project, &other, &other, "worker").is_none());
    assert!(crate::assistant_tasks::checkout::belongs(&project, &worker, &worker, "worker").is_some());
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"original");
    assert!(task.apply(&expected, || true));
    assert_eq!(fs::read(other.join("notes")).unwrap(), b"unrelated edit");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn exact_text_empty_files_and_literal_names_round_trip_without_an_index_write() {
    let (dir, base) = repo();
    let project = dir.join("home");
    let worker = dir.join("worker");
    let paths = ["notes", "old", "new folder/empty", "new folder/[raw] file"].map(String::from);
    let target = Target { project: &project, worker: &worker, branch: "trunk", base: &base, paths: &paths };
    fs::create_dir(worker.join("new folder")).unwrap();
    fs::write(worker.join("notes"), b"  value  \r\n\tlast ").unwrap();
    fs::remove_file(worker.join("old")).unwrap();
    fs::write(worker.join(&paths[2]), b"").unwrap();
    fs::write(worker.join(&paths[3]), b"first\r\nsecond\r\n").unwrap();
    fs::write(project.join("other"), b"local").unwrap();
    let index = fs::read(project.join(".git/index")).unwrap();
    let key = target.plan().unwrap().fingerprint;
    assert!(target.apply(&key, || true));
    for name in paths.iter() {
        assert_eq!(read(&project, name), read(&worker, name));
    }
    assert_eq!(fs::read(project.join(".git/index")).unwrap(), index);
    assert_eq!(fs::read(project.join("other")).unwrap(), b"local");
    assert!(!target.apply(&key, || {
        fs::write(project.join("notes"), b"  value  \n\tlast ").unwrap();
        true
    }));
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"  value  \n\tlast ");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn staged_drift_and_branch_changes_during_authorization_abort_the_whole_batch() {
    let (dir, base) = repo();
    let project = dir.join("home");
    let worker = dir.join("worker");
    let paths = ["notes", "old"].map(String::from);
    let target = Target { project: &project, worker: &worker, branch: "trunk", base: &base, paths: &paths };
    fs::write(worker.join("notes"), "first").unwrap();
    fs::remove_file(worker.join("old")).unwrap();
    let key = target.plan().unwrap().fingerprint;
    assert!(!target.apply(&key, || {
        git(&project, &["switch", "-qc", "elsewhere"]).unwrap();
        true
    }));
    git(&project, &["switch", "-q", "trunk"]).unwrap();
    assert!(!target.apply(&key, || {
        fs::write(project.join("old"), "index only").unwrap();
        git(&project, &["add", "old"]).unwrap();
        fs::write(project.join("old"), "original").unwrap();
        true
    }));
    assert_eq!(git(&project, &["show", ":old"]).unwrap(), b"index only");
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"original");
    assert_eq!(fs::read(project.join("old")).unwrap(), b"original");
    git(&project, &["restore", "--staged", "old"]).unwrap();
    git(&worker, &["add", "notes"]).unwrap();
    fs::write(worker.join("notes"), "different").unwrap();
    assert!(target.plan().is_none());
    fs::write(worker.join("notes"), "first").unwrap();
    assert!(target.apply(&key, || true));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_late_conflict_restores_deleted_modified_and_new_files_and_keeps_the_competing_edit() {
    let (dir, base) = repo();
    let project = dir.join("home");
    let worker = dir.join("worker");
    let paths = ["old", "notes", "folder/item", "other"].map(String::from);
    let target = Target { project: &project, worker: &worker, branch: "trunk", base: &base, paths: &paths };
    fs::remove_file(worker.join("old")).unwrap();
    fs::create_dir(worker.join("folder")).unwrap();
    for path in &paths[1..] {
        fs::write(worker.join(path), "edit").unwrap();
    }
    let plan = target.plan().unwrap();
    let mut tx = Transaction::default();
    tx.install(&target, &plan.pending[..3]).unwrap();
    fs::write(project.join("other"), "concurrent").unwrap();
    assert!(tx.install(&target, &plan.pending[3..]).is_none());
    tx.rollback(&project);
    drop(tx);
    assert_eq!(fs::read(project.join("other")).unwrap(), b"concurrent");
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"original");
    assert_eq!(fs::read(project.join("old")).unwrap(), b"original");
    assert!(!project.join("folder").exists());
    fs::write(project.join("other"), "original").unwrap();
    assert!(target.apply(&plan.fingerprint, || true));
    assert!(!project.join("old").exists());
    for name in &paths[1..] {
        assert_eq!(fs::read(project.join(name)).unwrap(), b"edit");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn aliases_and_special_paths_cannot_expand_the_review() {
    let (dir, base) = repo();
    let project = dir.join("home");
    let worker = dir.join("worker");
    let paths = [String::from("NOTES")];
    let target = Target { project: &project, worker: &worker, branch: "trunk", base: &base, paths: &paths };
    fs::write(worker.join("NOTES"), "case collision").unwrap();
    assert!(target.plan().is_none());
    for name in ["git~1/config", "x/.git/config", ".git./HEAD", "dir /x", "dir//x", "x:stream", "./x", "x/../y"] {
        assert!(read(&worker, name).is_none());
    }
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"original");
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn swapping_a_parent_or_executable_bit_after_review_blocks_every_edit() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let (dir, base) = repo();
    let project = dir.join("home");
    let worker = dir.join("worker");
    let paths = ["notes", "nested/new"].map(String::from);
    let target = Target { project: &project, worker: &worker, branch: "trunk", base: &base, paths: &paths };
    fs::create_dir(worker.join("nested")).unwrap();
    fs::write(worker.join("nested/new"), "new").unwrap();
    fs::write(worker.join("notes"), "changed").unwrap();
    let key = target.plan().unwrap().fingerprint;
    assert!(!target.apply(&key, || {
        symlink(&dir, project.join("nested")).unwrap();
        true
    }));
    assert!(!dir.join("new").exists());
    fs::remove_file(project.join("nested")).unwrap();
    assert!(!target.apply(&key, || {
        fs::set_permissions(project.join("notes"), fs::Permissions::from_mode(0o755)).unwrap();
        true
    }));
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"original");
    assert!(!project.join("nested").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn replacing_a_real_directory_with_another_empty_directory_invalidates_confirmation() {
    let (dir, base) = repo();
    let project = dir.join("home");
    let worker = dir.join("worker");
    let paths = ["notes", "docs/new page"].map(String::from);
    let target = Target { project: &project, worker: &worker, branch: "trunk", base: &base, paths: &paths };
    fs::create_dir(project.join("docs")).unwrap();
    fs::create_dir(worker.join("docs")).unwrap();
    fs::write(worker.join("docs/new page"), "summary").unwrap();
    fs::write(worker.join("notes"), "updated").unwrap();
    let key = target.plan().unwrap().fingerprint;
    let swapped = std::cell::Cell::new(false);
    assert!(!target.apply(&key, || {
        if fs::rename(project.join("docs"), dir.join("held")).is_err() { return false }
        fs::create_dir(project.join("docs")).unwrap();
        swapped.set(true);
        true
    }));
    #[cfg(unix)]
    assert!(swapped.get());
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"original");
    assert!(!project.join("docs/new page").exists());
    assert!(!dir.join("held/new page").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_unrelated_index_edit_survives_and_an_unsafe_index_flag_blocks_the_named_file() {
    let (dir, base) = repo();
    let project = dir.join("home");
    let worker = dir.join("worker");
    let paths = [String::from("notes")];
    let target = Target { project: &project, worker: &worker, branch: "trunk", base: &base, paths: &paths };
    fs::write(worker.join("notes"), "helper").unwrap();
    fs::write(project.join("other"), "staged separately").unwrap();
    git(&project, &["add", "other"]).unwrap();
    fs::write(project.join("other"), "unstaged too").unwrap();
    let key = target.plan().unwrap().fingerprint;
    assert!(!target.apply(&key, || {
        git(&project, &["update-index", "--skip-worktree", "notes"]).unwrap();
        true
    }));
    assert_eq!(target.review().err(), Some(Some(paths[0].as_str())));
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"original");
    git(&project, &["update-index", "--no-skip-worktree", "notes"]).unwrap();
    assert!(target.apply(&key, || true));
    assert_eq!(git(&project, &["show", ":other"]).unwrap(), b"staged separately");
    assert_eq!(fs::read(project.join("other")).unwrap(), b"unstaged too");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn explicit_checkout_line_endings_survive_edits_and_retry_but_local_whitespace_is_dirty() {
    let (dir, base) = repo();
    let project = dir.join("home");
    let worker = dir.join("worker");
    let paths = [String::from("steps.cmd")];
    let target = Target { project: &project, worker: &worker, branch: "trunk", base: &base, paths: &paths };
    assert_eq!(git(&project, &["show", ":steps.cmd"]).unwrap(), b"one\ntwo\n");
    fs::write(worker.join("steps.cmd"), b"one\r\nchanged  \r\n").unwrap();
    let key = target.plan().unwrap().fingerprint;
    fs::write(project.join("steps.cmd"), b"one \r\ntwo\r\n").unwrap();
    assert!(!target.apply(&key, || true));
    fs::write(project.join("steps.cmd"), b"one\r\ntwo\r\n").unwrap();
    assert!(target.apply(&key, || true));
    assert!(target.apply(&key, || true));
    assert_eq!(fs::read(project.join("steps.cmd")).unwrap(), b"one\r\nchanged  \r\n");
    assert_eq!(git(&project, &["show", ":steps.cmd"]).unwrap(), b"one\ntwo\n");
    fs::remove_dir_all(dir).unwrap();
}
