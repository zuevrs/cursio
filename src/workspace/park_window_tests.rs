//! Parking a pane in a window (`park/`, `t3`): the keys `⌃⇧↓` and `⌃⇧↑`, the card in the pile, the hand, a click, a closed pane, the rail and the
//! jump key that still see the pane, and the layout that keeps the pile. GPUI's test window, the real key map, real clicks. What is
//! carried by the pointer (a pane dropped on the pocket, a card dropped on a pane) is run by `park_gui.sh` in the real window.
//!
//! Each of the traps that Tern met on the way to 0.9.5 has a test with its letter: (a) a crash on parking, (b) the first drawing of the pile
//! (it stutters on a high-density screen when its pictures come late), (c) the size of an agent's mark on a card, (d) a card that shows through
//! under what is typed, (e) an Escape pair that shifts panes, (f) the clock of a working row, (g) many cards that bury the screen, (h) the card
//! of an agent that shows its Thread, a busy card that glows, and titles that blur under the pointer.

use super::door_tests::{quiet_workspace, tab_of};
use super::park::plan;
use super::popover_kit::{click, click_at, spots, window};
use super::*;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with the tabs of `tabs` (each a row of its panes, the first pane with the keyboard), the first one in front, drawn once. The key
/// map is the app's own.
pub(super) fn open(cx: &mut TestAppContext, tabs: &[&[PaneId]]) -> Scene {
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|ids| ids.to_vec()).collect();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for (n, ids) in tabs.iter().enumerate() {
            tab_of(&mut ws, ids, &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        let first = view.read(cx).tabs[0].focused;
        let focus = view.read(cx).panes[&first].view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// Runs `f` on the workspace with its window, as a command of the window does.
pub(super) fn run<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R) -> R {
    let out = cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| f(ws, window, cx))).expect("the window is open");
    settle(cx, handle);
    out
}

pub(super) fn leaves(cx: &mut TestAppContext, view: &Entity<Workspace>, tab: usize) -> Vec<PaneId> {
    cx.update(|cx| view.read(cx).tabs[tab].root.leaves())
}

pub(super) fn parked(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| view.read(cx).parked_panes.clone())
}

pub(super) fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> Vec<String> {
    spots(cx, handle, prefix).into_keys().collect()
}

pub(super) fn at_work() -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
        message: Some("Running tests".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

pub(super) fn asks() -> PaneStatus {
    PaneStatus { state: AgentState::Waiting, message: Some("May I run the tests?".to_string()), ..at_work() }
}

#[gpui_kit::test]
fn control_shift_down_parks_the_pane_with_the_keyboard_and_the_split_closes_up(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    run(cx, handle, &view, |ws, window, cx| {
        ws.tabs[0].focused = 2;
        ws.focus_current(window, cx);
    });
    press(cx, handle, "ctrl-shift-down");
    assert_eq!(parked(cx, &view), vec![2]);
    assert_eq!(leaves(cx, &view, 0), vec![1, 3], "the pane left its tab and the split closed up");
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs[0].focused, 3, "the keyboard went to the pane that came after it");
        assert!(ws.panes.contains_key(&2), "the pane is still the window's: its program runs on");
    });
    // One frame after the keys, the pile is drawn with the card of the pane (trap b: it is not a later frame that has it).
    let names = drawn(cx, handle, "park-");
    assert!(names.contains(&"park-pile".to_string()) && names.contains(&"park-card-2".to_string()), "{names:?}");
}

#[gpui_kit::test]
fn the_only_pane_of_a_tab_parked_takes_the_tab_with_it_and_the_last_tab_is_made_again(cx: &mut TestAppContext) {
    // The panes of the test are 101 and 102: the session counts the panes it makes from 1, and the fresh one must not be taken for a parked one.
    let (_guard, handle, view) = open(cx, &[&[101], &[102]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.park_pane(101, window, cx));
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs.len(), 1, "the tab of the pane is gone, and no one asked it to be kept for reopening");
        assert!(ws.closed.is_empty());
        assert_eq!(ws.tabs[ws.active].root.leaves(), vec![102]);
    });
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.park_pane(102, window, cx));
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.tabs.len(), 1, "a window is never left with no tab: a fresh one is opened");
        assert!(!ws.tabs[0].root.contains(101) && !ws.tabs[0].root.contains(102));
        assert_eq!(ws.parked_panes, vec![101, 102]);
    });
}

