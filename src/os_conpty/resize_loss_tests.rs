//! A pane that is resized while a program prints has every line that the console said (b2372, row T08 of the matrix of Windows).
//!
//! It had not: a pane that was resized twelve times while 250 numbered lines were printed lacked a few of the numbers after each run (8 runs of 8), and a pane that was
//! not resized lacked none. Where the numbers went was looked for in what the console said: every number that was missing had been said, once or twice, so the
//! repainting of the console (conhost 10.0.26100.9949 of Windows 11) does not drop them. They were the lines that the console scrolled off its screen between the
//! moment that the grid was given its new size (the server does that first) and the moment that the console read the signal and painted its screen again: a grid
//! that has more rows has room for those lines without scrolling, and the painting then wrote over its top rows. The painting begins with the cursor hidden, and either
//! goes to the first row (`ESC [ H`) or goes to the last row first, with a line feed there, which scrolls the screen of the pane by a line before the rows are painted;
//! both were seen. `os_pty::advance` looks for the rows that a painting begins with and scrolls the rows above them into the history first. The stand-ins of a console
//! that scrolls in that gap, in either way, are in the tests of `os_pty`; these are the console itself.
//!
//! The pane here reads the console as the server does: the grid (`Screen`) is fed through `osc::advance`, and is given each size before the console is.

use super::matrix_tests::stand_in;
use super::screen::Screen;
use super::win_tests::{ended_within, patience, plain};
use std::time::{Duration, Instant};

/// The sizes that the pane is given in turn: taller, shorter, taller than before, and near where it began.
const SIZES: [(u16, u16); 4] = [(100, 30), (60, 20), (120, 40), (80, 24)];

/// The numbers of the `LINE N` rows that these bytes say, in order, as text (the sequences that draw them are left out).
fn said(bytes: &[u8]) -> Vec<u32> {
    plain(bytes).split("LINE ").skip(1).filter_map(|rest| rest.get(..3)?.parse().ok()).collect()
}

/// The numbers of the rows of a screen and its history that say `LINE N`, from the oldest.
fn kept(screen: &Screen) -> Vec<u32> {
    screen.text().lines().filter_map(|row| row.trim().strip_prefix("LINE ")?.trim().parse().ok()).collect()
}

/// What `wanted` has that `found` has not, and what is twice or out of order in `found`, for the words of a failure.
fn difference(found: &[u32], wanted: &[u32]) -> String {
    let missing: Vec<u32> = wanted.iter().copied().filter(|number| !found.contains(number)).collect();
    let misplaced: Vec<u32> = found.windows(2).filter(|pair| pair[0] >= pair[1]).map(|pair| pair[1]).collect();
    format!("missing {missing:?}, twice or out of order {misplaced:?}")
}

/// Prints `count` numbered lines `pace` milliseconds apart on a console of 80 by 24 and resizes the pane `resizes` times, `gap` milliseconds apart, while it does.
/// Gives every byte that the console said, and the pane that read them.
fn run(count: u32, pace: u64, resizes: usize, gap: u64) -> (Vec<u8>, Screen) {
    let (mut process, handle) = stand_in(&format!("lines:{count}:{pace}"), 80, 24);
    let mut screen = Screen::new(80, 24, 5000);
    let mut raw = Vec::new();
    let mut buffer = [0u8; 4096];
    let deadline = Instant::now() + patience();
    let (mut began, mut next) = (None, 0);
    loop {
        assert!(Instant::now() < deadline, "the lines did not end: {:?}", screen.text());
        if let Some(at) = began
            && next < resizes
            && Instant::now().duration_since(at) >= Duration::from_millis(150 + gap * next as u64)
        {
            let (columns, rows) = SIZES[next % SIZES.len()];
            screen.resize(columns as usize, rows as usize);
            handle.resize(columns, rows).expect("the console is given its size");
            next += 1;
        }
        match handle.read_timeout(&mut buffer, 20) {
            Some(0) => break,
            Some(got) => {
                raw.extend_from_slice(&buffer[..got]);
                screen.feed(&buffer[..got]);
                if began.is_none() && plain(&raw).contains("LINE 001") {
                    began = Some(Instant::now());
                }
                if screen.text().contains("DONE") {
                    break;
                }
            }
            None => {}
        }
    }
    // What the console still has to say when the last line is there: a painting that was on its way.
    let mut quiet = [0u8; 4096];
    while let Some(got) = handle.read_timeout(&mut quiet, 400) {
        if got == 0 {
            break;
        }
        raw.extend_from_slice(&quiet[..got]);
        screen.feed(&quiet[..got]);
    }
    handle.kill();
    let _ = ended_within(&mut process, Duration::from_secs(10));
    (raw, screen)
}

#[test]
fn a_pane_that_is_not_resized_has_every_number_once_and_in_order() {
    let wanted: Vec<u32> = (1..=250).collect();
    let (_, screen) = run(250, 3, 0, 100);
    let found = kept(&screen);
    println!("control with no resize: {}", difference(&found, &wanted));
    assert_eq!(found, wanted, "{}", difference(&found, &wanted));
}

#[test]
fn a_pane_resized_twelve_times_while_numbers_are_printed_has_every_number_once_and_in_order() {
    let wanted: Vec<u32> = (1..=250).collect();
    let mut failures = Vec::new();
    for run_number in 1..=4 {
        println!("RUN {run_number}");
        let (raw, screen) = run(250, 3, 12, 100);
        let told = said(&raw);
        let unsaid: Vec<u32> = wanted.iter().copied().filter(|number| !told.contains(number)).collect();
        let found = kept(&screen);
        println!("run {run_number}: the console did not say {unsaid:?}; the pane has {}", difference(&found, &wanted));
        if !unsaid.is_empty() {
            failures.push(format!("run {run_number}: the console did not say {unsaid:?}: its own repainting dropped them, which no pane can mend"));
        }
        if found != wanted {
            failures.push(format!("run {run_number}: the pane has {}", difference(&found, &wanted)));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
