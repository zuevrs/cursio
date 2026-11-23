//! The marker that says a git folder is a task of Cursio's (`cursio-task` in git's own folder for the worktree). It is written when the
//! task is made and again when the files that were copied to it are known, and what reads it (`read_marker`) takes a marker that does
//! not read for a worktree that is none of Cursio's: the task is no longer a task. So a write that the disk cuts must leave the marker
//! that was there. The limit is the child's (`kit::run_child`).

use super::*;
use crate::atomic_file::kit;

fn marker(copies: usize) -> Marker {
    Marker {
        name: "fix-the-bug".to_string(),
        base: "main".to_string(),
        branch: "task/fix-the-bug".to_string(),
        made: 1_791_900_000,
        adopted: false,
        copied: (0..copies).map(|n| format!("config/secret-{n:04}.env")).collect(),
        manifest: (0..copies).map(|n| (format!("config/secret-{n:04}.env"), format!("{n:064x}"))).collect(),
    }
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_marker_is_written_whole_read_back_whole_and_replaced_by_the_next_one_with_no_piece_beside_it() {
    let admin = kit::folder("marker-whole");
    write_marker(&admin, &marker(0)).unwrap();
    assert_eq!(read_marker(&admin), Some(marker(0)));
    write_marker(&admin, &marker(20)).unwrap();
    assert_eq!(read_marker(&admin), Some(marker(20)));
    assert_eq!(names_in(&admin), [MARKER]);
    let _ = fs::remove_dir_all(&admin);
}

#[cfg(unix)]
#[test]
fn a_marker_that_a_size_limit_cuts_leaves_the_one_that_was_there_so_the_task_is_still_a_task() {
    if let Some(admin) = kit::child_folder() {
        write_marker(&admin, &marker(0)).unwrap();
        let old = fs::read(admin.join(MARKER)).unwrap();
        assert!(old.len() > 64, "the marker is bigger than the limit: {} bytes", old.len());
        kit::limit_files_to(64);

        let error = write_marker(&admin, &marker(20)).expect_err("the limit cuts the write");
        assert_eq!(error, "file too large");
        assert!(fs::read(admin.join(MARKER)).unwrap() == old, "the marker is whole");
        assert_eq!(read_marker(&admin), Some(marker(0)), "and it is still read as the task's");
        assert_eq!(names_in(&admin), [MARKER], "no piece is left");
        return;
    }
    let admin = kit::folder("marker-fsize");
    kit::run_child_to_pass("worktree::disk_failure_tests::a_marker_that_a_size_limit_cuts_leaves_the_one_that_was_there_so_the_task_is_still_a_task", &admin);
    let _ = fs::remove_dir_all(&admin);
}

#[test]
fn a_marker_is_never_made_in_a_folder_that_is_not_there_and_says_it_is_not_there() {
    let dir = kit::folder("marker-gone");
    let gone = dir.join("worktrees").join("fix-the-bug");
    assert_eq!(write_marker(&gone, &marker(1)), Err("it is not there".to_string()));
    assert!(!dir.join("worktrees").exists(), "a task that is gone does not get a folder made for its marker");
    let _ = fs::remove_dir_all(&dir);
}
