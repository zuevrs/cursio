//! What a window gives back of the memory it holds (`memory_notice.rs`): the allocator's free pages a little after a pane has gone, whichever way it went, and, when the system says it is short,
//! the history of the tabs that are out of view. In the first group the time is the test's own (`Giving::look` and `memory_tick` are given the instant of the look), so nothing waits; in the
//! second the system's word is the test's own too (`let_go_of_memory`), whatever the machine that runs the test says.

use super::door_tests::{pane_info, quiet_workspace, tab_of};
use super::memory_notice::Giving;
use super::popover_kit::window;
use super::*;
use crate::memory::pressure::Pressure;
use crate::wire::PaneInfo;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const BACK: PaneId = 3801;
const FRONT: PaneId = 3802;

fn secs(count: u64) -> Duration {
    Duration::from_secs(count)
}

fn panes(ids: &[PaneId]) -> HashSet<PaneId> {
    ids.iter().copied().collect()
}

#[test]
fn a_pane_that_has_gone_owes_the_allocator_a_call_once_nothing_has_gone_for_ten_seconds() {
    let mut giving = Giving::default();
    let start = Instant::now();
    assert!(!giving.look(start, panes(&[1, 2])), "the first look only learns which panes there are");
    assert!(!giving.look(start + secs(20), panes(&[1, 2, 3])), "a pane that came is no reason to give anything back");
    assert!(!giving.look(start + secs(40), panes(&[1, 3])), "pane 2 has gone: the allocator is asked once the going has stopped, not at once");
    assert!(!giving.look(start + secs(49), panes(&[1, 3])), "nine seconds after it are not ten");
    assert!(giving.look(start + secs(51), panes(&[1, 3])), "ten seconds after the last pane that went");
    assert!(!giving.look(start + secs(70), panes(&[1, 3])), "asked once, and not again while nothing else goes");
}

#[test]
fn a_field_that_held_a_very_long_message_and_was_emptied_owes_the_allocator_a_call_as_a_pane_that_has_gone_does() {
    let mut giving = Giving::default();
    let start = Instant::now();
    assert!(!giving.look(start, panes(&[1])), "the first look only learns which panes there are");
    crate::chat_ui::field_freed::emptied(crate::chat_ui::field_freed::BIG);
    assert!(!giving.look(start + secs(2), panes(&[1])), "it is not asked in the moment that the field is emptied: its pages are still being freed");
    assert!(!giving.look(start + secs(11), panes(&[1])), "nine seconds after the look that took the telling are not ten");
    assert!(giving.look(start + secs(13), panes(&[1])), "ten seconds after it");
    assert!(!giving.look(start + secs(30), panes(&[1])), "and once");
    // A field of a few lines says nothing to the window.
    crate::chat_ui::field_freed::emptied(40);
    assert!(!giving.look(start + secs(50), panes(&[1])));
    assert!(!giving.look(start + secs(70), panes(&[1])), "nothing is owed for it");
}

#[test]
fn a_pane_that_another_takes_the_place_of_has_gone_all_the_same() {
    // A new Thread in a pane's place, the other form of an agent and a restart each make a pane with a number of its own and end the old one: the numbers change by one out and one in.
    let mut giving = Giving::default();
    let start = Instant::now();
    giving.look(start, panes(&[7, 9]));
    assert!(!giving.look(start + secs(1), panes(&[8, 9])), "pane 7 was replaced by pane 8");
    assert!(!giving.look(start + secs(8), panes(&[8, 9])));
    assert!(giving.look(start + secs(12), panes(&[8, 9])), "and the allocator is asked ten seconds after the replacement");
}

#[test]
fn panes_that_keep_going_one_after_another_are_answered_for_a_minute_after_the_first() {
    // Tabs closed one by one, every few seconds, put the ask off each time; it still comes within a minute of the first, or a long clean-up would never give anything back.
    let mut giving = Giving::default();
    let start = Instant::now();
    let mut alive: Vec<PaneId> = (1..=30).collect();
    giving.look(start, panes(&alive));
    let mut asked_at = None;
    for step in 1..=30u64 {
        alive.pop();
        if giving.look(start + secs(step * 5), panes(&alive)) {
            asked_at = Some(step * 5);
            break;
        }
    }
    assert_eq!(asked_at, Some(65), "the first pane went at the fifth second, and the ask comes sixty seconds after it");
}

/// A window of two tabs with one stand-in pane in each: the first is in front.
fn two_tabs(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[BACK], "one", window, cx);
        tab_of(&mut ws, &[FRONT], "two", window, cx);
        ws.active = 0;
        ws
    })
}

/// The look that the window makes at its panes every second, at `now`.
fn tick(cx: &mut TestAppContext, ws: &Entity<Workspace>, now: Instant) {
    cx.update(|cx| ws.update(cx, |ws, _| ws.memory_tick(now)));
}

