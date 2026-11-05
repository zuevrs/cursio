//! What a program that says a great deal costs outside its pane (`OSC 7501`, `program_status::Paces`): the rail moves no oftener than a hook can make
//! it, a pane makes at most one notice in two seconds, a word that a gap held back is told by the watcher when the gap is over, and a hook and a
//! report that tell one change leave one word whichever came first. The times are the test's own: a pane's voice reads them from its test clock,
//! so nothing here waits, and no pane has a terminal or a program.

use super::program_voice_tests::{b64, hook_asks, print, rail, say, seat, serial, source};
use super::*;
use std::time::Duration;

/// A pane's number is the key of stores that every test of the binary shares, so these are unusual ones (the tests of `program_voice_tests` take 4701 up).
const PANE: u32 = 4751;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The watcher's pass over the pane at `at`: it tells a word that a gap held back, as `watch_panes` does.
fn watch(server: &Server, pane: &Pane, at: Instant) {
    let mut inner = lock(&pane.inner);
    inner.voice.clock = Some(at);
    if inner.voice.is_pending() {
        server.tell_program_status(pane, &mut inner);
    }
}

fn state_of(pane: &Pane) -> Option<AgentState> {
    rail(pane).map(|(state, ..)| state)
}

#[test]
fn a_hook_and_a_report_that_tell_one_change_within_a_moment_leave_one_word_whichever_came_first() {
    // The hook first: the report that says the same adds no word.
    let (server, pane, start) = seat(PANE);
    hook_asks(&server, &pane, start, "Bash: git push");
    let word = serial(&pane);
    say(&server, &pane, start + ms(80), &format!("state=blocked:kind=permission:msg={}", b64("git push")));
    assert_eq!(serial(&pane), word, "hook first: one word");
    assert_eq!(rail(&pane).map(|(_, line, ..)| line), Some("Needs approval: Bash: git push".into()));
    // The report first: the hook that says more puts its words on the rail and makes no second word.
    let (server, pane, start) = seat(PANE + 1);
    say(&server, &pane, start, &format!("state=blocked:kind=permission:msg={}", b64("git push")));
    let word = serial(&pane);
    assert_eq!(word, Some(1));
    hook_asks(&server, &pane, start + ms(80), "Bash: git push");
    assert_eq!(serial(&pane), word, "report first: one word, and so one notice and one wake of the Manager");
    assert_eq!(source(&pane), Some("hook"));
    assert_eq!(rail(&pane).map(|(_, line, ..)| line), Some("Needs approval: Bash: git push".into()), "the hook's call is on the rail");
}

#[test]
fn a_hook_that_asks_long_after_a_report_that_asked_is_a_word_of_its_own() {
    let (server, pane, start) = seat(PANE + 2);
    say(&server, &pane, start, &format!("state=blocked:kind=permission:msg={}", b64("git push")));
    let word = serial(&pane);
    hook_asks(&server, &pane, start + Duration::from_secs(4), "Bash: git push --force");
    assert!(serial(&pane) > word, "after the echo's time a hook's ask is news");
    // And a report that asks again itself is never taken for a hook's echo: it is a word of the program's, told when the gaps allow.
    say(&server, &pane, start + Duration::from_secs(10), &format!("state=blocked:kind=question:msg={}", b64("Which file?")));
    assert_eq!(rail(&pane).map(|(_, line, ..)| line), Some("Needs you: Which file?".into()));
}

#[test]
fn a_thousand_reports_in_one_read_move_the_rail_once() {
    let (server, pane, start) = seat(PANE + 3);
    let mut bytes = Vec::new();
    for n in 0..1000 {
        let state = if n % 2 == 0 { "blocked:kind=question" } else { "working" };
        bytes.extend(format!("\x1b]7501;state={state}:msg={}\x07", b64(&format!("n{n}"))).bytes());
    }
    print(&server, &pane, start, &bytes);
    assert_eq!(serial(&pane), Some(1), "one read is one word: the newest");
    assert_eq!(rail(&pane).map(|(state, line, ..)| (state, line)), Some((AgentState::Working, "n999".into())));
}

#[test]
fn a_thousand_reports_one_to_a_read_move_the_rail_once_and_the_newest_is_told_when_the_gap_is_over() {
    let (server, pane, start) = seat(PANE + 4);
    for n in 0..1000 {
        let state = if n % 2 == 0 { "blocked:kind=question" } else { "working" };
        say(&server, &pane, start, &format!("state={state}:msg={}", b64(&format!("n{n}"))));
    }
    say(&server, &pane, start, &format!("state=done:msg={}", b64("finished")));
    assert_eq!(serial(&pane), Some(1), "the first word was told and every other one waited for its gap");
    assert_eq!(state_of(&pane), Some(AgentState::Waiting));
    assert!(lock(&pane.inner).voice.is_pending());
    // The watcher comes by while the gap is not over: nothing. When it is over, the newest word is told, and the ones between are not.
    watch(&server, &pane, start + ms(700));
    assert_eq!(serial(&pane), Some(1), "a notice's gap is two seconds");
    watch(&server, &pane, start + ms(2100));
    assert_eq!(serial(&pane), Some(2));
    assert_eq!(rail(&pane).map(|(state, _, _, more)| (state, more)), Some((AgentState::Done, Some("finished".into()))));
    assert!(!lock(&pane.inner).voice.is_pending());
    watch(&server, &pane, start + ms(4000));
    assert_eq!(serial(&pane), Some(2), "nothing is held and nothing is told again");
}

#[test]
fn fifty_reports_a_second_for_twenty_seconds_move_the_rail_no_oftener_than_hooks_can_and_make_a_notice_in_two_seconds_at_most() {
    let (server, pane, start) = seat(PANE + 5);
    let cycle = ["working", "blocked:kind=question", "working", "done", "working", "error", "working"];
    let (mut moves, mut notices, mut seen) = (0, 0, None);
    for n in 0..1000u64 {
        let at = start + ms(20 * n);
        say(&server, &pane, at, &format!("state={}:msg={}", cycle[n as usize % cycle.len()], b64(&format!("step {n}"))));
        // The watcher's pass comes by every 700 ms, which is 35 reports.
        if n % 35 == 34 {
            watch(&server, &pane, at);
        }
        let now = serial(&pane);
        if now != seen {
            seen = now;
            moves += 1;
            if state_of(&pane).is_some_and(|state| state != AgentState::Working) {
                notices += 1;
            }
        }
    }
    // A move of the rail is at most one in 100 ms and a notice at most one in two seconds, in twenty seconds of reports.
    assert!((100..=201).contains(&moves), "the rail moved {moves} times in twenty seconds");
    assert!((5..=11).contains(&notices), "{notices} words that ask for a look in twenty seconds");
}

#[test]
fn a_pane_that_prints_prompts_and_nothing_else_never_moves_the_rail() {
    let (server, pane, start) = seat(PANE + 6);
    for n in 0..200u64 {
        print(&server, &pane, start + ms(10 * n), b"\x1b]133;D;0\x07\x1b]133;A\x07$ ");
    }
    assert_eq!(serial(&pane), None);
    assert!(!lock(&pane.inner).voice.is_pending());
}
