//! The record of the commands that were run when a read of it goes wrong on the way, or finds a row that is only in part there: a lock on a stretch of the file cuts
//! the read off, or another window is in the middle of writing a row. What is read is the rows that are whole, or an error and nothing else: never a record that is
//! made of what a read got before it failed. Every file is in a folder of the test's own.

use super::unread_tests::{NOW, row};
use super::*;
use crate::atomic_file::kit;

/// A file that gives its bytes up to `good` and then fails, as a read does that a lock on a stretch of the file cuts off.
struct CutOff {
    bytes: std::io::Cursor<Vec<u8>>,
    good: u64,
}

impl CutOff {
    fn new(bytes: Vec<u8>, good: u64) -> CutOff {
        CutOff { bytes: std::io::Cursor::new(bytes), good }
    }

    /// How far the reads got.
    fn position(&self) -> u64 {
        self.bytes.position()
    }
}

impl std::io::Read for CutOff {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let left = self.good.saturating_sub(self.bytes.position());
        if left == 0 {
            return Err(std::io::Error::other("a part of the file is locked by another process"));
        }
        let room = into.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        self.bytes.read(&mut into[..room])
    }
}

impl std::io::Seek for CutOff {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.bytes.seek(to)
    }
}

/// Rows of a record, the oldest first, as many as it takes to be `length` bytes or more.
fn rows_of(length: u64) -> Vec<u8> {
    let mut text = String::new();
    let mut n = 0;
    while (text.len() as u64) < length {
        text.push_str(&row(NOW - 1_000_000 + n, &format!("echo {n}")));
        n += 1;
    }
    text.into_bytes()
}

/// Three rows that are whole.
fn three_rows() -> String {
    let mut text = String::new();
    for n in 0..3 {
        text.push_str(&row(NOW - 10_000 + n, &format!("echo {n}")));
    }
    text
}

#[test]
fn a_read_that_fails_on_the_way_through_a_short_file_is_an_error_and_not_the_start_of_a_record() {
    let data = rows_of(2_000);
    let length = data.len() as u64;
    let mut cut = CutOff::new(data, length / 2);
    assert!(tail_of(&mut cut, length).is_err());
    assert_eq!(cut.position(), length / 2, "the read went as far as the cut: it did not fail at the door");
}

#[test]
fn a_read_that_fails_on_the_way_through_the_end_of_a_long_file_is_an_error_too() {
    let data = rows_of(READ + 5_000);
    let length = data.len() as u64;
    let good = length - 1_000;
    let mut cut = CutOff::new(data, good);
    assert!(tail_of(&mut cut, length).is_err());
    assert_eq!(cut.position(), good, "the read went as far as the cut: it did not fail at the door");
}

#[test]
fn a_read_that_goes_through_gives_all_of_a_short_file() {
    let data = rows_of(2_000);
    let length = data.len() as u64;
    let all = tail_of(&mut CutOff::new(data.clone(), u64::MAX), length).unwrap();
    assert!(all == data, "{} bytes are read of {}", all.len(), data.len());
}

#[test]
fn a_read_that_goes_through_gives_the_end_of_a_long_file_from_the_start_of_a_row() {
    let data = rows_of(READ + 5_000);
    let length = data.len() as u64;
    let end = tail_of(&mut CutOff::new(data.clone(), u64::MAX), length).unwrap();
    // The last `READ` bytes, less the row that the cut is in.
    let tail = &data[(length - READ) as usize..];
    let cut_row = tail.iter().position(|&byte| byte == b'\n').unwrap();
    assert!(end[..] == tail[cut_row + 1..], "{} bytes are read, and {} were to be", end.len(), tail.len() - cut_row - 1);
    assert_eq!(end.first(), Some(&b'{'), "what is read begins at a row");
}

#[test]
fn a_row_that_is_only_in_part_there_is_no_run_wherever_it_is_cut_and_is_one_when_it_is_whole() {
    let whole = three_rows();
    let last = row(NOW - 1000, "cargo build");
    let before = runs_in(whole.as_bytes(), NOW);
    assert_eq!(before.len(), 3);
    let without_line_end = last.trim_end().len();
    for cut in 0..without_line_end {
        let seen = runs_in(format!("{whole}{}", &last[..cut]).as_bytes(), NOW);
        assert_eq!(seen, before, "a row that is cut after {cut} of its {without_line_end} bytes is passed over");
    }
    for end in [without_line_end, last.len()] {
        let seen = runs_in(format!("{whole}{}", &last[..end]).as_bytes(), NOW);
        assert_eq!(seen.len(), 4, "a row that is there to its last byte is a run, with its line end or without it ({end} of {} bytes)", last.len());
        assert_eq!(seen[..3], before[..], "and the runs before it are the same");
        assert_eq!(seen[3].line, "cargo build");
    }
}

#[test]
fn a_record_that_ends_in_a_cut_row_is_read_without_it_and_with_it_once_it_is_finished() {
    let dir = kit::folder("runs-record-cut");
    let file = dir.join(FILE);
    let whole = three_rows();
    let last = row(NOW - 1000, "cargo build");
    let cut = last.len() / 2;
    std::fs::write(&file, format!("{whole}{}", &last[..cut])).unwrap();
    let seen = Log::open(file.clone(), NOW);
    assert_eq!(seen.runs().len(), 3, "the row that is cut is not a run");
    assert_eq!(std::fs::metadata(&file).unwrap().len(), (whole.len() + cut) as u64, "and the file is as it was");
    // The rest of the row comes from the window that was writing it.
    let mut writer = std::fs::OpenOptions::new().append(true).open(&file).unwrap();
    writer.write_all(&last.as_bytes()[cut..]).unwrap();
    drop(writer);
    let lines: Vec<String> = Log::open(file.clone(), NOW).runs().iter().map(|run| run.line.clone()).collect();
    assert_eq!(lines, ["echo 0", "echo 1", "echo 2", "cargo build"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_where_the_record_should_be_is_an_error_and_a_file_that_is_not_there_is_not() {
    let dir = kit::folder("runs-record-folder");
    let place = dir.join(FILE);
    std::fs::create_dir(&place).unwrap();
    assert!(read_runs(&place, NOW).is_err(), "a place that cannot be read is not a record with nothing in it");
    assert!(read_runs(&dir.join("not-there.jsonl"), NOW).unwrap().is_empty(), "a file that is not there is");
    let _ = std::fs::remove_dir_all(&dir);
}
