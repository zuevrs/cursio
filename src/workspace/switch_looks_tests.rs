//! The window's looks at the starts that are on the clock (`Workspace::look_at_starts`, `Looks`): one timer for all the starts of a window and not one for each, the panes behind looked at in turn, and the size of a
//! pane's notes asked for only when the folder of the notes has changed. A restart brings back two hundred panes at once, and each of them was a timer that woke the window every 33 ms and a look at the disk each time.
//! The panes are stand-ins that run nothing.

use super::*;
use crate::switch_timeline::{Stage, Way};
use std::time::UNIX_EPOCH;
use crate::testkit::steps::with;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab, in front, and `count` stand-in panes in it numbered from `first`.
fn scene(cx: &mut TestAppContext, first: PaneId, count: PaneId) -> (Scene, Vec<PaneId>) {
    let panes: Vec<PaneId> = (first..first + count).collect();
    let ids = panes.clone();
    let scene = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "starts", window, cx);
        ws.active = 0;
        ws
    });
    (scene, panes)
}

/// Puts the start of every pane on the clock, as a restart that brings the Threads back does.
fn start_all(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, panes: &[PaneId]) {
    with(cx, handle, workspace, |ws, _, cx| {
        for &pane in panes {
            ws.start_clock(pane, Way::NewThread, "claude", Pressed::now(), &[], cx);
        }
    });
}

/// Takes the starts of `panes` off the clock again, as a window that is closed does, for the next test of this thread.
fn let_go(panes: &[PaneId]) {
    GOING.with(|all| panes.iter().for_each(|pane| drop(all.borrow_mut().remove(pane))));
    panes.iter().for_each(|&pane| drop(switch_timeline::take(pane)));
}

#[test]
fn a_pane_behind_is_looked_at_once_in_every_few_ticks_and_the_panes_are_not_all_looked_at_together() {
    let places = 245;
    for tick in 0..3 * BEHIND_EVERY {
        let looked = (0..places).filter(|&place| is_looked_at(tick, place, false)).count();
        assert!(looked <= places.div_ceil(BEHIND_EVERY), "tick {tick} looked at {looked} of {places} panes that are behind");
    }
    for place in [0, 1, 7, 100, 244] {
        let ticks = (0..BEHIND_EVERY).filter(|&tick| is_looked_at(tick, place, false)).count();
        assert_eq!(ticks, 1, "the pane at {place} is looked at once in {BEHIND_EVERY} ticks");
    }
    assert!((0..BEHIND_EVERY).all(|tick| is_looked_at(tick, 5, true)), "a pane in front is looked at on every tick");
}

#[test]
fn the_size_of_the_notes_is_asked_for_once_in_a_folder_that_does_not_change() {
    let mut look = ShellLook::default();
    let (one, two) = (Some(Some(UNIX_EPOCH + Duration::from_secs(10))), Some(Some(UNIX_EPOCH + Duration::from_secs(11))));
    assert!(look.moved_under(None), "where nobody looked at the folder the size is asked for");
    assert!(look.moved_under(one), "the first time of the folder is a change");
    assert!(!look.moved_under(one), "and the same time is not");
    assert!(look.moved_under(two), "a note was written: the folder has another time");
    assert!(look.moved_under(Some(None)), "a folder that went away is a change too");
    assert!(!look.moved_under(Some(None)));
    look.heard(Some(true));
    assert!(!look.moved_under(one), "once the shell has been said nothing is asked for");
}

#[gpui_kit::test]
fn a_window_with_two_hundred_starts_holds_one_timer_for_them_all(cx: &mut TestAppContext) {
    let ((guard, handle, workspace), panes) = scene(cx, 52_100, 200);
    let before = TIMERS_MADE.with(|made| made.get());
    start_all(cx, handle, &workspace, &panes);
    // A second of the window's time: about thirty ticks of the clock's look, whatever the number of starts.
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    let made = TIMERS_MADE.with(|made| made.get()) - before;
    assert!((20..=40).contains(&made), "two hundred starts made {made} timers in a second: one timer ticks about thirty times");
    workspace.read_with(cx, |ws, _| assert_eq!(ws.start_looks.panes.len(), 200, "all the starts are still looked at"));
    let_go(&panes);
    drop(guard);
}

#[gpui_kit::test]
fn the_notes_of_sixty_starts_are_not_asked_for_at_every_look_but_a_note_that_comes_is_heard(cx: &mut TestAppContext) {
    let ((guard, handle, workspace), panes) = scene(cx, 52_400, 60);
    let before = switch_timeline::NOTES_ASKED.with(|asked| asked.get());
    start_all(cx, handle, &workspace, &panes);
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    let asked = switch_timeline::NOTES_ASKED.with(|asked| asked.get()) - before;
    assert!(asked <= 4 * panes.len(), "sixty starts asked for the size of their notes {asked} times in a second: a pane asks once and then waits for the folder to change");
    let slow = panes[7];
    let unix = switch_timeline::unix_ms();
    switch_timeline::notes(slow, &[(Stage::ShellSlow, unix), (Stage::LineTyped, unix + 8)]);
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.panes[&slow].terminal.read(cx).slow_shell(), "the notes that came after the look were heard, in front or not");
        assert!(!ws.panes[&panes[8]].terminal.read(cx).slow_shell(), "and the pane next to it, that had no notes, is not said to be slow");
    });
    let_go(&panes);
    drop(guard);
}

#[gpui_kit::test]
fn the_timer_ends_with_the_last_start_and_comes_again_with_the_next(cx: &mut TestAppContext) {
    let ((guard, handle, workspace), panes) = scene(cx, 52_700, 3);
    start_all(cx, handle, &workspace, &panes[..2]);
    // The starts end where they are looked at: these two are taken off the clock, as a start that has come to its end is.
    let_go(&panes[..2]);
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        assert!(ws.start_looks.panes.is_empty(), "the starts of panes that are gone are let go");
        assert!(!ws.start_looks.running, "and the timer ended with them");
    });
    let before = TIMERS_MADE.with(|made| made.get());
    start_all(cx, handle, &workspace, &panes[2..]);
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.start_looks.running, "the next start made the timer again"));
    assert!(TIMERS_MADE.with(|made| made.get()) > before);
    let_go(&panes);
    drop(guard);
}
