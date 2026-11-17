//! The card's move between the one row and the stacked card (`field_row`) in a window: what is written makes the card go from the height it
//! had to the one that its shape gives it over `GLIDE`, and the list above it goes the way with it and is not moved by 36 points in one frame;
//! the same way back when the text is cleared or sent. A change that the pane made is passed on at once, as is every change where no motion
//! is wanted, and the first frames of a card are no move. The clock of the motion is pinned and stepped by hand; where the card stands is read
//! from the box that it is known by (`chat-field`).

use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::field_row::{GLIDE, glided};
use crate::widgets;
use std::time::Duration;

/// How near the drawn card is to the height that the curve says: the library puts what moves on a whole point.
const NEAR: f32 = 1.5;

/// A Thread with one turn in it, so that its field is at the foot of the pane and the agent is at rest.
pub(super) fn at_rest() -> Vec<Event> {
    vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Hello.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window of that Thread at `width` by `height`, drawn until it settles, with the clock gone past anything that was moving.
pub(super) fn window_of(cx: &mut TestAppContext, width: f32, height: f32) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = slash_window(cx, at_rest());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
        frames(&view, window, cx, 4);
        widgets::advance_clock(Duration::from_millis(600));
        frames(&view, window, cx, 2);
    })
    .unwrap();
    (guard, handle, view)
}

/// Lets the glide of the card end, for a test that reads the card at the height that its shape gives it: a frame, so that a move that is to begin has
/// begun (a change of what is written or attached is seen by the frame that follows it), the clock of the motion past it, and two frames in which the
/// card is as high as what is in it. The pins that were written before the card glided read the heights of the new shape, which are the card's at the
/// end of the move: they call this after the change.
pub(super) fn settle(window: &mut Window, cx: &mut App) {
    window.render_frame(cx);
    widgets::advance_clock(Duration::from_millis(600));
    window.render_frame(cx);
    window.render_frame(cx);
}

/// `n` frames of the window, the view asked to draw each of them.
pub(super) fn frames(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, n: usize) {
    for _ in 0..n {
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    }
}

/// Where a named box was drawn in the last frame: x, y, width, height.
pub(super) fn box_of(name: &str) -> (f32, f32, f32, f32) {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
    (x, y, w, h)
}

/// What a frame drew of the card and of the list above it.
#[derive(Clone, Copy, Debug)]
struct Seen {
    /// The card's top and its height.
    top: f32,
    height: f32,
    /// How high the list of messages is.
    list: f32,
}

/// One frame of the window, `ms` of the clock of the motion after the last, and what it drew.
fn frame(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, ms: u64) -> Seen {
    widgets::advance_clock(Duration::from_millis(ms));
    crate::probe::forget();
    frames(view, window, cx, 1);
    let (field, list) = (box_of("chat-field"), box_of("chat-transcript"));
    Seen { top: field.1, height: field.3, list: list.3 }
}

/// What is in the field, as a person's keys leave it.
fn write(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(text, window, cx));
        // As its change would leave the flag of being empty (the owner's A959, P2: it decides whether the round button in Send's place is the microphone or the arrow).
        view.empty = text.trim().is_empty();
    });
}

/// The frames of a move at these times (ms since the first, which is `0`).
fn timeline(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, times: &[u64]) -> Vec<(u64, Seen)> {
    let mut at = 0;
    times
        .iter()
        .map(|&time| {
            let seen = frame(view, window, cx, time - at);
            at = time;
            (time, seen)
        })
        .collect()
}

const TIMES: [u64; 9] = [0, 16, 33, 66, 100, 140, 149, 150, 400];

