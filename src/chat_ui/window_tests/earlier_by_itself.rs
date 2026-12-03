//! The earlier rows of a long Thread come by themselves. A Thread of more than the first window of rows (`chat_msgs::FIRST`) is built from its last items, and the way to the
//! rest is the row `Show 300 earlier`; but a reader who goes up through what is built reaches the top of it and the next step is built above it with no press, and the row
//! he was reading stays where he reads it. The press stays for the reader who has no wheel, and for one who goes to the top in a single move.

use super::scroll_scan::*;
use super::*;

/// A Thread of `turns` turns that are over: three items each, so more than the first window holds, and more than one step.
fn long(turns: usize) -> Scene {
    Scene { name: "earlier_by_itself", history: finished(turns), later: Vec::new(), front: true, find: false }
}

/// The first item that is built, as the window holds it.
fn first_built(opened: &Opened, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| opened.view.read(cx).from)
}

#[gpui_kit::test]
fn the_wheel_goes_on_through_the_top_of_the_built_rows_and_the_next_step_is_built_with_no_press_and_no_jump(cx: &mut TestAppContext) {
    let opened = long(500).open(cx, BIG);
    let held = first_built(&opened, cx);
    assert!(held > crate::chat_msgs::STEP, "the Thread is longer than the first window by more than a step: the first built item is {held}");
    assert!(crate::probe::drawn_of("chat-earlier").is_none(), "at the end of the Thread the way to the earlier ones is far above");

    let mut before = opened.read(cx);
    let mut widened = None;
    for turn in 0..900 {
        opened.wheel(cx, Wheel::Pixels(80.0));
        let after = opened.frame(cx);
        let now = first_built(&opened, cx);
        if now < held {
            // The row that was first in sight before this turn of the wheel is where the wheel put it, give or take the next turn: the rows that came went above it.
            let (item, was) = before.seen().next().map(|(item, top, _)| (*item, *top)).expect("rows are in sight");
            let still = after.top_of(item).or_else(|| opened.read(cx).top_of(item)).expect("the row that was being read is still drawn");
            widened = Some((turn, now, (still - was).abs()));
            break;
        }
        before = after;
    }
    let (turn, now, moved) = widened.expect("the reader went up through the whole of what was built and nothing was added above it");
    assert_eq!(now, held - crate::chat_msgs::STEP, "one step of {} items was built above, after {turn} turns of the wheel", crate::chat_msgs::STEP);
    assert!(moved < 400.0, "the row that was being read moved {moved} points when the earlier ones came: it was to stay where it was");
}

#[gpui_kit::test]
fn a_reader_who_goes_to_the_top_in_one_move_has_the_next_step_built_too(cx: &mut TestAppContext) {
    let opened = long(500).open(cx, BIG);
    let held = first_built(&opened, cx);
    assert!(held > crate::chat_msgs::STEP);
    cx.update(|cx| opened.view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(0, cx))));
    opened.settle(cx, 900);
    assert_eq!(first_built(&opened, cx), held - crate::chat_msgs::STEP, "the top of what is built was reached, and the step above it is built");
}

#[gpui_kit::test]
fn the_row_at_the_top_stays_where_it_was_read_when_the_next_step_is_built_over_it(cx: &mut TestAppContext) {
    let opened = long(500).open(cx, BIG);
    let held = first_built(&opened, cx);
    let mut after = opened.read(cx);
    let mut turn = 0;
    // The reader goes up a small turn at a time until the step is built over what he reads: the row that was first in sight in the frame that asked for it is the one to follow.
    while first_built(&opened, cx) >= held {
        assert!(turn < 3000, "the reader went up through the whole of what was built and nothing was added above it");
        opened.wheel(cx, Wheel::Pixels(20.0));
        after = opened.frame(cx);
        turn += 1;
    }
    let (item, was) = after.seen().next().map(|(item, top, _)| (*item, *top)).expect("rows are in sight");
    // The wheel's own move is over, so that what moves the row after this is what the rows that came did to it.
    cx.update(|cx| opened.view.update(cx, |view, cx| view.list.update(cx, |list, _| list.let_go())));
    let mut last = after;
    for _ in 0..6 {
        last = opened.frame(cx);
    }
    let now = last.top_of(item).expect("the row that was being read is drawn");
    assert!((now - was).abs() < 2.0, "the row that was being read stood {was} and stands {now} once the earlier ones came over it");
}

#[gpui_kit::test]
fn the_first_row_that_was_built_stands_where_it_stood_when_the_reader_at_the_way_to_the_earlier_ones_has_them_built(cx: &mut TestAppContext) {
    let opened = long(500).open(cx, BIG);
    let held = first_built(&opened, cx);
    cx.update(|cx| opened.view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(0, cx))));
    // The first frame at the top: the way to the earlier ones is in sight and the first row that was built stands under it.
    let first = opened.draw(cx);
    let was = first.top_of(held).expect("the first row that was built is drawn under the way to the earlier ones");
    let mut last = first;
    for _ in 0..8 {
        last = opened.frame(cx);
    }
    assert_eq!(first_built(&opened, cx), held - crate::chat_msgs::STEP, "the step above the rows was built");
    let now = last.top_of(held).expect("the row is drawn");
    assert!((now - was).abs() < 2.0, "the first row that was built stood {was} under the top of the window and stands {now}: it was to stay where it was read");
}
