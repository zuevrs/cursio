//! The time of a message is said ONCE (`build126_menus_and_cards_plain`, t5; the owner asked why the time shows in several places at once while
//! the pointer is on a message). Under an answer it is the buttons' (`msg-time-N`, right after the last button of the strip since R07, b2038, where it was at the far
//! end of it; the strip is under the last answer of
//! a turn that is over and, for an older answer, shows while the pointer is on it); in his own box it is the corner's (`msg-time-N`, beside the copy
//! and take-back buttons). A label over the top edge of either (`chat-time-N`, which a pointer that had rested 300 ms on the message brought) is
//! gone. No agent runs: the Thread is told by hand, and the clock is the window's own motion clock, moved by the test.

use super::message_time::{at, boxes, middle, move_to, pass, said, size_to, tell, user};
use super::*;
use crate::chat::{Event, How};

/// The end of a turn that went well: what stamps an answer for the buttons under it.
fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 1 }
}

/// A Thread past its first moments in which he said a thing and the agent answered it, and the turn is over.
fn finished_thread(cx: &mut TestAppContext, answer: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 1_700.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), said(answer), done()]);
    // The rows that came a moment ago rise into their places.
    pass(cx, handle, &view, 1_000);
    (guard, handle, terminal, view)
}

/// The boxes that say the time of the message at `ix`, by name: the label over it (`chat-time-N`, gone) and the one of its buttons (`msg-time-N`).
fn times_of(found: &Boxes, ix: usize) -> Vec<String> {
    [format!("chat-time-{ix}"), format!("msg-time-{ix}")].into_iter().filter(|name| found.contains_key(name)).collect()
}

#[gpui_kit::test]
fn his_message_says_its_time_once_in_its_corner_after_the_pointer_has_rested_on_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = finished_thread(cx, "It is fixed, and the tests pass.");
    let (x, y) = middle(at(&boxes(cx, handle), "msg-box-0"));
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 400);
    let found = boxes(cx, handle);
    assert_eq!(times_of(&found, 0), ["msg-time-0"], "one time for his message, and it is the corner's: {:?}", found.keys().collect::<Vec<_>>());
    let (time, card) = (at(&found, "msg-time-0"), at(&found, "msg-box-0"));
    assert!(time.1 >= card.1 - 0.5 && time.1 + time.3 <= card.1 + card.3 + 0.5, "it is in the box, with the buttons: {time:?} in {card:?}");
}

#[gpui_kit::test]
fn an_answer_says_its_time_once_by_its_buttons_and_none_stands_over_its_text(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = finished_thread(cx, "It is fixed, and the tests pass.");
    let (x, y) = middle(at(&boxes(cx, handle), "chat-said-1"));
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 400);
    let found = boxes(cx, handle);
    assert_eq!(times_of(&found, 1), ["msg-time-1"], "one time for the answer, and it is the strip's: {:?}", found.keys().collect::<Vec<_>>());
    let (time, strip) = (at(&found, "msg-time-1"), at(&found, "msg-strip-1"));
    // DELETED (rule 8, a gap of the window): the pin that the time stands below the box of the answer's text to the half point. The strip of the buttons begins 4 points inside the last line's box now, in
    // the leading under the glyphs. That no time stands over the text is held by the name above: the one time is the strip's (`msg-time-1`) and the label that lay over the text (`chat-time-1`) is not there.
    assert!(time.0 + time.2 <= strip.0 + strip.2 + 0.5 && time.0 >= strip.0, "in the strip, inside it (right after its last button since R07; it was the far end): {time:?} in {strip:?}");
}

#[gpui_kit::test]
fn the_pointer_resting_on_neither_message_brings_no_second_time_at_any_moment(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = finished_thread(cx, "It is fixed, and the tests pass.");
    for name in ["msg-box-0", "chat-said-1"] {
        let (x, y) = middle(at(&boxes(cx, handle), name));
        move_to(cx, handle, x, y);
        for waited in [0_u64, 299, 1, 700] {
            pass(cx, handle, &view, waited);
            let found = boxes(cx, handle);
            assert!(!found.keys().any(|name| name.starts_with("chat-time-")), "{name} after {waited} ms more: {:?}", found.keys().collect::<Vec<_>>());
        }
    }
}

