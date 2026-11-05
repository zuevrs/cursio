//! The shuffle of the cards of a stack in a window (`tab_shuffle`, `build147`, t5): when the keyboard moves to another pane of the tab the cards swing for a
//! third of a second and the window asks for frames only for that long; where motion is not wanted, in the other three looks and for a pane that has no card
//! (past the third) nothing swings; the press of the card in front stays where it is throughout; a hop of the tab (`tab_bounce`) and a shuffle go on together, the hop
//! the box's and the shuffle the cards'; and a tab that closes leaves nothing of its order behind. The arithmetic is `mark::shuffle`, the bookkeeping `tab_shuffle.rs`.
//! A window of GPUI's test platform with stand-in panes, the motion clock stepped by hand.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::AgentIcons;
use crate::mark::shuffle;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// Numbers that no other test of the strip gives a pane.
const FIRST: PaneId = 9940;

/// The window lock of a test of this file. A test that turns the process's flag for less motion gives it back when it ends, well or not, before the lock is let go
/// (the flag outlives the app of the test, and the hop of a tab or the glide of a split in the next window test would find motion gone).
struct Held(#[allow(dead_code)] crate::probe::WindowGuard);

impl Drop for Held {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

struct Scene {
    _held: Held,
    _clock: crate::widgets::TestStepClockGuard,
    handle: AnyWindowHandle,
    view: gpui_kit::Entity<Workspace>,
}

/// A window with two tabs, the first (in front) of `panes` panes, in the look `look`, the hop of a tab on, at rest.
fn open(cx: &mut TestAppContext, look: AgentIcons, panes: usize) -> Scene {
    widgets::set_agent_icons(look);
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        let ids: Vec<PaneId> = (0..panes).map(|n| FIRST + n as PaneId).collect();
        tab_of(&mut ws, &ids, "many", window, cx);
        tab_of(&mut ws, &[FIRST + 50], "one", window, cx);
        ws.active = 0;
        ws.config.tab_bounce = true;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1400.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    let scene = Scene { _held: Held(guard), _clock: clock, handle, view };
    pass(cx, &scene, 600);
    scene
}

/// Time passes (the clock of the window's glides, which is the one a shuffle is told by) and frames are drawn with what came of it.
fn pass(cx: &mut TestAppContext, scene: &Scene, millis: u64) {
    let time = Duration::from_millis(millis);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..2 {
        spots(cx, scene.handle, "tab-disc-");
    }
}

fn busy(cx: &mut TestAppContext, scene: &Scene) -> bool {
    cx.update(|cx| scene.view.read(cx).sidebar.shuffles.busy(crate::widgets::clock_elapsed()))
}

fn focus(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.focus_pane(pane, window, cx))).expect("the window is open");
}

/// The box of the card in front of the first tab, as its press is drawn.
fn door(cx: &mut TestAppContext, scene: &Scene) -> [f32; 4] {
    let all = spots(cx, scene.handle, "tab-disc-0-0");
    *all.get("tab-disc-0-0").unwrap_or_else(|| panic!("the card in front is drawn: {:?}", all.keys().collect::<Vec<_>>()))
}