/// Trap (a): a crash on park. The odd places a pane is parked in: twice, a pane that is not there, with the hand open, with a pane zoomed, a pane that has ended.
#[gpui_kit::test]
fn parking_does_not_fall_over_in_the_odd_places(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 5], &[4]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.park_pane(1, window, cx));
        assert!(!ws.park_pane(1, window, cx), "a pane that is parked is not parked again");
        assert!(!ws.park_pane(99, window, cx), "a pane that is nobody's is not parked");
        // A pane zoomed in its tab: parking the pane next to it leaves the zoom where it was, and parking the zoomed one leaves none.
        ws.tabs[0].zoomed = Some(2);
        assert!(ws.park_pane(3, window, cx));
        assert_eq!(ws.tabs[0].zoomed, Some(2));
        assert!(ws.park_pane(2, window, cx));
        assert!(ws.tabs.iter().all(|tab| tab.zoomed.is_none_or(|zoomed| tab.root.contains(zoomed))), "a zoom is never of a pane that is gone");
    });
    // With the hand open, parking another pane keeps the hand consistent with the list.
    run(cx, handle, &view, |ws, window, cx| {
        ws.open_hand(window, cx);
        assert!(ws.park.hand.is_some());
        let before = ws.parked_panes.len();
        assert!(ws.park_pane(4, window, cx));
        assert_eq!(ws.parked_panes.len(), before + 1);
        if let Some(hand) = &ws.park.hand {
            assert!(hand.picked < ws.parked_panes.len());
        }
    });
    // A pane whose program has ended is parked as any: it is the card of a finished agent.
    run(cx, handle, &view, |ws, window, cx| {
        let id = ws.tabs[ws.active].focused;
        ws.panes[&id].terminal.update(cx, |terminal, _| terminal.exited = Some(0));
        let _ = ws.park_pane(id, window, cx);
    });
}

#[gpui_kit::test]
fn control_shift_up_fans_the_cards_the_newest_is_picked_and_up_deals_it_beside_the_pane_with_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.park_pane(2, window, cx));
        assert!(ws.park_pane(3, window, cx));
    });
    assert_eq!(parked(cx, &view), vec![2, 3]);
    press(cx, handle, "ctrl-shift-up");
    cx.update(|cx| {
        let hand = view.read(cx).park.hand.as_ref().expect("the hand is open");
        assert_eq!(hand.picked, 1, "the newest card is picked");
    });
    assert!(drawn(cx, handle, "park-hand").len() >= 3, "the hand and its two cards are drawn");
    press(cx, handle, "left");
    cx.update(|cx| assert_eq!(view.read(cx).park.hand.as_ref().unwrap().picked, 0));
    press(cx, handle, "right");
    press(cx, handle, "right");
    cx.update(|cx| assert_eq!(view.read(cx).park.hand.as_ref().unwrap().picked, 1, "the arrows stop at the ends"));
    press(cx, handle, "left");
    press(cx, handle, "up");
    assert_eq!(parked(cx, &view), vec![3], "the card that was picked was dealt");
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.park.hand.is_none(), "the hand is put away when a card is dealt");
        assert_eq!(ws.tabs[0].focused, 2, "the keyboard went to the pane that came back");
        let order = ws.tabs[0].root.leaves();
        let beside = order.iter().position(|id| *id == 2).unwrap();
        assert_eq!(order[beside - 1], 1, "it stands to the right of the pane that had the keyboard");
    });
}

#[gpui_kit::test]
fn down_or_escape_puts_the_cards_away_and_two_escapes_shift_no_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.park_pane(3, window, cx));
    });
    let layout = leaves(cx, &view, 0);
    press(cx, handle, "ctrl-shift-up");
    press(cx, handle, "down");
    cx.update(|cx| assert!(view.read(cx).park.hand.is_none()));
    press(cx, handle, "ctrl-shift-up");
    // Trap (e): an Escape pair, as an agent's rewind is asked, shifts nothing: the first puts the cards away and the second is the pane's own.
    press(cx, handle, "escape");
    press(cx, handle, "escape");
    cx.update(|cx| assert!(view.read(cx).park.hand.is_none()));
    assert_eq!(leaves(cx, &view, 0), layout);
    assert_eq!(parked(cx, &view), vec![3], "nothing was dealt");
    // The same key that opened the hand puts it away.
    press(cx, handle, "ctrl-shift-up");
    cx.update(|cx| assert!(view.read(cx).park.hand.is_some()));
    press(cx, handle, "ctrl-shift-up");
    cx.update(|cx| assert!(view.read(cx).park.hand.is_none()));
    // With none parked, the key says so and opens nothing.
    run(cx, handle, &view, |ws, window, cx| {
        ws.deal_back(3, window, cx);
    });
    press(cx, handle, "ctrl-shift-up");
    cx.update(|cx| assert!(view.read(cx).park.hand.is_none()));
}