#[gpui_kit::test]
fn the_card_goes_to_the_stacked_card_over_the_glide_when_a_second_line_is_written_and_back_when_it_is_cleared(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, view) = window_of(cx, 900.0, 700.0);
    let still = cx.update_window(handle, |_, window, cx| frame(&view, window, cx, 0)).unwrap();
    assert_eq!(still.height, field::ONE_ROW, "a Thread at rest in a pane of 900 is the one row: {still:?}");
    let stacked = field::height(2, 1, field::LINE);
    // A second line: the card is the new shape in the layout from the first frame, and is drawn as high as it was.
    let grow = cx
        .update_window(handle, |_, window, cx| {
            write(&view, "one\ntwo", window, cx);
            timeline(&view, window, cx, &TIMES)
        })
        .unwrap();
    let first = grow[0].1;
    assert_eq!(first.height, still.height, "in the frame that the line comes the card is as high as it was, and goes from there: {first:?}");
    assert_eq!((first.top, first.list), (still.top, still.list), "nothing over it is moved by the change in that frame: {first:?} {still:?}");
    for (ms, seen) in &grow {
        let want = glided(still.height, stacked, *ms as f32 / GLIDE.time.as_millis() as f32);
        assert!((seen.height - want).abs() <= NEAR, "at {ms} ms the card is {want} high on the curve: {seen:?}");
    }
    let heights: Vec<f32> = grow.iter().map(|(_, seen)| seen.height).collect();
    assert!(heights.windows(2).all(|pair| pair[1] >= pair[0] - 0.01), "it only goes taller: {heights:?}");
    assert!(heights[1] > still.height + 1.0, "it is on its way after one frame of 16 ms: {heights:?}");
    assert_eq!(*heights.last().unwrap(), stacked, "and it ends as high as the stacked card of two rows, to the last point: {heights:?}");
    // The list above it gives way as the card grows, with it, point for point, and never by the whole 60 at once.
    let lists: Vec<f32> = grow.iter().map(|(_, seen)| seen.list).collect();
    assert!(lists.windows(2).all(|pair| pair[1] <= pair[0] + 0.01), "the list only gets shorter: {lists:?}");
    for (ix, (_, seen)) in grow.iter().enumerate() {
        let taken = still.height - seen.height;
        assert!((seen.list - (still.list + taken)).abs() <= NEAR, "the list gives up what the card takes, at step {ix}: {seen:?} against {still:?}");
    }
    let biggest = lists.windows(2).map(|pair| pair[0] - pair[1]).fold(0.0f32, f32::max);
    assert!(biggest < (stacked - still.height) * 0.9, "no frame takes the whole change: the biggest step is {biggest} of {}", stacked - still.height);
    // The text cleared: the same way back.
    let back = cx
        .update_window(handle, |_, window, cx| {
            write(&view, "", window, cx);
            timeline(&view, window, cx, &TIMES)
        })
        .unwrap();
    assert_eq!(back[0].1.height, stacked, "the card is as high as it was in the frame that the text goes: {:?}", back[0].1);
    let heights: Vec<f32> = back.iter().map(|(_, seen)| seen.height).collect();
    assert!(heights.windows(2).all(|pair| pair[1] <= pair[0] + 0.01), "it only goes lower: {heights:?}");
    assert_eq!(*heights.last().unwrap(), field::ONE_ROW, "and it is the one row again at the end: {heights:?}");
    for (ms, seen) in &back {
        let want = glided(stacked, field::ONE_ROW, *ms as f32 / GLIDE.time.as_millis() as f32);
        assert!((seen.height - want).abs() <= NEAR, "at {ms} ms on the way back the card is {want} high: {seen:?}");
    }
}

/// A Thread of `turns` short turns, more than a pane of 600 points holds: the end of its list rests on the card.
fn long_thread(turns: usize) -> Vec<Event> {
    (0..turns)
        .flat_map(|turn| {
            [
                Event::User { text: format!("question {turn}"), queued: false, files: Vec::new() },
                Event::Said { text: format!("answer {turn}"), fresh: true },
                Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            ]
        })
        .collect()
}

/// How far the foot of the last said row that is drawn is over the top of the card, in the frame that was drawn last.
fn last_row_over_the_card() -> f32 {
    let boxes = super::composer_and_bar::boxes_drawn();
    let last = boxes
        .iter()
        .filter_map(|(name, at)| name.strip_prefix("chat-said-").and_then(|ix| ix.parse::<usize>().ok()).map(|ix| (ix, *at)))
        .max_by_key(|(ix, _)| *ix)
        .unwrap_or_else(|| panic!("a said row is drawn: {boxes:?}"))
        .1;
    boxes["chat-field"].1 - (last.1 + last.3)
}

