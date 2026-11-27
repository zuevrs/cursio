//! The middle of an empty Thread in the frame in which a strip comes to it or goes from it (`newroom::pad_for`). The block stands on a whole point because one point under it is
//! put there or not by the parity of what the pane has left, and that was read from the LAST frame, whose block had the strip that was then (or none). A strip changes the block
//! by its lift (`foot_chips::STRIP`), so with a lift that is an odd number the point was the wrong one for exactly one frame: the composer, its edge and every control in it stood
//! on a half point (441.5) and the frame after had them on a whole one (441). The lift is 28 today, an even number, with which it never was; with the lift at 27 this test read
//! 441.5 against 441 until `pad_for` was given the change of the lift, and it holds the frame for any lift. The frames are drawn here one after the other as a window draws them,
//! and what is read is the FIRST frame of the change, against the frame that follows it.

use super::foot_ask_opens::{asking, listen, say};
use super::*;

const SHORT: [&str; 3] = ["Allow once", "Always allow", "Reject"];

/// What a helper's ask puts in the middle of the pane: the composer, and the card of the foot that opens over it. The row of the foot is no part of it any more: a card whose chip stands
/// aside with no other chip to hold stands on the field's top edge and the row is not drawn (`foot_chips`, `alone`), so the first frame of the strip is the card and the field.
const OF_THE_ASK: [&str; 2] = ["chat-field", "chat-foot-card"];

/// Eight pane heights in a row: what the pane has left is odd for one and even for the next, so the point under the block is there for one and not for the next.
const HEIGHTS: [f32; 8] = [900.0, 901.0, 902.0, 903.0, 904.0, 905.0, 906.0, 907.0];

/// One frame, and the exact top of each of `names` that it drew (nothing of an older frame is read: the probes are forgotten first).
fn one_frame(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, names: &[&'static str]) -> Vec<(&'static str, f32)> {
    crate::probe::forget();
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    names.iter().filter_map(|name| crate::probe::drawn_of(name).map(|(_, y, ..)| (*name, y))).collect()
}

/// The frames settle: ten of them as a window draws them while nobody does anything.
fn settle(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) {
    for _ in 0..10 {
        one_frame(window, cx, view, &[]);
    }
}

/// The first frame after a change and the next one: every box that the first drew stands where the next has it.
fn the_first_frame_is_the_next(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, names: &[&'static str], height: f32, when: &str) {
    let first = one_frame(window, cx, view, names);
    let next = one_frame(window, cx, view, names);
    assert_eq!(first.iter().map(|(name, _)| *name).collect::<Vec<_>>(), names, "{height}: {when}: the first frame draws all of them: {first:?}");
    for ((name, then), (_, now)) in first.iter().zip(&next) {
        assert!((then - now).abs() < 0.01, "{height}: {name} is at {then} in the first frame {when} and at {now} in the next one");
    }
}

#[gpui_kit::test]
fn the_composer_of_an_empty_thread_does_not_move_in_the_first_frame_of_a_strip_that_comes_or_goes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        for height in HEIGHTS {
            window.resize(gpui_kit::size(px(720.0), px(height)));
            window.bounds_changed(cx);
            say(&told, Vec::new());
            settle(window, cx, &view);
            assert!(crate::probe::drawn_of("chat-state-room").is_some(), "{height}: the field stands in the middle of the pane, in its block");

            // The strip comes with a helper's ask: its first frame has the lift of the strip over the card.
            say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT)]);
            the_first_frame_is_the_next(window, cx, &view, &OF_THE_ASK, height, "in which the strip comes");
            settle(window, cx, &view);

            // The strip goes with the ask: the first frame without it.
            say(&told, Vec::new());
            the_first_frame_is_the_next(window, cx, &view, &OF_THE_ASK[..1], height, "in which the strip goes");
        }
    })
    .unwrap();
}
