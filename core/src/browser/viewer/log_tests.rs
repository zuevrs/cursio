//! The log that `CURSIO_LOG=1` turns on (`$TMPDIR/cursio.log`, `cursio_log`) is kept within a bound: the picker of an element writes a line for every
//! move of the pointer over a page, and the file had no end while the variable stayed set (`b1609`). The tests write to a file of their own, with
//! a small bound that stands for the 2 MiB of the real one.

use super::*;
use crate::testkit::scratch::fresh;

#[test]
fn a_picker_that_writes_a_line_for_every_move_leaves_a_log_within_its_bound_and_the_newest_lines() {
    let file = fresh("viewer-log-bound").join("cursio.log");
    let most = 16 << 10;
    for n in 0..3_000u128 {
        write_log_line(&file, n, &format!("inspect_hover: ({n}.0, 12.5)"), most).unwrap();
        let len = std::fs::metadata(&file).unwrap().len();
        assert!(len <= most as u64, "after line {n} the log is {len} bytes and the bound is {most}");
    }
    let told = std::fs::read_to_string(&file).unwrap();
    let numbers: Vec<u128> = told
        .lines()
        .map(|line| {
            let (ms, words) = line.split_once("] ").expect("a line is its time and its words");
            assert!(words.starts_with("inspect_hover: ("), "a whole line: {line:?}");
            ms.trim_start_matches('[').parse().unwrap()
        })
        .collect();
    assert_eq!(numbers.last(), Some(&2_999), "the newest line is the last");
    assert!(numbers.windows(2).all(|pair| pair[1] == pair[0] + 1), "what is left is the end of the session, with no gap");
    assert!(numbers.len() > 100, "the older half goes and the newer stays: {} lines", numbers.len());
}

#[test]
fn a_line_stays_one_line_and_a_very_long_one_is_cut_whole_to_a_quarter_of_the_bound() {
    let file = fresh("viewer-log-lines").join("cursio.log");
    write_log_line(&file, 7, "inspect_answer: found=true\nselector=\"a\"", 1 << 20).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "[7] inspect_answer: found=true | selector=\"a\"\n", "the words are made one line");
    // A selector or a page's own words may be of any length: the file is within the bound after it all the same.
    let most = 4096;
    write_log_line(&file, 8, &format!("inspect_answer: selector={}", "\u{1f600}".repeat(50_000)), most).unwrap();
    let told = std::fs::read_to_string(&file).unwrap();
    assert!(told.len() <= most, "{} bytes against a bound of {most}", told.len());
    assert!(told.ends_with('\n') && told.lines().last().unwrap().starts_with("[8] inspect_answer: selector="), "the cut line is the last, and ends as a line");
}