/// Whether the keyboard is in the pane that has it in the tab in front.
fn keyboard_in_the_pane(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| {
        let ws = view.read(cx);
        let focused = ws.tabs[ws.active].focused;
        ws.panes[&focused].view.read(cx).focus.contains_focused(window, cx)
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_click_on_a_card_of_the_pile_deals_it_back_and_one_on_the_dimmed_panes_puts_the_hand_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.park_pane(2, window, cx));
        assert!(ws.park_pane(3, window, cx));
    });
    click(cx, handle, "park-", "park-card-2");
    assert_eq!(parked(cx, &view), vec![3], "the card that was clicked was dealt");
    assert!(leaves(cx, &view, 0).contains(&2));
    assert!(keyboard_in_the_pane(cx, handle, &view), "the keyboard is in the pane that came back");
    press(cx, handle, "ctrl-shift-up");
    cx.update(|cx| assert!(view.read(cx).park.hand.is_some(), "the key opens the hand"));
    click_at(cx, handle, 24.0, 120.0);
    cx.update(|cx| assert!(view.read(cx).park.hand.is_none(), "a click on the dimmed panes puts the cards away"));
    assert_eq!(parked(cx, &view), vec![3]);
    // The press that put the cards away must not leave the keyboard in a hand that is gone: the key that opens it works again at once.
    assert!(keyboard_in_the_pane(cx, handle, &view), "the keyboard is back in the pane");
    press(cx, handle, "ctrl-shift-up");
    cx.update(|cx| assert!(view.read(cx).park.hand.is_some(), "the key opens the hand again"));
    click(cx, handle, "park-hand-card", "park-hand-card-3");
    assert!(parked(cx, &view).is_empty(), "a card of the hand is dealt by a click");
}

/// Trap (g): many cards bury the screen. Since `design44_park_calm` a parked pane is one chip of the bar's height in a row along the foot, which cannot bury
/// anything (it was six tall cards and a count): the row draws every chip and is taken along sideways where they are longer than the foot, and only past
/// `foot::MOST_CHIPS` are the oldest a count that opens the hand (`park_foot_tests.rs` has that case). This pin was "seven parked panes draw six cards and a
/// count"; it is mended to the new fact.
#[gpui_kit::test]
fn seven_parked_panes_draw_seven_chips_and_no_count_and_the_hand_has_all_seven(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4, 5, 6, 7, 8]]);
    run(cx, handle, &view, |ws, window, cx| {
        for id in 1..=7 {
            assert!(ws.park_pane(id, window, cx));
        }
    });
    let names = drawn(cx, handle, "park-");
    let cards: Vec<&String> = names.iter().filter(|name| name.starts_with("park-card-")).collect();
    assert_eq!(cards.len(), 7, "{names:?}");
    assert!(names.contains(&"park-card-1".to_string()) && names.contains(&"park-card-7".to_string()), "the oldest is drawn as well as the newest: {names:?}");
    assert!(!names.contains(&"park-more".to_string()), "no count: {names:?}");
    press(cx, handle, "ctrl-shift-up");
    cx.update(|cx| assert!(view.read(cx).park.hand.is_some()));
    assert_eq!(drawn(cx, handle, "park-hand-card-").len(), 7);
}

/// Trap (d): a card that shows through under what is typed. The pile stands clear for a moment after a card came, and while the pointer is on it
/// or a pane is carried; at rest it steps back (at 28 per cent) so that the line under it can be read.
#[gpui_kit::test]
fn the_pile_stands_clear_only_while_a_card_came_a_moment_ago_or_the_pointer_is_on_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.park_pane(2, window, cx));
        assert!(ws.pile_is_clear(crate::widgets::now()), "a card came: the pile is whole so that the person sees where it went");
    });
    let later = Duration::from_millis(2500);
    crate::widgets::advance_clock(later);
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(!ws.pile_is_clear(crate::widgets::now()), "and then it steps back from what is typed under it");
    });
    run(cx, handle, &view, |ws, _, _| ws.park.pointed = true);
    cx.update(|cx| assert!(view.read(cx).pile_is_clear(crate::widgets::now()), "the pointer on it brings it back"));
}

