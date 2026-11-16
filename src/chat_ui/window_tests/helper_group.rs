//! b2057 in a window: the helpers that an agent started stand in ONE card where it started them (`helper_group`),
//! drawn on the Thread's one card (`thread_card`): from three helpers on, a head that says `Started 3 helpers` while one works and `Ran 3 helpers`
//! when none does, with `1 failed` at once, a row for each, `Stop all` and then `Confirm`, and the done ones folded where there are many; one or two
//! helpers stay the plain rows that they were. What the words are, as data, is in `tests/helper_group.rs`. No agent runs: the Thread is told by hand.

use super::live_waits::{Boxes, drawn, hear};
use super::mentions_and_drafts::click_on;
use super::*;
use crate::chat::Event;

fn at_send() -> Vec<Event> {
    vec![Event::User { text: "split the work".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }]
}

/// A call that starts a helper, as the agent tells it.
fn begins(id: &str, title: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: "subagent".into(), parent: None, agent: Some("explore".into()), args: None }
}

/// The end of a call, well or not.
fn ends(id: &str, title: &str, ok: bool) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok, details: Vec::new(), stopped: false }
}

/// A Thread with `count` helpers at work, called `Helper 1`, `Helper 2` and so on.
fn with_helpers(count: usize) -> Vec<Event> {
    let mut told = at_send();
    told.extend((1..=count).map(|n| begins(&format!("h{n}"), &format!("Helper {n}"))));
    told
}

/// The name of the card of helpers, if the Thread has one (`chat-helpers-7`): not the names of its parts, which have more after the number.
fn card(boxes: &Boxes) -> Option<&str> {
    boxes.keys().map(String::as_str).find(|name| name.strip_prefix("chat-helpers-").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit())))
}

/// What the head of the card says, from the name that says it (a run of dashes of the probe's slug is one).
fn head(boxes: &Boxes) -> Option<String> {
    boxes.keys().find_map(|name| name.strip_prefix("chat-helpers-says-")).map(|words| words.split('-').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-"))
}

/// The rows of the plain helpers that the Thread draws, which a card takes the place of.
fn plain_rows(boxes: &Boxes) -> usize {
    boxes.keys().filter(|name| name.starts_with("chat-subagent-object-")).count()
}

/// The helpers' rows inside a card.
fn rows_in_card(boxes: &Boxes) -> usize {
    boxes.keys().filter(|name| name.starts_with("chat-helper-row-")).count()
}

/// What the Thread draws of helpers, for the message of a failure.
fn helper_names(boxes: &Boxes) -> Vec<&str> {
    boxes.keys().map(String::as_str).filter(|name| name.starts_with("chat-helper") || name.starts_with("chat-subagent-object")).collect()
}

#[gpui_kit::test]
fn three_helpers_are_one_card_where_the_first_began_and_no_longer_three_rows(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_helpers(3));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(card(&boxes).is_some(), "one card for the three: {:?}", helper_names(&boxes));
    assert_eq!(plain_rows(&boxes), 0, "and none of the rows that were: {:?}", helper_names(&boxes));
    assert_eq!(rows_in_card(&boxes), 3, "a row for each helper in the card: {:?}", helper_names(&boxes));
    assert_eq!(head(&boxes).as_deref(), Some("started-3-helpers-3-working"), "the head says `Started` while any works: {:?}", helper_names(&boxes));
    assert!(boxes.keys().any(|name| name.starts_with("chat-helpers-stop-all-")), "Stop all is in the card while a helper works: {:?}", helper_names(&boxes));
}

#[gpui_kit::test]
fn one_or_two_helpers_stay_the_plain_rows_that_they_were(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_helpers(2));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(card(&boxes), None, "two helpers are no card: {:?}", helper_names(&boxes));
    assert_eq!(plain_rows(&boxes), 2, "they are the rows that they were: {:?}", helper_names(&boxes));
}

