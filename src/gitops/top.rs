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

/// `top_of` for a click: git is asked on a thread of its own and waited for a moment (`stuck_disk`), so that a folder on a mount that does not answer holds no window. `root` itself where git did not
/// say in time, as where it cannot say.
pub fn top_asked(root: &Path) -> PathBuf {
    top_by(root, top_of)
}

/// `top_asked` with the question given, so that a test can hold it.
fn top_by(root: &Path, ask: impl FnOnce(&Path) -> PathBuf + std::marker::Send + 'static) -> PathBuf {
    let asked = root.to_path_buf();
    let place = crate::stuck_disk::place_of("top", root);
    crate::stuck_disk::within(&place, crate::stuck_disk::PATIENCE_ASKED, move || ask(&asked)).unwrap_or_else(|| root.to_path_buf())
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

    #[test]
    fn a_folder_that_does_not_answer_is_its_own_top_and_holds_no_click() {
        use crate::stuck_disk::{hold_out, place_of, until_back};
        let dir = crate::testkit::scratch::fresh("gitops-top-stuck");
        let top = dir.join("top");
        assert_eq!(top_by(&dir, {
            let top = top.clone();
            move |_| top
        }), top, "git said, and what it said is the top");
        let place = place_of("top", &dir);
        let release = hold_out(&place);
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = asked.clone();
        let said = top_by(&dir, move |_| {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            PathBuf::from("/never")
        });
        assert_eq!(said, dir, "git did not say in time: the folder is its own top");
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 0, "git is not asked a second time while the first question is out");
        release.send(()).unwrap();
        until_back(&place);
        assert_eq!(top_by(&dir, move |_| top.clone()), dir.join("top"), "git is asked again once the folder has come back");
    }
}
