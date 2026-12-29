//! What a build prints on a pipe is read into no more memory than the most that can be kept of it. A program that is not ours may print a line that has no end (a bar of progress
//! that draws over itself with a carriage return and never a newline, bytes with none in them at all) for as long as its budget lasts, and a reader that holds a line until it ends
//! holds all of it.

use super::*;
use crate::testkit::alloc::peak_of;
use std::io::Read as _;

#[test]
fn a_line_that_does_not_end_is_read_to_its_end_and_is_not_held_while_it_is() {
    let most = 64 << 10;
    let (kept, peak) = peak_of(|| drain_lines(std::io::repeat(b'a').take(32 << 20), most));
    assert_eq!(kept, "", "a line that cannot be kept is not kept, as it was not before");
    assert!(peak < 16 * most, "{peak} bytes were held at once of a log that is kept to {most}");
    // The same where the bytes are not text: a reading of them as text is three bytes for each.
    let (kept, peak) = peak_of(|| drain_lines(std::io::repeat(0xff).take(32 << 20), most));
    assert_eq!(kept, "");
    assert!(peak < 16 * most, "{peak} bytes were held at once of a log that is kept to {most}");
}

#[test]
fn a_line_that_is_too_long_is_dropped_whole_and_the_lines_before_and_after_it_are_kept() {
    let long = "x".repeat(300);
    assert_eq!(drain_lines(format!("one\n{long}\ntwo\n{long}{long}{long}").as_bytes(), 64), "one\ntwo\n");
    // A line is kept when it fits with its newline, and is not when it is one byte over.
    assert_eq!(drain_lines("123456789\n".as_bytes(), 10), "123456789\n");
    assert_eq!(drain_lines("1234567890\n".as_bytes(), 10), "");
    assert_eq!(drain_lines("x".repeat(65).as_bytes(), 64), "", "a line of one byte over, with no newline");
    assert_eq!(drain_lines(format!("{}\nafter\n", "x".repeat(65)).as_bytes(), 64), "after\n", "the newline that ends a line that was cut is the end of that line");
    // A last line with no newline is a line.
    assert_eq!(drain_lines("a\nb".as_bytes(), 10), "a\nb");
    // The bound is that of the whole log: what does not fit after the lines that did is left out, and a short line after it goes in where it fits.
    assert_eq!(drain_lines("aaaa\nbbbb\ncccc\nd\n".as_bytes(), 12), "aaaa\nbbbb\nd\n");
}
