//! Tests only: a home that is the test's own (b644). A test that opens a window, lists projects or reads what an agent kept in `~` would find the folders
//! of whoever runs it (`~/Projects`, `~/work`, `~/.claude`), so what it says depends on the Mac: a palette that lists a project twice or a title that no
//! test expected is a red on one machine and a green on the next. `ThrowawayHome` is a folder made for the test, given as `procinfo::home()` of its
//! thread, and taken away with everything in it when the guard is dropped, a pass or a panic alike (`Scratch`). No path of a person's disk is named.

use super::scratch::Scratch;
use crate::procinfo::HomePin;
use std::path::{Path, PathBuf};

/// A home of the test's own, which `procinfo::home()` gives on this thread while the guard is held. Readers that ask the environment for `HOME`
/// themselves (`std::env::var_os("HOME")`) are not given it: a test of one of those names the folder it wants itself.
pub struct ThrowawayHome {
    // The pin is put back first, and then the folder goes.
    _pin: HomePin,
    folder: Scratch,
}

impl ThrowawayHome {
    /// An empty home, `cursio-NAME-PID-N` under the temporary folder.
    pub fn new(name: &str) -> ThrowawayHome {
        let folder = Scratch::new(name);
        let path = folder.create().to_path_buf();
        ThrowawayHome { _pin: crate::procinfo::pin_home_in_test(path), folder }
    }

    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    /// A folder of the home that is a project of git's: it has a `.git` folder, and that is all that the scan of the projects asks of it (`disk::is_main_repo`).
    pub fn project(&self, relative: &str) -> PathBuf {
        let dir = self.folder.path().join(relative);
        std::fs::create_dir_all(dir.join(".git")).expect("a folder in the throw-away home");
        dir
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_throw_away_home_is_the_home_of_the_thread_while_it_is_held_and_is_gone_with_everything_in_it_after() {
        let before = crate::procinfo::home();
        let (path, project) = {
            let home = ThrowawayHome::new("throwaway-home");
            let project = home.project("Projects/app");
            assert_eq!(crate::procinfo::home().as_deref(), Some(home.path()), "the home of the thread is the folder");
            assert!(project.join(".git").is_dir() && project.starts_with(home.path()), "a project is a folder with a .git in the home: {project:?}");
            assert!(crate::disk::is_main_repo(&project), "and the scan takes it for a repository");
            (home.path().to_path_buf(), project)
        };
        assert!(!path.exists() && !project.exists(), "the folder and what the test put in it are gone when the guard is dropped");
        assert_eq!(crate::procinfo::home(), before, "and the home is the one it was");
    }
}
