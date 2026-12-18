//! Nothing of the list at the side moves under the pointer (A1572): the pointer coming to a row, crossing what stands in it and leaving it changes no box of any row, mark, title or number,
//! and the titles of tabs of one pane and of stacks begin at one place. Every box is compared with the same box at rest in the same window, so no size or gap is pinned here.
//! A window of GPUI's test platform with stand-in panes.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::stack_count_tests::open;
use super::tab_list_rows_tests::{middle_of, point_at};
use super::*;
use crate::testkit::steps::settle;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

type Boxes = BTreeMap<String, [f32; 4]>;

/// The parts of the rows that the pointer must not move: the rows, their piles and cards, their titles and the number that a stack says.
const STANDING: [&str; 5] = ["side-tab-", "side-pile-", "side-title-name-", "side-more-", "side-mark-"];

/// What a frame that has settled draws of `STANDING` (the layout of a list takes two frames).
fn standing(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    for _ in 0..2 {
        spots(cx, handle, "side-");
    }
    spots(cx, handle, "side-").into_iter().filter(|(name, _)| STANDING.iter().any(|prefix| name.starts_with(prefix))).collect()
}

/// The two are one drawing: the same parts, each in the same box.
fn same(rest: &Boxes, now: &Boxes, said: &str) {
    assert_eq!(rest.keys().collect::<Vec<_>>(), now.keys().collect::<Vec<_>>(), "{said}: the same parts are drawn");
    for (name, at_rest) in rest {
        let here = now[name];
        assert!(at_rest.iter().zip(here).all(|(a, b)| (a - b).abs() < 0.01), "{said}: {name} was {at_rest:?} at rest and is {here:?}");
    }
}

/// The controls that stand in the row of the tab `tab` while the pointer is on it: each card of its pile, the chevron of a stack and the close.
fn controls(cx: &mut TestAppContext, handle: AnyWindowHandle, tab: usize) -> Vec<String> {
    let cards = format!("side-mark-{tab}-");
    let (chevron, close) = (format!("side-unfurl-{tab}"), format!("side-close-{tab}"));
    spots(cx, handle, "side-").into_keys().filter(|name| name.starts_with(&cards) || *name == chevron || *name == close).collect()
}

fn on_row(cx: &mut TestAppContext, handle: AnyWindowHandle, tab: usize) {
    let (x, y) = middle_of(cx, handle, &format!("side-tab-{tab}"));
    point_at(cx, handle, x, y);
}

#[gpui_kit::test]
fn nothing_of_the_list_moves_under_the_pointer_across_its_controls_or_when_it_leaves(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, false);
    let rest = standing(cx, handle);
    assert!(rest.keys().any(|name| name.starts_with("side-more-")), "the stacks say how many panes they hold: {:?}", rest.keys().collect::<Vec<_>>());
    for tab in 0..4 {
        on_row(cx, handle, tab);
        same(&rest, &standing(cx, handle), &format!("the pointer is on row {tab}"));
        let here = controls(cx, handle, tab);
        assert!(here.iter().any(|name| name.starts_with("side-close-")), "the close comes under the pointer: {here:?}");
        // Across what stands in the row, one control after the other, with the pointer coming to each from the last.
        for name in here {
            let (x, y) = middle_of(cx, handle, &name);
            point_at(cx, handle, x, y);
            same(&rest, &standing(cx, handle), &format!("the pointer is on {name}"));
        }
    }
    point_at(cx, handle, 900.0, 600.0);
    same(&rest, &standing(cx, handle), "the pointer has left");
}

#[gpui_kit::test]
fn a_long_name_keeps_the_room_it_has_at_rest_and_the_close_is_never_over_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, false);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            for tab in ws.tabs.iter_mut() {
                tab.name = Some("A name that is a good deal longer than any row of the list could hold".to_string());
            }
            cx.notify();
        })
    });
    // A name that changed crosses into the new words for a little while, in a box that is laid out its own way: the list is read after that time.
    settle(cx, handle);
    let rest = standing(cx, handle);
    for tab in 0..4 {
        on_row(cx, handle, tab);
        same(&rest, &standing(cx, handle), &format!("the pointer is on row {tab}, whose name is cut at rest"));
        let all = spots(cx, handle, "side-");
        let (title, close) = (all[&format!("side-title-name-{tab}")], all[&format!("side-close-{tab}")]);
        assert!(title[0] + title[2] <= close[0] + 0.5, "the name of row {tab} ends before the close: {title:?}, {close:?}");
        if let Some(chevron) = all.get(&format!("side-unfurl-{tab}")) {
            assert!(title[0] + title[2] <= chevron[0] + 0.5, "and before the chevron: {title:?}, {chevron:?}");
        }
    }
}

#[gpui_kit::test]
fn the_titles_of_tabs_of_one_pane_and_of_stacks_begin_at_one_place_after_the_widest_pile(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, false);
    let rest = standing(cx, handle);
    let titles: Vec<f32> = (0..4).map(|tab| rest[&format!("side-title-name-{tab}")][0]).collect();
    assert!(titles.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.5), "every title begins at one place: {titles:?}");
    let piles: Vec<[f32; 4]> = (0..4).map(|tab| rest[&format!("side-pile-{tab}")]).collect();
    assert!(piles[1][2] > piles[0][2], "a stack's pile is wider than a tab of one pane's, which is what the column has to hold: {piles:?}");
    let widest_right = piles.iter().map(|pile| pile[0] + pile[2]).fold(0.0, f32::max);
    assert!(titles[0] >= widest_right, "no title begins under a pile: {titles:?} against {widest_right}");
}

// Numbers that no other test gives a pane.
const ONE: PaneId = 9671;
const TWO: PaneId = 9672;
const THREE: PaneId = 9673;

/// A window of 1000 x 700 with the vertical list and one tab of three panes, in front.
fn three_panes(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[ONE, TWO, THREE], "tab 0", window, cx);
        ws.active = 0;
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_words_of_a_line_of_the_panes_have_the_room_they_have_at_rest_while_the_pointer_is_on_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = three_panes(cx);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let tab = ws.tabs[0].id;
            ws.toggle_unfurl(tab, cx);
        })
    });
    // The group of lines opens over a short time: what is compared is the list after it has.
    settle(cx, handle);
    let words = |cx: &mut TestAppContext| -> Boxes { spots(cx, handle, "side-each-words-").into_iter().collect() };
    for _ in 0..2 {
        words(cx);
    }
    let rest = words(cx);
    assert_eq!(rest.len(), 3, "a line for each pane: {:?}", rest.keys().collect::<Vec<_>>());
    for n in 0..3 {
        let (x, y) = middle_of(cx, handle, &format!("side-each-0-{n}"));
        point_at(cx, handle, x, y);
        let now = words(cx);
        assert_eq!(rest, now, "the words of every line are where they were while the pointer is on line {n}");
        let all = spots(cx, handle, "side-");
        let (line_words, close) = (rest[&format!("side-each-words-0-{n}")], all[&format!("side-well-close-0-{n}")]);
        assert!(line_words[0] + line_words[2] <= close[0] + 0.5, "the close of line {n} is after its words: {line_words:?}, {close:?}");
    }
}
