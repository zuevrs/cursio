//! A Thread that stopped at a limit of its plan and was found there when Cursio was started again says when it is back from the time that the window kept for THAT Thread (`LimitWait::resets_at`, read from the layout file at
//! the start), and never counts the wait down from the moment the window took its pane up (`Terminal::attach` begins the clock of the state then). The row of its tab and the card of the Board say it alike. Another Thread's wait is never
//! taken for it, and a Thread that was kept none, or whose reset came while the window was closed, says `Limit` and no time. A Thread that stopped while the window looked is counted from its stop as it was (`limit_mark_window_tests`).
//!
//! GPUI's test window; the Thread is told what a session would tell it, the pane is told by the server what the agent said, and the clock and the waits that the layout file kept are the test's own. Nothing is started and no agent is asked.

use super::limit_continue_window_tests::{LIMIT, PANE, Scene, THREE, at_its_limit, no_accounts, settle};
use super::limit_resume::Waits;
use crate::config::LimitWait;
use crate::rail::LimitFound;
use crate::testkit::limits::clock_in_test;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::TestAppContext;

const NOW: i64 = 1_800_000_000;

/// The conversation id that `at_its_limit` gives the Thread of the scene called `name`.
fn thread_of(name: &str) -> String {
    format!("{name}-thread")
}

/// A wait as the layout file keeps it: the Thread, when it resets, and no row (a row is a fact of the run that wrote it).
fn wait(thread: &str, resets_at: i64) -> LimitWait {
    LimitWait { thread: thread.to_string(), name: "Tests".to_string(), resets_at, row: None }
}

/// The server's word on the pane: the agent stopped with `said`, and nobody has looked at it yet. `kept` is what the layout file kept of the waits, as the start reads it (`Waits::load`). `found` says that the window took the
/// pane up with the agent at that stop, as it does when Cursio is started again (`Terminal::status_found`), and not that it saw the stop come.
fn stopped_with(cx: &mut TestAppContext, scene: &Scene, said: &str, kept: &[LimitWait], found: bool) {
    cx.update(|cx| {
        scene.ws.update(cx, |ws, cx| {
            let status = PaneStatus {
                state: AgentState::Error,
                message: Some(said.to_string()),
                serial: 1,
                task: Some("Write the tests".to_string()),
                activity: None,
                agent: Some("Claude Code".to_string()),
                subagents: Vec::new(),
                session: Some("limit-found-status".to_string()),
                doing: None,
            };
            ws.limit_waits = Waits::load(kept, NOW);
            let pane = ws.panes.get_mut(&PANE).expect("the pane of the Thread");
            pane.terminal.update(cx, |terminal, _| {
                terminal.status = Some(status);
                if found {
                    terminal.status_found_now();
                }
            });
            pane.attention = true;
            cx.notify();
        });
    });
    settle(cx, scene.handle);
}

/// What the second line of the tab of the Thread says.
fn row_words(cx: &mut TestAppContext, scene: &Scene) -> String {
    cx.update(|cx| scene.ws.update(cx, |ws, cx| ws.sidebar_rows(cx).into_iter().next().expect("the tab has a row").second.clone()))
}

/// What the window knows of the limit that the pane was found at, as it set it when it last looked at its panes.
fn found_of(cx: &mut TestAppContext, scene: &Scene) -> Option<LimitFound> {
    cx.update(|cx| scene.ws.update(cx, |ws, _| crate::rail::limit_found(&(ws.machine.clone(), PANE))))
}

/// What the Board says of its cards, as the dump of the view gives it.
fn board(cx: &mut TestAppContext, scene: &Scene) -> String {
    scene.handle.update(cx, |_, window, cx| scene.ws.update(cx, |ws, cx| ws.open_overview(window, cx))).expect("the window is open");
    settle(cx, scene.handle);
    cx.update(|cx| {
        scene.ws.update(cx, |ws, cx| {
            let mut out = String::new();
            ws.overview_describe(&mut out, cx);
            out
        })
    })
}

