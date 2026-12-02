//! What the card of a side says when it does not go well (`build245_side_ask_states`, s3): a question that fails has the Thread's own error row in the card and
//! its `Try again` asks this side once more; a side that failed has a quiet card inside the card, with `Try again` and the program's words behind `Details`, and
//! the button opens another side in its place with the last question held for it; a side that has no program any more says why in the Thread's own words; a
//! question that has had no word of an answer for a minute says so, with Stop, and goes on waiting. No agent runs: the side is told by hand.

use super::asking_states::{QUESTION, ask, names, press_named, up, works};
use super::*;
use std::time::Duration;

const BAD: &str = "provider said: 503 service unavailable";
const WHY: &str = "Claude did not take `plan` for its `mode`: it cannot be asked on the side, which only reads";

fn field_value(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).side_field(cx).expect("the card has a field").read(cx).value().to_string())
}

fn lines(standing: &Rc<RefCell<Standing>>) -> usize {
    standing.borrow().lines.len()
}

#[gpui_kit::test]
fn a_question_that_ends_in_an_error_has_the_threads_error_row_and_its_try_again_asks_the_side_once_more(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    side_hears(cx, &standing, vec![Event::Note { text: BAD.into(), bad: true }, Event::Done { how: How::Failed, words: BAD.into(), secs: 2 }]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.keys().any(|name| name.starts_with("chat-error-line-")), "the Thread's own line says that the turn failed: {:?}", names(&boxes));
    let retry = boxes.get("chat-retry").copied().unwrap_or_else(|| panic!("`Try again` is on the line: {:?}", names(&boxes)));
    let card = boxes["chat-side-card"];
    assert!(retry.0 >= card.0 && retry.0 + retry.2 <= card.0 + card.2 + 0.5, "inside the card: {retry:?} in {card:?}");
    // The turn is over: the card is not left waiting, and the side is not said to have failed.
    assert!(boxes.contains_key("side-send") && !boxes.contains_key("side-stop") && !boxes.contains_key("chat-side-failed"), "{:?}", names(&boxes));
    assert_eq!(phase(cx, &view).map(|(word, _)| word), Some("ready"));
    // The button says the question again to this side, and to nothing else.
    forget_told();
    press_named(cx, handle, "chat-retry");
    assert_eq!(said_so(), [Input::Say { text: QUESTION.into(), files: Vec::new() }], "the question that failed is asked of the side again");
    // The program takes it up: the card works again, as it does for a question typed in the field.
    side_hears(cx, &standing, vec![message(QUESTION)]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("side-stop") && boxes.contains_key("chat-side-mark"), "the card answers to the second try as to the first: {:?}", names(&boxes));
    // (The line that pinned the words of the field here, `Waiting for the answer…`, is deleted with them: b4647, see `asking_states`.)
}

#[gpui_kit::test]
fn a_side_that_failed_has_a_quiet_card_inside_the_card_with_try_again_under_its_sentence(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, vec![Event::Reset, Event::Note { text: WHY.into(), bad: true }, Event::Over]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    let (card, sentence) = (boxes["chat-side-card"], boxes["chat-side-failed"]);
    let retry = boxes.get("chat-side-retry").copied().unwrap_or_else(|| panic!("`Try again` is in the card: {:?}", names(&boxes)));
    assert!(retry.1 >= sentence.1 + sentence.3 - 0.5, "the button is under the sentence: {retry:?} under {sentence:?}");
    assert!(retry.0 >= card.0 && retry.0 + retry.2 <= card.0 + card.2 + 0.5 && retry.1 + retry.3 <= card.1 + card.3 + 0.5, "and inside the card: {retry:?} in {card:?}");
    assert!(boxes.contains_key("chat-side-close") && !boxes.contains_key("chat-side-field") && !boxes.contains_key("side-send"), "{:?}", names(&boxes));
    assert!(boxes.contains_key("chat-side-details"), "the program's own words are one press away");
    assert_eq!(lines(&standing), 1);
}

