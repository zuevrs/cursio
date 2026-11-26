//! Where the first row of the earlier sessions stands in the open group of the list of tabs, for the rows that fade at an edge of the list and for the row that a key walked to (b3880): the head
//! over the rows is as tall as its chips and the bar of chosen rows make it, so the place that the group is told (`above`, the least it can be) is not always where the first row stands, and a
//! row near the top edge faded as if it stood higher than it does. What stands over the rows is measured from what the last frame drew, and the least is used where nothing can be said.

use super::list_earlier_tests::{column, sessions_of};
use super::session_archive_tests::settle;
use super::*;
use crate::workspace::popover_kit::spots;
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, TestAppContext};

#[test]
fn a_head_that_is_taller_than_the_least_puts_the_rows_lower_by_what_it_has_more_and_a_measure_that_no_head_can_have_is_not_believed() {
    let (above, floor) = (300.0, 40.0);
    assert_eq!(section_top_placed(above, floor, None), above, "nothing was drawn yet: the least");
    assert_eq!(section_top_placed(above, floor, Some(40.0)), above, "a head of the least height: where it always was");
    assert_eq!(section_top_placed(above, floor, Some(68.0)), above + 28.0, "a row of chips under the filter: the rows stand that much lower");
    assert_eq!(section_top_placed(above, floor, Some(110.0)), above + 70.0, "and the bar of chosen rows over the chips");
    assert_eq!(section_top_placed(above, floor, Some(39.7)), above, "a head a hair under the least is a rounding, and the least stands");
    assert_eq!(section_top_placed(above, floor, Some(0.0)), above, "a head of no height is none that the group drew");
    assert_eq!(section_top_placed(above, floor, Some(5_000.0)), above, "and one as tall as a list is not a head either");
}

/// How far under the top of the body of the group the first row was drawn, by the probes of the frame, in design points.
fn drawn_head(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    let all = spots(cx, handle, "");
    crate::scale::design(all["session-earlier-0"][1] - all["side-earlier-body"][1])
}

/// How far down the content of the list the first row was drawn, in design points: the box of the content moves with the scroll, so this is the same at any scroll.
fn drawn_place(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    let all = spots(cx, handle, "");
    crate::scale::design(all["session-earlier-0"][1] - all["side-list"][1])
}

/// The first session is chosen with the secondary key held: the bar of the chosen rows comes between the head and the rows.
fn choose_the_first(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    let pc = crate::keymap::windows::windows_keys();
    let keys = Modifiers { platform: !pc, control: pc, ..Default::default() };
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            let root = ws.sessions_root().expect("the group is of a folder");
            let key = ws.shown_earlier_rows(&root, cx).first().expect("a session to choose").0.key.clone();
            assert!(ws.click_chooses(ChosenRow::Session(key), keys, cx), "the key chooses the row");
        })
    });
}

fn measured(cx: &mut TestAppContext, view: &Entity<Workspace>) -> f32 {
    view.read_with(cx, |ws, _| ws.files.card.earlier_head_height()).expect("a frame drew the body of the group")
}

fn counted(cx: &mut TestAppContext, view: &Entity<Workspace>) -> f32 {
    view.read_with(cx, |ws, _| ws.files.card.fade_placed.get())
}

#[gpui_kit::test]
fn what_stands_over_the_rows_of_the_open_group_is_measured_alone_and_with_the_bar_of_chosen_rows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, true, sessions_of("placed-a", 6));
    settle(cx, handle);
    let alone = measured(cx, &view);
    assert!((alone - drawn_head(cx, handle)).abs() < 0.5, "the measure is how far the first row stands under the top of the body: {alone} against {}", drawn_head(cx, handle));
    choose_the_first(cx, &view);
    settle(cx, handle);
    let barred = measured(cx, &view);
    assert!(barred > alone + 1.0, "the bar of the chosen rows stands over the rows and the measure has it: {alone} and then {barred}");
    assert!((barred - drawn_head(cx, handle)).abs() < 0.5, "and it is what the frame drew: {barred} against {}", drawn_head(cx, handle));
}

#[gpui_kit::test]
fn the_fade_counts_the_first_row_from_where_it_is_drawn_when_the_bar_of_chosen_rows_moves_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, true, sessions_of("placed-b", 6));
    settle(cx, handle);
    let (place, count) = (drawn_place(cx, handle), counted(cx, &view));
    choose_the_first(cx, &view);
    settle(cx, handle);
    let (moved, counted_moved) = (drawn_place(cx, handle) - place, counted(cx, &view) - count);
    assert!(moved > 1.0, "the bar moved the rows down: {moved}");
    assert!((counted_moved - moved).abs() < 0.5, "and the fade counts the rows {counted_moved} lower, as far as they were moved ({moved})");
}
