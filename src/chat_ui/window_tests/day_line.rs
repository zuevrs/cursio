//! The quiet line of a new day (`t7` of `build98_g2_threads_small_hands`) in a window of GPUI's test context, through the real frame loop: it
//! stands over the first message that was told on another local day than the message before it, and never over the first message of a Thread
//! nor between two messages of one day. No agent runs: the Thread is told by hand, and a night is the window's motion clock. The hour of the day is the
//! test's too (b671): a test that steps the clock starts at 12:00 of a fixed day (`widgets::step_clock_in_test` pins `sessions::wall_now`), and the tests
//! of the line that must come at midnight pin 23:30 themselves, so none of them depends on the hour that the Mac it runs on has.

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

/// What the clock of this place reads for an instant: the seconds since its midnight and the day (days since 1970-01-01).
fn clock_of(at: std::time::SystemTime) -> (u64, i64) {
    let local = at.duration_since(std::time::UNIX_EPOCH).expect("after 1970").as_secs() as i64 + crate::sessions::utc_offset(at);
    (local.rem_euclid(86_400) as u64, local.div_euclid(86_400))
}

/// 23:30 on the fixed day that a test that steps the clock starts in (`step_clock_in_test` begins at its 12:00).
fn half_past_eleven_at_night() -> std::time::SystemTime {
    crate::testkit::sessions::test_noon() + std::time::Duration::from_secs(11 * 3_600 + 30 * 60)
}

#[test]
fn a_test_that_steps_the_clock_starts_at_noon_and_the_wall_is_the_one_it_had_when_the_guard_is_dropped() {
    let before = crate::sessions::wall_now();
    let (wall, moved) = {
        let _clock = crate::widgets::step_clock_in_test();
        (crate::chat_ui::when::wall(), crate::widgets::clock_ms())
    };
    assert_eq!(wall, crate::testkit::sessions::test_noon() + std::time::Duration::from_millis(moved), "the noon of the fixed day, and what this thread's clock was moved by");
    assert_eq!(clock_of(wall).0, 12 * 3_600 + moved / 1_000, "that is 12:00 by the clock of this place");
    let after = crate::sessions::wall_now();
    let apart = after.duration_since(before).unwrap_or_else(|error| error.duration());
    assert!(apart < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "after the guard the clock is the one it was before: {apart:?} apart");
}

#[gpui_kit::test]
fn an_hour_of_talk_from_half_past_eleven_has_the_line_of_the_new_day_over_the_first_message_after_midnight_and_over_no_other(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _wall = crate::testkit::sessions::pin_wall_in_test(half_past_eleven_at_night());
    let (_guard, handle, terminal, view) = live_thread_saying(cx, "It is fixed, and the tests pass.");
    let (second, day) = clock_of(crate::chat_ui::when::wall());
    assert!((23 * 3_600 + 30 * 60..23 * 3_600 + 31 * 60).contains(&second), "the Thread began at 23:30: {second} s into the day {day}");
    for round in 0..3 {
        pass(cx, handle, &view, 20 * 60 * 1_000);
        tell(cx, handle, &terminal, &view, vec![user(&format!("question {round}")), said(&format!("answer {round}"))]);
    }
    pass(cx, handle, &view, 1_000);
    // The questions came at 23:50, 00:10 and 00:30: the line of the new day is over the second one, and the third is in the same day as it.
    let found = boxes(cx, handle);
    assert_eq!(
        named(&found, "chat-day-line-"),
        ["chat-day-line-4", "chat-day-line-word-4"],
        "one line, over the first message after midnight: {:?}",
        found.keys().collect::<Vec<_>>()
    );
    assert_eq!(clock_of(crate::chat_ui::when::wall()).1, day + 1, "the wall is in the next day now");
}
