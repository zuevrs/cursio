use std::path::{Component, Path, PathBuf};
use std::io::Read;

fn note(path: &Path) -> Option<String> {
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(65537).read_to_string(&mut text).ok()?;
    (text.len() <= 65536).then_some(text)
}

fn pointer(file: &Path) -> Option<PathBuf> {
    let text = note(file)?;
    file.parent()?.join(text.strip_prefix("gitdir: ")?.trim_end_matches(['\r', '\n'])).canonicalize().ok()
}

// A Worktree can itself be the project. Its administrative directory is
// private, but the common directory has to be the same on both sides.
fn common(admin: &Path) -> Option<PathBuf> {
    let file = admin.join("commondir");
    match file.symlink_metadata() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => admin.canonicalize().ok(),
        _ => admin.join(note(&file)?.trim_end_matches(['\r', '\n'])).canonicalize().ok(),
    }
}

fn repository(folder: &Path) -> Option<(PathBuf, PathBuf)> {
    for top in folder.ancestors() {
        let dot = top.join(".git");
        match dot.symlink_metadata() {
            Ok(meta) if meta.is_dir() => return Some((top.to_owned(), dot.canonicalize().ok()?)),
            Ok(_) => return Some((top.to_owned(), common(&pointer(&dot)?)?)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return None,
        }
    }
    None
}

// A copied gitfile can point at a sibling with the same base and common
// directory. Its index belongs only to the folder registered by Git.
fn private_admin(dot: &Path) -> Option<PathBuf> {
    let admin = pointer(dot)?;
    let back = note(&admin.join("gitdir"))?;
    let registered = admin.join(back.trim_end_matches(['\r', '\n']));
    (registered.canonicalize().ok()? == dot.canonicalize().ok()?).then_some(admin)
}

fn settled(admin: &Path) -> bool {
    // A merge can have an unchanged tree and no index lock while Git
    // still expects a commit. Each linked checkout has its own state.
    ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply", "sequencer", "BISECT_START"]
        .iter().all(|name| admin.join(name).symlink_metadata().is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound))
}

pub(super) fn interrupted(folder: &Path) -> bool {
    repository(folder).is_some_and(|(top, _)| {
        let dot = top.join(".git");
        if dot.is_dir() { !settled(&dot) } else { private_admin(&dot).is_some_and(|admin| !settled(&admin)) }
    })
}

