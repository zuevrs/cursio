//! What a program's progress (`OSC 9;4`, `progress.rs`) does on the marks of the strip (b3328, `progress_ring.rs`), in a window of GPUI's test platform with stand-in panes: a pane
//! that says a number has a ring on its own card of the tab's stack, one that says it cannot tell how far gives the tab's mark its working dots and no ring, a program that takes it
//! away or says nothing leaves the marks as they were, and the working mark of the notification grid is the switch of the family.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::NotificationConfig;
use crate::progress::{Progress, State};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

// Numbers that no other test gives a pane.
const FRONT: PaneId = 9970;
const BEHIND: PaneId = 9971;

/// A window with one tab of two stand-in panes: the first has the keyboard, so its card is in front and the second stands behind it.
fn two_panes(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FRONT, BEHIND], "build", window, cx);
        ws
    })
}

/// The program of `pane` says how it stands.
fn say(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, state: State, percent: Option<u8>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hear_progress_in_test(Progress { state, percent }, cx));
    });
}

/// What the last frames drew whose name begins with `prefix`: two frames, because a box is known one frame after the element is.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> BTreeMap<String, [f32; 4]> {
    spots(cx, handle, prefix);
    spots(cx, handle, prefix)
}

fn meets(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

fn rings(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    drawn(cx, handle, "tab-progress-")
}

fn working_dots(cx: &mut TestAppContext, handle: AnyWindowHandle) -> usize {
    drawn(cx, handle, "work-").keys().filter(|name| name.starts_with("work-still-tab-mark-") || name.starts_with("work-turning-tab-mark-")).count()
}

#[gpui_kit::test]
fn a_pane_that_says_a_number_has_a_ring_on_its_own_card_of_the_tab_and_the_program_that_takes_it_away_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx);
    assert!(rings(cx, handle).is_empty(), "a program that says nothing has no ring");

    // The pane in front says 40 per cent: its card, the front one, wears the ring.
    say(cx, &workspace, FRONT, State::Normal, Some(40));
    let all = drawn(cx, handle, "tab-");
    let ring = all.get(&crate::progress_ring::name(FRONT)).copied().expect("a program that says a number has a ring");
    assert!(meets(ring, all["tab-disc-0-0"]), "the ring is on the card of the pane that says it: {ring:?} and the front card {:?}", all["tab-disc-0-0"]);
    assert!(!all.contains_key(&crate::progress_ring::name(BEHIND)), "the pane that says nothing has none");

    // The pane behind says its own, in the colour of a failure: its card has a ring, and the one in front keeps its own.
    say(cx, &workspace, BEHIND, State::Error, Some(70));
    let all = drawn(cx, handle, "tab-");
    let behind = all.get(&crate::progress_ring::name(BEHIND)).copied().expect("each pane has its own ring");
    assert!(meets(behind, all["tab-disc-0-1"]), "the ring of the pane behind is on its card, which shows at the right of the front one: {behind:?} and {:?}", all["tab-disc-0-1"]);
    assert!(all.contains_key(&crate::progress_ring::name(FRONT)));

    // A pause that says no number keeps how far it was, and the ring stays; a remove takes it away.
    say(cx, &workspace, FRONT, State::Paused, None);
    assert!(rings(cx, handle).contains_key(&crate::progress_ring::name(FRONT)));
    say(cx, &workspace, FRONT, State::Remove, None);
    let left = rings(cx, handle);
    assert!(!left.contains_key(&crate::progress_ring::name(FRONT)) && left.contains_key(&crate::progress_ring::name(BEHIND)), "{:?}", left.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_program_that_cannot_say_how_far_gives_the_tab_its_working_dots_and_no_ring(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx);
    assert_eq!(working_dots(cx, handle), 0, "nothing works: the tab has no dots");

    say(cx, &workspace, BEHIND, State::Indeterminate, None);
    assert!(rings(cx, handle).is_empty(), "a program with no number has no ring");
    assert_eq!(working_dots(cx, handle), 1, "the tab's one mark says that a program in it works");

    // A number is a ring and no dots: how far is the better word.
    say(cx, &workspace, BEHIND, State::Normal, Some(10));
    assert_eq!(rings(cx, handle).len(), 1);
    assert_eq!(working_dots(cx, handle), 0);

    say(cx, &workspace, BEHIND, State::Remove, None);
    assert_eq!(working_dots(cx, handle), 0, "a program that took its word back leaves the mark as it was");
}

#[gpui_kit::test]
fn the_working_mark_of_the_notification_grid_is_the_switch_of_the_ring_and_of_the_dots(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx);
    say(cx, &workspace, FRONT, State::Normal, Some(55));
    say(cx, &workspace, BEHIND, State::Indeterminate, None);
    assert_eq!(rings(cx, handle).len(), 1);
    assert_eq!(working_dots(cx, handle), 1);

    // Each test is a thread of its own, so the marks that this one turns off are its own (`notify::marks`).
    crate::notify::marks::set(&Config { notifications: NotificationConfig { working_mark: false, ..NotificationConfig::default() }, ..Config::default() });
    assert!(rings(cx, handle).is_empty(), "a person who turned the working mark off has no ring");
    assert_eq!(working_dots(cx, handle), 0, "and no dots from a program that reports");

    crate::notify::marks::set(&Config::default());
    assert_eq!(rings(cx, handle).len(), 1, "turned on again, the ring is back at once");
}
