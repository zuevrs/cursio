//! A project whose folder name begins or ends with a space (the Finder lets a person name one so): git says its top folder with the space, and the project is looked at by that
//! folder and no other. `trim` on git's answer made it a folder that is not there, and the project could not be looked at at all.

use super::*;
use crate::testkit::odd::{self, Odd};

fn git_ok(dir: &Path, args: &[&str]) -> Option<()> {
    let said = odd::git(dir, args)?;
    assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
    Some(())
}

#[test]
fn a_project_whose_folder_name_has_a_space_at_either_end_is_looked_at_by_that_folder() {
    let odd = Odd::new("worktree-spaced-top");
    for name in ["my app ", " my app", "  both  "] {
        let dir = odd.path().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        if git_ok(&dir, &["init", "-q", "-b", "main"]).is_none() {
            return;
        }
        odd.file(&dir, "a.txt", "one\n");
        git_ok(&dir, &["add", "-A"]);
        git_ok(&dir, &["commit", "-q", "-m", "first"]);
        let dir = crate::os_fs::canonical(&dir).unwrap();
        let found = look(&dir).unwrap_or_else(|why| panic!("{name:?} is looked at: {why}"));
        assert_eq!(found.top, dir, "git's top folder for {name:?} is that folder, spaces and all");
        assert_eq!(found.branch.as_deref(), Some("main"));
    }
}
