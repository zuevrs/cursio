//! The quiet line of a new day (`t7` of `build98_g2_threads_small_hands`) in a window of GPUI's test context, through the real frame loop: it
//! stands over the first message that was told on another local day than the message before it, and never over the first message of a Thread
//! nor between two messages of one day. No agent runs: the Thread is told by hand, and a night is the window's motion clock.

use super::message_time::{Boxes, at, boxes, live_thread_saying, pass, said, tell, user};
use super::*;

/// The names of what is drawn that begin with `start`.
fn named(found: &Boxes, start: &str) -> Vec<String> {
    found.keys().filter(|name| name.starts_with(start)).cloned().collect()
}

const DAY_MS: u64 = 25 * 3_600 * 1_000;

#[gpui_kit::test]
fn the_first_message_after_a_night_has_the_line_of_its_day_over_it_and_the_first_message_of_the_thread_has_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = live_thread_saying(cx, "It is fixed, and the tests pass.");
    assert!(named(&boxes(cx, handle), "chat-day-line").is_empty(), "no line before the first message, nor between messages of one day");
    // A night goes by with the window open, and the user comes back.
    pass(cx, handle, &view, DAY_MS);
    tell(cx, handle, &terminal, &view, vec![user("and what about the docs?"), said("They are next.")]);
    pass(cx, handle, &view, 1_000);
    let found = boxes(cx, handle);
    assert_eq!(named(&found, "chat-day-line-"), ["chat-day-line-2", "chat-day-line-word-2"], "one line, over the message that began the day: {:?}", found.keys().collect::<Vec<_>>());
    let (line, card) = (at(&found, "chat-day-line-2"), at(&found, "msg-box-2"));
    assert!(line.1 + line.3 <= card.1 + 0.5, "the line is over the message: {line:?} over {card:?}");
    assert!(line.2 > 100.0, "and runs across the column: {line:?}");
    let reply = at(&found, "chat-said-3");
    assert!(reply.1 > card.1, "the answer under it has no line of its own");
    // The next morning is the next line, over the first message of that day only; the first one, which now says `Yesterday`, stays.
    pass(cx, handle, &view, DAY_MS);
    tell(cx, handle, &terminal, &view, vec![user("one more thing"), said("Go on.")]);
    pass(cx, handle, &view, 1_000);
    let found = boxes(cx, handle);
    assert_eq!(
        named(&found, "chat-day-line-"),
        ["chat-day-line-2", "chat-day-line-4", "chat-day-line-word-2", "chat-day-line-word-4"],
        "a line over each message that began a day: {:?}",
        found.keys().collect::<Vec<_>>()
    );
}

#[gpui_kit::test]
fn a_thread_that_stays_in_one_day_has_no_line_however_long_it_goes_on(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = live_thread_saying(cx, "It is fixed, and the tests pass.");
    for round in 0..3 {
        pass(cx, handle, &view, 20 * 60 * 1_000);
        tell(cx, handle, &terminal, &view, vec![user(&format!("question {round}")), said(&format!("answer {round}"))]);
    }
    pass(cx, handle, &view, 1_000);
    assert!(named(&boxes(cx, handle), "chat-day-line").is_empty(), "an hour of talk is one day: {:?}", boxes(cx, handle).keys().collect::<Vec<_>>());
}
