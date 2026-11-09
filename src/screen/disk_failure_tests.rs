//! The log of what an agent did on the screen (`screen.log`) is cut to its last lines when it has grown. That cut is the log's only
//! rewrite, so it must be whole or not at all: a plain write cuts the file to nothing first, and a size limit or a full disk leaves
//! the person the first lines of a log that was theirs to read (`cursio screen log`). The limit is the child's (`kit::run_child`).

#[cfg(unix)]
use super::LOG_GROWS_TO;
#[cfg(unix)]
use super::{LOG_KEEPS, trim_log};
#[cfg(unix)]
use crate::atomic_file::kit;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
#[cfg(unix)]
use std::path::Path;

/// A log that has grown past its bound, a line of its own for each thing that was done.
#[cfg(unix)]
fn a_long_log() -> String {
    let mut text = String::new();
    let mut n = 0;
    while (text.len() as u64) <= LOG_GROWS_TO + 4_096 {
        text.push_str(&format!("2026-10-28 03:00:00  click button {n} in Notes\n"));
        n += 1;
    }
    text
}

#[cfg(unix)]
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[cfg(unix)]
#[test]
fn a_log_that_has_grown_is_cut_to_its_last_lines_whole_for_the_person_alone_and_one_that_has_not_is_left() {
    let dir = kit::folder("screen-log-cut");
    let path = dir.join("screen.log");
    let long = a_long_log();
    std::fs::write(&path, &long).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();

    trim_log(&path);
    let kept = std::fs::read_to_string(&path).unwrap();
    let all: Vec<&str> = long.lines().collect();
    assert_eq!(kept.lines().count(), LOG_KEEPS);
    assert_eq!(kept.lines().collect::<Vec<_>>(), all[all.len() - LOG_KEEPS..], "the last lines, whole, in order");
    assert!(kept.ends_with('\n'));
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600, "what an agent did on the screen is for the person alone");
    assert_eq!(names_in(&dir), ["screen.log"], "no piece is left");

    // A log within its bound is not rewritten at all.
    let before = std::fs::read(&path).unwrap();
    trim_log(&path);
    assert!(std::fs::read(&path).unwrap() == before);
    // And a log that is not there is not made by the cut.
    trim_log(&dir.join("none.log"));
    assert_eq!(names_in(&dir), ["screen.log"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_cut_that_a_size_limit_stops_leaves_the_whole_log_and_no_piece() {
    if let Some(dir) = kit::child_folder() {
        let path = dir.join("screen.log");
        let long = a_long_log();
        std::fs::write(&path, &long).unwrap();
        kit::limit_files_to(16 * 1024);

        trim_log(&path);
        assert!(std::fs::read_to_string(&path).unwrap() == long, "the log is whole: nothing of what was done is lost to a cut that failed");
        assert_eq!(names_in(&dir), ["screen.log"], "no piece is left");
        return;
    }
    let dir = kit::folder("screen-log-fsize");
    kit::run_child_to_pass("screen::disk_failure_tests::a_cut_that_a_size_limit_stops_leaves_the_whole_log_and_no_piece", &dir);
    let _ = std::fs::remove_dir_all(&dir);
}
