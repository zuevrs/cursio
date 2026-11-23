//! A sent message dims while the box that edits another one is open, and, while the question about going back to a message is asked, the messages after it (b3261; Cursor's `.human-dimmed` at half
//! the ink, whole again under the pointer). What is read is the opacity that the window recorded for the card (`probe::drawn_of`); the window moves less, so that each step is there in the frame that
//! causes it. No agent runs: the Thread is told by hand.

use super::edit_and_revert::three_turns;
use super::glyph_field::without_motion;
use super::message_time::{at, boxes, middle, move_to, size_to};
use super::*;
use crate::chat_ui::user_state::DIMMED;

/// How clear the card of this name was drawn in the last frame.
fn clear(name: &str) -> f32 {
    crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn")).4
}

/// Whether the card of this name is drawn at `level`, to what the eye cannot tell.
fn is(name: &str, level: f32) -> bool {
    (clear(name) - level).abs() < 1e-3
}

#[gpui_kit::test]
fn a_message_dims_while_another_is_edited_and_while_going_back_to_one_before_it_and_the_pointer_lights_it_again(cx: &mut TestAppContext) {
    // His messages are the items 0, 4 and 8, and each turn has the line of the files that it changed (going back to a message asks about them).
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(true));
    size_to(cx, handle, 860.0, 760.0);
    without_motion(cx, |cx| {
        let found = boxes(cx, handle);
        for name in ["msg-box-0", "msg-box-4", "msg-box-8"] {
            assert!(is(name, 1.0), "{name} is whole while nothing is open: {}", clear(name));
        }

        // The box that edits the second message is open: the other two are dimmed.
        cx.update_window(handle, |_, window, cx| assert!(view.update(cx, |view, cx| view.open_edit(4, window, cx)))).unwrap();
        let _ = boxes(cx, handle);
        assert!(is("msg-box-0", DIMMED) && is("msg-box-8", DIMMED), "the others are dimmed: {} and {}", clear("msg-box-0"), clear("msg-box-8"));
        // The pointer on one of them lights it again, and only it.
        let (x, y) = middle(at(&found, "msg-box-8"));
        move_to(cx, handle, x, y);
        assert!(is("msg-box-8", 1.0) && is("msg-box-0", DIMMED), "the pointer lights the one it is on: {} and {}", clear("msg-box-8"), clear("msg-box-0"));
        move_to(cx, handle, 2.0, 2.0);
        assert!(is("msg-box-8", DIMMED), "and it is dimmed again when the pointer goes: {}", clear("msg-box-8"));
        // The box is let go of: all are whole.
        cx.update(|cx| view.update(cx, |view, cx| view.close_edit(None, cx)));
        let _ = boxes(cx, handle);
        for name in ["msg-box-0", "msg-box-4", "msg-box-8"] {
            assert!(is(name, 1.0), "{name} is whole again once the box is shut: {}", clear(name));
        }

        // The question about going back to the second message: what comes after it is dimmed, it and what is before it are not.
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.begin_revert(4, window, cx))).unwrap();
        assert!(cx.update(|cx| view.read(cx).revert_ask.as_ref().is_some_and(|ask| ask.ix == 4)), "the question is asked under the second message");
        let _ = boxes(cx, handle);
        assert!(is("msg-box-8", DIMMED), "what going back would take out is dimmed: {}", clear("msg-box-8"));
        assert!(is("msg-box-4", 1.0) && is("msg-box-0", 1.0), "the message that is asked about and the one before it are not: {} and {}", clear("msg-box-4"), clear("msg-box-0"));
    });
}
