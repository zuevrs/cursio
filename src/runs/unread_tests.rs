//! A history that has no run in it, and a history that the disk will not give. The first is no runs. The second is no one's word that there are none: it is told as what it is where a person is told, it is
//! never made over from nothing, a window that asks again is given what is there when the disk gives it, and a scheduler that begins looks again before it takes it for none. The failures are put in by a stand-in
//! for the reading, which fails as a disk does, so that no test depends on what the disk at hand does; the one that only Windows makes (a file that another program does not let be read) has a test of its own.

use super::*;
use std::time::{Duration, SystemTime};

fn run(id: u64) -> Run {
    Run {
        id,
        schedule: format!("job-{id}"),
        started: 1_760_000_000 + id as i64,
        finished: Some(1_760_000_030 + id as i64),
        status: Status::Done,
        why: "schedule".to_string(),
        seats: Vec::new(),
        note: None,
        read: false,
        finding: None,
        spent: None,
    }
}

fn file(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("runs-unread-{name}")).join("history.jsonl")
}

fn ids(path: &Path) -> Vec<u64> {
    load(path).iter().map(|run| run.id).collect()
}

/// A reading that fails as a disk does when another program has the file, or the rights are not the user's.
fn refused(_: &Path) -> std::io::Result<Vec<Run>> {
    Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
}

/// The file is said to have been written `ago` ago: what a file that has stood for a while has.
fn written_ago(path: &Path, ago: Duration) {
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - ago).unwrap();
}

fn reads_so_far() -> usize {
    READS.with(|reads| reads.get())
}

/// A file of `count` runs that is past the size at which it is made over when a line is written to it: a note of 2000 letters in each.
fn big_history(path: &Path, count: u64) {
    let mut text = String::new();
    for id in 1..=count {
        let mut one = run(id);
        one.note = Some("n".repeat(2000));
        text.push_str(&serde_json::to_string(&one).unwrap());
        text.push('\n');
    }
    assert!(text.len() as u64 > TIDY_BYTES);
    std::fs::write(path, text).unwrap();
}

#[test]
fn no_file_an_empty_file_and_a_file_with_no_run_in_it_are_all_a_history_with_no_runs() {
    let path = file("empty");
    assert_eq!(try_load(&path).unwrap(), vec![], "no file");
    for (text, what) in [("", "an empty file"), ("\r\n\r\n  \n", "line ends and spaces"), ("not json\n{\"id\": 3}\n", "lines that are no run")] {
        std::fs::write(&path, text).unwrap();
        assert_eq!(try_load(&path).unwrap(), vec![], "{what}");
        assert_eq!(asked(&path, false), vec![], "{what}");
    }
}

#[test]
fn a_folder_in_the_place_of_the_history_is_unreadable_and_no_empty_history() {
    let path = file("folder");
    std::fs::create_dir(&path).unwrap();
    let error = try_load(&path).unwrap_err();
    assert_ne!(error.kind(), std::io::ErrorKind::NotFound, "{error}");
    assert_eq!(load(&path), vec![], "`load` is what it was: no runs");
    assert!(record(&path, &run(1)).is_err(), "and nothing can be written there");
    assert!(mark_read(&path, &[1]).is_err(), "a history that cannot be read has no run to mark, which is told, and is not `0 marked`");
}

#[test]
fn a_file_that_is_too_large_to_be_a_history_is_unreadable_and_is_made_over_from_the_run_that_is_written() {
    let path = file("large");
    let large = std::fs::File::create(&path).unwrap();
    large.set_len(MOST_BYTES + 1).unwrap();
    drop(large);
    assert_eq!(try_load(&path).unwrap_err().kind(), std::io::ErrorKind::FileTooLarge);
    assert_eq!(load(&path), vec![], "it is not read");
    assert_eq!(mark_read(&path, &[1]).unwrap(), 0, "a file that is no history of ours has no run to mark, as it always had none");
    record(&path, &run(1)).unwrap();
    assert_eq!(ids(&path), [1], "the run that was written is the history, and is not lost with the file that was too large");
    assert!(std::fs::metadata(&path).unwrap().len() < TIDY_BYTES);
}

#[test]
fn a_history_that_the_disk_will_not_give_is_not_made_over_from_nothing() {
    let path = file("tidy-refused");
    big_history(&path, 150);
    let before = std::fs::read(&path).unwrap();
    let error = append_reading(&path, &run(151), refused).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    // Every run that was there is there, and the line that was written is too.
    let after = std::fs::read(&path).unwrap();
    assert!(after.starts_with(&before) && after.len() > before.len(), "the file was written over");
    assert_eq!(ids(&path).len(), 151);
    // The line that is written when the disk gives the file again makes it over, with every run in it.
    record(&path, &run(152)).unwrap();
    assert_eq!(ids(&path), (1..=152).collect::<Vec<u64>>());
}

