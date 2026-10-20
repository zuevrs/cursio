//! The bar's ONE door to the overview (build6_board_door, the owner's pictures of 2026-10-20): its glyph opens the overview in the form
//! that was used last (the Board the first time in a window's life), a press while any form is open puts the overview away, and the
//! glyph is lit exactly while the overview is open. A real window of GPUI's test platform with the bar drawn, and the clicks go through
//! the real input path by the name that the scripts know the glyph by (`bar-board`); two tabs, for the overview has nothing to show
//! with none.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn window_of_two(cx: &mut TestAppContext) -> Opened {
    popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[71], "one", window, cx);
        tab_of(&mut ws, &[72], "two", window, cx);
        ws
    })
}

/// What the person can tell between two frames: the form on the screen (none: closed), the form that the door opens next, and whether
/// the glyph is drawn lit (the bar asks `door_is_open(Door::Board)` for it).
#[derive(Debug, PartialEq)]
struct Seen {
    open: Option<ViewMode>,
    next: ViewMode,
    lit: bool,
}

fn seen(cx: &mut TestAppContext, (_, handle, workspace): &Opened) -> Seen {
    handle
        .update(cx, |_, _, cx| {
            let ws = workspace.read(cx);
            Seen { open: ws.open_view(), next: ws.overview_last, lit: ws.door_is_open(Door::Board) }
        })
        .expect("the window is open")
}

/// The glyph of the bar, pressed as a hand presses it.
fn press_the_door(cx: &mut TestAppContext, (_, handle, _): &Opened) {
    popover_kit::click(cx, *handle, "bar-", "bar-board");
}

/// A form chosen in the overview's own head (the switch of four).
fn choose(cx: &mut TestAppContext, (_, handle, _): &Opened, form: &str) {
    popover_kit::click(cx, *handle, "overview-", form);
}

fn is(open: Option<ViewMode>, next: ViewMode) -> Seen {
    Seen { open, next, lit: open.is_some() }
}

#[gpui_kit::test]
fn the_bar_has_one_door_and_it_is_the_board_glyph_with_the_stack_icon_gone(cx: &mut TestAppContext) {
    let opened = window_of_two(cx);
    let names = popover_kit::drawn(cx, opened.1, "bar-");
    assert!(names.iter().any(|name| name == "bar-board"), "the glyph of the door is in the bar: {names:?}");
    assert!(!names.iter().any(|name| name == "bar-all-tabs"), "the stack icon is gone from the bar: {names:?}");
}

#[gpui_kit::test]
fn the_first_press_opens_the_board_and_the_second_puts_it_away(cx: &mut TestAppContext) {
    let opened = window_of_two(cx);
    assert_eq!(seen(cx, &opened), is(None, ViewMode::Board), "a window begins with the overview shut, and the Board is what the door opens");
    press_the_door(cx, &opened);
    assert_eq!(seen(cx, &opened), is(Some(ViewMode::Board), ViewMode::Board), "the first press opens the Board, and the glyph is lit");
    press_the_door(cx, &opened);
    assert_eq!(seen(cx, &opened), is(None, ViewMode::Board), "the second press puts it away, and the glyph is not lit");
    press_the_door(cx, &opened);
    assert_eq!(seen(cx, &opened).open, Some(ViewMode::Board), "and it opens again");
}

#[gpui_kit::test]
fn the_press_after_the_list_was_chosen_opens_the_list_and_after_the_timeline_the_timeline(cx: &mut TestAppContext) {
    let opened = window_of_two(cx);
    press_the_door(cx, &opened);
    choose(cx, &opened, "overview-list");
    assert_eq!(seen(cx, &opened), is(Some(ViewMode::List), ViewMode::List), "the List is chosen inside the overview, and the door will open it");
    press_the_door(cx, &opened);
    assert_eq!(seen(cx, &opened), is(None, ViewMode::List), "a press with the List open puts the overview away: from any form, not only the Board");
    press_the_door(cx, &opened);
    assert_eq!(seen(cx, &opened), is(Some(ViewMode::List), ViewMode::List), "the press after it opens the List and not the Board");
    choose(cx, &opened, "overview-timeline");
    press_the_door(cx, &opened);
    press_the_door(cx, &opened);
    assert_eq!(seen(cx, &opened), is(Some(ViewMode::Timeline), ViewMode::Timeline), "then the Timeline");
    choose(cx, &opened, "overview-board");
    press_the_door(cx, &opened);
    press_the_door(cx, &opened);
    assert_eq!(seen(cx, &opened), is(Some(ViewMode::Board), ViewMode::Board), "and the Board again when the Board was the one chosen last");
}

#[gpui_kit::test]
fn the_glyph_is_lit_while_the_overview_is_open_in_any_form_and_not_when_it_is_shut(cx: &mut TestAppContext) {
    let opened = window_of_two(cx);
    assert!(!seen(cx, &opened).lit, "shut: not lit");
    press_the_door(cx, &opened);
    for form in ["overview-list", "overview-timeline", "overview-grid", "overview-board"] {
        choose(cx, &opened, form);
        assert!(seen(cx, &opened).lit, "{form}: the glyph is lit");
    }
    press_the_door(cx, &opened);
    assert!(!seen(cx, &opened).lit, "put away: not lit");
}
