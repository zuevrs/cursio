//! The configured pane count applies to the expanded sidebar, the strip and the Board.
//! Count the actual pane controls so a change of spacing cannot alter the result.

use super::popover_kit::spots;
use super::stack_count_tests::{open, set};
use super::*;
use crate::config::{TabIconCount, TabsLayout};
use crate::mark::stack;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The panes that each tab of the scene holds (`stack_count_tests::COUNTS`): one, three, four and five.
const PANES: [usize; 4] = [1, 3, 4, 5];

/// How many cards a pile of this `shape` that was drawn `width` wide holds (the width of a stack is the front card and the peek of each card behind), and none for one that was not drawn.
fn cards_of_width(shape: stack::Shape, drawn: Option<&[f32; 4]>) -> usize {
    drawn.map_or(0, |drawn| ((drawn[2] - shape.w) / shape.peek).round() as usize + 1)
}

// A closed row has one Thread mark. Open the pane controls before testing the configured limit.
fn expand_rows(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    set(cx, workspace, |ws| {
        ws.config.tabs = TabsLayout::Vertical;
        ws.sidebar.unfurled.extend(ws.tabs.iter().skip(1).map(|tab| tab.id));
    });
}

/// The window is told the count as the shell tells it, whenever the file changes: the stack's own number, and the config the window holds.
fn count_is(cx: &mut TestAppContext, workspace: &Entity<Workspace>, cards: i32) {
    stack::set_count(cards as usize);
    set(cx, workspace, |ws| ws.config.tab_icon_count = TabIconCount(cards));
}

/// A frame that has settled: the layout of a list takes two.
fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> std::collections::BTreeMap<String, [f32; 4]> {
    for _ in 0..2 {
        spots(cx, handle, prefix);
    }
    spots(cx, handle, prefix)
}

#[gpui_kit::test]
fn the_strip_draws_as_many_cards_as_the_count_says_up_to_five_and_a_plus_for_the_panes_it_has_no_card_for(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, false);
    set(cx, &workspace, |ws| ws.config.tabs = TabsLayout::Horizontal);
    for count in 1..=5 {
        count_is(cx, &workspace, count);
        let all = settled(cx, handle, "tab-");
        for (n, panes) in PANES.iter().enumerate() {
            let cards = (0..5).filter(|card| all.contains_key(&format!("tab-disc-{n}-{card}"))).count();
            assert_eq!(cards, (*panes).min(count as usize), "the strip draws a card for each pane up to {count}: the tab of {panes} panes");
            assert_eq!(all.contains_key(&format!("tab-more-{n}")), *panes > count as usize, "and says `+N` only for the panes that have no card: the tab of {panes} panes at {count}");
        }
    }
}

#[gpui_kit::test]
fn the_list_draws_as_many_cards_as_the_count_says_up_to_three_which_is_all_a_row_has_room_for(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, false);
    expand_rows(cx, &workspace);
    for count in 1..=5 {
        count_is(cx, &workspace, count);
        let all = settled(cx, handle, "side-");
        for (n, panes) in PANES.iter().enumerate().skip(1) {
            let cards = all.keys().filter(|name| name.starts_with(&format!("side-mark-{n}-"))).count();
            let room = (count as usize).min(3);
            assert_eq!(cards, (*panes).min(room), "the pile of the list holds a card for each pane up to {room} (the count {count}, and no more than three in a row): the tab of {panes} panes");
            // MENDED to the new fact (A1572): the row says the number of its panes whatever the count of cards is (it said `+N` for the panes with no card, and only for those).
            assert_eq!(all.contains_key(&format!("side-more-{n}")), *panes >= 2, "and the row says how many panes the stack holds, with the cards as they are: the tab of {panes} panes at {count}");
        }
    }
}

#[gpui_kit::test]
fn three_is_what_a_tab_shows_until_the_count_says_otherwise_in_the_strip_and_in_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, false);
    assert_eq!(stack::count(), 3, "the count of a window that has not been told anything");
    expand_rows(cx, &workspace);
    let list = settled(cx, handle, "side-");
    set(cx, &workspace, |ws| ws.config.tabs = TabsLayout::Horizontal);
    let strip = settled(cx, handle, "tab-");
    for (n, panes) in PANES.iter().enumerate().skip(1) {
        assert_eq!(list.keys().filter(|name| name.starts_with(&format!("side-mark-{n}-"))).count(), (*panes).min(3), "the list: the tab of {panes} panes");
        assert_eq!((0..5).filter(|card| strip.contains_key(&format!("tab-disc-{n}-{card}"))).count(), (*panes).min(3), "the strip: the tab of {panes} panes");
    }
}

#[gpui_kit::test]
fn the_chip_of_a_pinned_tab_and_the_corner_of_the_overviews_card_follow_the_count_as_the_strip_does(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, false);
    set(cx, &workspace, |ws| {
        ws.config.tabs = TabsLayout::Horizontal;
        ws.tabs[3].pinned = true;
    });
    count_is(cx, &workspace, 3);
    let three = settled(cx, handle, "tab-")["tab-3"][2];
    count_is(cx, &workspace, 5);
    let five = settled(cx, handle, "tab-")["tab-3"][2];
    assert!(five > three, "the compact chip of a tab of five panes is wider for five cards than for three: {three} then {five}");
    count_is(cx, &workspace, 1);
    let one = settled(cx, handle, "tab-")["tab-3"][2];
    assert!(one < three, "and narrower for one card: {one} then {three}");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_overview(window, cx))).expect("the window is open");
    for (count, cards) in [(5, 5), (2, 2), (3, 3)] {
        count_is(cx, &workspace, count);
        let all = settled(cx, handle, "overview-");
        // MENDED to the new fact: the Board's stack is `stack::BOARD`, a square of 24 (it was the strip's 24 x 20).
        let drawn = cards_of_width(stack::BOARD, all.get("overview-stack-3"));
        assert_eq!(drawn, cards, "the card of the tab of five panes stands for {cards} of them at {count}");
        assert_eq!(all.contains_key("overview-more-3"), 5 > cards, "and says `+N` for the rest only");
        assert_eq!(cards_of_width(stack::BOARD, all.get("overview-stack-0")), 1, "a tab of one pane is one card whatever the count says");
        assert!(!all.contains_key("overview-more-0"), "and says no `+N`");
    }
}