#[gpui_kit::test]
fn try_again_on_a_side_that_failed_opens_another_in_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    let had = what_the_thread_has(cx, &terminal);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, vec![Event::Reset, Event::Note { text: WHY.into(), bad: true }, Event::Over]);
    drawn(cx, handle, &view, 860.0, 700.0);
    press_named(cx, handle, "chat-side-retry");
    assert_eq!(lines(&standing), 2, "another side was asked for, with the line of the first");
    assert_eq!(phase(cx, &view), Some(("starting", None)), "it is opening, and not failed");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("chat-side-starting") && !boxes.contains_key("chat-side-failed") && !boxes.contains_key("chat-side-retry"), "{:?}", names(&boxes));
    assert!(!boxes.contains_key("chat-side-note"), "nothing was asked, so nothing waits: {:?}", names(&boxes));
    assert!(cx.update(|cx| view.read(cx).side_is_open()), "and the Thread has one side");
    // It comes up and is asked as any side is.
    side_hears(cx, &standing, hello("s3"));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("side-send") && boxes.contains_key("chat-side-field"), "{:?}", names(&boxes));
    assert_eq!(what_the_thread_has(cx, &terminal), had, "the Thread did not hear of any of it");
}

#[gpui_kit::test]
fn try_again_carries_the_last_question_to_the_new_side_and_it_goes_once_when_the_side_is_up(cx: &mut TestAppContext) {
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    side_hears(cx, &standing, vec![Event::Note { text: WHY.into(), bad: true }, Event::Over]);
    drawn(cx, handle, &view, 860.0, 700.0);
    assert_eq!(phase(cx, &view).map(|(word, _)| word), Some("failed"), "the program is gone with the question unanswered");
    forget_told();
    press_named(cx, handle, "chat-side-retry");
    assert_eq!(lines(&standing), 2);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(said_so().is_empty(), "nothing goes to a side that is not up: {:?}", said_so());
    assert_eq!(field_value(cx, &view), QUESTION, "the question waits in the field of the new card");
    assert!(boxes.contains_key("chat-side-note") && boxes.contains_key("chat-side-starting"), "and the card says that it goes when the side is open: {:?}", names(&boxes));
    side_hears(cx, &standing, hello("s3"));
    assert_eq!(said_so(), [Input::Say { text: QUESTION.into(), files: Vec::new() }], "the question that failed goes, once, to the side that is up");
    assert_eq!(field_value(cx, &view), "");
}

#[gpui_kit::test]
fn try_again_where_the_thread_may_not_have_a_side_keeps_the_card_that_failed_and_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    side_hears(cx, &standing, vec![Event::Reset, Event::Note { text: WHY.into(), bad: true }, Event::Over]);
    drawn(cx, handle, &view, 860.0, 700.0);
    // The Thread's agent says that it cannot fork a session any more: no side can be begun, and the card that failed says so under its sentence.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Forkable { can: false }], cx);
            cx.notify();
        })
    });
    press_named(cx, handle, "chat-side-retry");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert_eq!(lines(&standing), 1, "no other pane was started");
    assert_eq!(phase(cx, &view).map(|(word, _)| word), Some("failed"), "the card is the one that failed");
    assert!(boxes.contains_key("chat-side-failed") && boxes.contains_key("chat-side-retry") && boxes.contains_key("chat-side-note"), "{:?}", names(&boxes));
    assert!(cx.update(|cx| view.read(cx).side_is_open()));
}

