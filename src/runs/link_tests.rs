//! The history of the automations, when the person keeps their dotfiles in a repository and the file is a link into it: the file that is
//! written whole again (`write_whole`, when it has grown) is a link after it, and the file that it points at has the runs.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;

#[cfg(unix)]
fn run(id: u64) -> Run {
    Run {
        id,
        schedule: "morning".to_string(),
        started: 1_000 + id as i64,
        finished: None,
        status: Status::Running,
        why: "manual".to_string(),
        seats: Vec::new(),
        note: None,
        read: false,
        finding: None,
        spent: None,
    }
}

#[cfg(unix)]
#[test]
fn a_link_at_the_history_stays_a_link_when_it_is_written_whole_again() {
    let dir = crate::testkit::scratch::fresh("atomic-runs-links");
    let path = dir.join("history.jsonl");
    let mut times = 0;
    kit::links_stay_links(&path, b"a line of an older history\n", || {
        times += 1;
        let _ = write_whole(&path, &[run(times), run(times + 10)]);
    });
}

#[cfg(unix)]
#[test]
fn a_history_that_grew_past_what_it_needs_is_written_again_where_the_link_points_and_still_appended_to() {
    let dir = crate::testkit::scratch::fresh("atomic-runs-links-grown");
    let path = dir.join("history.jsonl");
    let theirs = dir.join("dotfiles").join("history.jsonl");
    std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    crate::os_fs::symlink(&theirs, &path).unwrap();
    // Changes of one run, one line each, until the file has passed `TIDY_BYTES` and is written whole: a line for the run.
    let mut run = run(1);
    run.note = Some("x".repeat(2_000));
    let mut length = 0;
    let mut written_whole = false;
    for _ in 0..(TIDY_BYTES / 2_000 + 40) {
        record(&path, &run).unwrap();
        let now = std::fs::metadata(&theirs).map_or(0, |meta| meta.len());
        written_whole = now < length;
        if written_whole {
            break;
        }
        length = now;
    }
    assert!(written_whole, "the file was not written whole at {length} bytes");
    assert!(std::fs::read_link(&path).is_ok_and(|to| to == theirs), "the link was replaced by a file");
    assert_eq!(std::fs::read_to_string(&theirs).unwrap().lines().count(), 1, "the file the link points at was written whole");
    record(&path, &Run { read: true, ..run.clone() }).unwrap();
    assert!(std::fs::read_link(&path).is_ok_and(|to| to == theirs));
    assert_eq!(std::fs::read_to_string(&theirs).unwrap().lines().count(), 2, "a change is appended where the link points");
    assert_eq!(load(&path).len(), 1);
}