#[test]
fn a_look_that_failed_is_told_as_what_was_read_before_and_is_not_kept() {
    let path = file("look");
    record(&path, &run(1)).unwrap();
    written_ago(&path, Duration::from_secs(3600));
    let from = reads_so_far();
    assert_eq!(looked_through(&path, try_load).len(), 1);
    assert_eq!(looked_through(&path, try_load).len(), 1);
    assert_eq!(reads_so_far() - from, 1, "a file that stands as it did is read once");
    // The file changes, and the disk will not give it: the window is told what it had.
    record(&path, &run(2)).unwrap();
    written_ago(&path, Duration::from_secs(3600));
    assert_eq!(looked_through(&path, refused).len(), 1, "what was read before");
    // Nothing of that look is kept: the next ask reads the file again, and finds both runs.
    assert_eq!(looked_through(&path, try_load).len(), 2);

    // A file that was never read, and is not given: no runs, and it is read at the next ask, not told as empty until it changes.
    let other = file("look-never");
    record(&other, &run(7)).unwrap();
    written_ago(&other, Duration::from_secs(3600));
    assert_eq!(looked_through(&other, refused), vec![]);
    let from = reads_so_far();
    assert_eq!(looked_through(&other, try_load).len(), 1);
    assert_eq!(reads_so_far() - from, 1);
}

#[test]
fn a_scheduler_that_begins_looks_again_before_it_takes_a_history_it_is_not_given_for_none() {
    let path = file("begin");
    record(&path, &run(1)).unwrap();
    record(&path, &run(2)).unwrap();

    // The disk refuses twice and then gives the file: the runs are the history, after two waits.
    let mut looks = 0;
    let mut waits = Vec::new();
    let runs = load_after_waiting(
        &path,
        |path| {
            looks += 1;
            if looks <= 2 { refused(path) } else { try_load(path) }
        },
        |wait| waits.push(wait),
    );
    assert_eq!((ids_of(&runs), looks), (vec![1, 2], 3));
    assert_eq!(waits, [BEGIN_PAUSE, BEGIN_PAUSE]);

    // A disk that never gives it is looked at the number of times that is meant, with a wait between two looks and none after the last, and then there is no history.
    let (mut looks, mut waited) = (0, 0);
    let runs = load_after_waiting(
        &path,
        |path| {
            looks += 1;
            refused(path)
        },
        |_| waited += 1,
    );
    assert_eq!((runs, looks, waited), (vec![], BEGIN_LOOKS, BEGIN_LOOKS - 1));

    // A file that is given at once is looked at once, and a file that is too large, which no later look will change, is told as no history at once.
    let (mut looks, mut waited) = (0, 0);
    let runs = load_after_waiting(
        &path,
        |path| {
            looks += 1;
            try_load(path)
        },
        |_| waited += 1,
    );
    assert_eq!((ids_of(&runs), looks, waited), (vec![1, 2], 1, 0));
    let (mut looks, mut waited) = (0, 0);
    let runs = load_after_waiting(
        &path,
        |_| {
            looks += 1;
            Err(std::io::Error::from(std::io::ErrorKind::FileTooLarge))
        },
        |_| waited += 1,
    );
    assert_eq!((runs, looks, waited), (vec![], 1, 0));
}

fn ids_of(runs: &[Run]) -> Vec<u64> {
    runs.iter().map(|run| run.id).collect()
}

/// A program that reads a file and does not let it be read by another while it does (a scan, an index) makes a failure that only Windows has: the sharing violation, which is neither a missing
/// file nor a folder.
#[cfg(windows)]
#[test]
fn a_history_that_another_program_does_not_let_be_read_is_unreadable_and_comes_back_when_it_lets_go() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let path = file("held");
    record(&path, &run(1)).unwrap();
    record(&path, &run(2)).unwrap();
    written_ago(&path, Duration::from_secs(3600));
    // A handle that shares nothing: the file is there, and it cannot be opened for reading.
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
    let error = try_load(&path).unwrap_err();
    assert!(matches!(error.raw_os_error(), Some(32 | 33)), "{error}");
    assert_eq!(load(&path), vec![], "`load` says what it always said");
    assert!(mark_read(&path, &[1]).is_err(), "the runs could not be read, so none could be marked");
    assert!(record(&path, &run(3)).is_err(), "and a line cannot be added to what is held");
    assert_eq!(asked(&path, false), vec![], "a window is told that there are none while it is held, and that is not kept");
    drop(held);
    assert_eq!(asked(&path, false).len(), 2, "and the next ask reads the file, which has not changed");
    assert_eq!(mark_read(&path, &[1]).unwrap(), 1);
    assert_eq!(ids(&path), [1, 2], "nothing was lost");
}
