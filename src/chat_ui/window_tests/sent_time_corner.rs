//! The time that his message was sent stands in the corner of its box, in the row of its copy button, and takes no room: the box is as tall with it as without it. A message that nobody saw
//! come (one that a Thread tells again from the session's own history, `replay_times.rs`) has no time to say, and says none: the same words in its box leave the same room. No agent runs: the
//! Thread is told by hand.

use super::message_time::{at, boxes, middle, move_to, pass, said, size_to, user};
use super::omp_field_stays::{Begins, hello, omp_window};
use super::replay_times::{hear, settle, up};
use super::*;
use crate::chat::Event;

const WORDS: &str = "fix the build";

#[gpui_kit::test]
fn the_time_that_his_message_was_sent_sits_in_the_row_of_its_copy_button_and_takes_no_room(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // The Thread of a session that was gone back to: what is told again was not seen to come, so its message has no time. The same words are said again in the window, and that message has the moment
    // it was said.
    let (_guard, handle, terminal, view) = omp_window(cx, Begins::Asked("s-1"), vec![Event::Reset, hello(false, Some("s-1"))]);
    hear(cx, &terminal, &view, vec![user(WORDS), said("Done.")]);
    hear(cx, &terminal, &view, up());
    settle(cx, handle);
    hear(cx, &terminal, &view, vec![user(WORDS)]);
    size_to(cx, handle, 860.0, 1_700.0);
    pass(cx, handle, &view, 1_000);
    // The pointer is on each of his messages in turn, so that its corner is in.
    let mut corner = |ix: usize| {
        let (x, y) = middle(at(&boxes(cx, handle), &format!("msg-box-{ix}")));
        move_to(cx, handle, x, y);
        pass(cx, handle, &view, 400);
        boxes(cx, handle)
    };
    let (unknown, known) = (corner(0), corner(2));
    assert!(!unknown.contains_key("msg-time-0"), "no span for a time that nobody knows: {:?}", unknown.keys().collect::<Vec<_>>());
    assert!(unknown.contains_key("msg-copy-0") && known.contains_key("msg-copy-2"), "both have their copy button");
    let (time, copy) = (at(&known, "msg-time-2"), at(&known, "msg-copy-2"));
    let (time_middle, copy_middle) = (time.1 + time.3 / 2.0, copy.1 + copy.3 / 2.0);
    assert!((time_middle - copy_middle).abs() <= 1.0, "the time is in the row of the copy button: {time:?} beside {copy:?}");
    assert!(time.0 + time.2 <= copy.0 + 0.5, "and before the button, not over it: {time:?} before {copy:?}");
    let (without, with) = (at(&unknown, "msg-box-0"), at(&known, "msg-box-2"));
    assert!((without.3 - with.3).abs() <= 0.5, "the box of the same words is as tall with the time as without it: {without:?} and {with:?}");
    assert!((without.2 - with.2).abs() <= 0.5, "and as wide: {without:?} and {with:?}");
}
