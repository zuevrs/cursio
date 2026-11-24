//! A pane carried onto a tab and held there opens that tab (b3321): the tab blinks twice after the pane has rested on it for a third of a second and is in front
//! a third of a second later, still under the pointer, so the pane can be let go on the panes of the tab it was brought to and stand in their split. Moving off the tab before it opens, or
//! resting on the tab the pane is in or the one in front, opens nothing. Where motion is not wanted the blink is left out and the tab opens at the same time. Windows of GPUI's test platform with
//! stand-in panes and the real mouse; the pace is the motion clock's and the executor's, which a test moves together, so how fast the machine is changes nothing.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{drawn, spots, window};
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point};
use std::collections::BTreeMap;
use std::time::Duration;

// Numbers that no other test gives a pane: the first tab has `ONE` (which stays) and `TWO` (which is carried); the others have one each.
const ONE: PaneId = 9710;
const TWO: PaneId = 9711;
const THIRD: PaneId = 9712;
const FOURTH: PaneId = 9713;

/// The lock of the window and the pinned clock of a test; the process's flag for motion is turned back when the test ends, well or not, before the window goes.
struct Held {
    _lock: crate::probe::WindowGuard,
    _clock: crate::widgets::TestStepClockGuard,
}

impl Drop for Held {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

type Scene = (Held, AnyWindowHandle, Entity<Workspace>);

/// A window 1200 points wide with three tabs, along the top or at the side: `ONE` and `TWO` in the first (in front), `THIRD` alone in the second, `FOURTH` alone in the third. Motion is wanted or not, as the test says.
fn open(cx: &mut TestAppContext, layout: TabsLayout, motion_wanted: bool) -> Scene {
    let (lock, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[ONE, TWO], "first", window, cx);
        for (id, name) in [(THIRD, "second"), (FOURTH, "third")] {
            tab_of(&mut ws, &[id], name, window, cx);
        }
        ws.active = 0;
        ws.config.tabs = layout;
        ws
    });
    let held = Held { _lock: lock, _clock: crate::widgets::step_clock_in_test() };
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    motion(cx, motion_wanted);
    pass(cx, handle, 600);
    (held, handle, view)
}