#[gpui_kit::test]
fn the_third_helper_that_comes_makes_the_two_rows_one_card(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, with_helpers(2));
    drawn(cx, handle, &view, 860.0, 900.0);
    hear(cx, handle, &terminal, &view, vec![begins("h3", "Helper 3")]);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(card(&boxes).is_some() && plain_rows(&boxes) == 0, "the card stands where the first one began: {:?}", helper_names(&boxes));
    assert_eq!(rows_in_card(&boxes), 3, "{:?}", helper_names(&boxes));
}

#[gpui_kit::test]
fn a_failure_shows_in_the_head_at_once_while_the_others_work_and_the_words_turn_to_ran_when_all_have_stopped(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, with_helpers(3));
    drawn(cx, handle, &view, 860.0, 900.0);
    // The names of an earlier frame stay in a window test that draws by itself, so each look at what the card says (and at what it no longer has) is a frame of its own.
    hear(cx, handle, &terminal, &view, vec![ends("h2", "Helper 2", false)]);
    let failing = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(head(&failing).as_deref(), Some("started-3-helpers-1-failed-2-working"), "a failure is said at once and the others are still said to work: {:?}", helper_names(&failing));
    hear(cx, handle, &terminal, &view, vec![ends("h1", "Helper 1", true), ends("h3", "Helper 3", true)]);
    let over = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(head(&over).as_deref(), Some("ran-3-helpers-1-failed"), "when none works the head says what they did: {:?}", helper_names(&over));
    assert!(!over.keys().any(|name| name.starts_with("chat-helpers-stop-all-")), "and there is nothing left to stop: {:?}", helper_names(&over));
}

#[gpui_kit::test]
fn stop_all_asks_once_more_and_the_second_press_is_the_stop(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_helpers(3));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    let stop_all = boxes.keys().find(|name| name.starts_with("chat-helpers-stop-all-")).cloned().expect("Stop all is in the card");
    forget_told();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, &stop_all)).expect("the window is open");
    assert!(said_so().is_empty(), "the first press stops nothing: {:?}", said_so());
    let asked = drawn(cx, handle, &view, 860.0, 900.0);
    let confirm = asked.keys().find(|name| name.starts_with("chat-helpers-stop-confirm-")).cloned().expect("the same place says Confirm now");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, &confirm)).expect("the window is open");
    assert_eq!(said_so(), vec![crate::chat::Input::Cancel], "the second press stops the turn, once");
}

#[gpui_kit::test]
fn many_helpers_fold_the_ones_that_are_done_under_a_row_that_says_how_many(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = with_helpers(6);
    for n in 1..=4 {
        told.push(ends(&format!("h{n}"), &format!("Helper {n}"), true));
    }
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert_eq!(head(&boxes).as_deref(), Some("started-6-helpers-2-working"), "{:?}", helper_names(&boxes));
    assert_eq!(rows_in_card(&boxes), 4, "the two that work and the two that were done last stay in sight: {:?}", helper_names(&boxes));
    assert!(boxes.keys().any(|name| name.starts_with("chat-helpers-more-")), "and the rest are one row that says so: {:?}", helper_names(&boxes));
}

#[gpui_kit::test]
fn the_pile_of_marks_stands_in_the_room_of_the_sign_and_the_title_begins_after_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_helpers(3));
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    // The names of the pile and of the title, not the names of their parts, which have more after the number.
    let placed = |prefix: &str| boxes.iter().find(|(name, _)| name.strip_prefix(prefix).is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()))).map(|(_, placed)| *placed);
    let pile = placed("chat-helpers-pile-").unwrap_or_else(|| panic!("the pile is drawn: {:?}", helper_names(&boxes)));
    let title = placed("chat-helpers-title-").unwrap_or_else(|| panic!("the title is drawn: {:?}", helper_names(&boxes)));
    // Three faces side by side stood out of the room on both sides and lay over the first letter of the title (seen in a picture of the card).
    assert!(pile.2 <= super::super::thread_card::SIGN + 0.5, "the pile is no wider than the room of the sign: {pile:?}");
    assert!(pile.0 + pile.2 <= title.0 + 0.5, "the pile {pile:?} ends before the title {title:?} begins");
}
