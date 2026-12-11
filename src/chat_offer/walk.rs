//! The walks of a project's files that an `@` in a Thread's field is offered from. How a folder is walked (the ignore files, the cap, the clock) is the disk's (`disk::walk_files`); what an `@` asks of it is
//! here: how many files it reads, which folders it leaves alone, and how far down the first look goes.

use std::path::Path;

/// The most files of a project that an `@` in a Thread's field looks through: a project of three hundred thousand files is one, and a file past the first hundred thousand that the walk met could
/// not be named at all.
const MENTIONED: usize = 500_000;

/// The folders that no `@` goes into though no ignore file names them: what a package manager keeps is a hundred thousand files that nobody names by hand, and in a folder with no ignore file
/// they would be where the cap went.
const NEVER_MENTIONED: &[&str] = &["node_modules"];

/// How many levels down the first look at a project goes (`index_near`): the files that are near the root are the ones that a first `@` names.
const NEAR_DEPTH: usize = 3;

/// The most files that the first look keeps.
const NEAR_FILES: usize = 20_000;

/// The files that an `@` of a Thread's field can name (`MENTIONED` at most, and none of `NEVER_MENTIONED`), by their paths from the root, in the order of the names.
pub(crate) fn index_for_mentions(root: &Path) -> Vec<String> {
    crate::disk::walk_files(root, MENTIONED, NEVER_MENTIONED, None, None)
}

/// The files of the first levels of a project, listed as `index_for_mentions` lists them: read in a moment, so that a first `@` has something to name while the whole walk goes on.
pub(crate) fn index_near(root: &Path) -> Vec<String> {
    crate::disk::walk_files(root, NEAR_FILES, NEVER_MENTIONED, Some(NEAR_DEPTH), None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk::index_up_to;
    use crate::testkit::scratch;

    #[test]
    fn the_first_look_keeps_the_files_near_the_root_and_the_package_folders_are_left_out_of_both_lists() {
        let root = scratch::fresh("walk-near");
        for path in ["a.txt", "x/b.txt", "x/y/c.txt", "x/y/z/d.txt", "x/y/z/w/e.txt", "node_modules/p.js", "node_modules/q/r.js"] {
            let at = root.join(path);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(&at, b"x\n").unwrap();
        }
        assert_eq!(index_near(&root), ["a.txt", "x/b.txt", "x/y/c.txt"], "the first three levels, and no package folder");
        assert_eq!(index_for_mentions(&root), ["a.txt", "x/b.txt", "x/y/c.txt", "x/y/z/d.txt", "x/y/z/w/e.txt"], "the whole walk has every level and no package folder");
        assert_eq!(index_up_to(&root, 100).len(), 7, "the other lists of the app are not told to leave the package folder out");
    }
}