#[gpui_kit::test]
fn a_side_whose_program_is_gone_says_it_in_the_threads_words_and_not_that_it_ended_before_it_could_be_asked(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, standing) = thread(cx, true);
    assert!(open(cx, handle, &view));
    // The program ended and said nothing: no note of the engine's is there to be the reason.
    side_hears(cx, &standing, vec![Event::Reset, Event::Over]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    let (word, why) = phase(cx, &view).expect("a card");
    let why = why.expect("a reason");
    assert_eq!(word, "failed");
    assert!(why.ends_with("stopped"), "the band of a Thread that ended says it so: {why}");
    assert!(!why.contains("before it could be asked"), "{why}");
    assert!(boxes.contains_key("chat-side-failed") && boxes.contains_key("chat-side-retry"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn a_question_with_no_word_of_an_answer_for_a_minute_says_so_with_stop_and_goes_on_waiting(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    drawn(cx, handle, &view, 860.0, 700.0);
    crate::widgets::advance_clock(Duration::from_secs(59));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-side-no-answer"), "not before the minute: {:?}", names(&boxes));
    crate::widgets::advance_clock(Duration::from_secs(2));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    let line = boxes.get("chat-side-no-answer").copied().unwrap_or_else(|| panic!("the line that says there is no answer yet: {:?}", names(&boxes)));
    let stop = boxes.get("chat-side-no-answer-stop").copied().unwrap_or_else(|| panic!("with Stop: {:?}", names(&boxes)));
    assert!(!boxes.contains_key("chat-side-live"), "it stands where the working line stood: {:?}", names(&boxes));
    let (answer, field, card) = (boxes["chat-side-answer"], boxes["chat-side-field"], boxes["chat-side-card"]);
    assert!(line.1 >= answer.1 + answer.3 - 1.0 && line.1 + line.3 <= field.1 + 0.5, "under the question and over the field: {line:?}");
    assert!(stop.0 >= line.0 && stop.0 + stop.2 <= line.0 + line.2 + 0.5 && line.0 + line.2 <= card.0 + card.2 + 0.5, "{stop:?} in {line:?} in {card:?}");
    // The side is not said to have failed: it keeps waiting, with the square and the mark.
    assert!(boxes.contains_key("side-stop") && boxes.contains_key("chat-side-mark") && !boxes.contains_key("chat-side-failed"), "{:?}", names(&boxes));
    assert_ne!(phase(cx, &view).map(|(word, _)| word), Some("failed"));
    // The first word of an answer takes the line away and begins a wait of its own.
    side_hears(cx, &standing, vec![Event::Said { text: "src/main.rs".into(), fresh: true }]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-side-no-answer") && !boxes.contains_key("chat-side-live"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn stop_on_the_line_of_no_answer_ends_the_question_as_the_square_does(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    drawn(cx, handle, &view, 860.0, 700.0);
    crate::widgets::advance_clock(Duration::from_secs(61));
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    press_named(cx, handle, "chat-side-no-answer-stop");
    assert_eq!(said_so(), [Input::Cancel], "the question is ended, once");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("chat-side-no-answer") && !boxes.contains_key("chat-side-no-answer-stop"), "from the press the line says that it stops: {:?}", names(&boxes));
    side_hears(cx, &standing, vec![Event::Done { how: How::Stopped, words: String::new(), secs: 61 }]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-side-no-answer") && boxes.contains_key("side-send"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_minute_is_counted_from_the_question_and_begins_again_with_the_next_one(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    drawn(cx, handle, &view, 860.0, 700.0);
    crate::widgets::advance_clock(Duration::from_secs(40));
    drawn(cx, handle, &view, 860.0, 700.0);
    side_hears(cx, &standing, vec![Event::Said { text: "src/main.rs.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 40 }]);
    drawn(cx, handle, &view, 860.0, 700.0);
    // A second question 40 seconds later has a minute of its own: the 80 seconds since the first are not counted against it.
    ask(cx, handle, &view, "and the tests?");
    side_hears(cx, &standing, works("and the tests?"));
    drawn(cx, handle, &view, 860.0, 700.0);
    crate::widgets::advance_clock(Duration::from_secs(40));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("chat-side-no-answer"), "{:?}", names(&boxes));
}
