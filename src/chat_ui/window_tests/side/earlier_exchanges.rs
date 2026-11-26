//! The card of a side that is asked for again lists what was asked and answered before (b2432): the newest five, oldest first, each a dim line over the new rows that a press
//! opens to its answer. The Thread keeps them while it is open and no longer, and only those that were answered whole. No agent runs: the side is told by hand.

use super::asking_states::{QUESTION, ask, names, press_named, up, works};
use super::*;

const ANSWER: &str = "src/main.rs starts it.";

/// A question asked of the side that is up, and answered whole by its program.
fn answered(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, standing: &Rc<RefCell<Standing>>, question: &str, answer: &str) {
    ask(cx, handle, view, question);
    side_hears(cx, standing, vec![message(question), Event::Started, Event::Said { text: answer.into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }]);
    drawn(cx, handle, view, 860.0, 700.0);
}

/// The card put away with Escape, which ends it where no answer is on its way, and asked for again as the key does it, with its program up.
fn closed_and_asked_again(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, standing: &Rc<RefCell<Standing>>, session: &str) -> Boxes {
    press(cx, handle, "escape");
    assert!(!cx.update(|cx| view.read(cx).side_is_open()), "the card ended: nothing was on its way");
    assert!(open(cx, handle, view), "and the Thread may be asked on the side again");
    side_hears(cx, standing, hello(session));
    drawn(cx, handle, view, 860.0, 700.0)
}

fn remembered(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).side_remembers())
}

#[gpui_kit::test]
fn a_card_that_is_asked_for_again_lists_the_question_that_was_answered_and_a_press_opens_its_answer(cx: &mut TestAppContext) {
    let (_guard, handle, view, standing, first) = up(cx, 860.0, 700.0);
    assert!(!first.contains_key("chat-side-earlier"), "a Thread that was never asked on the side has nothing to list: {:?}", names(&first));
    answered(cx, handle, &view, &standing, QUESTION, ANSWER);
    let boxes = closed_and_asked_again(cx, handle, &view, &standing, "s3");
    assert_eq!(remembered(cx, &view), [QUESTION], "the Thread remembered the question when the card ended");
    for name in ["chat-side-earlier", "chat-side-earlier-0"] {
        assert!(boxes.contains_key(name), "{name} is drawn in the card that came back: {:?}", names(&boxes));
    }
    assert!(!boxes.contains_key("chat-side-earlier-0-answer"), "the answer is shut: {:?}", names(&boxes));
    let (card, head, block, field) = (boxes["chat-side-card"], boxes["chat-side-head"], boxes["chat-side-earlier"], boxes["chat-side-field"]);
    assert!(block.1 >= head.1 + head.3 - 0.5, "the block is under the head: {block:?} under {head:?}");
    assert!(block.1 + block.3 <= field.1 + 0.5, "and over the field: {block:?} over {field:?}");
    assert!(block.0 >= card.0 - 0.5 && block.0 + block.2 <= card.0 + card.2 + 0.5, "and inside the card: {block:?} in {card:?}");
    // A press on the line opens the answer under it, and a second press shuts it.
    press_named(cx, handle, "chat-side-earlier-0");
    let opened = drawn(cx, handle, &view, 860.0, 700.0);
    let (line, answer) = (opened["chat-side-earlier-0"], opened.get("chat-side-earlier-0-answer").copied().unwrap_or_else(|| panic!("the answer opens: {:?}", names(&opened))));
    assert!(answer.1 >= line.1 + line.3 - 0.5, "the answer is under its line: {answer:?} under {line:?}");
    press_named(cx, handle, "chat-side-earlier-0");
    assert!(!drawn(cx, handle, &view, 860.0, 700.0).contains_key("chat-side-earlier-0-answer"), "the second press shuts it");
}