#[gpui_kit::test]
fn the_allocator_is_asked_for_its_free_pages_ten_seconds_after_a_tab_is_closed(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = two_tabs(cx);
    // The window looks at its panes by the clock too, when a tab is closed (`focus_current`), a moment after `start` and not at the instants that this test gives the look by hand: the
    // times below are after that, so that the order of the two does not matter.
    let start = Instant::now();
    tick(cx, &ws, start);
    let before = crate::testkit::memory::given_back();

    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.close_tab_at(1, window, cx))).expect("the window is open");
    assert!(cx.update(|cx| !ws.read(cx).panes.contains_key(&FRONT)), "the pane of the closed tab is gone");
    tick(cx, &ws, start + secs(3));
    assert_eq!(crate::testkit::memory::given_back(), before, "not at the moment of the close: the rest of what the tab held is still being freed");
    tick(cx, &ws, start + secs(40));
    assert_eq!(crate::testkit::memory::given_back(), before + 1, "once nothing has gone for ten seconds the allocator is asked");
    tick(cx, &ws, start + secs(100));
    assert_eq!(crate::testkit::memory::given_back(), before + 1, "and it is asked once");
}

#[gpui_kit::test]
fn a_window_that_keeps_all_its_panes_never_asks(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = two_tabs(cx);
    let start = Instant::now();
    // A window looks at its panes as it is made, and the pane it starts with is one that `quiet_workspace` takes away, so the first looks here may owe the allocator one call for it: they
    // settle that before the count starts, and what is counted is the ten minutes after, in which the two panes stay.
    tick(cx, &ws, start);
    tick(cx, &ws, start + secs(30));
    let before = crate::testkit::memory::given_back();
    for step in 2..22u64 {
        tick(cx, &ws, start + secs(step * 30));
    }
    assert_eq!(crate::testkit::memory::given_back(), before, "ten minutes of looks and no pane has gone");
}

/// A tab of one stand-in pane that keeps as many lines of history as a pane of the window does: `pane_info` keeps a hundred, fewer than a pane that is let go of keeps, so no pane of the
/// other tests of the window is ever let go of.
fn deep_tab(ws: &mut Workspace, id: PaneId, window: &mut Window, cx: &mut Context<Workspace>) {
    let info = PaneInfo { scrollback: 10_000, ..pane_info(id) };
    let attached = ws.attach_pane(&info, window, cx);
    ws.session.unregister(attached);
    super::panes::set_pane_procs_for_test(id, info.pid, Vec::new());
    let tab = ws.next_tab;
    ws.next_tab += 1;
    ws.tabs.push(Tab { id: tab, root: Node::Leaf(id), focused: id, name: None, kept_with: None, pinned: false, zoomed: None });
}

fn is_light(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> bool {
    cx.update(|cx| ws.read(cx).panes[&pane].terminal.read(cx).is_light())
}

/// The system says it is at `level`, to the window.
fn told(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, level: Pressure) {
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.let_go_of_memory(level, window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_system_short_of_memory_has_the_history_of_the_tabs_out_of_view_let_go_of_at_once_and_the_tab_in_front_left_alone(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        deep_tab(&mut ws, BACK, window, cx);
        deep_tab(&mut ws, FRONT, window, cx);
        ws.active = 1;
        ws
    });
    // The look that the window makes every second: the first tab is out of view, and has not been for the few seconds after which it is let go of by itself.
    cx.update(|cx| ws.update(cx, |ws, cx| ws.tune_history(cx)));
    assert!(!is_light(cx, &ws, BACK), "a moment out of view is not enough with room");
    told(cx, handle, &ws, Pressure::Normal);
    assert!(!is_light(cx, &ws, BACK), "a system with room asks nothing");

    let before = crate::testkit::memory::given_back();
    told(cx, handle, &ws, Pressure::Warn);
    assert!(is_light(cx, &ws, BACK), "the system is short: the history of the tab out of view goes now");
    assert!(!is_light(cx, &ws, FRONT), "and the tab in front is not touched");
    assert_eq!(crate::testkit::memory::given_back(), before + 1, "what that frees goes back to the system");

    // The person goes back to the first tab: nothing was lost, the history comes back (the server has it).
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.active = 0;
            ws.tune_history(cx);
        })
    });
    assert!(!is_light(cx, &ws, BACK), "the tab that is in front has its history again");
}

#[gpui_kit::test]
fn the_last_word_of_trouble_lets_go_of_the_same_history_as_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        deep_tab(&mut ws, BACK, window, cx);
        deep_tab(&mut ws, FRONT, window, cx);
        ws.active = 1;
        ws
    });
    cx.update(|cx| ws.update(cx, |ws, cx| ws.tune_history(cx)));
    told(cx, handle, &ws, Pressure::Critical);
    assert!(is_light(cx, &ws, BACK), "the history of the tab out of view goes");
    assert!(!is_light(cx, &ws, FRONT), "and the tab in front is left alone at every level");
}
