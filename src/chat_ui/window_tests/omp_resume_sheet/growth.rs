//! The window of omp's sessions when the older rows join the end of its list (`omp_sheets::host::read_sessions` reads the newest rows first, and the whole list behind them): what the person is looking at does not
//! move. The rows that were listed stay in their order, the light stays on its row with what was read for it, the list stays scrolled where it was, and a press at a place of the list still lands on the row that
//! stood there. A test holds the older rows back (`hold_the_rest`) to look at the window before and after they come. No agent runs, and no folder of the person's own is read.

use super::previews::rested;
use super::staged::{fields, long_home, rows_of};
use super::*;
use crate::chat_ui::omp_sheets::hold_the_rest;

/// Where the row called `name` is drawn now: the middle of it, in points of the window.
pub(super) fn drawn_at(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::centre(name)
    })
    .unwrap()
    .unwrap_or_else(|| panic!("{name} is drawn"))
}

/// How far the list of the window is scrolled from its top, in points.
fn scrolled(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> f32 {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).picker_sheet_scrolled(cx)
    })
    .unwrap()
    .expect("the window is open")
}

/// Whether two places of the window are one, to a fraction of a point.
fn same_place(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5
}

/// A press and a let-go at a place of the window, through its real input path.
pub(super) fn click_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
            cx,
        );
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }), cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_rows_that_were_listed_keep_their_order_and_the_light_its_row_and_its_preview_when_the_older_rows_join(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("growth-order", 60);
    let hold = hold_the_rest();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    for _ in 0..3 {
        press(cx, handle, "down");
    }
    rested(cx);
    let before = report(cx, handle, &view);
    assert!(before.contains("| lit Session 03 |") && before.contains("| glance Session 03 |"), "the light is on the fourth row and its preview was read: {before}");
    hold.send(()).unwrap();
    let after = report(cx, handle, &view);
    assert_eq!(fields(&after)[1], "ready", "the whole list is read: {after}");
    assert_eq!(rows_of(&after).len(), 60, "{after}");
    assert_eq!(rows_of(&after)[..rows_of(&before).len()], rows_of(&before)[..], "the rows that were listed are the first rows now, in the same order");
    assert!(after.contains("| lit Session 03 |"), "the light stays on its row: {after}");
    assert!(after.contains("| glance Session 03 |"), "and what was read for the pane stays read: {after}");
}

#[gpui_kit::test]
fn the_list_stays_scrolled_where_it_was_and_no_row_moves_when_the_older_rows_join_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("growth-scroll", 60);
    let hold = hold_the_rest();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    for _ in 0..30 {
        press(cx, handle, "down");
    }
    let (row_at, scroll_at) = (drawn_at(cx, handle, "omp-resume-row-30"), scrolled(cx, handle, &view));
    assert!(scroll_at > 0.0, "the list was scrolled down to the light: {scroll_at}");
    hold.send(()).unwrap();
    report(cx, handle, &view);
    let row_now = drawn_at(cx, handle, "omp-resume-row-30");
    assert!(same_place(row_now, row_at), "the row stands where it stood: {row_at:?} then, {row_now:?} now");
    let scroll_now = scrolled(cx, handle, &view);
    assert!((scroll_now - scroll_at).abs() < 0.5, "and the list is scrolled as far as it was: {scroll_at} then, {scroll_now} now");
}

#[gpui_kit::test]
fn a_list_that_a_hand_scrolled_away_from_the_light_is_not_brought_back_to_it_when_the_older_rows_join(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("growth-away", 60);
    let hold = hold_the_rest();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    for _ in 0..30 {
        press(cx, handle, "down");
    }
    cx.update_window(handle, |_, _, cx| view.read(cx).picker_sheet_scroll_by_hand(0.0, cx)).unwrap();
    assert_eq!(scrolled(cx, handle, &view), 0.0, "the hand took the list back to its top, and the light is thirty rows down");
    hold.send(()).unwrap();
    let after = report(cx, handle, &view);
    assert!(after.contains("| lit Session 30 |"), "the light is where it was: {after}");
    assert_eq!(scrolled(cx, handle, &view), 0.0, "the list stays at the top: the older rows coming in do not take it to the light");
}

#[gpui_kit::test]
fn a_press_at_a_place_of_the_list_lands_on_the_row_that_stood_there_though_the_older_rows_came_in_between(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("growth-press", 60);
    let hold = hold_the_rest();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    let place = drawn_at(cx, handle, "omp-resume-row-3");
    hold.send(()).unwrap();
    report(cx, handle, &view);
    click_at(cx, handle, place);
    let said = report(cx, handle, &view);
    assert!(said.contains("| lit Session 03 |"), "the hand that aimed at the fourth row has it: {said}");
}
