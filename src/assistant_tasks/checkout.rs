use std::path::Path;
use std::io::Read;

fn note(path: &Path) -> Option<String> {
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(65537).read_to_string(&mut text).ok()?;
    (text.len() <= 65536).then_some(text)
}

// A saved directory can still exist after the Worktree was replaced.
// Check both directions of Git's link before handing the folder to an agent.
pub(super) fn linked(root: &Path, cwd: &Path, branch: &str) -> Option<()> {
    let relative = cwd.strip_prefix(root).ok()?;
    let real = root.canonicalize().ok()?;
    if root.symlink_metadata().ok()?.file_type().is_symlink() || !cwd.is_dir() || cwd.canonicalize().ok()? != real.join(relative) {
        return None;
    }
    let dot = root.join(".git");
    let target = note(&dot)?;
    let admin = root.join(target.trim_end().strip_prefix("gitdir: ")?);
    let back = note(&admin.join("gitdir"))?;
    if admin.join(back.trim_end()).canonicalize().ok()? != dot.canonicalize().ok()? {
        return None;
    }
    let head = note(&admin.join("HEAD"))?;
    (head.trim_end().strip_prefix("ref: refs/heads/")? == branch).then_some(())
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
            let result = Command::new("git").current_dir(dir).args(args).output().unwrap();
            assert!(result.status.success(), "{args:?} {}", String::from_utf8_lossy(&result.stderr));
            result.stdout
        };
        git(&project, &["init", "-q"]);
        fs::write(project.join("item"), "base").unwrap();
        git(&project, &["add", "item"]);
        git(&project, &["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "--no-gpg-sign", "-qm", "base"]);
        let head = git(&project, &["rev-parse", "HEAD"]);
        fs::write(project.join("item"), "local").unwrap();
        let tree = project.join("worker");
        git(&project, &["worktree", "add", "-qb", "worker", "worker"]);
        assert!(linked(&tree, &tree, "worker").is_some());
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
        git(&tree, &["checkout", "--detach"]);
        assert!(linked(&tree, &tree, "worker").is_none());
        fs::remove_dir_all(project).unwrap();
    }
}
