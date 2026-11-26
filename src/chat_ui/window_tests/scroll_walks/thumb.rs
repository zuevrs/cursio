//! The scrollbar's thumb of a long Thread (`scroller::hints`, b2477): it says how long the Thread is and holds as the reader climbs, a drag of it lands on the place that it shows, and
//! the list beside it moves no row by any of this. The numbers here are the scrollbar's (`MessageScrollerState::thumb`), never a picture of it.

use super::*;
use crate::chat_ui::scroller::hints;
use gpui_kit::base::ScrollbarHandle as _;

/// What the scrollbar reads of the list in a frame: the box, the content that it measures and how far the list stands in it.
#[derive(Clone, Copy, Debug)]
struct Thumb {
    viewport: f32,
    content: f32,
    offset: f32,
}

impl Thumb {
    /// How much of the track the thumb fills.
    fn fills(&self) -> f32 {
        self.viewport / self.content
    }

    /// How far along its track the thumb stands: nought at the start of the content, one at its end.
    fn along(&self) -> f32 {
        self.offset / (self.content - self.viewport).max(1.0)
    }
}

fn thumb_of(opened: &Opened, cx: &mut TestAppContext) -> Thumb {
    cx.update(|cx| {
        let list = opened.view.read(cx).list.read(cx);
        let (viewport, content) = list.thumb();
        Thumb { viewport, content, offset: list.thumb_offset() }
    })
}

/// The same as the list alone gives it, which is what the scrollbar went by before the heights were kept.
fn thumb_alone(opened: &Opened, cx: &mut TestAppContext) -> Thumb {
    let _alone = hints::leave_out(true);
    thumb_of(opened, cx)
}

/// The Thread of `thread_of_turns`, its runs opened long ago, at its end.
fn long_thread(cx: &mut TestAppContext) -> Opened {
    open_the_thread_after(cx, BIG, Vec::new(), 2600)
}

/// A hand that climbs by `points` with a brisk pad, a frame after each event.
fn climb(opened: &Opened, cx: &mut TestAppContext, points: f32) {
    let mut gave = 0.0;
    while gave < points {
        send(opened, cx, pad(64.0));
        opened.frame(cx);
        gave += 64.0;
    }
}

#[gpui_kit::test]
fn the_thumb_of_a_long_thread_says_how_long_it_is_and_holds_as_the_reader_climbs_two_screens(cx: &mut TestAppContext) {
    let opened = long_thread(cx);
    let rows = cx.update(|cx| opened.view.read(cx).rows.len());
    assert!(rows >= 380, "the Thread has about four hundred rows: {rows}");
    let (end, end_alone) = (thumb_of(&opened, cx), thumb_alone(&opened, cx));
    climb(&opened, cx, 2.0 * BIG.1);
    let (up, up_alone) = (thumb_of(&opened, cx), thumb_alone(&opened, cx));
    eprintln!("thumb\tat the end\t{end:?}\tfills {:.4}\talong {:.4}", end.fills(), end.along());
    eprintln!("thumb\ttwo screens up\t{up:?}\tfills {:.4}\talong {:.4}", up.fills(), up.along());
    eprintln!("thumb\tat the end, the list alone\t{end_alone:?}\tfills {:.4}\talong {:.4}", end_alone.fills(), end_alone.along());
    eprintln!("thumb\ttwo screens up, the list alone\t{up_alone:?}\tfills {:.4}\talong {:.4}", up_alone.fills(), up_alone.along());
    // The list alone counts the rows that it measured: the last few screens, which a person has as the whole Thread, and a thumb that is most of its track.
    assert!(end_alone.content < 6.0 * BIG.1, "the list alone knows only the rows near the end: {end_alone:?}");
    // The heights kept say that the Thread is some hundred rows of a few dozen points at least, and the thumb is the share of it that the box is.
    assert!(end.content > rows as f32 * 20.0, "{end:?}");
    assert!(end.fills() < 0.2 * end_alone.fills(), "the thumb is a small part of its track: {:.3} against {:.3}", end.fills(), end_alone.fills());
    // Two screens up: the thumb is as long as it was (the rows read meanwhile move the mean of the heights a little), and it has gone up the way the hand went.
    assert!((up.fills() / end.fills() - 1.0).abs() < 0.4, "the thumb kept its length: {:.4} then {:.4}", end.fills(), up.fills());
    assert!(up.along() < end.along() && up.along() > 0.8 * end.along(), "the thumb went up a little: {:.4} then {:.4}", end.along(), up.along());
    // The list alone made its content some screens taller in the same climb, which is how the thumb went about.
    assert!(up_alone.content > 1.3 * end_alone.content, "the list alone grew by the rows it measured: {} then {}", end_alone.content, up_alone.content);
}