#[gpui_kit::test]
fn a_thread_found_at_its_limit_after_a_restart_says_the_reset_that_was_kept_for_its_own_thread_and_no_other(cx: &mut TestAppContext) {
    let clock = clock_in_test(NOW);
    let _store = no_accounts("limit-found-own");
    let scene = at_its_limit(cx, "limit-found-own", "Claude Code", &THREE, false, true);
    // The layout kept two waits: another Thread's, ten minutes away, and this Thread's own, fifty minutes away. What the words of the stop say (`resets in 2h`) is two hours from a stop that the window did not see, which is
    // what a count from the moment the pane was taken up would say.
    let kept = [wait(&thread_of("limit-found-other"), NOW + 600), wait(&thread_of("limit-found-own"), NOW + 3_000)];
    stopped_with(cx, &scene, LIMIT, &kept, true);
    assert_eq!(row_words(cx, &scene), "Limit \u{b7} back in 50m", "the wait of its own Thread, and not the two hours, nor the other Thread's ten minutes");
    assert_eq!(found_of(cx, &scene), Some(LimitFound { resets_at: Some(NOW + 3_000) }));
    // Ten minutes on, the same wait is forty minutes away: the words follow the kept time and do not begin again from the moment the pane was taken up.
    clock.set(NOW + 600);
    assert_eq!(row_words(cx, &scene), "Limit \u{b7} back in 40m");
    // At the second it resets, and after it, the row promises nothing.
    clock.set(NOW + 3_000);
    assert_eq!(row_words(cx, &scene), "Limit");
}

#[gpui_kit::test]
fn the_card_of_the_board_of_a_thread_found_at_its_limit_says_the_kept_reset_as_the_tab_does(cx: &mut TestAppContext) {
    let _clock = clock_in_test(NOW);
    let _store = no_accounts("limit-found-board");
    let scene = at_its_limit(cx, "limit-found-board", "Claude Code", &THREE, false, true);
    let kept = [wait(&thread_of("limit-found-board-other"), NOW + 600), wait(&thread_of("limit-found-board"), NOW + 3_000)];
    stopped_with(cx, &scene, LIMIT, &kept, true);
    let dump = board(cx, &scene);
    assert!(dump.contains("| Limit \u{b7} back in 50m"), "the foot of the card says what the tab says:\n{dump}");
    assert!(!dump.contains("back in 2h") && !dump.contains("back in 10m"), "neither the words counted from the start nor another Thread's wait:\n{dump}");
}

#[gpui_kit::test]
fn a_thread_found_at_its_limit_that_was_kept_no_wait_of_its_own_says_limit_and_no_time(cx: &mut TestAppContext) {
    let _clock = clock_in_test(NOW);
    let _store = no_accounts("limit-found-none");
    let scene = at_its_limit(cx, "limit-found-none", "Claude Code", &THREE, false, true);
    let own = thread_of("limit-found-none");
    // Only another Thread's wait is kept, and it is near: it is not this Thread's, and the two hours of its words are counted from nothing.
    stopped_with(cx, &scene, LIMIT, &[wait(&thread_of("limit-found-elsewhere"), NOW + 60)], true);
    assert_eq!(row_words(cx, &scene), "Limit");
    assert_eq!(found_of(cx, &scene), Some(LimitFound { resets_at: None }));
    // Nothing is kept at all.
    stopped_with(cx, &scene, LIMIT, &[], true);
    assert_eq!(row_words(cx, &scene), "Limit");
    // Its own reset came while the window was closed: the table does not keep what is by (`Waits::load`), so no time is said.
    stopped_with(cx, &scene, LIMIT, &[wait(&own, NOW - 5)], true);
    assert_eq!(row_words(cx, &scene), "Limit");
    // The wait that is kept for its own Thread is read as soon as it is there, with no new stop.
    stopped_with(cx, &scene, LIMIT, &[wait(&own, NOW + 5_400)], true);
    assert_eq!(row_words(cx, &scene), "Limit \u{b7} back in 1h 30m");
}

#[gpui_kit::test]
fn a_thread_that_stopped_while_the_window_looked_is_counted_from_its_stop_whatever_the_table_holds(cx: &mut TestAppContext) {
    let _clock = clock_in_test(NOW);
    let _store = no_accounts("limit-found-seen");
    let scene = at_its_limit(cx, "limit-found-seen", "Claude Code", &THREE, false, true);
    // The stop came here, so the window has its moment (`Terminal::status_age`): the words are read from it, as they were. What the table holds is for a Thread that was found at its stop.
    stopped_with(cx, &scene, LIMIT, &[wait(&thread_of("limit-found-seen"), NOW + 3_000)], false);
    assert_eq!(row_words(cx, &scene), "Limit \u{b7} back in 2h");
    assert_eq!(found_of(cx, &scene), None, "the window saw it come: it was not found at its stop");
}
