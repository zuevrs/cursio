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
    git(&project, &["-c", "user.name=Test", "-c", "user.email=t@example.invalid", "commit", "--allow-empty", "--no-gpg-sign", "-qm", "advance"]).unwrap();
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
    assert!(crate::assistant_tasks::checkout::belongs(&project, &other, &other, "worker").is_none());
    assert!(crate::assistant_tasks::checkout::belongs(&project, &worker, &worker, "worker").is_some());
    assert_eq!(fs::read(project.join("notes")).unwrap(), b"original");
    assert!(task.apply(&expected, || true));
    assert_eq!(fs::read(other.join("notes")).unwrap(), b"unrelated edit");
    fs::remove_dir_all(dir).unwrap();
}
