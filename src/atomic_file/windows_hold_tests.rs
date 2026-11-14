//! A write that a program on Windows holds off for a moment or for good: another program has the file open and does not allow it to be
//! replaced (a virus scanner, a search index; `share_mode` without `FILE_SHARE_DELETE` is how a test is one), and the rename of the write
//! is refused until that program lets go. Every file is in a folder of the test's own.

use super::kit::folder;
use super::*;
use std::time::{Duration, Instant};

/// Opens the file as a program that reads it does when it does not allow it to be replaced or taken away.
pub(super) fn hold(path: &Path) -> File {
    use std::os::windows::fs::OpenOptionsExt as _;
    const FILE_SHARE_READ: u32 = 1;
    OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path).expect("to open the file for holding")
}

/// What is in the folder: nothing of the write itself may be left there.
pub(super) fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_file_that_a_reader_holds_is_replaced_when_the_reader_lets_go_and_not_before() {
    let dir = folder("held-then-let-go");
    let file = dir.join("state.json");
    std::fs::write(&file, b"old").unwrap();
    let held = hold(&file);
    let hold_for = Duration::from_millis(300);
    let began = Instant::now();
    let letting_go = std::thread::spawn(move || {
        std::thread::sleep(hold_for);
        drop(held);
    });
    write(&file, b"new", Mode::Usual).expect("a write waits for a reader that lets go in a moment");
    let waited = began.elapsed();
    letting_go.join().unwrap();
    assert!(waited >= hold_for - Duration::from_millis(50), "the file was held, so the write was not done before the reader let go: {waited:?}");
    assert_eq!(std::fs::read(&file).unwrap(), b"new");
    assert_eq!(names_in(&dir), ["state.json"], "no piece of the write is left");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_a_reader_never_lets_go_of_is_left_as_it_was_and_the_write_says_in_words_why_it_gave_up() {
    let dir = folder("held-for-good");
    let file = dir.join("state.json");
    std::fs::write(&file, b"old").unwrap();
    let held = hold(&file);
    let began = Instant::now();
    let refused = write(&file, b"new", Mode::Usual).expect_err("a file that is held cannot be replaced");
    let waited = began.elapsed();
    assert!(waited >= Duration::from_millis(900), "it tries for the second that it gives: {waited:?}");
    assert!(waited < crate::testkit::slack_for(Duration::from_secs(10)), "and it does not wait for ever: {waited:?}");
    let words = crate::io_words::why(&refused);
    assert!(words.contains("another program holds it"), "the refusal says what it most likely is, and not the system's own sentence: {words}");
    drop(held);
    assert_eq!(std::fs::read(&file).unwrap(), b"old", "the file is as it was");
    assert_eq!(names_in(&dir), ["state.json"], "no piece of the write is left");
    let _ = std::fs::remove_dir_all(&dir);
}
