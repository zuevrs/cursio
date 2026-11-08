//! What the repository must not carry: a path under `.par/` (`fix291_repo_has_no_workshop_files`, the owner's A678 of 2026-11-09).
//!
//! `.par/` is the workshop: the orchestrator's tools, its scripts for the harness, its notes and the run folders of the workers. It lives in the workspace folder ABOVE this repository,
//! which is not in git. On 2026-10-29 a worker's commit (`7ea08996a`) put one of those scripts, `.par/live/computers_real.sh`, into the repository, and it stayed there eleven days, because
//! nothing looked at what the tree HOLDS under that name (`tree_tests` is the look at build folders and big files). The rule has no exception and no switch: a tracked path whose first
//! part is `.par` is a fault, and the way out is to keep the file in the run folder and to `git rm --cached` it from the commit.
//!
//! The test is skipped where there is no `git`, no git folder (a source archive) or no way to start git, and says so.

use std::path::PathBuf;
use std::process::Command;

#[test]
fn no_tracked_path_is_a_workshop_file() {
    let Some(binary) = crate::disk::git() else {
        println!("SKIPPED: git is not here");
        return;
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if !root.join(".git").exists() {
        println!("SKIPPED: {} has no git folder", root.display());
        return;
    }
    // `ls-files` reads the index and asks for no identity; the settings of whoever runs the test and the variables that would point git at another repository are left out.
    let mut command = Command::new(binary);
    crate::testkit::git::hermetic(&mut command);
    let Ok(ran) = command.arg("-C").arg(&root).args(["ls-files", ".par"]).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE").output() else {
        println!("SKIPPED: git could not be started in {}", root.display());
        return;
    };
    if !ran.status.success() {
        println!("SKIPPED: git could not list the files of {}", root.display());
        return;
    }
    let listed = String::from_utf8_lossy(&ran.stdout);
    assert!(
        listed.trim().is_empty(),
        "a path under .par/ is a workshop file: it belongs to the workspace folder above the repository, not to the product\n{listed}`git rm --cached PATH` takes it out of the commit and keeps it on the disk"
    );
}
