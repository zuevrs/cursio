//! The git folders of a linked Worktree, for the agent that works in it (b444, fix148).
//!
//! A Task's Worktree has a `.git` FILE, not a folder, and the file says where the Worktree's own git folder is (`<clone>/.git/worktrees/NAME`: its
//! index, its head); that folder's `commondir` says where the clone's is (`<clone>/.git`: the objects and the branches that a commit writes). Both
//! lie outside the folder the agent works in, so an agent that is shut to that folder, or asks before it writes outside it, cannot commit. The
//! protocol lets the client name more folders for a session (`additionalDirectories`); these are the ones that a Worktree needs.
//!
//! Only files are read, so that nothing is started and a Thread that is begun in a folder with no git in it is not slowed.

use std::path::{Path, PathBuf};

/// The git folders that a commit in `folder` writes and that are not inside `folder`: the Worktree's own, then the clone's. Empty for a folder in
/// a clone (its `.git` is a folder inside it, the agent's to write already), for a folder with no git, and for a `.git` file that names a
/// folder that is not there. A folder below the Worktree's root is looked up from the root, as git does. Each folder is the real one (`canonicalize`),
/// which is how a sandbox names a place and how git wrote it.
pub(crate) fn of(folder: &Path) -> Vec<PathBuf> {
    for root in folder.ancestors() {
        let dot = root.join(".git");
        let Ok(meta) = std::fs::symlink_metadata(&dot) else { continue };
        if !meta.is_file() {
            return Vec::new();
        }
        return linked(root, &dot);
    }
    Vec::new()
}

/// The folders that the `.git` file of a Worktree whose root is `root` names.
fn linked(root: &Path, dot: &Path) -> Vec<PathBuf> {
    let Some(own) = std::fs::read_to_string(dot).ok().and_then(|text| crate::facts::gitdir_of(&text, root)) else {
        return Vec::new();
    };
    let Some(own) = crate::os_fs::canonical(&own).ok().filter(|dir| dir.is_dir()) else {
        return Vec::new();
    };
    let mut roots = vec![own.clone()];
    // A submodule's `.git` file names its folder in `.git/modules/NAME` and has no `commondir`: that folder is all there is.
    if let Some(common) = std::fs::read_to_string(own.join("commondir"))
        .ok()
        .and_then(|text| crate::os_fs::canonical(own.join(text.trim())).ok())
        .filter(|dir| dir.is_dir() && *dir != own)
    {
        roots.push(common);
    }
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(name: &str) -> PathBuf {
        let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap().join(format!("cursio-git-roots-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn a_relative_gitdir_is_said_from_the_root_of_the_worktree() {
        // `worktree.useRelativePaths` of a newer git writes the path from the Worktree's root: `gitdir: ../clone/.git/worktrees/task`.
        let base = scene("relative");
        let (task, admin) = (base.join("task"), base.join("clone/.git/worktrees/task"));
        std::fs::create_dir_all(&task).unwrap();
        std::fs::create_dir_all(&admin).unwrap();
        std::fs::write(admin.join("commondir"), "../..\n").unwrap();
        std::fs::write(task.join(".git"), "gitdir: ../clone/.git/worktrees/task\n").unwrap();
        assert_eq!(of(&task), [admin, base.join("clone/.git")]);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_submodule_has_its_own_git_folder_and_no_clone_to_add() {
        let base = scene("submodule");
        let (sub, modules) = (base.join("super/libs/sub"), base.join("super/.git/modules/sub"));
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::create_dir_all(&modules).unwrap();
        std::fs::write(sub.join(".git"), "gitdir: ../../.git/modules/sub\n").unwrap();
        assert_eq!(of(&sub), [modules]);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_commondir_that_is_not_there_leaves_only_the_worktrees_own_folder() {
        let base = scene("no-common");
        let (task, admin) = (base.join("task"), base.join("clone/.git/worktrees/task"));
        std::fs::create_dir_all(&task).unwrap();
        std::fs::create_dir_all(&admin).unwrap();
        std::fs::write(admin.join("commondir"), "../../../gone\n").unwrap();
        std::fs::write(task.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
        assert_eq!(of(&task), [admin]);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_clone_inside_a_worktree_is_a_clone() {
        // The nearest `.git` is the one that counts: a folder `.git` below a Worktree's root is another repository's own.
        let base = scene("nested");
        let (task, admin, inner) = (base.join("task"), base.join("clone/.git/worktrees/task"), base.join("task/vendor/lib"));
        std::fs::create_dir_all(&admin).unwrap();
        std::fs::create_dir_all(inner.join(".git")).unwrap();
        std::fs::write(admin.join("commondir"), "../..\n").unwrap();
        std::fs::write(task.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
        assert!(of(&inner).is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }
}
