//! The scheduler looks at the Computers that its runs are on at the same time (`Lines::ask_all`, which `Live::refresh` asks): a Computer that is off makes its ssh wait out its ten seconds, and the
//! Computers that are on are not kept waiting for it, nor for each other. Before, each was looked at after the one before it, so that one Computer that did not answer held up what the Thread of every
//! run on every other Computer said of its turn (a run was told as done, or as asking, a minute late) for as long as it waited, on every look at the panes. A line is a number here, and the world that
//! opens it is a function that waits for the others to be opening theirs: no time is measured, a line that is opened alone says so.

use super::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// What a connect of a test does: it says that it began, waits until `all` connects have, and is a line (the number of its beginning) when they did, and an error when none of the others came within
/// `patience`: the connect of a machine that was asked after the one before it was done, which does not wait for the others and so waits for nothing. The time is only the end of a hang.
fn together(begun: &AtomicUsize, all: usize, patience: Duration) -> Result<usize, String> {
    let number = begun.fetch_add(1, Ordering::SeqCst) + 1;
    let until = Instant::now() + patience;
    while begun.load(Ordering::SeqCst) < all {
        if Instant::now() > until {
            return Err("opened alone".to_string());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(number)
}

fn names(machines: &[&str]) -> Vec<Option<String>> {
    machines.iter().map(|name| (!name.is_empty()).then(|| name.to_string())).collect()
}

/// What `Live::refresh` did before `ask_all`: each machine in its turn, the one after the one before it was done.
fn one_after_the_other(machines: &[Option<String>], connect: impl Fn(Option<&str>) -> Result<usize, String>, ask: impl Fn(&mut usize) -> Result<usize, String>) -> Vec<(String, Result<usize, String>)> {
    machines
        .iter()
        .map(|machine| (machine.clone().unwrap_or_default(), connect(machine.as_deref()).and_then(|mut line| ask(&mut line))))
        .collect()
}

#[test]
fn the_computers_are_looked_at_at_the_same_time_and_not_one_after_the_other() {
    let begun = AtomicUsize::new(0);
    let machines = names(&["", "pc", "mac", "nas"]);
    let mut lines: Lines<usize> = Lines::new();
    let answers = lines.ask_all(&machines, |_| together(&begun, 4, Duration::from_secs(5)), |line| Ok(*line));
    assert_eq!(answers.len(), 4, "{answers:?}");
    for (machine, answer) in &answers {
        assert!(answer.is_ok(), "{machine:?} was opened one after the others: {answers:?}");
    }
    assert_eq!(lines.open.len(), 4, "a line that answered is kept for the next look");
}

/// The wait for each other is what tells the two ways apart: the way that the scheduler had (each machine after the one before it) opens the first of them alone, and is told so.
#[test]
fn computers_that_are_looked_at_one_after_the_other_open_alone_and_the_test_above_would_have_told() {
    let begun = AtomicUsize::new(0);
    let machines = names(&["", "pc", "mac"]);
    let answers = one_after_the_other(&machines, |_| together(&begun, 3, Duration::from_millis(100)), |line| Ok(*line));
    assert_eq!(answers[0].1, Err("opened alone".to_string()), "the first was opened with none of the others begun: {answers:?}");
    assert!(answers.iter().filter(|(_, answer)| answer.is_err()).count() >= 2, "{answers:?}");
}

#[test]
fn a_computer_that_cannot_be_reached_holds_up_no_other_and_keeps_nothing_and_is_not_asked() {
    let machines = names(&["", "off", "pc"]);
    let (asked, mut lines): (AtomicUsize, Lines<usize>) = (AtomicUsize::new(0), Lines::new());
    let answers = lines.ask_all(
        &machines,
        |machine| if machine == Some("off") { Err("no route to the computer".to_string()) } else { Ok(7) },
        |line| {
            asked.fetch_add(1, Ordering::SeqCst);
            Ok(*line)
        },
    );
    let by: HashMap<String, Result<usize, String>> = answers.into_iter().collect();
    assert_eq!(by.len(), 3, "{by:?}");
    assert_eq!(by[""], Ok(7));
    assert_eq!(by["pc"], Ok(7));
    assert_eq!(by["off"], Err("no route to the computer".to_string()));
    assert_eq!(asked.load(Ordering::SeqCst), 2, "nothing is asked of a Computer that was not reached");
    let mut kept: Vec<&str> = lines.open.keys().map(String::as_str).collect();
    kept.sort_unstable();
    assert_eq!(kept, ["", "pc"], "no line is kept for the Computer that was not reached");
}

#[test]
fn a_line_that_is_open_is_asked_again_and_not_opened_again_and_a_line_whose_question_failed_is_let_go() {
    let opened = AtomicUsize::new(0);
    let connect = |_: Option<&str>| Ok(opened.fetch_add(1, Ordering::SeqCst) + 1);
    let machines = names(&["", "pc"]);
    let mut lines: Lines<usize> = Lines::new();
    let first = lines.ask_all(&machines, connect, |line| Ok(*line));
    assert!(first.iter().all(|(_, answer)| answer.is_ok()), "{first:?}");
    assert_eq!(opened.load(Ordering::SeqCst), 2);
    // The next look goes over the lines that are open.
    let again = lines.ask_all(&machines, connect, |line| Ok(*line));
    let mut numbers: Vec<usize> = again.into_iter().map(|(_, answer)| answer.unwrap()).collect();
    numbers.sort_unstable();
    assert_eq!(numbers, [1, 2], "the lines that were open were asked");
    assert_eq!(opened.load(Ordering::SeqCst), 2, "no line is opened again while it answers");
    // A connection that dropped while it was held says so when it is asked: its line is let go of, and the next look opens a new one.
    let dead = lines.ask_all(&machines, connect, |_| Err::<usize, String>("broken pipe".to_string()));
    assert!(dead.iter().all(|(_, answer)| answer == &Err("broken pipe".to_string())), "{dead:?}");
    assert!(lines.open.is_empty(), "a line that failed is not kept");
    let new = lines.ask_all(&machines, connect, |line| Ok(*line));
    assert!(new.iter().all(|(_, answer)| answer.is_ok()), "{new:?}");
    assert_eq!(opened.load(Ordering::SeqCst), 4, "a new line was opened for each");
}

#[test]
fn a_machine_that_is_named_twice_is_asked_once_and_no_machine_is_no_look() {
    let opened = AtomicUsize::new(0);
    let mut lines: Lines<usize> = Lines::new();
    let machines = names(&["pc", "pc"]);
    let answers = lines.ask_all(&machines, |_| Ok(opened.fetch_add(1, Ordering::SeqCst) + 1), |line| Ok(*line));
    assert_eq!(answers, [("pc".to_string(), Ok(1))]);
    assert_eq!(opened.load(Ordering::SeqCst), 1);
    assert!(lines.ask_all(&[], |_| Ok(1), |line: &mut usize| Ok(*line)).is_empty());
}
