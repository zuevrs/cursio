//! Where a pane that is carried to the strip or to the list puts its tab (`pane_place`): between two chips, after the last chip and on the plus the strip draws a line in the gap and a drop puts the
//! new tab there; in the room under the rows of the list, and on a heading, the list holds a gap open and a drop puts the new tab there; on a chip or a row that the pane may join nothing is drawn and a
//! drop joins it, as it always did; a pane that is alone in its tab has no place. A window of the test platform with stand-in panes and the real mouse; the function that tells the place from the pointer and
//! the boxes is read without a window in `tabs/pane_drop_tests.rs`.

use super::door_tests::{quiet_workspace, tab_of};
use super::pane_place::{GAP, Place, Row};
use super::popover_kit::{drawn, spots, window};
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point};
use std::collections::BTreeMap;
use std::time::Duration;

// Numbers that no other test gives a pane: the first tab has the two panes, `ONE` (which stays) and `TWO` (which is carried); the others have one.
const ONE: PaneId = 9700;
const TWO: PaneId = 9701;
const THIRD: PaneId = 9702;
const FOURTH: PaneId = 9703;
const FIFTH: PaneId = 9704;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window 1200 points wide with four tabs, the first in front: `ONE` and `TWO` in the first, `THIRD`, `FOURTH` and `FIFTH` alone in the others. The tabs are along the top or at the side; at the
/// side, `projects` puts the first two in one project and the others in another, so that the list has two headings.
fn open(cx: &mut TestAppContext, layout: TabsLayout, projects: bool) -> Scene {
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[ONE, TWO], "first", window, cx);
        for (id, name) in [(THIRD, "second"), (FOURTH, "third"), (FIFTH, "fourth")] {
            tab_of(&mut ws, &[id], name, window, cx);
        }
        ws.active = 0;
        ws.config.tabs = layout;
        if projects {
            for (ix, root) in ["/work/alpha", "/work/alpha", "/work/beta", "/work/beta"].into_iter().enumerate() {
                ws.tabs[ix].kept_with = Some(PathBuf::from(root));
            }
        }
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

/// Time passes past every glide of the window, and a frame is drawn.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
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

/// The pointer goes to the place with the button down, and a frame is drawn there; then time passes and the frame is drawn again with the pointer where it is.
fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseMoveEvent { position: point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer rests at the place: it goes there, the glides end and it is told again, as a hand does.
fn rest_at(cx: &mut TestAppContext, handle: AnyWindowHandle, at: (f32, f32)) {
    glide(cx, handle, at);
    settle(cx, handle);
    glide(cx, handle, at);
}

fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseUpEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

fn spot(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str, name: &str) -> [f32; 4] {
    let all = spots(cx, handle, prefix);
    *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()))
}

fn middle([x, y, w, h]: [f32; 4]) -> (f32, f32) {
    (x + w / 2.0, y + h / 2.0)
}

/// The boxes of the chips of the strip (`tab-N`), or of the rows of the list (`side-tab-N`), by the place of the tab.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> BTreeMap<usize, [f32; 4]> {
    spots(cx, handle, prefix).into_iter().filter_map(|(name, at)| Some((name.strip_prefix(prefix)?.parse().ok()?, at))).collect()
}

/// The pane's handle is taken and carried a little way: the carry has begun.
fn pick_up(cx: &mut TestAppContext, handle: AnyWindowHandle, id: PaneId) {
    let start = middle(spot(cx, handle, "pane-drag-", &format!("pane-drag-{id}")));
    press(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1 + 6.0));
    glide(cx, handle, (start.0 + 9.0, start.1 + 9.0));
}

