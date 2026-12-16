//! The record of the commands that were run (`terminal-runs.jsonl`) when the file is there and cannot be read just now: another program keeps others from
//! reading it, or holds a lock on it, or the person has no right to read it. A start then has no runs to begin with, and it must not make the file smaller from
//! them: that would write nothing over the whole record. Windows gives the length of a file that it will not let be read, so a start took the file for a long
//! one and made it over. Every file is in a folder of the test's own.

use super::*;
use crate::atomic_file::kit;

pub(super) const NOW: u64 = 1_800_000_000_000;

/// How many runs the long record holds: more than are kept (`MAX_RUNS`), and so many bytes that a start makes the file smaller (`READ / 2`).
const ROWS: usize = 6_000;

/// The command of the run that stands at `n` in the long record.
fn command(n: usize) -> String {
    format!("cargo test --package app --lib tests::{n}")
}

/// A row as the file holds it, with its line end.
pub(super) fn row(at: u64, line: &str) -> String {
    let row = Row { at, folder: "/work/app".to_string(), line: line.to_string(), exit: Some(0) };
    format!("{}\n", serde_json::to_string(&row).unwrap())
}

/// The record that the file holds: `ROWS` runs, the oldest first, the last of them a second before `NOW`.
fn long_record() -> Vec<u8> {
    let mut text = String::new();
    for n in 0..ROWS {
        text.push_str(&row(NOW - (ROWS - n) as u64 * 1000, &command(n)));
    }
    assert!(text.len() as u64 > READ / 2, "a record of {} bytes is not one that a start makes smaller", text.len());
    text.into_bytes()
}

/// That the file holds these bytes and no others. Told in lengths: the bytes are too many to be printed.
fn assert_file_holds(file: &Path, bytes: &[u8], why: &str) {
    let found = std::fs::read(file).unwrap();
    assert!(found == bytes, "{why}: the file holds {} bytes and held {}", found.len(), bytes.len());
}

/// That a start reads what `long_record` holds: the newest `MAX_RUNS` of it.
fn assert_all_of_it_is_read(file: &Path) {
    let runs = Log::open(file.to_path_buf(), NOW).runs();
    assert_eq!(runs.len(), MAX_RUNS, "the next start reads the record that the file held");
    assert_eq!(runs.first().map(|run| run.line.clone()), Some(command(ROWS - MAX_RUNS)));
    assert_eq!(runs.last().map(|run| run.line.clone()), Some(command(ROWS - 1)));
}

/// A program that has the file open and does not let others read it: they may write it and take it away, and may not read it (`share_mode` is what the
/// program that opens a file allows the others to do).
#[cfg(windows)]
fn keep_readers_out(file: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    const FILE_SHARE_WRITE: u32 = 2;
    const FILE_SHARE_DELETE: u32 = 4;
    let held = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_WRITE | FILE_SHARE_DELETE).open(file).expect("the file is opened to be held");
    assert!(std::fs::File::open(file).is_err(), "a read of the file is refused: that is what the test stands on");
    assert!(std::fs::metadata(file).is_ok_and(|meta| meta.len() > READ / 2), "and its length can still be asked, which is how a start knows that it is long");
    held
}

