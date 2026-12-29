//! A folder of builds that nobody may add to (a folder under `C:\Program Files` that an administrator made, a share that is read-only): a new build comes in a folder of its own beside the others, so the
//! window that runs from one takes no update from its card. It was offered the press, downloaded the whole zip, and was refused at the first folder it made, with `permission was denied` after the wait.
//! The deny that stands in for such a folder is the real one of the system's own `icacls`, taken away again whichever way the test ends.

#![cfg(windows)]

use super::{Install, STAGE};
use crate::testkit::scratch::fresh;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Takes away a deny that `icacls` put, whichever way the test ends.
pub(super) struct Denied(PathBuf);

impl Denied {
    /// Nobody may add a file or a folder to `dir` (they may read it, and write what is in it): a folder that the person who runs the program may not write to, as one under `Program Files` is.
    pub(super) fn add_in(dir: &Path) -> Denied {
        let done = Command::new("icacls").arg(dir).args(["/deny", "*S-1-1-0:(WD,AD)"]).output().expect("icacls runs");
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stdout));
        Denied(dir.to_path_buf())
    }
}

impl Drop for Denied {
    fn drop(&mut self) {
        let _ = Command::new("icacls").arg(&self.0).args(["/remove:d", "*S-1-1-0"]).output();
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

#[test]
fn an_install_in_a_folder_that_nobody_may_add_to_takes_no_build_and_the_look_leaves_nothing_in_either() {
    let world = fresh("win-install-read-only");
    let root = world.join("Programs").join("Cursio");
    std::fs::create_dir_all(root.join("0.1.0-alpha.4")).unwrap();
    std::fs::write(root.join("0.1.0-alpha.4").join(super::EXE), b"the build that runs").unwrap();
    let install = Install::at(&root);

    assert!(install.takes_a_build(), "a folder that may be written to takes one");
    assert_eq!(names(&root), ["0.1.0-alpha.4"], "and the look at it leaves nothing there");

    let denied = Denied::add_in(&root);
    assert!(!install.takes_a_build(), "a folder that nobody may add to takes none");
    assert_eq!(names(&root), ["0.1.0-alpha.4"], "and the look at that leaves nothing there either");
    assert!(!names(&root).iter().any(|name| name.starts_with(STAGE)));
    drop(denied);
    assert!(install.takes_a_build(), "the folder is as it was once the deny is gone");
}

#[test]
fn an_install_whose_folder_is_not_there_takes_no_build() {
    let world = fresh("win-install-read-only-gone");
    assert!(!Install::at(world.join("not-there")).takes_a_build());
}