fn place(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<Place> {
    view.read_with(cx, |ws, _| ws.pane_place.get())
}

/// The panes of each tab, in the order of the row.
fn leaves(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<Vec<PaneId>> {
    view.read_with(cx, |ws, _| ws.tabs.iter().map(|tab| tab.root.leaves()).collect())
}

#[gpui_kit::test]
fn a_pane_carried_between_two_chips_shows_a_line_in_their_gap_and_a_drop_puts_its_tab_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, false);
    assert!(drawn(cx, handle, "tab-place-line").is_empty(), "nothing is carried: no line");
    let chips = boxes(cx, handle, "tab-");
    pick_up(cx, handle, TWO);
    let (second, third) = (chips[&1], chips[&2]);
    let between = ((second[0] + second[2] + third[0]) / 2.0, second[1] + second[3] / 2.0);
    assert!(between.0 > second[0] + second[2] && between.0 < third[0], "the pointer is in the gap between the second chip and the third: {between:?}");
    rest_at(cx, handle, between);

    assert_eq!(place(cx, &view), Some(Place { row: Row::Strip, boundary: 2, tab: 2 }), "the place is before the third chip");
    let line = spot(cx, handle, "tab-place-line", "tab-place-line");
    assert!(line[0] >= second[0] + second[2] - 1.0 && line[0] + line[2] <= third[0] + 1.0, "the line stands in the gap, outside both chips: {line:?} between {second:?} and {third:?}");
    assert!(line[1] >= third[1] - 1.0 && line[1] + line[3] <= third[1] + third[3] + 1.0, "and is no higher than a chip: {line:?} for {third:?}");
    assert_eq!(boxes(cx, handle, "tab-"), chips, "the chips stand where they stood: the line takes no room");

    release(cx, handle, between);
    assert_eq!(leaves(cx, &view), [vec![ONE], vec![THIRD], vec![TWO], vec![FOURTH], vec![FIFTH]], "the pane has a tab of its own where the line was");
    assert_eq!(place(cx, &view), None, "and no place is shown once it is let go");
    assert!(drawn(cx, handle, "tab-place-line").is_empty(), "the line is gone");
    assert_eq!(view.read_with(cx, |ws, _| ws.active), 2, "the new tab is the one in front");
}

#[gpui_kit::test]
fn a_pane_carried_before_the_first_chip_has_its_tab_first(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, false);
    let chips = boxes(cx, handle, "tab-");
    pick_up(cx, handle, TWO);
    let first = chips[&0];
    // The strip's box reaches a little past its tabs (`SHADOW_ROOM`): the place before the first chip is there.
    let before = (first[0] - 3.0, first[1] + first[3] / 2.0);
    rest_at(cx, handle, before);
    assert_eq!(place(cx, &view), Some(Place { row: Row::Strip, boundary: 0, tab: 0 }), "before the first chip is the first place");
    let line = spot(cx, handle, "tab-place-line", "tab-place-line");
    assert!(line[0] + line[2] <= first[0] + 1.0, "the line stands before the first chip: {line:?} and {first:?}");
    release(cx, handle, before);
    assert_eq!(leaves(cx, &view), [vec![TWO], vec![ONE], vec![THIRD], vec![FOURTH], vec![FIFTH]], "the pane's tab is the first");
}

#[gpui_kit::test]
fn a_pane_carried_to_the_plus_or_the_free_end_has_its_tab_after_the_last_and_the_line_is_after_the_last_chip(cx: &mut TestAppContext) {
    for (name, prefix) in [("new-tab", "new-tab"), ("strip-free", "strip-free")] {
        let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, false);
        let chips = boxes(cx, handle, "tab-");
        pick_up(cx, handle, TWO);
        let over = middle(spot(cx, handle, prefix, name));
        rest_at(cx, handle, over);
        assert_eq!(place(cx, &view), Some(Place { row: Row::Strip, boundary: 4, tab: 4 }), "on {name} the place is after the last chip");
        let (last, line) = (chips[&3], spot(cx, handle, "tab-place-line", "tab-place-line"));
        assert!(line[0] >= last[0] + last[2], "on {name} the line stands after the last chip: {line:?} and {last:?}");
        release(cx, handle, over);
        // The pane's own tab was the first and the tab it makes stood after it: it is the last now, where it stood before this.
        assert_eq!(leaves(cx, &view), [vec![ONE], vec![THIRD], vec![FOURTH], vec![FIFTH], vec![TWO]], "dropped on {name} the tab is the last");
    }
}

#[gpui_kit::test]
fn a_pane_carried_over_a_chip_it_may_join_shows_no_place_and_a_drop_joins_that_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, false);
    pick_up(cx, handle, TWO);
    let over = middle(boxes(cx, handle, "tab-")[&1]);
    rest_at(cx, handle, over);
    assert_eq!(place(cx, &view), None, "on a chip there is no place between");
    assert!(drawn(cx, handle, "tab-place-line").is_empty(), "and no line");
    release(cx, handle, over);
    assert_eq!(leaves(cx, &view), [vec![ONE], vec![THIRD, TWO], vec![FOURTH], vec![FIFTH]], "the pane joined the tab it was dropped on");
}

#[gpui_kit::test]
fn a_pane_that_is_alone_in_its_tab_has_no_place_on_the_strip_and_a_drop_between_chips_does_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal, false);
    let chips = boxes(cx, handle, "tab-");
    // The fourth tab is picked, and its only pane is taken: it has a tab of its own already.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(3, window, cx))).expect("the window is open");
    settle(cx, handle);
    pick_up(cx, handle, FIFTH);
    let (first, second) = (chips[&0], chips[&1]);
    let between = ((first[0] + first[2] + second[0]) / 2.0, first[1] + first[3] / 2.0);
    rest_at(cx, handle, between);
    assert_eq!(place(cx, &view), None, "a pane that is alone has no place");
    assert!(drawn(cx, handle, "tab-place-line").is_empty(), "and no line");
    release(cx, handle, between);
    assert_eq!(leaves(cx, &view), [vec![ONE, TWO], vec![THIRD], vec![FOURTH], vec![FIFTH]], "nothing moved");
}