#[cfg(windows)]
#[test]
fn a_record_that_a_program_keeps_others_from_reading_is_left_as_it_was() {
    let dir = kit::folder("runs-record-held");
    let file = dir.join(FILE);
    let before = long_record();
    std::fs::write(&file, &before).unwrap();
    let held = keep_readers_out(&file);
    let log = Log::open(file.clone(), NOW);
    drop(held);
    assert_file_holds(&file, &before, "the record that could not be read was written over");
    drop(log);
    assert_all_of_it_is_read(&file);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_record_that_a_program_has_locked_is_left_as_it_was() {
    let dir = kit::folder("runs-record-locked");
    let file = dir.join(FILE);
    let before = long_record();
    std::fs::write(&file, &before).unwrap();
    let holder = std::fs::OpenOptions::new().read(true).write(true).open(&file).unwrap();
    holder.lock().expect("a lock on the whole file");
    // The file opens and the first read of it fails: a read that is cut off, not one that is refused at the door.
    let mut reader = std::fs::File::open(&file).expect("a lock does not keep the file from being opened");
    let cut = reader.read_to_end(&mut Vec::new()).expect_err("a locked file cannot be read");
    assert!(cut.raw_os_error().is_some(), "{cut}");
    drop(reader);
    let log = Log::open(file.clone(), NOW);
    holder.unlock().unwrap();
    drop(holder);
    assert_file_holds(&file, &before, "the record that could not be read was written over");
    drop(log);
    assert_all_of_it_is_read(&file);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_record_that_a_program_has_to_itself_is_left_as_it_was() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let dir = kit::folder("runs-record-alone");
    let file = dir.join(FILE);
    let before = long_record();
    std::fs::write(&file, &before).unwrap();
    // Nobody may read it, write it or take it away: a new file cannot take its place either.
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
    let log = Log::open(file.clone(), NOW);
    drop(held);
    assert_file_holds(&file, &before, "the record that could not be read was written over");
    drop(log);
    assert_all_of_it_is_read(&file);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn what_is_noted_while_the_record_cannot_be_read_goes_after_what_it_holds() {
    let dir = kit::folder("runs-record-noted");
    let file = dir.join(FILE);
    let before = long_record();
    std::fs::write(&file, &before).unwrap();
    let held = keep_readers_out(&file);
    let log = Log::open(file.clone(), NOW);
    assert!(log.note(NOW + 1000, "/work/app", "git status", Some(0)));
    assert!(log.note(NOW + 2000, "/work/app", "cargo test", Some(101)));
    drop(held);
    let after = std::fs::read(&file).unwrap();
    assert!(after.starts_with(&before), "what the file held is where it was: it holds {} bytes and held {}", after.len(), before.len());
    assert_eq!(after[before.len()..].iter().filter(|byte| **byte == b'\n').count(), 2, "and the two runs follow it, a row to a line");
    drop(log);
    let again = Log::open(file.clone(), NOW + 3000);
    let lines: Vec<String> = again.runs().iter().rev().take(3).map(|run| run.line.clone()).collect();
    assert_eq!(lines, ["cargo test", "git status", command(ROWS - 1).as_str()], "the next start has the old runs and the new ones, in order");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_record_that_the_person_has_no_right_to_read_is_left_as_it_was() {
    use std::os::unix::fs::PermissionsExt as _;
    // Root reads whatever the mode says, and has nothing here to show.
    if kit::is_root() {
        return;
    }
    let dir = kit::folder("runs-record-no-right");
    let file = dir.join(FILE);
    let before = long_record();
    std::fs::write(&file, &before).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert!(std::fs::File::open(&file).is_err(), "a read of the file is refused: that is what the test stands on");
    let log = Log::open(file.clone(), NOW);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_file_holds(&file, &before, "the record that could not be read was written over");
    drop(log);
    assert_all_of_it_is_read(&file);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_record_that_is_not_there_is_an_empty_one_and_opening_it_makes_no_file() {
    let dir = kit::folder("runs-record-missing");
    let file = dir.join(FILE);
    let log = Log::open(file.clone(), NOW);
    assert!(log.runs().is_empty());
    assert!(!file.exists(), "a start that finds no record does not make one");
    assert!(log.note(NOW, "/work/app", "ls", Some(0)));
    assert_eq!(Log::open(file.clone(), NOW).runs().len(), 1, "the first run that is noted makes it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_record_that_is_there_and_holds_nothing_is_an_empty_one_and_is_left_as_it_is() {
    let dir = kit::folder("runs-record-empty");
    let file = dir.join(FILE);
    std::fs::write(&file, b"").unwrap();
    let log = Log::open(file.clone(), NOW);
    assert!(log.runs().is_empty());
    assert_eq!(std::fs::metadata(&file).unwrap().len(), 0);
    assert!(log.note(NOW, "/work/app", "ls", Some(0)));
    assert_eq!(Log::open(file.clone(), NOW).runs().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_record_that_is_read_and_holds_nothing_to_keep_is_still_made_over_to_nothing() {
    let dir = kit::folder("runs-record-old");
    let file = dir.join(FILE);
    // Every run is older than the days that are kept: the file is long and it reads, and what it says is that there is nothing in it to keep.
    let old = NOW - (KEEP_DAYS + 5) * DAY_MS;
    let mut text = String::new();
    for n in 0..ROWS {
        text.push_str(&row(old + n as u64, &command(n)));
    }
    assert!(text.len() as u64 > READ / 2);
    std::fs::write(&file, text).unwrap();
    let log = Log::open(file.clone(), NOW);
    assert!(log.runs().is_empty());
    assert_eq!(std::fs::metadata(&file).unwrap().len(), 0, "a record that could be read is made as small as what it holds, as it was before");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_record_that_is_read_and_holds_more_than_is_kept_is_still_made_smaller_when_it_is_opened() {
    let dir = kit::folder("runs-record-long");
    let file = dir.join(FILE);
    let before = long_record();
    std::fs::write(&file, &before).unwrap();
    let log = Log::open(file.clone(), NOW);
    assert_eq!(log.runs().len(), MAX_RUNS);
    let after = std::fs::read(&file).unwrap();
    assert!(after.len() < before.len(), "the file holds {} bytes and held {}", after.len(), before.len());
    assert_eq!(after.iter().filter(|byte| **byte == b'\n').count(), MAX_RUNS, "a row of the file for each run that is kept");
    drop(log);
    assert_all_of_it_is_read(&file);
    let _ = std::fs::remove_dir_all(&dir);
}