#[gpui_kit::test]
fn a_message_that_was_in_the_thread_before_the_window_looked_has_no_time_made_up_however_long_the_pointer_rests(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![user("an old question"), said("an old answer"), done()]);
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    for name in ["msg-box-0", "chat-said-1"] {
        let (x, y) = middle(at(&boxes(cx, handle), name));
        move_to(cx, handle, x, y);
        pass(cx, handle, &view, 5_000);
        let found = boxes(cx, handle);
        assert!(!found.keys().any(|name| name.starts_with("msg-time-") || name.starts_with("chat-time-")), "{name}: a time that was never seen is not made up: {:?}", found.keys().collect::<Vec<_>>());
    }
}

/// An answer of fourteen paragraphs: the list holds it as a row for each of its blocks.
fn long_answer() -> String {
    (1..=14).map(|n| format!("Paragraph {n} of the long answer: its words are there so that the answer is cut into rows of the list.")).collect::<Vec<_>>().join("\n\n")
}

#[gpui_kit::test]
fn a_long_answer_that_the_list_holds_as_rows_has_one_time_and_it_is_under_its_last_block(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = finished_thread(cx, &long_answer());
    let first = at(&boxes(cx, handle), "chat-said-1");
    let (x, y) = middle(first);
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 400);
    // The pointer goes on to the next block (its own row of the list): nothing new is said.
    move_to(cx, handle, x, first.1 + first.3 + 30.0);
    pass(cx, handle, &view, 400);
    let found = boxes(cx, handle);
    assert_eq!(times_of(&found, 1), ["msg-time-1"], "one time for the whole answer: {:?}", found.keys().collect::<Vec<_>>());
    let (time, strip) = (at(&found, "msg-time-1"), at(&found, "msg-strip-1"));
    assert!(time.1 >= first.1 + first.3, "under the first block, as the strip is under the last one: {time:?} under {first:?}");
    assert!(time.0 >= strip.0 - 0.5 && time.0 + time.2 <= strip.0 + strip.2 + 0.5, "and in the strip: {time:?} in {strip:?}");
}

#[gpui_kit::test]
fn while_the_turn_goes_on_the_answer_has_no_time_and_his_message_has_its_own(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    // No end of the turn comes: the answer is not over, and what ends a turn is what stamps an answer.
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), said("It is fixed, and the tests pass.")]);
    pass(cx, handle, &view, 1_000);
    let (x, y) = middle(at(&boxes(cx, handle), "chat-said-1"));
    move_to(cx, handle, x, y);
    pass(cx, handle, &view, 400);
    let found = boxes(cx, handle);
    assert_eq!(times_of(&found, 1), Vec::<String>::new(), "nothing says when an answer that is not over began: {:?}", found.keys().collect::<Vec<_>>());
    assert_eq!(times_of(&found, 0), ["msg-time-0"], "his message has the one it was sent at");
}

/// What stands at the far end of the strip under an answer at the widths of a narrow pane: the time is still said once, in the strip, or not at all
/// where the strip has no room for it, and a label over the text never takes its place.
#[gpui_kit::test]
fn an_answer_in_a_narrow_pane_says_its_time_once_in_its_strip_or_not_at_all(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 900.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), said("It is fixed, and the tests pass."), done()]);
    pass(cx, handle, &view, 1_000);
    let mut seen = Vec::new();
    for width in [700.0_f32, 410.0, 300.0] {
        size_to(cx, handle, width, 900.0);
        pass(cx, handle, &view, 600);
        let (x, y) = middle(at(&boxes(cx, handle), "chat-said-1"));
        move_to(cx, handle, x, y);
        pass(cx, handle, &view, 400);
        let found = boxes(cx, handle);
        assert!(!found.keys().any(|name| name.starts_with("chat-time-")), "{width} pt: no label over the text: {:?}", found.keys().collect::<Vec<_>>());
        let time = found.get("msg-time-1").copied();
        seen.push((width, time.is_some(), found.get("msg-strip-1").copied()));
        if let Some(time) = time {
            let strip = at(&found, "msg-strip-1");
            assert!(time.0 >= strip.0 - 0.5 && time.0 + time.2 <= strip.0 + strip.2 + 0.5, "{width} pt: the time is inside the strip: {time:?} in {strip:?}");
            assert!(time.3 <= strip.3 + 0.5, "{width} pt: and on the strip's one line: {time:?} in {strip:?}");
        }
    }
    eprintln!("time of an answer by width (width, shown, strip): {seen:?}");
    assert!(seen.iter().any(|(_, shown, _)| *shown), "at least one of the three widths has room for it: {seen:?}");
}
