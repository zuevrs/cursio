//! The answer to a window's ask for the runs (`asked`): the file is read again only when it is not as it stood when it was last read.

use super::*;
use std::time::{Duration, SystemTime};

fn history_in(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("runs-asked-{name}")).join("history.jsonl")
}

fn one_run(id: u64) -> Run {
    Run {
        id,
        schedule: "nightly".into(),
        started: 1000 + id as i64,
        finished: Some(1060 + id as i64),
        status: Status::Done,
        why: "schedule".into(),
        seats: Vec::new(),
        note: None,
        read: false,
        finding: None,
        spent: None,
    }
}

/// The file is said to have been written `ago` ago: what a file that has stood for a while has.
fn written_ago(path: &Path, ago: Duration) {
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - ago).unwrap();
}

/// How many times the files of this test were read, from `since`: the count is the thread's, and a thread may have run another test before.
fn reads_since(since: usize) -> usize {
    READS.with(|reads| reads.get()) - since
}

fn reads_so_far() -> usize {
    READS.with(|reads| reads.get())
}

#[test]
fn a_history_file_that_stands_as_it_did_is_read_once_for_all_the_asks_of_a_window() {
    let path = history_in("stands");
    let from = reads_so_far();
    record(&path, &one_run(1)).unwrap();
    written_ago(&path, Duration::from_secs(3600));
    let first = asked(&path, false);
    assert_eq!(first.len(), 1);
    for _ in 0..5 {
        assert_eq!(asked(&path, true), news(&first));
        assert_eq!(asked(&path, false), first);
    }
    assert_eq!(reads_since(from), 1, "ten asks, and the file was read for the first of them only");
}

#[test]
fn a_file_that_changes_is_read_again_and_a_file_written_a_moment_ago_is_read_at_every_ask_until_it_has_stood() {
    let path = history_in("changes");
    let from = reads_so_far();
    record(&path, &one_run(1)).unwrap();
    written_ago(&path, Duration::from_secs(3600));
    assert_eq!(asked(&path, false).len(), 1);
    assert_eq!(reads_since(from), 1);
    record(&path, &one_run(2)).unwrap();
    assert_eq!(asked(&path, false).len(), 2, "the new run is in the answer at the next ask");
    assert_eq!(asked(&path, false).len(), 2);
    assert_eq!(reads_since(from), 3, "written a moment ago: the stamp of a disk may be the same for two writes, so it is not trusted yet");
    written_ago(&path, Duration::from_secs(3600));
    assert_eq!(asked(&path, false).len(), 2);
    assert_eq!(asked(&path, false).len(), 2);
    assert_eq!(reads_since(from), 4, "it has stood: read once more, and then kept");
}

#[test]
fn a_file_that_is_not_there_is_no_history_and_the_runs_that_are_written_later_are_asked_for() {
    let path = history_in("late");
    let from = reads_so_far();
    assert_eq!(asked(&path, false), vec![]);
    assert_eq!(asked(&path, true), vec![]);
    assert_eq!(reads_since(from), 2, "nothing is kept of a file that is not there");
    record(&path, &one_run(1)).unwrap();
    written_ago(&path, Duration::from_secs(3600));
    assert_eq!(asked(&path, false).len(), 1);
}