/// What the system says about motion, as the window is told it, and what the widgets then say (`widgets::moves()`): asked again for as long as another test turns
/// it back, for the flag is the process's.
fn motion(cx: &mut TestAppContext, wanted: bool) -> bool {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(1));
    loop {
        cx.update(|cx| {
            cx.set_reduce_motion(!wanted);
            crate::widgets::follow_the_system(cx);
        });
        if crate::widgets::moves() == wanted {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[gpui_kit::test]
fn a_move_of_the_keyboard_to_another_pane_swings_the_cards_for_a_third_of_a_second_and_then_the_window_asks_for_nothing(cx: &mut TestAppContext) {
    let scene = open(cx, AgentIcons::Tile, 3);
    assert!(!busy(cx, &scene), "nothing swings at rest");
    let rest = door(cx, &scene);
    focus(cx, &scene, FIRST + 1);
    pass(cx, &scene, 0);
    assert!(busy(cx, &scene), "the keyboard moved to the second pane: the cards swing");
    let all = spots(cx, scene.handle, "tab-disc-0-");
    assert_eq!(all.keys().map(String::as_str).collect::<Vec<_>>(), ["tab-disc-0-0", "tab-disc-0-1", "tab-disc-0-2"], "the doors of the three cards are drawn while they swing");
    assert_eq!(door(cx, &scene), rest, "the press of the card in front stays where the card will be");
    pass(cx, &scene, shuffle::MS / 2);
    assert!(busy(cx, &scene), "half way it still goes on");
    assert_eq!(door(cx, &scene), rest, "and the press has not moved");
    pass(cx, &scene, shuffle::MS / 2 + 1);
    assert!(!busy(cx, &scene), "after its third of a second it is over and no frame is asked for");
    assert_eq!(door(cx, &scene), rest, "the card in front is where it was, now the second pane's");
    // The same pane again: nothing begins.
    focus(cx, &scene, FIRST + 1);
    pass(cx, &scene, 0);
    assert!(!busy(cx, &scene), "the keyboard did not move");
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_cards_jump_and_nothing_asks_for_a_frame(cx: &mut TestAppContext) {
    let scene = open(cx, AgentIcons::Tile, 3);
    assert!(motion(cx, false), "motion is turned off");
    focus(cx, &scene, FIRST + 2);
    pass(cx, &scene, 0);
    assert!(!busy(cx, &scene), "with less motion asked for the cards are where they go on the frame after the key");
    let all = spots(cx, scene.handle, "tab-disc-0-");
    assert_eq!(all.len(), 3, "and the three cards are drawn");
}

#[gpui_kit::test]
fn the_three_older_looks_draw_one_tile_and_nothing_swings(cx: &mut TestAppContext) {
    for look in [AgentIcons::Plain, AgentIcons::Brand, AgentIcons::Colour] {
        let scene = open(cx, look, 3);
        focus(cx, &scene, FIRST + 1);
        pass(cx, &scene, 0);
        assert!(!busy(cx, &scene), "{look:?} has no stack to shuffle");
        assert_eq!(spots(cx, scene.handle, "tab-disc-0-").len(), 1, "{look:?} draws one tile for the tab");
    }
}

#[gpui_kit::test]
fn a_pane_that_has_no_card_is_no_swap_and_one_that_has_is(cx: &mut TestAppContext) {
    // Six panes, cards for the first three. The keyboard to the fourth: its card is not there to pull forward, and the stack only changes. (The first window is let
    // go before the second is opened: a window holds the lock of the windows of a test, and a thread that asks for it twice waits for itself.)
    {
        let scene = open(cx, AgentIcons::Tile, 6);
        focus(cx, &scene, FIRST + 3);
        pass(cx, &scene, 0);
        assert!(!busy(cx, &scene), "the fourth pane has no card to swing");
    }
    // To the third, from a window that has just been opened: a swap among the cards that are drawn.
    let scene = open(cx, AgentIcons::Tile, 6);
    focus(cx, &scene, FIRST + 2);
    pass(cx, &scene, 0);
    assert!(busy(cx, &scene), "the third pane has a card, and it comes in front");
}

#[gpui_kit::test]
fn a_hop_of_the_tab_and_a_shuffle_of_its_cards_go_on_together_the_hop_the_boxs_and_the_shuffle_the_cards(cx: &mut TestAppContext) {
    let scene = open(cx, AgentIcons::Tile, 3);
    let rest = door(cx, &scene);
    cx.update(|cx| {
        scene.view.update(cx, |ws, _| {
            let id = ws.tabs[0].id;
            assert!(ws.sidebar.bounces.begin(id, crate::widgets::clock_elapsed()));
        })
    });
    pass(cx, &scene, 150);
    let lift = cx.update(|cx| {
        let ws = scene.view.read(cx);
        ws.tab_lift(ws.tabs[0].id)
    });
    assert!(lift > 2.5, "the hop is at its top: {lift}");
    focus(cx, &scene, FIRST + 1);
    pass(cx, &scene, 0);
    assert!(busy(cx, &scene), "the cards swing while the box is in the air");
    let up = rest[1] - door(cx, &scene)[1];
    assert!((up - lift).abs() < 0.6, "the press stands as high as the hop lifts the box ({lift}) and the swing does not move it: {up}");
    pass(cx, &scene, 400);
    assert!(!busy(cx, &scene), "both are over");
    assert_eq!(door(cx, &scene), rest, "and the stack stands where it did");
}

#[gpui_kit::test]
fn a_tab_that_closes_leaves_nothing_of_its_order_behind(cx: &mut TestAppContext) {
    let scene = open(cx, AgentIcons::Tile, 3);
    let (gone, kept) = cx.update(|cx| {
        let ws = scene.view.read(cx);
        (ws.tabs[0].id, ws.tabs[1].id)
    });
    let seen = cx.update(|cx| scene.view.read(cx).sidebar.shuffles.tabs_kept());
    assert!(seen.contains(&gone), "the first tab is a stack and its order is known: {seen:?}");
    cx.update(|cx| {
        scene.view.update(cx, |ws, cx| {
            ws.tabs.remove(0);
            ws.active = 0;
            cx.notify();
        })
    });
    pass(cx, &scene, 100);
    let seen = cx.update(|cx| scene.view.read(cx).sidebar.shuffles.tabs_kept());
    assert!(!seen.contains(&gone), "the closed tab is forgotten at the next frame: {seen:?} (kept: {kept})");
}
