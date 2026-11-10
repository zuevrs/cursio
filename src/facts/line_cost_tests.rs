//! A long line of Markdown whose marks pair with nothing, read into its words (`plain_lines`, where the rail, the head and the overview card take the
//! sentence of an answer from): what it costs grows with its length and no faster. A `[` looked to the end of the line for its `]` and then for the `)`
//! that closes its address, and a run of backticks for the run that closes it, so a line of a hundred thousand `[` was read in the time of its square.
//! Each shape is read once as ONE line and once as TEN lines a tenth as long: the same work if the cost is linear, ten times as much in one line if
//! it is quadratic. Read on the thread's own CPU clock, as `palette::goto` reads its own, for a loaded machine cuts the wall clock into slices that
//! are no measure of work.

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// How long the words of `text` take to read, all lines of it.
fn cost(text: &str) -> Duration {
    let began = thread_cpu_time();
    let words: usize = std::hint::black_box(plain_lines(std::hint::black_box(text))).map(|line| line.len()).sum();
    std::hint::black_box(words);
    thread_cpu_time().saturating_sub(began).max(Duration::from_micros(1))
}

/// One line of about `total` letters of `piece` and the same letters as ten lines.
fn one_and_ten(piece: &str, total: usize) -> (String, String) {
    let line = |letters: usize| piece.repeat(letters.div_ceil(piece.chars().count()));
    (line(total), vec![line(total / 10); 10].join("\n"))
}

/// The shapes of a line whose marks do not pair: every one of them made the reading look to the end of the line more than once.
const SHAPES: [(&str, &str); 5] = [
    ("openers of a link with nothing to close them", "["),
    ("openers of a picture with nothing to close them", "!["),
    ("labels whose address is never closed", "[a](x"),
    ("labels of a reference whose second pair never closes", "[a][x"),
    ("single ticks, each closed by the next", "`a"),
];

/// Runs of ticks of every length from one up with a space after each: the code that one opens is closed by the next run of its length, which is none.
fn growing_ticks(total: usize) -> String {
    let mut out = String::new();
    let mut run = 1;
    while out.len() < total {
        out.push_str(&"`".repeat(run));
        out.push(' ');
        run += 1;
    }
    out
}

#[test]
fn a_line_of_marks_that_pair_with_nothing_costs_what_ten_lines_a_tenth_as_long_cost() {
    const TOTAL: usize = 40_000;
    let mut report = String::new();
    for (what, piece) in SHAPES {
        let (one, ten) = one_and_ten(piece, TOTAL);
        // The best of three: a read that was cut by the machine's other work is slow by no fault of its own, and a quadratic one is slow every time.
        let ratio = (0..3)
            .map(|_| cost(&one).as_secs_f64() / cost(&ten).as_secs_f64())
            .fold(f64::INFINITY, f64::min);
        report.push_str(&format!("{what}: {ratio:.1}x; "));
        assert!(ratio < 4.0, "{what}: one line of {} letters cost {ratio:.1} times what ten lines of a tenth cost, and a linear read costs about the same ({report})", one.len());
    }
}

#[test]
fn runs_of_ticks_of_every_length_cost_what_ten_lines_a_tenth_as_long_cost() {
    let (one, ten) = (growing_ticks(40_000), vec![growing_ticks(4_000); 10].join("\n"));
    let ratio = (0..3).map(|_| cost(&one).as_secs_f64() / cost(&ten).as_secs_f64()).fold(f64::INFINITY, f64::min);
    // Looking to the end of the line for every run grows with the length by its square root only (there are that many runs), so the bound is lower than the one of the links.
    assert!(ratio < 2.0, "runs of ticks of growing length: {ratio:.1} times what ten lines of a tenth cost");
}

#[test]
fn the_words_of_a_line_do_not_change_where_a_look_ahead_is_remembered() {
    // The answers that the one pass gives are the answers that the look to the end of the line gave.
    for (text, words) in [
        ("[a](b) and [c][d] and ![e](f)", "a and c and e"),
        ("[a](b and [c](d)", "a"),
        ("a ``b ` c`` d `e", "a b ` c d `e"),
        ("`a` ``b`` ```c``` `d", "a b c `d"),
        ("[[a](b)](c) [", "[a](c) ["),
        ("`[a`](b) [c](d`)", "[a](b) c"),
        ("![a](b)![c]", "a![c]"),
    ] {
        assert_eq!(plain_line(text), words, "{text:?}");
    }
}