/// Trap (f): the clock of a working row. A parked pane is the same pane: the rail lists it with the time it has been at work, and a mark of where
/// it is, before and after.
#[gpui_kit::test]
fn a_parked_agent_stays_in_the_rail_with_its_clock_and_says_it_is_parked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    run(cx, handle, &view, |ws, _, cx| {
        ws.panes[&2].terminal.update(cx, |terminal, _| terminal.status = Some(at_work()));
    });
    let before = cx.update(|cx| view.read(cx).agents(cx));
    assert!(before.iter().any(|agent| agent.key.1 == 2), "the agent is in the rail while it is in a tab: {before:?}");
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.park_pane(2, window, cx));
    });
    let after = cx.update(|cx| view.read(cx).agents(cx));
    let row = after.iter().find(|agent| agent.key.1 == 2).expect("a parked agent is still in the rail");
    let was = before.iter().find(|agent| agent.key.1 == 2).unwrap();
    assert_eq!(row.look, was.look, "it is working as it was");
    assert!(row.for_secs >= was.for_secs, "its clock was not set back by parking");
    assert!(row.place.as_deref().is_some_and(|place| place.starts_with("Parked")), "{:?}", row.place);
}

/// The jump key: an agent that asks from a parked card is the most pressing, and the key deals it into the tab in front.
#[gpui_kit::test]
fn the_jump_key_finds_a_parked_agent_that_asks_and_deals_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2]]);
    run(cx, handle, &view, |ws, window, cx| {
        ws.panes[&2].terminal.update(cx, |terminal, _| terminal.status = Some(asks()));
        assert!(ws.park_pane(2, window, cx));
    });
    press(cx, handle, "cmd-j");
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.parked_panes.is_empty(), "the key brought the card in front of the person");
        assert!(ws.tabs[ws.active].root.contains(2));
        assert_eq!(ws.tabs[ws.active].focused, 2);
    });
}

#[gpui_kit::test]
fn a_parked_pane_that_is_closed_is_ended_and_its_card_goes_while_the_others_stay(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.park_pane(2, window, cx));
        assert!(ws.park_pane(3, window, cx));
        ws.close_pane_by_id(2, window, cx);
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.parked_panes, vec![3]);
        assert!(!ws.panes.contains_key(&2), "the program of the pane was ended with its card");
        assert!(ws.panes.contains_key(&3) && ws.panes.contains_key(&1));
    });
}

#[gpui_kit::test]
fn the_layout_keeps_the_pile_as_tabs_of_one_pane_in_the_order_they_were_parked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.park_pane(3, window, cx));
        assert!(ws.park_pane(2, window, cx));
    });
    let state = cx.update(|cx| view.read(cx).state(cx));
    assert_eq!(state.tabs.len(), 1);
    let saved: Vec<u32> = state.parked.iter().map(|card| card.focused).collect();
    assert_eq!(saved, vec![3, 2], "oldest first, as the pile is");
    let text = serde_json::to_string(&state).unwrap();
    assert!(text.contains("\"parked\""));
}

/// What parking is not: it is not a closing. The tab was not saved to be reopened, and the pane's own state (its mark, its name) is not touched.
#[gpui_kit::test]
fn parking_is_not_a_closing_and_touches_nothing_of_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1], &[2, 3]]);
    run(cx, handle, &view, |ws, window, cx| {
        ws.panes.get_mut(&1).unwrap().mark = crate::mark::Mark::parse("coral:rocket");
        assert!(ws.park_pane(1, window, cx));
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.closed.is_empty(), "the one-pane tab is not in the list of the tabs that can be reopened");
        assert_eq!(ws.panes[&1].mark, crate::mark::Mark::parse("coral:rocket"));
        assert!(ws.panes[&1].terminal.read(cx).exited.is_none());
    });
}

#[test]
fn the_tile_of_an_agent_on_a_card_is_the_one_tile_of_the_rail_at_the_sizes_the_corner_rule_knows() {
    // Trap (c): the size of the mark on a card was not the size of the mark in the rail. `mark::tile` is the one drawing; the sizes are these two.
    assert_eq!((plan::CARD_TILE, plan::HAND_TILE), (24.0, 32.0));
    for size in [plan::CARD_TILE, plan::HAND_TILE] {
        let corner = crate::widgets::tile_corner(size);
        assert!(corner == crate::design::R_SMALL || corner == crate::design::R_CONTROL, "{size}: {corner}");
    }
}