// A checkout or reset can have prepared a new index while HEAD and all
// reviewed bytes still match. Leave the lock and the pending index to Git.
fn available_index(admin: &Path) -> bool {
    settled(admin) && admin.join("index").symlink_metadata().is_ok_and(|meta| meta.is_file())
        && admin.join("index.lock").symlink_metadata().is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

// Require the same project subfolder in the task checkout. A nested
// repository at the saved cwd would receive commands intended for its parent.
pub(crate) fn belongs(project: &Path, root: &Path, cwd: &Path, branch: &str) -> Option<()> {
    checked_head(project, root, cwd, branch).map(|_| ())
}

// The provider can take time to open. At the final handoff check the
// source ref as well as the worker, without running Git on the UI thread.
pub(super) fn before_prompt(project: &Path, root: &Path, cwd: &Path, branch: &str, from: &str, base: &str) -> bool {
    let Some(head) = checked_head(project, root, cwd, branch) else { return false };
    let Some(short) = base.get(..9) else { return false };
    let head = head.trim_end_matches(['\r', '\n']);
    if let Some(name) = head.strip_prefix("ref: refs/heads/") {
        from == name || from == format!("{name} at {short}")
    } else {
        head == base && from == format!("the checked-out commit {short}")
    }
}

fn checked_head(project: &Path, root: &Path, cwd: &Path, branch: &str) -> Option<String> {
    linked(root, cwd, branch)?;
    let project = project.canonicalize().ok()?;
    let (top, expected) = repository(&project)?;
    // Git permits a forced second checkout of the project's branch.
    // Compare the private HEADs even when both currently name the same commit.
    let dot = top.join(".git");
    let owner = if dot.is_dir() {
        dot
    } else {
        let admin = private_admin(&dot)?;
        if admin.parent()? != expected.join("worktrees") { return None }
        admin
    };
    // Git treats a missing index as empty. A redirected index can instead
    // show another checkout's staged changes as this task's own files.
    if !available_index(&owner) {
        return None;
    }
    let head = note(&owner.join("HEAD"))?;
    if head.trim_end() == format!("ref: refs/heads/{branch}") {
        return None;
    }
    let real_cwd = cwd.canonicalize().ok()?;
    let real_root = root.canonicalize().ok()?;
    let (actual, repo) = repository(&real_cwd)?;
    let admin = pointer(&root.join(".git"))?;
    (actual == real_root && expected == repo && common(&admin)? == expected
        && admin.parent()? == expected.join("worktrees")
        && !real_root.starts_with(&top) && !top.starts_with(&real_root)
        && real_cwd == real_root.join(project.strip_prefix(top).ok()?)).then_some(head)
}

// Check both directions of Git's link before handing the folder to an agent.
pub(super) fn linked(root: &Path, cwd: &Path, branch: &str) -> Option<()> {
    let relative = cwd.strip_prefix(root).ok()?;
    if !root.is_absolute() || branch.is_empty() || relative.components().any(|part| !matches!(part, Component::Normal(_))) {
        return None;
    }
    let real = root.canonicalize().ok()?;
    if real != root && crate::os_fs::plain(&real) != root {
        return None;
    }
    if root.symlink_metadata().ok()?.file_type().is_symlink() || !cwd.is_dir() || cwd.canonicalize().ok()? != real.join(relative) {
        return None;
    }
    let dot = root.join(".git");
    let admin = private_admin(&dot)?;
    if !available_index(&admin) {
        return None;
    }
    let head = note(&admin.join("HEAD"))?;
    (head.trim_end_matches(['\r', '\n']).strip_prefix("ref: refs/heads/")? == branch).then_some(())
}

// A truncated worktree list could hide another checkout. Query the
// physical commit graph under the same constraints as the return writer.
pub(super) fn within(dir: &Path, args: &[&str]) -> Option<String> {
    let program = crate::disk::git()?;
    let env = [("GIT_OPTIONAL_LOCKS", "0"), ("GIT_NO_REPLACE_OBJECTS", "1"), ("GIT_NO_LAZY_FETCH", "1")];
    let ran = crate::gitops::run(&program, dir, args, &env, None, std::time::Duration::from_secs(3)).ok()?;
    if !ran.ok() || ran.cut {
        return None;
    }
    Some(String::from_utf8(ran.stdout).ok()?.trim_end_matches(['\r', '\n']).to_owned())
}

// Only a fresh start may consume the checkout as a blank slate. After
// a crash, even an ignored file can belong to a previous worker or a person.
// The original project's index and working files are never part of this test.
pub(super) fn ready_to_start(project: &Path, root: &Path, from: &str, base: &str) -> bool {
    let Some(short) = base.get(..9) else { return false };
    let source = if from == format!("the checked-out commit {short}") {
        within(project, &["rev-parse", "--symbolic-full-name", "HEAD"]).as_deref() == Some("HEAD")
    } else {
        crate::gitops::return_edits::origin(project, from, base).is_some()
    };
    source && within(root, &["status", "--porcelain=v1", "-z", "--untracked-files=normal",
        "--ignored=matching", "--ignore-submodules=none"]).as_deref() == Some("")
}

// Starts use exactly the saved base. At return a worker may have committed
// its edits, but the original base must still belong to that history.
pub(super) fn scoped(project: &Path, root: &Path, cwd: &Path, branch: &str, base: &str, starting: bool) -> bool {
    if !matches!(base.len(), 40 | 64) || !base.bytes().all(|byte| byte.is_ascii_hexdigit())
        || belongs(project, root, cwd, branch).is_none()
    {
        return false;
    }
    // A branch ref can itself be symbolic. Resolve the whole chain before
    // accepting edits, including after a restart.
    let symbolic = ["symbolic-ref", "-q", "HEAD"];
    let expected = format!("refs/heads/{branch}");
    if within(root, &symbolic).as_ref() != Some(&expected) {
        return false;
    }
    // Detached projects have no branch to share. A failed query is not
    // proof of detachment.
    let Some(owner) = within(project, &["rev-parse", "--symbolic-full-name", "HEAD"]) else { return false };
    if owner == expected || owner.is_empty() {
        return false;
    }
    // A forced third checkout can advance the worker ref from outside
    // both folders. Refuse it until the branch is exclusive again.
    let Some(list) = within(root, &["worktree", "list", "--porcelain"]) else { return false };
    let row = format!("branch {expected}");
    if list.lines().filter(|line| *line == row).count() != 1 {
        return false;
    }
    let head = ["rev-parse", "--verify", "HEAD"];
    if starting {
        within(project, &head).as_deref() == Some(base) && within(root, &head).as_deref() == Some(base)
    } else {
        within(root, &["merge-base", base, "HEAD"]).as_deref() == Some(base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, process::Command};

    #[test]
    fn only_the_linked_branch_can_receive_edits() {
        let project = std::env::temp_dir().join(format!("helper-checkout-{}", std::process::id()));
        fs::create_dir(&project).unwrap();
        let git = |dir: &Path, args: &[&str]| {
            let mut command = Command::new("git");
            crate::testkit::git::hermetic(&mut command);
            let result = command.current_dir(dir).args(args).output().unwrap();
            assert!(result.status.success(), "{args:?} {}", String::from_utf8_lossy(&result.stderr));
            result.stdout
        };
        let scratch = project.canonicalize().unwrap();
        let project = scratch.join("project");
        fs::create_dir(&project).unwrap();
        git(&project, &["init", "-q"]);
        fs::write(project.join("item"), "base").unwrap();
        fs::create_dir(project.join("src")).unwrap();
        fs::write(project.join("src/lib"), "source").unwrap();
        git(&project, &["add", "item", "src"]);
        git(&project, &["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "--no-gpg-sign", "-qm", "base"]);
        let head = git(&project, &["rev-parse", "HEAD"]);
        fs::write(project.join("item"), "local").unwrap();
        let tree = scratch.join("worker");
        git(&project, &["worktree", "add", "-qb", "worker", "../worker"]);
        assert!(belongs(&project, &tree, &tree, "worker").is_some());
        assert!(belongs(&project.join("src"), &tree, &tree.join("src"), "worker").is_some());
        assert!(belongs(&project.join("src"), &tree, &tree, "worker").is_none());
        assert!(linked(&tree, &tree.join("src/.."), "worker").is_none());
        let other = project.join("other");
        fs::create_dir(&other).unwrap();
        git(&other, &["init", "-q"]);
        assert!(belongs(&other, &tree, &tree, "worker").is_none());
        let nested = tree.join("src/.git");
        fs::create_dir(&nested).unwrap();
        assert!(belongs(&project.join("src"), &tree, &tree.join("src"), "worker").is_none());
        fs::remove_dir(nested).unwrap();
        let pointer_file = tree.join(".git");
        let admin = pointer(&pointer_file).unwrap();
        let back = admin.join("gitdir");
        let saved = fs::read(&back).unwrap();
        fs::write(&back, project.join(".git").to_str().unwrap()).unwrap();
        assert!(linked(&tree, &tree, "worker").is_none());
        fs::write(back, saved).unwrap();
        assert!(belongs(&project, &tree, &tree, "worker").is_some());
        assert_eq!(fs::read(tree.join("item")).unwrap(), b"base");
        fs::write(tree.join("item"), "edit").unwrap();
        assert!(!git(&tree, &["diff", "HEAD"]).is_empty());
        assert_eq!(git(&project, &["rev-parse", "HEAD"]), head);
        assert_eq!(fs::read(project.join("item")).unwrap(), b"local");
        assert!(linked(&tree, &project, "worker").is_none());
        assert!(linked(&tree, &tree, "other").is_none());
        #[cfg(unix)]
        {
            let escape = tree.join("escape");
            std::os::unix::fs::symlink(&project, &escape).unwrap();
            assert!(linked(&tree, &escape, "worker").is_none());
        }
        git(&tree, &["switch", "-qc", "unrelated"]);
        assert!(belongs(&project, &tree, &tree, "worker").is_none());
        git(&tree, &["switch", "-q", "worker"]);
        assert!(belongs(&project, &tree, &tree, "worker").is_some());
        assert_eq!(git(&tree, &["diff", "--name-only", "HEAD"]), b"item\n");
        assert_eq!(fs::read(tree.join("item")).unwrap(), b"edit");
        assert_eq!(fs::read(project.join("item")).unwrap(), b"local");
        let base = std::str::from_utf8(&head).unwrap().trim();
        let check = |starting| scoped(&project, &tree, &tree, "worker", base, starting);
        assert!(check(true));
        git(&project, &["worktree", "add", "-qf", "../duplicate", "worker"]);
        assert!(!check(true));
        assert!(!check(false));
        git(&project, &["worktree", "remove", "../duplicate"]);
        assert!(check(true));
        let original = git(&project, &["symbolic-ref", "HEAD"]);
        let original = std::str::from_utf8(&original).unwrap().trim();
        git(&project, &["switch", "-q", "--ignore-other-worktrees", "worker"]);
        assert!(!check(true));
        assert!(!check(false));
        git(&project, &["switch", "-q", original.strip_prefix("refs/heads/").unwrap()]);
        git(&project, &["symbolic-ref", "refs/heads/alias", "refs/heads/worker"]);
        git(&project, &["symbolic-ref", "HEAD", "refs/heads/alias"]);
        assert!(!check(false));
        git(&project, &["symbolic-ref", "HEAD", original]);
        git(&project, &["symbolic-ref", "--delete", "refs/heads/alias"]);
        git(&tree, &["symbolic-ref", "refs/heads/worker", original]);
        assert!(!check(false));
        git(&tree, &["symbolic-ref", "--delete", "refs/heads/worker"]);
        git(&tree, &["update-ref", "refs/heads/worker", base]);
        assert!(check(true));
        let peer = scratch.join("peer");
        git(&project, &["worktree", "add", "-qb", "peer", "../peer"]);
        assert!(scoped(&project, &peer, &peer, "peer", base, true));
        assert!(!scoped(&project, &tree, &peer, "worker", base, false));
        assert!(!scoped(&project, &peer, &peer, "worker", base, false));
        assert!(!scoped(&project, &tree, &tree, "worker", &base[..9], true));
        git(&tree, &["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "--no-gpg-sign", "-qam", "edit"]);
        assert!(!check(true));
        assert!(check(false));
        let advanced = git(&tree, &["rev-parse", "HEAD"]);
        git(&tree, &["reset", "--soft", base]);
        assert!(check(true));
        let later = std::str::from_utf8(&advanced).unwrap().trim();
        assert!(!scoped(&project, &tree, &tree, "worker", later, false));
        git(&project, &["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "--no-gpg-sign", "-qm", "advance", "--allow-empty"]);
        assert!(!check(true));
        assert!(check(false));
        #[cfg(unix)]
        {
            let alias = scratch.join("alias");
            std::os::unix::fs::symlink(&scratch, &alias).unwrap();
            let redirected = alias.join("worker");
            assert!(belongs(&project, &redirected, &redirected, "worker").is_none());
        }
        assert_eq!(fs::read(project.join("item")).unwrap(), b"local");
        assert_eq!(git(&project, &["diff", "--name-only"]), b"item\n");
        git(&tree, &["checkout", "--detach"]);
        assert!(linked(&tree, &tree, "worker").is_none());
        fs::remove_dir_all(scratch).unwrap();
    }
}

#[cfg(test)]
#[path = "checkout/delivery.rs"]
mod delivery;

/// Resolve the original source again on a background worker. The project
/// may have advanced since launch. Only a descendant can be reviewed and
/// the return writer still checks each selected path against the base.
pub(crate) fn review_source(task: &super::record::Operation) -> Result<(), String> {
    let changed = || "Check the original Project branch and Worktree. Both folders were left unchanged.".to_owned();
    if task.access != super::record::Access::Edit || !task.host.is_empty() || task.caller.host != task.host
        || task.digest != task.basis().digest() || task.tree.is_none() {
        return Err(changed());
    }
    let place = task.place.as_ref().ok_or_else(changed)?;
    let project = Path::new(&task.folder);
    let worker = Path::new(&place.path);
    for folder in [project, worker, Path::new(&place.cwd)] {
        let metadata = folder.metadata().map_err(|error| crate::io_words::why(&error))?;
        if !metadata.is_dir() { return Err(changed()) }
    }
    if !super::dispatch::in_scope(task, Path::new(&place.cwd), false)
        || !before_prompt(project, worker, Path::new(&place.cwd), &place.branch, &place.from, &place.commit)
        || within(project, &["merge-base", &place.commit, "HEAD"]).as_deref() != Some(&place.commit)
        || [project, worker].iter().any(|folder| within(folder, &["ls-files", "-u", "-z"]).as_deref() != Some(""))
    {
        return Err(changed());
    }
    Ok(())
}

#[cfg(test)]
mod review_tests;
