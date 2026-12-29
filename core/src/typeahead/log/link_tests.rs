//! The record of the commands that were run (`terminal-runs.jsonl`), when the person keeps their dotfiles in a repository and the file is
//! a link into it: it is a link after it is made smaller, and the file that it points at has the runs. What is written is as private as
//! the rows that are added to it.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;

#[cfg(unix)]
const NOW: u64 = 1_800_000_000_000;

#[cfg(unix)]
#[test]
fn a_link_at_the_record_stays_a_link_when_it_is_made_smaller() {
    let dir = kit::folder("runs-log-links");
    let file = dir.join(FILE);
    let log = Log::open(file.clone(), NOW);
    let mut times = 0;
    kit::links_stay_links(&file, b"an older row that is not one\n", || {
        times += 1;
        assert!(log.note(NOW + times, "/work", &format!("cargo test {times}"), Some(0)));
        log.rewrite();
    });
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_record_that_is_made_smaller_is_as_private_as_the_rows_that_are_added_to_it() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;
    let dir = kit::folder("runs-log-mode");
    let file = dir.join(FILE);
    let log = Log::open(file.clone(), NOW);
    assert!(log.note(NOW, "/work", "cargo test", Some(0)));
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&file), 0o600, "the row that is added");
    log.rewrite();
    assert_eq!(mode(&file), 0o600, "the file that is written again");
    assert_eq!(Log::open(file.clone(), NOW).runs().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