#[gpui_kit::test]
fn the_earlier_lines_stand_over_the_rows_of_the_new_question_and_the_field_is_under_both(cx: &mut TestAppContext) {
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    answered(cx, handle, &view, &standing, QUESTION, ANSWER);
    closed_and_asked_again(cx, handle, &view, &standing, "s3");
    answered(cx, handle, &view, &standing, "and where does it end?", "In the same file.");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    let (block, rows, field) = (boxes["chat-side-earlier"], boxes["chat-side-answer"], boxes["chat-side-field"]);
    assert!(rows.1 >= block.1 + block.3 - 0.5, "the rows of the new question are under the block: {rows:?} under {block:?}");
    assert!(rows.1 + rows.3 <= field.1 + 0.5, "and over the field: {rows:?} over {field:?}");
    assert!(boxes.keys().any(|name| name.starts_with("chat-said-")), "the new answer is in the rows: {:?}", names(&boxes));
    assert!(boxes.contains_key("chat-side-earlier-0") && !boxes.contains_key("chat-side-earlier-1"), "and the new question is not an earlier line while its card is open: {:?}", names(&boxes));
}

#[gpui_kit::test]
fn only_the_newest_five_are_kept_and_they_are_listed_oldest_first(cx: &mut TestAppContext) {
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    for n in 1..=4 {
        answered(cx, handle, &view, &standing, &format!("question {n}"), &format!("answer {n}"));
    }
    closed_and_asked_again(cx, handle, &view, &standing, "s3");
    for n in 5..=7 {
        answered(cx, handle, &view, &standing, &format!("question {n}"), &format!("answer {n}"));
    }
    let boxes = closed_and_asked_again(cx, handle, &view, &standing, "s4");
    assert_eq!(remembered(cx, &view), ["question 3", "question 4", "question 5", "question 6", "question 7"], "the two oldest went");
    let lines: Vec<_> = (0..5).map(|n| boxes.get(&format!("chat-side-earlier-{n}")).copied().unwrap_or_else(|| panic!("line {n} is drawn: {:?}", names(&boxes)))).collect();
    assert!(!boxes.contains_key("chat-side-earlier-5"), "never more than five: {:?}", names(&boxes));
    for pair in lines.windows(2) {
        assert!(pair[1].1 >= pair[0].1 + pair[0].3 - 0.5, "oldest first, each under the one before it: {pair:?}");
    }
}

#[gpui_kit::test]
fn a_question_whose_answer_was_not_over_when_the_side_ended_is_not_kept(cx: &mut TestAppContext) {
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    answered(cx, handle, &view, &standing, QUESTION, ANSWER);
    ask(cx, handle, &view, "and where does it end?");
    side_hears(cx, &standing, works("and where does it end?"));
    side_hears(cx, &standing, vec![Event::Said { text: "In the sam".into(), fresh: true }]);
    drawn(cx, handle, &view, 860.0, 700.0);
    cx.update(|cx| view.update(cx, |view, cx| view.end_side(cx)));
    assert_eq!(remembered(cx, &view), [QUESTION], "only the question that was answered is kept");
}

#[gpui_kit::test]
fn a_side_that_failed_after_an_answer_hands_it_to_the_card_that_replaces_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    answered(cx, handle, &view, &standing, QUESTION, ANSWER);
    ask(cx, handle, &view, "and where does it end?");
    side_hears(cx, &standing, works("and where does it end?"));
    side_hears(cx, &standing, vec![Event::Note { text: "the program stopped".into(), bad: true }, Event::Over]);
    let failed = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(failed.contains_key("chat-side-retry") && !failed.contains_key("chat-side-earlier"), "a card that says why its side failed lists nothing: {:?}", names(&failed));
    press_named(cx, handle, "chat-side-retry");
    let again = drawn(cx, handle, &view, 860.0, 700.0);
    assert_eq!(remembered(cx, &view), [QUESTION], "the answer that came before the failure is kept, and the question that failed is not");
    assert!(again.contains_key("chat-side-earlier-0") && !again.contains_key("chat-side-earlier-1"), "the card of the new side lists it: {:?}", names(&again));
}
