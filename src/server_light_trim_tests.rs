//! A pane that has little history and whose history has not changed for a while gives back the rows that its grid holds ready for the lines to come (`PaneInner::trim_if_due`): it does so once
//! for each time its history grew, and what it holds and prints afterwards is what a pane that was never trimmed holds and prints. The panes are the server's test panes of
//! `server_light_tests.rs` (no program), and nothing waits: a test says what time it is.

use super::super::light_tests::{AFTER, feed, later, numbers, pane_of, same, varied};
use super::*;

#[test]
fn a_pane_with_little_history_is_trimmed_once_after_the_grace_and_again_only_after_its_history_grew() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 10_000, 110, 32);
    feed(&pane, &numbers(300));
    let mut inner = lock(&pane.inner);
    assert!(!inner.lightable(), "too little history to let go of ({} rows)", inner.term.history_size());
    let base = Instant::now();
    inner.light.used = base;
    inner.light.grown.1 = base;
    assert!(!inner.trim_if_due(base + AFTER - Duration::from_millis(1), AFTER), "a moment short of the grace");
    assert!(inner.trim_if_due(base + AFTER, AFTER), "left alone for the whole grace");
    assert!(!inner.trim_if_due(base + AFTER * 5, AFTER), "and not again while its history stays as it is");
    // Its history grew: the grace is counted from then, and the rows are given back again after it.
    let grew = base + Duration::from_secs(900);
    inner.light.grown = (inner.term.history_size() + 1, grew);
    assert!(!inner.trim_if_due(grew + AFTER - Duration::from_millis(1), AFTER));
    assert!(inner.trim_if_due(grew + AFTER, AFTER));
    assert!(!inner.trim_if_due(grew + AFTER * 5, AFTER));
}

#[test]
fn a_window_that_asked_for_the_pane_lately_keeps_it_as_it_is() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 10_000, 110, 32);
    feed(&pane, &numbers(300));
    let mut inner = lock(&pane.inner);
    let base = Instant::now();
    inner.light.grown.1 = base;
    inner.light.used = base + AFTER;
    assert!(!inner.trim_if_due(base + AFTER + AFTER - Duration::from_millis(1), AFTER), "counted from the attach or the resize, as the lightening is");
    assert!(inner.trim_if_due(base + AFTER + AFTER, AFTER));
}

#[test]
fn a_program_that_prints_without_scrolling_is_trimmed_all_the_same() {
    // The program of a Thread beats once in a second or so, and a beat is a print. A pane that waited for the grace to pass without a print would never be trimmed.
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 10_000, 110, 32);
    feed(&pane, &numbers(300));
    let grown = lock(&pane.inner).light.grown;
    assert_eq!(grown.0, lock(&pane.inner).term.history_size(), "the pane noted the history that the lines made");
    for beat in 0..20 {
        feed(&pane, format!("\x1b]2;a Thread {beat}\x07\rworking {beat}").as_bytes());
    }
    assert_eq!(lock(&pane.inner).light.grown, grown, "titles and a line that is written over again do not change the history");
    assert!(lock(&pane.inner).trim_if_due(later(), AFTER), "the grace is counted from the last time the history changed, not from the last print");
}

#[test]
fn a_pane_that_scrolls_is_not_trimmed_while_it_does() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 10_000, 110, 32);
    feed(&pane, &numbers(300));
    let mut inner = lock(&pane.inner);
    let base = Instant::now();
    inner.light.used = base;
    inner.light.grown.1 = base;
    std::thread::sleep(Duration::from_millis(2));
    let held = inner.term.history_size();
    inner.parse_output(&numbers(50));
    assert!(inner.term.history_size() > held);
    let (rows, since) = inner.light.grown;
    assert_eq!(rows, inner.term.history_size());
    assert!(since > base, "lines that scroll are what the pane counts");
    assert!(!inner.trim_if_due(since + AFTER - Duration::from_millis(1), AFTER), "so it is not trimmed while its lines still scroll");
    assert!(inner.trim_if_due(since + AFTER, AFTER));
}

#[test]
fn a_trimmed_pane_holds_and_prints_what_a_pane_that_was_never_trimmed_does() {
    let server = Server::new_test_server();
    let (trimmed, _first) = pane_of(&server, 1, 10_000, 110, 32);
    let (whole, _second) = pane_of(&server, 2, 10_000, 110, 32);
    for pane in [&trimmed, &whole] {
        feed(pane, &varied(300, 11));
    }
    assert!(lock(&trimmed.inner).trim_if_due(later(), AFTER));
    same(&trimmed, &whole, "right after the trim");
    // More lines than the grid held ready: it takes rows again where the lines scroll, and they are the same lines.
    for pane in [&trimmed, &whole] {
        feed(pane, &numbers(2_500));
    }
    same(&trimmed, &whole, "after lines that scrolled past what was held ready");
    // The lines came from the program, so the history grew since: a second trim after another grace gives back what they took, and a line left unfinished is as it was.
    assert!(lock(&trimmed.inner).trim_if_due(later(), AFTER));
    for pane in [&trimmed, &whole] {
        feed(pane, b"left half of a line");
    }
    same(&trimmed, &whole, "after the second trim, with a line unfinished");
}

#[test]
fn the_look_at_the_panes_trims_what_it_cannot_lighten_and_counts_only_the_lightened() {
    let server = Server::new_test_server();
    let (long, _first) = pane_of(&server, 1, 10_000, 110, 32);
    let (short, _second) = pane_of(&server, 2, 10_000, 110, 32);
    feed(&long, &numbers(3_000));
    feed(&short, &numbers(300));
    assert_eq!(server.lighten_idle_panes(Instant::now(), AFTER), 0, "nothing is due yet");
    assert!(lock(&short.inner).light.trimmed.is_none());
    assert_eq!(server.lighten_idle_panes(later(), AFTER), 1, "the long pane is lightened, and only it is counted");
    assert!(lock(&long.inner).is_light());
    assert!(lock(&long.inner).light.trimmed.is_none(), "a lightened pane gave its spare rows back with the rows (`lighten`)");
    assert!(!lock(&short.inner).is_light());
    assert!(lock(&short.inner).light.trimmed.is_some(), "the short pane was trimmed");
    assert!(!lock(&short.inner).trim_if_due(later(), AFTER), "and is not trimmed again");
}

#[test]
fn a_lightened_pane_is_not_trimmed_on_top_of_it() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 10_000, 110, 32);
    feed(&pane, &numbers(3_000));
    let mut inner = lock(&pane.inner);
    assert!(inner.lighten_if_due(later(), AFTER) > 0);
    assert!(!inner.trim_if_due(later(), AFTER));
}