#[gpui_kit::test]
fn a_list_that_fills_the_pane_keeps_its_last_row_the_same_distance_from_the_card_while_the_card_glides(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = slash_window(cx, long_thread(40));
    let at_rest = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(900.0), px(600.0)));
            window.bounds_changed(cx);
            frames(&view, window, cx, 4);
            widgets::advance_clock(Duration::from_millis(600));
            frames(&view, window, cx, 2);
            crate::probe::forget();
            frames(&view, window, cx, 1);
            (box_of("chat-field").3, last_row_over_the_card())
        })
        .unwrap();
    let (rest_height, rest_distance) = at_rest;
    assert_eq!(rest_height, field::ONE_ROW, "the card of a Thread at rest is the one row: {rest_height}");
    assert!((0.0..80.0).contains(&rest_distance), "the end of the list rests on the card, which is what is tested: the last row is {rest_distance} over it");
    // A second line, and then no line: the last row stays where it was over the card at every frame of the move, which takes the list's room away
    // (or gives it back) by what the card takes, so the text at the end of the list does not jump.
    for (text, name) in [("one\ntwo", "grows"), ("", "shrinks")] {
        let frames_of_the_move = cx
            .update_window(handle, |_, window, cx| {
                write(&view, text, window, cx);
                let mut at = 0;
                TIMES
                    .iter()
                    .map(|&time| {
                        widgets::advance_clock(Duration::from_millis(time - at));
                        at = time;
                        crate::probe::forget();
                        frames(&view, window, cx, 1);
                        (time, box_of("chat-field").3, last_row_over_the_card())
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap();
        let heights: Vec<f32> = frames_of_the_move.iter().map(|(_, height, _)| *height).collect();
        assert!(heights.iter().any(|height| *height != heights[0]) && heights[0] != heights[heights.len() - 1], "the card {name}, over the frames: {heights:?}");
        for (ms, height, distance) in &frames_of_the_move {
            assert!((distance - rest_distance).abs() <= NEAR, "the card {name}: at {ms} ms (card {height}) the last row is {distance} over it, and was {rest_distance} over the one row");
        }
    }
}

#[gpui_kit::test]
fn a_line_that_is_too_long_for_the_row_is_a_move_too_and_the_card_grows_while_the_text_goes_on(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, view) = window_of(cx, 900.0, 700.0);
    let long = "a long line of words that goes on and on and on past the room that the row has between the plus and the chips of the card ".repeat(2);
    let moved = cx
        .update_window(handle, |_, window, cx| {
            write(&view, &long, window, cx);
            timeline(&view, window, cx, &[0, 33, 66, 400])
        })
        .unwrap();
    let (first, last) = (moved[0].1, moved[3].1);
    assert_eq!(first.height, field::ONE_ROW, "drawn as high as the row in the first frame: {first:?}");
    assert!(moved[1].1.height > field::ONE_ROW && moved[1].1.height < last.height, "on its way at 33 ms: {moved:?}");
    assert!(last.height >= field::height(1, 1, field::LINE), "and a stacked card at the end: {last:?}");
    // Another word while it moves: the move goes to the card that the text has now, and does not begin again from the row.
    let more = cx
        .update_window(handle, |_, window, cx| {
            write(&view, &format!("{long}{long}"), window, cx);
            timeline(&view, window, cx, &[0, 400])
        })
        .unwrap();
    assert!(more[0].1.height >= last.height - 0.01, "a card that grows by the text goes on growing from where it stands: {more:?} after {last:?}");
}

#[gpui_kit::test]
fn a_change_that_the_pane_makes_is_passed_on_at_once_and_the_first_frames_of_a_card_are_no_move(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, view) = window_of(cx, 900.0, 700.0);
    assert_eq!(cx.update(|cx| view.read(cx).row.moved), None, "a card that came up has made no move: it was never seen to grow");
    // The pane is made narrow (200: the text would have less than its floor beside the `+`, the model's mark and the microphone; mended with build305, the owner's A910: the model's
    // chip is in the row and says less before the words go, so the row stands down to a pane of 268 points and it was 280 here; mended again with the owner's A959, P2: with nothing
    // written the bare microphone is not in the row, so it stands down to about 236 and the pane here is 200, it was 240): the card at rest is the stacked one there.
    let narrow = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(200.0), px(700.0)));
            window.bounds_changed(cx);
            frames(&view, window, cx, 4);
            timeline(&view, window, cx, &[0, 16, 400])
        })
        .unwrap();
    // The bar measures its width one frame late, so the card is the new shape after a few frames; what matters is that it is at once and not
    // on a way: the same height at every time, and no move was begun.
    for (ms, seen) in &narrow {
        assert_eq!(seen.height, narrow[0].1.height, "at {ms} ms the card of a narrow pane is as high as at 0: {seen:?}");
        assert!(seen.height >= field::height(1, 1, field::LINE), "and it is the stacked card: {seen:?}");
    }
    assert_eq!(cx.update(|cx| view.read(cx).row.moved), None, "a change that the pane made began no move");
    let wide = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(900.0), px(700.0)));
            window.bounds_changed(cx);
            frames(&view, window, cx, 4);
            timeline(&view, window, cx, &[0, 16, 400])
        })
        .unwrap();
    for (ms, seen) in &wide {
        assert_eq!(seen.height, field::ONE_ROW, "and back in a wide pane the card is the row at once, at {ms} ms: {seen:?}");
    }
}

#[gpui_kit::test]
fn where_no_motion_is_wanted_the_card_is_the_new_shape_in_the_frame_that_the_text_comes_and_nothing_is_kept(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, view) = window_of(cx, 900.0, 700.0);
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let grown = cx
            .update_window(handle, |_, window, cx| {
                write(&view, "one\ntwo", window, cx);
                frame(&view, window, cx, 0)
            })
            .unwrap();
        assert_eq!(grown.height, field::height(2, 1, field::LINE), "the card is the stacked card of two rows in the frame that the line comes: {grown:?}");
        assert_eq!(cx.update(|cx| view.read(cx).row.moved), None, "no move was made for it");
        let gone = cx
            .update_window(handle, |_, window, cx| {
                write(&view, "", window, cx);
                frame(&view, window, cx, 0)
            })
            .unwrap();
        assert_eq!(gone.height, field::ONE_ROW, "and the row is back in the frame that the text goes: {gone:?}");
    }));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}
