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

/// The files that an `@` of a Thread's field can name (`MENTIONED` at most, and none of `NEVER_MENTIONED`), by their paths from the root, in the order of the names. It has no clock: the 3 seconds of the
/// walk of the other lists would cut the big projects that this one is made to read whole, so it ends at its cap and nowhere else, and a project that reaches the cap is noted as a large one.
pub(crate) fn index_for_mentions(root: &Path) -> Vec<String> {
    crate::disk::walk_files(root, MENTIONED, NEVER_MENTIONED, None, None)
}

/// The most files of one of the folders that a Thread's agent has besides its own that an `@` looks through, and the longest that its walk may take (`chat_ui::more_files`): a Thread reads each of them alone,
/// so the list is held smaller than the Thread's own folder's and has a clock, and a folder that is huge or slow costs the Thread's other folders and its keys nothing.
const MENTIONED_ELSEWHERE: usize = 100_000;
const ELSEWHERE_TIME: std::time::Duration = std::time::Duration::from_secs(3);

/// The files that an `@` of a Thread can name in one of the agent's other folders, by their paths from that folder, in the order of the names (`MENTIONED_ELSEWHERE` at most, and none of `NEVER_MENTIONED`).
pub(crate) fn index_elsewhere(folder: &Path) -> Vec<String> {
    crate::disk::walk_files(folder, MENTIONED_ELSEWHERE, NEVER_MENTIONED, None, Some(ELSEWHERE_TIME))
}

/// The files of the first levels of a project, listed as `index_for_mentions` lists them: read in a moment, so that a first `@` has something to name while the whole walk goes on. It says nothing of a
/// project that it could not hold whole (`disk::first_files`): the whole walk that follows is the one that says whether the project is large.
pub(crate) fn index_near(root: &Path) -> Vec<String> {
    near_files(root, NEAR_FILES)
}

/// `index_near` with the most files that it keeps given, which a test makes small.
fn near_files(root: &Path, most: usize) -> Vec<String> {
    crate::disk::first_files(root, most, NEVER_MENTIONED, Some(NEAR_DEPTH))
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

    #[test]
    fn the_first_look_that_stops_at_its_most_does_not_say_the_project_is_large_and_the_whole_walk_that_stops_at_its_own_does() {
        let root = scratch::fresh("walk-near-large");
        for number in 0..6 {
            std::fs::write(root.join(format!("f{number}.txt")), b"x\n").unwrap();
        }
        let _ = crate::disk::with_large(std::mem::take);
        assert_eq!(near_files(&root, 3).len(), 3, "the first look ends at its most");
        assert!(crate::disk::with_large(std::mem::take).is_empty(), "and says nothing of the project: the whole walk that follows is the one that says whether it is large");
        assert_eq!(crate::disk::walk_files(&root, 3, NEVER_MENTIONED, None, None).len(), 3, "the whole walk ends at its own most");
        assert_eq!(crate::disk::with_large(std::mem::take), vec![root.clone()], "and notes the project as a large one, as it always did");
        assert_eq!(index_for_mentions(&root).len(), 6, "a project under the most of the whole walk is read to its end, with no clock");
        assert!(crate::disk::with_large(std::mem::take).is_empty());
    }
}
