//! What a start asks of the log that the run before it left: the end of the file, and not all of it. The file may be whatever a person pointed the link at (`keep_newer_half`),
//! and what is asked after (`last_run_never_ended`) is the last word of it.

use super::*;
use crate::testkit::scratch::Scratch;

/// Lines of fifty bytes each, the first `line 000` and so on.
fn lines(count: usize) -> String {
    (0..count).map(|n| format!("line {n:03} {}\n", "z".repeat(40))).collect()
}

#[test]
fn the_end_of_a_long_file_is_read_from_the_start_of_a_line_and_not_all_of_it() {
    let scratch = Scratch::new("window-log-tail");
    let path = scratch.create().join(FILE);
    let text = lines(100);
    assert_eq!(text.len(), 5_000);
    std::fs::write(&path, &text).unwrap();
    let tail = tail_text(&path, 1_000).expect("a file that is there is read");
    assert!(tail.len() <= 1_000, "{} bytes of a file that holds five thousand", tail.len());
    assert!(tail.starts_with("line "), "from the start of a line, not the middle of one: {tail:?}");
    assert!(tail.ends_with(&text[text.len() - 50..]), "the end of the file is the end of what is read");
    assert!(tail.len() >= 950, "the most that fits of whole lines: {} bytes", tail.len());
}

#[test]
fn a_file_that_is_not_longer_than_the_bound_is_read_whole_and_one_that_is_not_there_says_nothing() {
    let scratch = Scratch::new("window-log-short");
    let path = scratch.create().join(FILE);
    let text = lines(20);
    std::fs::write(&path, &text).unwrap();
    assert_eq!(tail_text(&path, text.len()).as_deref(), Some(text.as_str()));
    assert_eq!(tail_text(&path, 10 * text.len()).as_deref(), Some(text.as_str()));
    assert_eq!(tail_text(&scratch.create().join("none.log"), 1_000), None);
    // A file that is no text says nothing, as it did.
    std::fs::write(&path, [0xff_u8, 0xfe, b'\n', 0xc3]).unwrap();
    assert_eq!(tail_text(&path, 1_000), None);
}

#[test]
fn a_start_that_is_far_behind_the_end_of_a_long_file_is_not_a_run_that_never_ended() {
    let scratch = Scratch::new("window-log-far");
    let path = scratch.create().join(FILE);
    // A file that someone else made, with the start of a run that is gone at its beginning and more than the bound of other words after it.
    let started = line_of(1_793_841_012, &start_words("0.1.0", "abc123", None, i32::MAX as u32));
    std::fs::write(&path, format!("{started}{}", lines(MOST / 50 + 100))).unwrap();
    assert!(last_run_never_ended(&started), "the start of a process that is gone, last of its file, is a run that never ended");
    let tail = tail_text(&path, MOST).unwrap();
    assert!(!last_run_never_ended(&tail), "what was in front of the last bound of the file is not read");
}
