use super::*;

struct Pair {
    root: PathBuf,
    project: PathBuf,
    worker: PathBuf,
    base: String,
}

fn run(folder: &Path, args: &[&str]) -> Vec<u8> {
    let mut cmd = std::process::Command::new(crate::disk::git().unwrap());
    crate::testkit::git::hermetic(&mut cmd);
    let output = cmd.current_dir(folder).args(args).output().unwrap();
    assert!(output.status.success(), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
    output.stdout
}

fn commit(folder: &Path) {
    run(folder, &["-c", "user.name=Test", "-c", "user.email=t@example.invalid", "commit", "--no-gpg-sign", "-qm", "snapshot"]);
}

impl Pair {
    fn new() -> Self {
        let root = crate::testkit::scratch::fresh("return-retry").canonicalize().unwrap();
        let project = root.join("source");
        let worker = root.join("result");
        fs::create_dir(&project).unwrap();
        run(&project, &["init", "-q", "-b", "main"]);
        for name in ["alpha", "beta", "obsolete", "local"] {
            fs::write(project.join(name), name).unwrap();
        }
        run(&project, &["add", "."]);
        commit(&project);
        run(&project, &["worktree", "add", "-qb", "task", "../result"]);
        let base = String::from_utf8(run(&project, &["rev-parse", "HEAD"])).unwrap().trim().to_owned();
        fs::write(worker.join("alpha"), b"amended\n").unwrap();
        fs::write(worker.join("beta"), b"second revision").unwrap();
        fs::remove_file(worker.join("obsolete")).unwrap();
        fs::write(worker.join("fresh"), b"").unwrap();
        Self { root, project, worker, base }
    }

    fn target<'a>(&'a self, paths: &'a [String]) -> Target<'a> {
        Target { project: &self.project, worker: &self.worker, branch: "main", base: &self.base, paths }
    }
}

#[test]
fn refresh_after_advance_keeps_exact_committed_and_staged_resolutions() {
    let pair = Pair::new();
    let paths = ["alpha", "beta", "obsolete", "fresh"].map(String::from);
    let target = pair.target(&paths);
    let root = &pair.project;
    let original = target.review().unwrap().fingerprint;
    fs::write(root.join("local"), b"independent").unwrap();
    run(root, &["add", "local"]);
    commit(root);
    assert!(!target.apply(&original, || true));
    let refreshed = target.review().unwrap().fingerprint;
    assert_ne!(original, refreshed);
    fs::write(root.join("alpha"), b"local conflict").unwrap();
    assert_eq!(target.review().err(), Some(Some(paths[0].as_str())));
    assert!(!target.apply(&refreshed, || true));
    fs::copy(pair.worker.join("alpha"), root.join("alpha")).unwrap();
    run(root, &["add", "alpha"]);
    commit(root);
    fs::remove_file(root.join("obsolete")).unwrap();
    fs::write(root.join("fresh"), b"").unwrap();
    run(root, &["add", "obsolete", "fresh"]);
    fs::write(root.join("local"), b"personal").unwrap();
    let head = run(root, &["rev-parse", "HEAD"]);
    let index = fs::read(root.join(".git/index")).unwrap();
    let retry = target.review().unwrap();
    assert_eq!(retry.pending.len(), 1);
    assert!(!target.apply(&refreshed, || true));
    assert!(!target.apply(&retry.fingerprint, || false));
    assert_eq!(fs::read(root.join("beta")).unwrap(), b"beta");
    assert!(target.apply(&retry.fingerprint, || true));
    assert!(target.review().unwrap().present());
    assert!(target.apply(&retry.fingerprint, || true));
    assert_eq!(fs::read(root.join(".git/index")).unwrap(), index);
    assert_eq!(run(root, &["rev-parse", "HEAD"]), head);
    assert_eq!(run(root, &["symbolic-ref", "HEAD"]), b"refs/heads/main\n");
    assert_eq!(fs::read(root.join("local")).unwrap(), b"personal");
    for name in &paths {
        assert_eq!(read(root, name), read(&pair.worker, name));
    }
}

#[test]
fn a_new_index_receipt_invalidates_the_old_press_even_when_bytes_match() {
    let pair = Pair::new();
    let paths = ["alpha", "beta"].map(String::from);
    let target = pair.target(&paths);
    let root = &pair.project;
    fs::copy(pair.worker.join("alpha"), root.join("alpha")).unwrap();
    let first = target.review().unwrap();
    assert!(!target.apply(&first.fingerprint, || {
        run(root, &["add", "alpha"]);
        true
    }));
    assert_eq!(fs::read(root.join("beta")).unwrap(), b"beta");
    let retry = target.review().unwrap();
    assert_ne!(first.fingerprint, retry.fingerprint);
    fs::write(root.join("alpha"), b"alpha").unwrap();
    assert!(target.review().is_err());
    fs::write(root.join("alpha"), b"another resolution").unwrap();
    run(root, &["add", "alpha"]);
    fs::copy(pair.worker.join("alpha"), root.join("alpha")).unwrap();
    assert!(!target.apply(&retry.fingerprint, || true));
    assert!(target.review().is_err());
    assert_eq!(run(root, &["show", ":alpha"]), b"another resolution");
}

#[test]
fn retry_cannot_expand_to_a_manually_reverted_path_or_another_worker() {
    let pair = Pair::new();
    let paths = ["alpha", "beta"].map(String::from);
    let target = pair.target(&paths);
    let root = &pair.project;
    fs::copy(pair.worker.join("alpha"), root.join("alpha")).unwrap();
    let retry = target.review().unwrap();
    assert_eq!(retry.pending.len(), 1);
    fs::write(root.join("alpha"), b"alpha").unwrap();
    assert!(!target.apply(&retry.fingerprint, || true));
    assert_eq!(fs::read(root.join("beta")).unwrap(), b"beta");
    fs::copy(pair.worker.join("alpha"), root.join("alpha")).unwrap();
    let other = pair.root.join("sibling");
    run(root, &["worktree", "add", "-qb", "sibling", "../sibling"]);
    for name in &paths {
        fs::copy(pair.worker.join(name), other.join(name)).unwrap();
    }
    let different = Target { worker: &other, ..target };
    assert!(!different.apply(&retry.fingerprint, || true));
    fs::write(pair.worker.join("alpha"), b"amended\r\n").unwrap();
    assert!(!target.apply(&retry.fingerprint, || true));
    assert_eq!(fs::read(root.join("beta")).unwrap(), b"beta");
}

#[test]
fn interruption_after_install_and_an_independent_commit_require_a_fresh_press() {
    let pair = Pair::new();
    let paths = ["alpha", "fresh", "beta"].map(String::from);
    let target = pair.target(&paths);
    let root = &pair.project;
    let first = target.review().unwrap();
    let mut tx = Transaction::default();
    tx.install(&target, &first.pending[..2]).unwrap();
    let backup = root.join(&tx.files[0].backup);
    drop(tx);
    fs::write(root.join("local"), b"separate change").unwrap();
    run(root, &["add", "local"]);
    commit(root);
    let retry = target.review().unwrap();
    assert_eq!(retry.pending.len(), 1);
    assert!(!target.apply(&first.fingerprint, || true));
    assert!(!target.apply(&retry.fingerprint, || {
        fs::write(root.join("beta"), b"local conflict").unwrap();
        true
    }));
    assert_eq!(fs::read(root.join("beta")).unwrap(), b"local conflict");
    fs::write(root.join("beta"), b"beta").unwrap();
    assert!(target.apply(&retry.fingerprint, || true));
    assert_eq!(fs::read(backup).unwrap(), b"alpha");
    assert_eq!(fs::read(root.join("beta")).unwrap(), b"second revision");
}

#[cfg(unix)]
#[test]
fn same_content_permission_edits_survive_rollback_and_cleanup() {
    use std::os::unix::fs::PermissionsExt;
    let pair = Pair::new();
    let paths = ["alpha", "beta"].map(String::from);
    let target = pair.target(&paths);
    let root = &pair.project;
    let alpha = root.join("alpha");
    let beta = root.join("beta");
    fs::set_permissions(&alpha, fs::Permissions::from_mode(0o640)).unwrap();
    let plan = target.review().unwrap();
    let mut tx = Transaction::default();
    tx.install(&target, &plan.pending).unwrap();
    let backup = root.join(&tx.files[0].backup);
    assert_eq!(alpha.metadata().unwrap().permissions().mode() & 0o777, 0o640);
    fs::set_permissions(&alpha, fs::Permissions::from_mode(0o600)).unwrap();
    tx.rollback(root);
    assert_eq!(alpha.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(fs::read(&alpha).unwrap(), b"amended\n");
    assert_eq!(fs::read(backup).unwrap(), b"alpha");
    assert_eq!(fs::read(beta).unwrap(), b"beta");
    let now = target.review().unwrap();
    let mut next = Transaction::default();
    next.install(&target, &now.pending).unwrap();
    let held = root.join(&next.files[0].backup);
    fs::set_permissions(&held, fs::Permissions::from_mode(0o750)).unwrap();
    assert!(!next.finish());
    assert_eq!(held.metadata().unwrap().permissions().mode() & 0o777, 0o750);
}

#[test]
fn same_branch_with_rewritten_history_or_a_different_committed_edit_is_blocked() {
    let pair = Pair::new();
    let paths = ["alpha", "beta"].map(String::from);
    let target = pair.target(&paths);
    let root = &pair.project;
    let press = target.review().unwrap().fingerprint;
    fs::write(root.join("alpha"), b"third version").unwrap();
    run(root, &["add", "alpha"]);
    commit(root);
    fs::copy(pair.worker.join("alpha"), root.join("alpha")).unwrap();
    run(root, &["add", "alpha"]);
    assert!(target.review().is_err());
    assert!(!target.apply(&press, || true));
    assert_eq!(run(root, &["show", "HEAD:alpha"]), b"third version");
    assert_eq!(run(root, &["show", ":alpha"]), b"amended\n");
    assert_eq!(fs::read(root.join("beta")).unwrap(), b"beta");

    let fork = Pair::new();
    let alternate = fork.target(&paths);
    run(&fork.project, &["-c", "user.name=Test", "-c", "user.email=t@example.invalid",
        "commit", "--amend", "--no-gpg-sign", "-qm", "replacement root"]);
    assert_eq!(run(&fork.project, &["rev-parse", "HEAD^{tree}"]), run(&fork.worker, &["rev-parse", "HEAD^{tree}"]));
    assert!(alternate.review().is_err());
}

#[cfg(unix)]
#[test]
fn interrupted_result_replaced_by_a_link_never_counts_as_complete() {
    use std::os::unix::fs::symlink;
    let pair = Pair::new();
    let paths = ["alpha", "beta"].map(String::from);
    let target = pair.target(&paths);
    let root = &pair.project;
    let alpha = root.join("alpha");
    let other = pair.root.join("outside");
    let before = target.review().unwrap();
    let mut tx = Transaction::default();
    tx.install(&target, &before.pending[..1]).unwrap();
    let backup = root.join(&tx.files[0].backup);
    drop(tx);
    let remaining = target.review().unwrap();
    fs::rename(&alpha, &other).unwrap();
    symlink(&other, &alpha).unwrap();
    assert!(target.review().is_err());
    assert!(!target.apply(&remaining.fingerprint, || true));
    assert_eq!(fs::read_link(&alpha).unwrap(), other);
    assert_eq!(fs::read(&other).unwrap(), b"amended\n");
    assert_eq!(fs::read(&backup).unwrap(), b"alpha");
    assert_eq!(fs::read(root.join("beta")).unwrap(), b"beta");
    fs::remove_file(&alpha).unwrap();
    fs::rename(&other, &alpha).unwrap();
    assert!(target.apply(&remaining.fingerprint, || true));
    assert_eq!(fs::read(&backup).unwrap(), b"alpha");
}

#[test]
fn blocked_comparison_shows_only_the_reviewed_path_without_authorizing_writes() {
    let pair = Pair::new();
    let paths = ["alpha", "beta"].map(String::from);
    let target = pair.target(&paths);
    let root = &pair.project;
    let press = target.review().unwrap().fingerprint;
    let local = b"unrelated private draft";
    fs::write(root.join("alpha"), local).unwrap();
    let name = target.review().err().flatten().unwrap();
    let lines = target.conflict_preview(name).unwrap();
    let mut expected = Vec::new();
    preview(&mut expected, name, b"alpha", b"amended\n").unwrap();
    assert_eq!(lines, expected);
    assert!(target.conflict_preview("local").is_none());
    assert!(target.conflict_preview("../outside").is_none());
    assert!(!target.apply(&press, || true));
    fs::write(pair.worker.join(name), b"binary\0data").unwrap();
    assert!(target.conflict_preview(name).is_none());
    fs::write(pair.worker.join(name), b"amended\r\n").unwrap();
    fs::write(root.join(name), b"alpha").unwrap();
    assert_ne!(target.review().unwrap().fingerprint, press);
    assert!(!target.apply(&press, || true));
    assert_eq!(fs::read(root.join(name)).unwrap(), b"alpha");
    assert_eq!(fs::read(root.join("beta")).unwrap(), b"beta");
}