/// What the system says about motion, as the window is told it, and what the widgets then say (`widgets::moves()`). It asks again for as long as another window's test turns it back.
fn motion(cx: &mut TestAppContext, wanted: bool) {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(1));
    loop {
        cx.update(|cx| {
            cx.set_reduce_motion(!wanted);
            crate::widgets::follow_the_system(cx);
        });
        if crate::widgets::moves() == wanted {
            return;
        }
        assert!(std::time::Instant::now() < until, "the process's flag for motion would not turn to {wanted}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Time passes (`ms` of the executor's clock and of the motion clock) and the window is drawn once, as a person's screen is while they wait with the hand still.
fn pass(cx: &mut TestAppContext, handle: AnyWindowHandle, ms: u64) {
    let time = Duration::from_millis(ms);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseDownEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer goes to the place with the button down, and a frame is drawn there.
fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseMoveEvent { position: point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseUpEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    pass(cx, handle, 600);
}

fn spot(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) -> [f32; 4] {
    let all = spots(cx, handle, prefix);
    *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()))
}

fn middle([x, y, w, h]: [f32; 4]) -> (f32, f32) {
    (x + w / 2.0, y + h / 2.0)
}

/// The boxes of the chips of the strip (`tab-N`), or of the rows of the list (`side-tab-N`), by the place of the tab.
fn chips(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> BTreeMap<usize, [f32; 4]> {
    spots(cx, handle, prefix).into_iter().filter_map(|(name, at)| Some((name.strip_prefix(prefix)?.parse().ok()?, at))).collect()
}

/// The pane's handle is taken and carried a little way: the carry has begun, and the pointer is over the pane's head.
fn pick_up(cx: &mut TestAppContext, handle: AnyWindowHandle, id: PaneId) {
    let start = middle(spot(cx, handle, "pane-drag-", &format!("pane-drag-{id}")));
    press(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1 + 6.0));
    glide(cx, handle, (start.0 + 9.0, start.1 + 9.0));
}

fn active(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    view.read_with(cx, |ws, _| ws.active)
}

/// The panes of each tab, in the order of the row.
fn leaves(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<Vec<PaneId>> {
    view.read_with(cx, |ws, _| ws.tabs.iter().map(|tab| tab.root.leaves()).collect())
}

/// The names of the blinks that are drawn, whether of a chip or of a row: one for each tab that blinks.
fn blinks(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    let mut all = drawn(cx, handle, "tab-spring-");
    all.extend(drawn(cx, handle, "side-spring-"));
    all
}

#[gpui_kit::test]
fn a_pane_held_on_another_tab_makes_it_blink_and_then_opens_it_and_a_drop_on_its_pane_joins_the_split(cx: &mut TestAppContext) {
    let (_held, handle, view) = open(cx, TabsLayout::Horizontal, true);
    let second = middle(chips(cx, handle, "tab-")[&1]);
    pick_up(cx, handle, TWO);
    assert!(blinks(cx, handle).is_empty(), "nothing blinks while the pane is carried and over no tab");

    // The pointer comes to rest on the second chip: the tab is lit as it was, and nothing more for a third of a second.
    glide(cx, handle, second);
    pass(cx, handle, 150);
    assert_eq!(active(cx, &view), 0, "after a moment the tab is not open yet");
    assert!(blinks(cx, handle).is_empty(), "and does not blink yet");

    // Past a third of a second the tab blinks, and it is still not in front.
    pass(cx, handle, 250);
    assert_eq!(blinks(cx, handle), ["tab-spring-1"], "the tab that the pane rests on blinks, and no other");
    assert_eq!(active(cx, &view), 0, "the blink is not the opening");

    // Another third of a second on, the tab is in front and the blink is over.
    pass(cx, handle, 400);
    assert_eq!(active(cx, &view), 1, "held there the tab opens");
    assert!(blinks(cx, handle).is_empty(), "and its blink is over");

    // The pane is carried on, over the panes of the tab that opened, and let go at the right edge of the one there: it stands in that split.
    let edge = middle(spot(cx, handle, "drop-edge-", &format!("drop-edge-{THIRD}-right")));
    glide(cx, handle, edge);
    release(cx, handle, edge);
    assert_eq!(leaves(cx, &view), [vec![ONE], vec![THIRD, TWO], vec![FOURTH]], "the carried pane stands beside the pane of the tab that it opened");
}

#[gpui_kit::test]
fn a_pane_that_leaves_the_tab_before_it_opens_opens_nothing_and_neither_does_one_held_on_its_own_tab(cx: &mut TestAppContext) {
    let (_held, handle, view) = open(cx, TabsLayout::Horizontal, true);
    let all = chips(cx, handle, "tab-");
    pick_up(cx, handle, TWO);

    // On the second chip for less than a third of a second and away again, over the panes: the wait is over, and nothing opens or blinks later.
    glide(cx, handle, middle(all[&1]));
    pass(cx, handle, 200);
    glide(cx, handle, (600.0, 400.0));
    pass(cx, handle, 1000);
    assert_eq!(active(cx, &view), 0, "a pane that left before the wait was over opens nothing");
    assert!(blinks(cx, handle).is_empty(), "and nothing blinks");

    // On the tab it came from, which is in front: there is nothing to open, however long it is held.
    glide(cx, handle, middle(all[&0]));
    pass(cx, handle, 1000);
    assert_eq!(active(cx, &view), 0, "the tab in front stays");
    assert!(blinks(cx, handle).is_empty(), "and does not blink for the pane that is its own");

    // Let go there, nothing moved.
    release(cx, handle, middle(all[&0]));
    assert_eq!(leaves(cx, &view), [vec![ONE, TWO], vec![THIRD], vec![FOURTH]], "nothing moved");
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_tab_opens_at_the_same_time_with_no_blink(cx: &mut TestAppContext) {
    let (_held, handle, view) = open(cx, TabsLayout::Horizontal, false);
    let second = middle(chips(cx, handle, "tab-")[&1]);
    pick_up(cx, handle, TWO);
    glide(cx, handle, second);
    pass(cx, handle, 400);
    assert!(blinks(cx, handle).is_empty(), "where motion is not wanted nothing blinks");
    assert_eq!(active(cx, &view), 0, "and the tab is not open before the wait is over");
    pass(cx, handle, 400);
    assert_eq!(active(cx, &view), 1, "the tab opens after the same wait");
}

#[gpui_kit::test]
fn a_pane_held_on_a_row_of_the_list_makes_it_blink_and_then_opens_its_tab(cx: &mut TestAppContext) {
    let (_held, handle, view) = open(cx, TabsLayout::Vertical, true);
    let second = middle(chips(cx, handle, "side-tab-")[&1]);
    pick_up(cx, handle, TWO);
    glide(cx, handle, second);
    pass(cx, handle, 400);
    assert_eq!(blinks(cx, handle), ["side-spring-1"], "the row that the pane rests on blinks, and no other");
    assert_eq!(active(cx, &view), 0, "the blink is not the opening");
    pass(cx, handle, 400);
    assert_eq!(active(cx, &view), 1, "held there the tab opens");
    assert!(blinks(cx, handle).is_empty(), "and its blink is over");
    release(cx, handle, second);
}
