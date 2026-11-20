//! The brief that a hand-over from one agent to another writes (`handoff::save`, a file of its own for each hand-over, named from the
//! time and the names of the two agents) against a name that is as long as a person made it and a disk that cuts the write. The ask: the
//! brief is saved whole for the person alone, whatever the agents are called, and a write that fails leaves no half of a brief.
//! The limit is the child's (`kit::run_child`).

use super::*;
use crate::atomic_file::kit;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn an_agent_with_a_very_long_name_or_none_that_a_file_can_hold_still_gets_its_brief_whole_and_for_the_person_alone() {
    let dir = kit::folder("handoff-names");
    let long = "my own agent ".repeat(100);
    for (from, to) in [(long.as_str(), "Codex"), ("Claude Code", long.as_str()), (long.as_str(), long.as_str()), ("\u{e9}".repeat(300).as_str(), "../../etc/passwd"), ("a/b\0c", "")] {
        let path = save(&dir, from, to, "# the brief\n", 1_791_900_000).unwrap_or_else(|error| panic!("{} letters and {} letters: {error}", from.len(), to.len()));
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        assert!(name.len() <= 255 && name.ends_with(".md") && !name.contains('/') && !name.contains('\0'), "{name:?}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# the brief\n");
        // A mode is a Unix's: a Windows has none to read back.
        #[cfg(unix)]
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600, "a brief holds what the agents said: for the person alone");
        assert_eq!(path.parent().unwrap(), dir, "and it is in the folder for briefs and nowhere else");
    }
    // Two hand-overs of the same names in one second are two files.
    let again = save(&dir, &long, &long, "# the second\n", 1_791_900_000).unwrap();
    assert_eq!(std::fs::read_to_string(&again).unwrap(), "# the second\n");
    assert_eq!(names_in(&dir).len(), 6);
    // What the names come to is the same for what is the same, and short for a short name.
    assert_eq!(slug("Claude Code"), "claude-code");
    let cut = slug(&long);
    assert!((MOST_SLUG - 1..=MOST_SLUG).contains(&cut.len()) && !cut.ends_with('-'), "{cut:?}: the cut loses at most the dash that it ends on");
    assert_eq!(slug("\u{e9}\u{e9}"), "agent");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_brief_that_a_size_limit_cuts_is_not_left_half_written_and_the_briefs_before_it_are_as_they_were() {
    if let Some(dir) = kit::child_folder() {
        let first = save(&dir, "Claude Code", "Codex", "# the first brief\n", 1_791_900_000).unwrap();
        kit::limit_files_to(16 * 1024);
        let error = save(&dir, "Claude Code", "Codex", &"x".repeat(64 * 1024), 1_791_900_100).expect_err("the limit cuts the write");
        assert_eq!(crate::io_words::why(&error), "file too large");
        assert_eq!(names_in(&dir), [first.file_name().unwrap().to_str().unwrap().to_string()], "no half of a brief is left");
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "# the first brief\n");
        return;
    }
    let dir = kit::folder("handoff-fsize");
    kit::run_child_to_pass("handoff::disk_failure_tests::a_brief_that_a_size_limit_cuts_is_not_left_half_written_and_the_briefs_before_it_are_as_they_were", &dir);
    let _ = std::fs::remove_dir_all(&dir);
}