#[gpui_kit::test]
fn with_the_heights_left_out_the_thumb_is_what_the_list_alone_says(cx: &mut TestAppContext) {
    let opened = long_thread(cx);
    climb(&opened, cx, BIG.1);
    let alone = thumb_alone(&opened, cx);
    let (place, (viewport, extent)) = cx.update(|cx| {
        let list = opened.view.read(cx).list.read(cx);
        (list.place(), list.extent())
    });
    assert_eq!(alone.viewport, viewport);
    assert!((alone.offset - place).abs() < 0.01, "the thumb stands where the list stands: {} and {place}", alone.offset);
    assert!((alone.content - extent).abs() < 0.01 || alone.content == viewport, "the content is the list's rows (less the blank under them): {} and {extent}", alone.content);
}

#[gpui_kit::test]
fn a_thumb_dragged_to_the_middle_puts_the_list_in_the_middle_of_the_rows_and_to_its_end_makes_the_list_follow_its_end(cx: &mut TestAppContext) {
    let opened = long_thread(cx);
    let rows = cx.update(|cx| opened.view.read(cx).rows.len());
    climb(&opened, cx, 2.0 * BIG.1);
    let before = thumb_of(&opened, cx);
    let handle = cx.update(|cx| opened.view.read(cx).list.read(cx).thumb_handle());
    handle.start_drag();
    handle.set_offset(gpui_kit::point(px(0.0), px(-0.5 * (before.content - before.viewport))));
    opened.frame(cx);
    let middle = look(&opened, cx).anchor.0;
    let held = thumb_of(&opened, cx);
    handle.end_drag();
    eprintln!("thumb\tdragged to the middle\trow {middle} of {rows}\tbefore {before:?}\twhile held {held:?}");
    assert!(middle > rows / 4 && middle < rows * 3 / 4, "the list stands on row {middle} of {rows}");
    assert!((held.along() - 0.5).abs() < 0.1, "the thumb stands where it was put while it is held: {:.3}", held.along());
    assert!(!cx.update(|cx| opened.view.read(cx).list.read(cx).is_following_tail()), "the list does not follow its end from the middle");
    // And now to the very end of its track.
    handle.start_drag();
    let now = thumb_of(&opened, cx);
    handle.set_offset(gpui_kit::point(px(0.0), px(-(now.content - now.viewport))));
    handle.end_drag();
    opened.settle(cx, 600);
    assert!(cx.update(|cx| opened.view.read(cx).list.read(cx).is_following_tail()), "the list follows its end again");
}

#[gpui_kit::test]
fn a_pane_that_goes_to_another_width_and_back_has_the_thumb_that_it_had(cx: &mut TestAppContext) {
    let opened = long_thread(cx);
    let first = thumb_of(&opened, cx);
    resize(&opened, cx, (BIG.0 - 260.0, BIG.1));
    opened.settle(cx, 400);
    let narrow = thumb_of(&opened, cx);
    resize(&opened, cx, BIG);
    opened.settle(cx, 400);
    let again = thumb_of(&opened, cx);
    eprintln!("thumb\twidth {} then {} then {}\t{first:?}\t{narrow:?}\t{again:?}", BIG.0, BIG.0 - 260.0, BIG.0);
    assert!(narrow.content > first.content, "a narrower pane wraps more and the Thread is taller: {} then {}", first.content, narrow.content);
    assert!((again.content / first.content - 1.0).abs() < 0.05, "back at the width, the heights that were drawn at it say the Thread is as tall as it was: {} then {}", first.content, again.content);
}

/// What a climb of the pad and the way back looked like in the list, frame by frame: the row at the top and how far into it the list stands, where it stands and how tall its rows are.
fn the_walk(cx: &mut TestAppContext, alone: bool) -> Vec<(usize, f32, f32, f32)> {
    let _alone = hints::leave_out(alone);
    let opened = long_thread(cx);
    let mut seen = Vec::new();
    for k in 0..160 {
        send(&opened, cx, pad(if k < 100 { PAD * 3.0 } else { -PAD * 3.0 }));
        opened.frame(cx);
        let now = look(&opened, cx);
        seen.push((now.anchor.0, now.anchor.1, now.offset, now.extent));
    }
    seen
}

#[gpui_kit::test]
fn the_list_beside_the_thumb_goes_the_same_way_whether_the_heights_are_kept_or_not(cx: &mut TestAppContext) {
    let kept = the_walk(cx, false);
    let alone = the_walk(cx, true);
    assert_eq!(kept.len(), alone.len());
    for (frame, (with, without)) in kept.iter().zip(&alone).enumerate() {
        assert_eq!(with, without, "frame {frame}: the list stood at row {} + {} with the heights kept and at row {} + {} without", with.0, with.1, without.0, without.1);
    }
}
