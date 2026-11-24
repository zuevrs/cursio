//! The top of the working tree that a project's folder is in (b4014). Git names a file from the top, whatever folder it is run in (`subfolder_tests`), so the name that a listing gives is a file of the
//! tree and is found from the top: joined to the project's folder it is a file that is not there, where the project is a folder inside the tree.

use super::*;
use std::path::PathBuf;

/// The top of the working tree that `root` is in: `root` itself when it is the top, the folder above it as many times as it is deep when it is a folder inside the tree. `root` itself also where git
/// cannot say (a folder that is in no repository), which is where a name is found if it is found at all.
pub fn top_of(root: &Path) -> PathBuf {
    let Ok(ran) = git_ok(root, &["rev-parse", "--show-prefix"], QUICK, true, None) else { return root.to_path_buf() };
    // `app/`: the folders from the top to `root`, with a slash after each; nothing at the top.
    let depth = ran.out().trim().split('/').filter(|folder| !folder.is_empty()).count();
    root.ancestors().nth(depth).map_or_else(|| root.to_path_buf(), Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    #[test]
    fn the_top_of_a_folder_inside_a_tree_is_the_folder_that_holds_the_dot_git() {
        let scratch = Scratch::new("gitops-top");
        let repo = scratch.create().to_path_buf();
        let deep = repo.join("app").join("src");
        std::fs::create_dir_all(&deep).expect("the folders are made");
        std::fs::write(deep.join("lib.rs"), "one\n").expect("a file is written");
        let mut init = std::process::Command::new(crate::disk::git().expect("git is here"));
        crate::testkit::git::hermetic(&mut init);
        assert!(init.current_dir(&repo).args(["init", "-q"]).status().expect("git runs").success());
        assert_eq!(top_of(&repo), repo, "the top is its own top");
        assert_eq!(top_of(&repo.join("app")), repo, "one folder in");
        assert_eq!(top_of(&deep), repo, "two folders in");
    }
}