#[gpui_kit::test]
fn a_pane_carried_into_the_room_under_the_rows_holds_a_gap_open_there_and_a_drop_puts_its_tab_last(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Vertical, false);
    assert!(drawn(cx, handle, "side-place-gap").is_empty(), "nothing is carried: no gap");
    let rows = boxes(cx, handle, "side-tab-");
    let list = spot(cx, handle, "side-list", "side-list");
    pick_up(cx, handle, TWO);
    let last = rows[&3];
    let under = (last[0] + last[2] / 2.0, (last[1] + last[3] + list[1] + list[3]) / 2.0);
    assert!(under.1 > last[1] + last[3] + 2.0 * GAP && under.1 < list[1] + list[3], "the pointer is in the room under the last row: {under:?} (the list {list:?}, the row {last:?})");
    rest_at(cx, handle, under);

    assert_eq!(place(cx, &view), Some(Place { row: Row::List, boundary: 4, tab: 4 }), "the place is after the last row");
    let gap = spot(cx, handle, "side-place-gap", "side-place-gap");
    assert_eq!(gap[3], GAP, "the gap is as high as the list makes it: {gap:?}");
    assert!(gap[1] >= last[1] + last[3] - 1.0, "and is after the last row: {gap:?} and {last:?}");
    assert_eq!(boxes(cx, handle, "side-tab-"), rows, "the rows stand where they stood: the gap is after them");

    release(cx, handle, under);
    assert_eq!(leaves(cx, &view), [vec![ONE], vec![THIRD], vec![FOURTH], vec![FIFTH], vec![TWO]], "the pane has a tab of its own after the last");
    assert!(drawn(cx, handle, "side-place-gap").is_empty(), "the gap is closed once it is let go");
}

#[gpui_kit::test]
fn a_pane_carried_to_a_heading_holds_a_gap_open_under_it_and_a_drop_puts_its_tab_before_the_first_row_of_the_project(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Vertical, true);
    let rows = boxes(cx, handle, "side-tab-");
    let headings = spots(cx, handle, "side-heading-");
    assert_eq!(headings.len(), 2, "two projects, two headings: {headings:?}");
    pick_up(cx, handle, TWO);
    let beta = middle(headings["side-heading-1"]);
    rest_at(cx, handle, beta);

    assert_eq!(place(cx, &view), Some(Place { row: Row::List, boundary: 2, tab: 2 }), "the place is before the third row, the first of the second project");
    let gap = spot(cx, handle, "side-place-gap", "side-place-gap");
    let now = boxes(cx, handle, "side-tab-");
    assert!(gap[1] >= headings["side-heading-1"][1] + headings["side-heading-1"][3] - 1.0 && gap[1] + gap[3] <= now[&2][1] + 1.0, "the gap is between the heading and the row: {gap:?}");
    assert_eq!((now[&0], now[&1]), (rows[&0], rows[&1]), "the rows before the gap stand where they stood");
    assert!((now[&2][1] - rows[&2][1] - GAP).abs() <= 1.0 && (now[&3][1] - rows[&3][1] - GAP).abs() <= 1.0, "the rows after it are made room for: {now:?} and {rows:?}");
    assert_eq!(spots(cx, handle, "side-heading-")["side-heading-1"], headings["side-heading-1"], "and the heading under the pointer has not moved");

    release(cx, handle, beta);
    assert_eq!(leaves(cx, &view), [vec![ONE], vec![THIRD], vec![TWO], vec![FOURTH], vec![FIFTH]], "the tab stands before the third");
}

#[gpui_kit::test]
fn a_pane_carried_over_a_row_it_may_join_shows_no_gap_and_a_drop_joins_that_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Vertical, false);
    let rows = boxes(cx, handle, "side-tab-");
    pick_up(cx, handle, TWO);
    let over = middle(rows[&1]);
    rest_at(cx, handle, over);
    assert_eq!(place(cx, &view), None, "on a row there is no place between");
    assert!(drawn(cx, handle, "side-place-gap").is_empty(), "and no gap");
    assert_eq!(boxes(cx, handle, "side-tab-"), rows, "the rows stand where they stood");
    release(cx, handle, over);
    assert_eq!(leaves(cx, &view), [vec![ONE], vec![THIRD, TWO], vec![FOURTH], vec![FIFTH]], "the pane joined the tab of the row it was dropped on");
}

