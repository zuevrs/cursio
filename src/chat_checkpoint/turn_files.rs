//! Which files a kept turn changed, by their paths: what the group `Changed in the last turn` of the Changes side is made of. The
//! two checkpoints that bound a turn are trees of the project, so this asks git, and the window asks it out of the way of a frame.

use super::{GONE, Turn};
use crate::checkpoint;

/// The paths that `turn` changed between its two checkpoints, from the top of the project, in the order of the paths. A file that was
/// moved is both of its names: git status tells a move in the folder as the old name taken away and the new one made, so the list of
/// changes must find either. A path that is not a valid name is left out, since no row of the list can be that file. A turn whose
/// checkpoints are not there any more says so, in the words of `read`.
pub fn changed_files(turn: &Turn) -> Result<Vec<String>, String> {
    let turns = checkpoint::turns(&turn.root, &turn.scope).map_err(|error| error.to_string())?;
    let found = turns.into_iter().find(|one| one.n == turn.n);
    let (Some(start), Some(end)) = (found.as_ref().and_then(|one| one.start.as_ref()), found.as_ref().and_then(|one| one.end.as_ref())) else {
        return Err(GONE.to_string());
    };
    // What git brought in meanwhile (a pull, a rebase, a checkout) is not what the turn changed: the files are read from the start with that put in.
    let base = checkpoint::turn_base(&turn.root, start, end);
    let changes = checkpoint::turn_diff(&turn.root, &base, &end.tree).map_err(|error| error.to_string())?;
    let mut paths: Vec<String> = changes.into_iter().filter(|change| change.utf8).flat_map(|change| change.from.into_iter().chain([change.path])).collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// A throwaway project: a git folder with a few files that were there before the turn.
    fn project(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-turn-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success());
        std::fs::write(dir.join("src/lib.rs"), "one\ntwo\nthree\n").unwrap();
        std::fs::write(dir.join("README.md"), "read me\n").unwrap();
        std::fs::write(dir.join("old.txt"), "old\n").unwrap();
        std::fs::write(dir.join("kept.txt"), "kept\n").unwrap();
        dir
    }

    fn turn_of(dir: &Path, scope: &str, n: u32) -> Turn {
        Turn { root: dir.to_path_buf(), scope: scope.into(), n }
    }

    #[test]
    fn the_files_a_stand_in_turn_changed_are_listed_by_path_and_the_ones_it_left_alone_are_not() {
        let dir = project("edits");
        let scope = "chat-turn-files";
        crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
        // The turn: two files are edited, one is made in a folder that was not there, one is taken away, and kept.txt is not touched.
        std::fs::write(dir.join("src/lib.rs"), "one\nTWO\nthree\n").unwrap();
        std::fs::write(dir.join("README.md"), "read me\nand more\n").unwrap();
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        std::fs::write(dir.join("docs/new.md"), "new\n").unwrap();
        std::fs::remove_file(dir.join("old.txt")).unwrap();
        crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

        let changed = changed_files(&turn_of(&dir, scope, 1)).unwrap();
        assert_eq!(changed, ["README.md", "docs/new.md", "old.txt", "src/lib.rs"]);
        assert!(!changed.iter().any(|path| path == "kept.txt"), "a file the turn did not touch is not in the group");

        // The next turn is its own: it changed one file, and the first turn's files are not in it.
        crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
        std::fs::write(dir.join("kept.txt"), "kept\nnow changed\n").unwrap();
        crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();
        assert_eq!(changed_files(&turn_of(&dir, scope, 2)).unwrap(), ["kept.txt"]);
        assert_eq!(changed_files(&turn_of(&dir, scope, 1)).unwrap(), changed, "the first turn still says what it changed");

        // A turn that is not there says so, in the words of `read`.
        assert_eq!(changed_files(&turn_of(&dir, scope, 9)), Err(GONE.to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_the_turn_moved_is_found_by_either_of_its_names() {
        let dir = project("moved");
        let scope = "chat-turn-moved";
        crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
        let said = std::fs::read(dir.join("old.txt")).unwrap();
        std::fs::remove_file(dir.join("old.txt")).unwrap();
        std::fs::write(dir.join("renamed.txt"), said).unwrap();
        crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();
        assert_eq!(changed_files(&turn_of(&dir, scope, 1)).unwrap(), ["old.txt", "renamed.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_turn_that_changed_nothing_has_no_files() {
        let dir = project("idle");
        let scope = "chat-turn-idle";
        crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
        crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();
        assert!(changed_files(&turn_of(&dir, scope, 1)).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
