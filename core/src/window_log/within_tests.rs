//! `add_within`: the rule of the window's log for a file that may hold another number of bytes, which the two debug logs (`CURSIO_SCROLL_LOG`,
//! `CURSIO_LOG`) use (`b1609`). Each test writes to a file of its own.

use super::*;
use crate::testkit::scratch::fresh;

#[test]
fn a_file_with_a_bound_of_its_own_is_cut_to_its_newer_half_from_the_start_of_a_line() {
    let path = fresh("window-log-within").join("debug.log");
    let most = 1000;
    for n in 0..500 {
        add_within(&path, &format!("line {n:04} {}\n", "x".repeat(20)), most).unwrap();
        let len = std::fs::metadata(&path).unwrap().len();
        assert!(len <= most as u64, "after line {n} the file is {len} bytes and the bound is {most}");
    }
    let told = std::fs::read_to_string(&path).unwrap();
    let numbers: Vec<usize> = told.lines().map(|line| line["line ".len()..][..4].parse().expect("a whole line that begins with its number")).collect();
    assert_eq!(numbers.last(), Some(&499), "the newest line is the last");
    assert!(numbers.windows(2).all(|pair| pair[1] == pair[0] + 1), "what is left is the end, with no gap");
    assert!(numbers.len() >= 10, "the newer half stays: {} lines", numbers.len());
}

#[test]
fn a_line_longer_than_a_quarter_of_the_bound_is_cut_at_a_whole_letter_and_keeps_its_line_end() {
    let path = fresh("window-log-long").join("debug.log");
    let most = 2000;
    for n in 0..300 {
        add_within(&path, &format!("short {n:03}\n"), most).unwrap();
    }
    // A family of three, joined: five chars and 18 bytes that are one letter. 90 KB of them, in a file that holds 2 KB.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    add_within(&path, &format!("start {}\n", family.repeat(5_000)), most).unwrap();
    let told = std::fs::read_to_string(&path).expect("what is left is text, cut at a letter and never in the middle of one");
    assert!(told.len() <= most, "{} bytes against a bound of {most}", told.len());
    assert!(told.ends_with('\n'), "the cut line still ends as a line");
    let last = told.lines().last().unwrap();
    let letters = last.strip_prefix("start ").expect("the new line is the last");
    assert!(!letters.is_empty() && letters.chars().count().is_multiple_of(5), "no family is cut in the middle: {} chars", letters.chars().count());
    // The words of a line that fits are not touched.
    add_within(&path, "after\n", most).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().ends_with("after\n"));
}