/// A window 1200 points wide with sixteen tabs along the top, more than the strip holds: the first fifteen have one pane each and the last has `ONE` and `TWO` and is in front, so the strip
/// has been scrolled to the end of its row. It is wide enough for the strip to show three chips whatever stands around it: on a PC the caption buttons and the rest of the bar leave a strip
/// of 347 points in a window of 900, which shows two chips, and the test needs two that are both in view and not the last.
fn open_scrolled(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for n in 0..15 {
            tab_of(&mut ws, &[9710 + n], &format!("a tab with a name {n}"), window, cx);
        }
        tab_of(&mut ws, &[ONE, TWO], "the last", window, cx);
        ws.config.tabs = TabsLayout::Horizontal;
        ws.active = 15;
        ws.scroll_to_tab(15);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    settle(cx, handle);
    (guard, handle, view)
}

#[gpui_kit::test]
fn a_pane_carried_over_a_strip_that_was_scrolled_is_told_its_place_from_where_the_chips_are_seen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open_scrolled(cx);
    let scrolled = view.read_with(cx, |ws, _| f32::from(ws.tab_scroll.offset().x));
    assert!(scrolled < -50.0, "the strip goes on past its edge and was scrolled to its last tab: {scrolled}");
    // What the strip shows of its row: from its left edge to its right, as the window holds them (the box named `tab-strip` is laid in what is scrolled, and says where the row begins).
    let (seen_from, seen_to) = view.read_with(cx, |ws, _| {
        let bounds = ws.tab_scroll.bounds();
        (crate::scale::design(f32::from(bounds.origin.x)), crate::scale::design(f32::from(bounds.origin.x + bounds.size.width)))
    });
    let chips = boxes(cx, handle, "tab-");
    // Two neighbours that are both in view, not the last.
    let k = chips
        .iter()
        .find_map(|(&ix, at)| {
            let next = chips.get(&(ix + 1))?;
            (ix + 2 < chips.len() && at[0] >= seen_from && next[0] + next[2] <= seen_to).then_some(ix)
        })
        .unwrap_or_else(|| panic!("two neighbouring chips are in view: {chips:?} in {seen_from} to {seen_to}"));
    pick_up(cx, handle, TWO);
    let (left, right) = (chips[&k], chips[&(k + 1)]);
    let between = ((left[0] + left[2] + right[0]) / 2.0, left[1] + left[3] / 2.0);
    rest_at(cx, handle, between);
    assert_eq!(place(cx, &view), Some(Place { row: Row::Strip, boundary: k + 1, tab: k + 1 }), "the place is before the chip that is seen after the pointer, though the chips are laid out where the scroll began");
    let line = spot(cx, handle, "tab-place-line", "tab-place-line");
    assert!(line[0] >= left[0] + left[2] - 1.0 && line[0] + line[2] <= right[0] + 1.0, "and the line stands in the gap that the pointer is in: {line:?} between {left:?} and {right:?}");
    release(cx, handle, between);
    let panes: Vec<PaneId> = view.read_with(cx, |ws, _| ws.tabs.iter().map(|tab| tab.focused).collect());
    assert_eq!(panes.len(), 17, "the pane has a tab of its own");
    assert_eq!(panes[k + 1], TWO, "and it stands where the line was");
}

#[gpui_kit::test]
fn a_pane_carried_off_the_list_and_the_strip_has_no_place(cx: &mut TestAppContext) {
    for layout in [TabsLayout::Horizontal, TabsLayout::Vertical] {
        let (_guard, handle, view) = open(cx, layout, false);
        pick_up(cx, handle, TWO);
        // The place is shown over the strip, and over the list, and is forgotten when the pointer leaves them.
        let (name, prefix) = if layout == TabsLayout::Horizontal { ("strip-free", "strip-free") } else { ("side-list", "side-list") };
        let [x, y, w, h] = spot(cx, handle, prefix, name);
        let over = if layout == TabsLayout::Horizontal { (x + w / 2.0, y + h / 2.0) } else { (x + w / 2.0, y + h - 4.0) };
        rest_at(cx, handle, over);
        assert!(place(cx, &view).is_some(), "{layout:?}: the place is shown over {name}");
        rest_at(cx, handle, (600.0, 500.0));
        assert_eq!(place(cx, &view), None, "{layout:?}: the pointer is over the panes, which have their own boxes, and no place is shown");
        assert!(drawn(cx, handle, "tab-place-line").is_empty() && drawn(cx, handle, "side-place-gap").is_empty(), "{layout:?}: and nothing is drawn");
        release(cx, handle, (600.0, 500.0));
    }
}
