//! The panel of a side question of omp (`/btw`, b2395), in a window: typed in a Thread of omp over its own protocol it opens a card in which the question goes to omp
//! (`Input::Btw`) and not to a forked side, the answer is drawn as the log is told it (`Event::BtwTurn`, `BtwDelta`), Stop, a follow-up, a new question and the earlier topics
//! are what the card sends and shows, and nothing of it is the Thread's. The rules of what the card shows are data in `chat_ui/btw_panel/model_tests.rs`; here is what the
//! window does with them. No omp runs: the Thread is told by hand, and what is said to omp is read from what the Thread asked to say.

use super::edit_and_revert::click_named;
use super::side::{Boxes, Standing, drawn, open, thread};
use super::*;
use crate::chat::btw::Status;
use crate::chat::Input;
use std::cell::RefCell;
use std::rc::Rc;

const QUESTION: &str = "which file starts it?";
const IS_OLD: &str = "This omp has no side questions. They came with omp 18.6.3.";

/// A Thread of omp over its own protocol (`--omp-rpc`), asked something and answered, in a window that has a way to start the card of a side.
fn omp_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<Standing>>) {
    let (guard, handle, terminal, view, standing) = thread(cx, true);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.started_as("\"$CURSIO_BIN\" acp --name omp --omp-rpc -- omp");
            terminal.hears(&[Event::Hello { who: "omp".into(), cwd: super::side::work_folder(), ready: true, session: Some("s1".into()) }], cx);
        });
    });
    (guard, handle, terminal, view, standing)
}

fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| write_and_send(view, text, window, cx)).expect("the window is open");
}

fn draft(cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    cx.update(|cx| view.read(cx).draft(cx))
}

fn is_open(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).btw_is_open())
}

/// What omp's side questions have told the Thread, as the program tells it.
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, told: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            cx.notify();
        })
    });
}

fn turn(topic: &str, n: usize, question: &str, answer: &str, status: Status) -> Event {
    Event::BtwTurn { topic: topic.into(), turn: n, question: question.into(), answer: answer.into(), status, why: None, at: Some(10) }
}

/// The questions that the card shows, with their answers and how far each has come.
fn shown(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(String, String, &'static str)> {
    cx.update(|cx| view.read(cx).btw_card_entity().map(|card| card.read(cx).turns_shown(cx)).unwrap_or_default())
}

fn earlier(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(String, &'static str)> {
    cx.update(|cx| view.read(cx).btw_card_entity().map(|card| card.read(cx).earlier_shown(cx)).unwrap_or_default())
}

fn press_named(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, name)).expect("the window is open");
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// Types as the input method would, where the keyboard is, and presses Return.
fn ask(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text(words, window, cx))).expect("the window is open");
    press(cx, handle, "enter");
}

/// The panel is open over a Thread of omp with a question that has been answered in the topic `t1`.
fn answered(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete)]);
    (guard, handle, terminal, view)
}

#[gpui_kit::test]
fn a_typed_btw_in_a_thread_of_omp_opens_the_panel_and_asks_omp_a_side_question_and_not_a_forked_side(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    let had = cx.update(|cx| terminal.read(cx).chat().expect("a conversation").describe());
    forget_told();
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    assert!(is_open(cx, &view), "the panel is open");
    // MENDED to the new fact (b2428): the panel is the Thread's side now, and `side_is_open` says so as it does for the card of a fork; what is not there is that card.
    assert!(cx.update(|cx| view.read(cx).side_phase(cx)).is_none(), "and no card of a forked side");
    let said = said_so();
    assert!(said.contains(&Input::Btw { question: QUESTION.into(), topic: None }), "the question goes to omp, as one that begins a topic: {said:?}");
    assert!(said.contains(&Input::ReadBtw), "the topics that omp keeps are asked for when the panel opens: {said:?}");
    assert!(said.iter().all(|input| !matches!(input, Input::Say { .. })), "nothing is said to the model: {said:?}");
    assert_eq!(draft(cx, &view), "", "the words left the Thread's field, as a message that was sent does");
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().expect("a conversation").describe()), had, "the Thread has neither the question nor the answer");
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")], "the question is on the card from the press");
}

#[gpui_kit::test]
fn a_bare_btw_opens_the_panel_for_a_question_and_the_keyboard_is_in_its_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = omp_thread(cx);
    forget_told();
    send(cx, handle, &view, "/btw");
    assert!(is_open(cx, &view));
    assert!(said_so().iter().all(|input| !matches!(input, Input::Btw { .. })), "nothing was asked: {:?}", said_so());
    // What is typed next is the card's, and Return asks it.
    ask(cx, handle, &view, QUESTION);
    assert_eq!(draft(cx, &view), "", "the Thread's field has none of it");
    assert!(said_so().contains(&Input::Btw { question: QUESTION.into(), topic: None }), "{:?}", said_so());
}

#[gpui_kit::test]
fn the_answer_is_drawn_as_the_log_is_told_it_and_the_button_is_the_stop_until_it_ends(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "", Status::Running)]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")], "omp has the topic and no word of the answer yet");
    hear(cx, &terminal, vec![Event::BtwDelta { topic: "t1".into(), text: "It starts ".into() }, Event::BtwDelta { topic: "t1".into(), text: "in main.rs.".into() }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts in main.rs.".to_string(), "writing")]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("btw-stop") && !boxes.contains_key("btw-send"), "an answer is on its way: the square, not the arrow: {:?}", names(&boxes));
    assert!(boxes.contains_key("btw-question-0") && boxes.contains_key("btw-answer-0"), "{:?}", names(&boxes));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete)]);
    assert_eq!(shown(cx, &view)[0].2, "done");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("btw-send") && !boxes.contains_key("btw-stop"), "the answer is over: the arrow is back: {:?}", names(&boxes));
    assert!(boxes.contains_key("btw-copy") && boxes.contains_key("btw-new"), "and the answer can be copied and another asked: {:?}", names(&boxes));
}

/// The questions of the panel that were told to omp, in order.
fn asked_of_omp() -> Vec<Input> {
    said_so().into_iter().filter(|input| matches!(input, Input::Btw { .. })).collect()
}

/// What the card says under its list of what was typed and did not go.
fn said_under(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).btw_card_entity().and_then(|card| card.read(cx).said_under()))
}

/// A second `/btw` typed while an answer is on its way waits for it (b4311): omp serves a side question in the line of its commands and the panel keeps one topic in view, so the question is
/// not sent at once, the card says in one line that the first is still being answered, and the question is asked, as a topic of its own, when that answer is over. Never twice, and never
/// a second conversation begun under the first.
#[gpui_kit::test]
fn a_second_btw_while_an_answer_is_on_its_way_waits_for_it_and_is_asked_when_it_is_over(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts ", Status::Running)]);
    forget_told();
    send(cx, handle, &view, "/btw and the other one?");
    assert!(asked_of_omp().is_empty(), "the second question is not sent while the first is being answered: {:?}", said_so());
    assert_eq!(draft(cx, &view), "", "the words left the Thread's field: they are held, not lost");
    assert!(said_under(cx, &view).is_some(), "the card says in a line that the first question is still being answered");
    let now = shown(cx, &view);
    assert_eq!((now.len(), now[0].0.as_str()), (1, QUESTION), "the answer that is on its way stays in view, and no second topic is begun");
    // The log is told more of the answer: still nothing goes.
    hear(cx, &terminal, vec![Event::BtwDelta { topic: "t1".into(), text: "in main.rs.".into() }]);
    assert!(asked_of_omp().is_empty(), "{:?}", said_so());
    assert!(said_under(cx, &view).is_some(), "and the line stays while it waits");
    // The answer is over: the question goes, as one that begins a topic, and the line is gone.
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete)]);
    assert_eq!(asked_of_omp(), [Input::Btw { question: "and the other one?".into(), topic: None }], "it goes once the answer is over, with no topic to go on from");
    assert!(said_under(cx, &view).is_none(), "the line is gone");
    let now = shown(cx, &view);
    assert_eq!((now.len(), now[0].0.as_str()), (1, "and the other one?"), "the question that waited begins a topic of its own and is shown");
    // Once: what the log is told after that does not send it again.
    hear(cx, &terminal, vec![turn("t2", 0, "and the other one?", "", Status::Running)]);
    assert_eq!(asked_of_omp().len(), 1, "{:?}", said_so());
}

/// Questions that wait go one at a time, each when the answer before it is over, in the order they were typed.
#[gpui_kit::test]
fn two_questions_that_wait_go_one_after_the_other_each_when_the_answer_before_it_is_over(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "", Status::Running)]);
    forget_told();
    send(cx, handle, &view, "/btw second?");
    send(cx, handle, &view, "/btw third?");
    assert!(asked_of_omp().is_empty(), "{:?}", said_so());
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "done.", Status::Complete)]);
    assert_eq!(asked_of_omp(), [Input::Btw { question: "second?".into(), topic: None }], "the second goes first, and the answer to it holds the third");
    hear(cx, &terminal, vec![turn("t2", 0, "second?", "", Status::Running)]);
    assert_eq!(asked_of_omp().len(), 1, "{:?}", said_so());
    hear(cx, &terminal, vec![turn("t2", 0, "second?", "done.", Status::Complete)]);
    assert_eq!(asked_of_omp().len(), 2, "{:?}", said_so());
    assert_eq!(asked_of_omp()[1], Input::Btw { question: "third?".into(), topic: None });
}

fn names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-btw") || name.starts_with("btw-")).collect()
}

#[gpui_kit::test]
fn the_square_stops_the_topic_that_is_at_work_once_and_escape_stops_it_and_closes_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts ", Status::Running)]);
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    press_named(cx, handle, "btw-stop");
    assert_eq!(said_so(), [Input::BtwCancel { topic: Some("t1".into()) }], "the stop names the topic that is shown");
    // From the press until the answer is over a second press says nothing more.
    drawn(cx, handle, &view, 860.0, 700.0);
    press_named(cx, handle, "btw-stop");
    assert_eq!(said_so().len(), 1, "asked once: {:?}", said_so());
    // omp ends the answer with what was written, and the arrow is back.
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts ", Status::Cancelled)]);
    assert_eq!(shown(cx, &view)[0].2, "stopped");
    // Another question is at work: Escape stops it and closes the card, and never goes on to the Thread under it.
    ask(cx, handle, &view, "and the tests?");
    hear(cx, &terminal, vec![turn("t1", 1, "and the tests?", "", Status::Running)]);
    forget_told();
    press(cx, handle, "escape");
    assert!(!is_open(cx, &view), "the card is closed");
    assert_eq!(said_so(), [Input::BtwCancel { topic: Some("t1".into()) }], "the answer that was on its way is stopped, for omp would hold up the Thread's next message with it");
}

#[gpui_kit::test]
fn escape_on_a_card_that_is_not_at_work_closes_it_and_stops_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = answered(cx);
    forget_told();
    press(cx, handle, "escape");
    assert!(!is_open(cx, &view));
    assert!(said_so().is_empty(), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_question_written_in_the_card_goes_on_from_the_topic_that_is_shown_and_a_new_question_begins_one(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = answered(cx);
    forget_told();
    ask(cx, handle, &view, "and the tests?");
    assert!(said_so().contains(&Input::Btw { question: "and the tests?".into(), topic: Some("t1".into()) }), "{:?}", said_so());
    let now = shown(cx, &view);
    assert_eq!((now.len(), now[0].0.as_str(), now[1].0.as_str(), now[1].2), (2, QUESTION, "and the tests?", "waiting"), "the topic stays and the new question is under it at once");
    hear(cx, &terminal, vec![turn("t1", 1, "and the tests?", "In tests/.", Status::Complete)]);
    let now = shown(cx, &view);
    assert_eq!((now.len(), now[1].1.as_str(), now[1].2), (2, "In tests/.", "done"), "omp's record is the row now, and the question is not shown twice");
    // `New question`: nothing is shown, and what is written begins a topic.
    drawn(cx, handle, &view, 860.0, 700.0);
    press_named(cx, handle, "btw-new");
    assert!(shown(cx, &view).is_empty());
    forget_told();
    ask(cx, handle, &view, "something else?");
    assert!(said_so().contains(&Input::Btw { question: "something else?".into(), topic: None }), "{:?}", said_so());
}

#[gpui_kit::test]
fn the_topics_before_this_one_are_listed_and_a_press_on_one_shows_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    hear(cx, &terminal, vec![turn("t0", 0, "an old question", "an old answer", Status::Complete), Event::BtwHistory { order: vec!["t0".into()], why: None, lasting: false }]);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete)]);
    assert_eq!(earlier(cx, &view), [("an old question".to_string(), "done")]);
    drawn(cx, handle, &view, 860.0, 700.0);
    press_named(cx, handle, "btw-earlier");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("btw-earlier-0"), "the list is open: {:?}", names(&boxes));
    press_named(cx, handle, "btw-earlier-0");
    assert_eq!(shown(cx, &view), [("an old question".to_string(), "an old answer".to_string(), "done")], "the topic that was pressed is shown");
    assert_eq!(earlier(cx, &view), [(QUESTION.to_string(), "done")], "and the one that was shown is among the earlier ones now");
}

#[gpui_kit::test]
fn a_question_that_omp_did_not_take_says_why_and_try_again_asks_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    // MENDED to the new fact: the refusal that stood here was the old omp's own sentence, which does not last any more as a refusal to try again (the next test); this one is a reason
    // that a second asking may get past.
    hear(cx, &terminal, vec![Event::BtwRefused { topic: None, why: "omp did not take the question: rate limited".into(), lasting: false }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "refused")]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("btw-failed-0") && boxes.contains_key("btw-retry"), "{:?}", names(&boxes));
    forget_told();
    press_named(cx, handle, "btw-retry");
    assert_eq!(said_so(), [Input::Btw { question: QUESTION.into(), topic: None }], "the same question is asked again");
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")], "and is waited for, with the failure gone");
}

/// An omp that was started before it was updated: its answer to `btw` is its word for a command it has not got. The card says so once, offers no `Try again` (the same question
/// asked of that program again is refused the same way), and says what does help (a new Thread); the question goes nowhere but to omp's side question, and never into the Thread. A question
/// that is taken afterwards clears the failure in the same card and its answer is drawn: a new Thread, on the omp that is installed now, is a program that takes it (its card is a card like this one).
#[gpui_kit::test]
fn an_omp_that_has_no_side_questions_says_so_with_no_try_again_and_the_question_never_goes_to_the_thread(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    let had = cx.update(|cx| terminal.read(cx).chat().expect("a conversation").describe());
    forget_told();
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![Event::BtwRefused { topic: None, why: IS_OLD.into(), lasting: true }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "unavailable")]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("btw-failed-0") && boxes.contains_key("btw-new-thread-way"), "the sentence and the way that helps are drawn: {:?}", names(&boxes));
    assert!(!boxes.contains_key("btw-retry"), "no Try again: it would be refused the same way, again and again: {:?}", names(&boxes));
    assert!(boxes.contains_key("btw-send") && !boxes.contains_key("btw-stop"), "nothing is at work: the field takes another question: {:?}", names(&boxes));
    let said = said_so();
    assert!(said.contains(&Input::Btw { question: QUESTION.into(), topic: None }), "the question went to omp's side question: {said:?}");
    assert!(said.iter().all(|input| !matches!(input, Input::Say { .. })), "and to nothing else: no word is said to the model: {said:?}");
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().expect("a conversation").describe()), had, "the Thread has neither the question nor the refusal");
    assert_eq!(draft(cx, &view), "", "and its field has none of it");
    // A program that takes the question (a new Thread on the omp that is installed now; the same Thread hears a turn here, in its place): the failure goes and the answer is drawn.
    forget_told();
    ask(cx, handle, &view, QUESTION);
    assert_eq!(said_so(), [Input::Btw { question: QUESTION.into(), topic: None }], "the second question goes the same way, once");
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")], "the failure is gone and the answer is waited for");
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete)]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts in main.rs.".to_string(), "done")]);
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().expect("a conversation").describe()), had, "the Thread still has neither the question nor the answer");
}

#[gpui_kit::test]
fn copy_puts_the_answer_on_the_clipboard_and_add_to_the_thread_quotes_it_into_the_threads_field_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = answered(cx);
    drawn(cx, handle, &view, 860.0, 700.0);
    press_named(cx, handle, "btw-copy");
    assert_eq!(cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).as_deref(), Some("It starts in main.rs."));
    forget_told();
    press_named(cx, handle, "btw-add");
    assert_eq!(draft(cx, &view), crate::chat_msgs::quote("It starts in main.rs."), "the answer is a draft that the person edits");
    assert!(said_so().is_empty(), "the button sends nothing: {:?}", said_so());
    assert!(is_open(cx, &view), "and the card stays");
}

/// The chips of `names` that are not where they were, one line each: a chip that is not drawn in both frames is one of them. The layout rounds to half a point and the probe to a whole one.
fn moved(before: &Boxes, after: &Boxes, names: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter_map(|name| match (before.get(*name), after.get(*name)) {
            (Some(was), Some(now)) if [was.0 - now.0, was.1 - now.1, was.2 - now.2, was.3 - now.3].iter().all(|gap| gap.abs() <= 1.5) => None,
            (was, now) => Some(format!("{name} was {was:?} and is {now:?}")),
        })
        .collect()
}

#[gpui_kit::test]
fn the_copy_chip_keeps_its_box_when_it_says_copied_and_so_do_the_chips_beside_it(cx: &mut TestAppContext) {
    // The chips under an answer stand in one row, and a `Copy` that became `Copied` in a box of its own width pushed `Add to the Thread` along. What is read is where each chip was drawn, by its
    // name; no size, colour, word or gap is pinned.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = answered(cx);
    let chips = ["btw-new", "btw-copy", "btw-add"];
    let rest = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(chips.iter().all(|chip| rest.contains_key(*chip)), "the answer has its three chips under it: {:?}", names(&rest));
    press_named(cx, handle, "btw-copy");
    assert_eq!(cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())).as_deref(), Some("It starts in main.rs."), "the press copied, so the chip is on its other word");
    let copied = drawn(cx, handle, &view, 860.0, 700.0);
    let gone = moved(&rest, &copied, &chips);
    assert!(gone.is_empty(), "no chip under the answer moves when the Copy chip says Copied:\n{}", gone.join("\n"));
}

#[gpui_kit::test]
fn side_in_a_thread_of_omp_is_the_panel_too_and_nothing_is_forked_or_copied_for_it(cx: &mut TestAppContext) {
    // MENDED to the new fact (b2428): `/side` kept the card of a fork in omp's Thread (a copy of the session's file, a second program), and a `/btw` over it put that card out of sight.
    // omp answers a side question itself, so `/side`, `/btw` and the key are the one panel and there is no card of a fork to put out of sight (`side/omp_side.rs` has the fork
    // card that is open when the Thread's agent turns out to be omp).
    let (_guard, handle, terminal, view, standing) = omp_thread(cx);
    forget_told();
    send(cx, handle, &view, "/side which file starts it?");
    assert!(is_open(cx, &view), "`/side` is the panel");
    assert!(cx.update(|cx| view.read(cx).side_phase(cx)).is_none(), "and no card of a fork");
    // MENDED to the new fact (b4311): a `/btw` typed while an answer is on its way waits for it (`a_second_btw_while_an_answer_is_on_its_way_waits_for_it_and_is_asked_when_it_is_over`), so
    // the answer to the first is over before the other is typed; this test is about the panel being the one door of both words, and no longer sends the second under a running answer.
    hear(cx, &terminal, vec![turn("t1", 0, "which file starts it?", "It starts in main.rs.", Status::Complete)]);
    send(cx, handle, &view, "/btw and the other one?");
    assert!(is_open(cx, &view));
    let asked: Vec<(String, Option<String>)> = said_so().into_iter().filter_map(|input| if let Input::Btw { question, topic } = input { Some((question, topic)) } else { None }).collect();
    assert_eq!(asked, [("which file starts it?".to_string(), None), ("and the other one?".to_string(), None)], "each is a question of the panel that begins a topic");
    // The key that asks on the side brings the keyboard to the panel that is open and opens no other card.
    assert!(open(cx, handle, &view));
    assert!(is_open(cx, &view) && cx.update(|cx| view.read(cx).side_phase(cx)).is_none());
    assert!(standing.borrow().lines.is_empty(), "no program was started for any of them: {:?}", standing.borrow().lines);
}

#[gpui_kit::test]
fn a_thread_of_omp_that_is_not_ready_says_so_in_one_quiet_line_and_the_words_stay_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    hear(cx, &terminal, vec![Event::Hello { who: "omp".into(), cwd: super::side::work_folder(), ready: false, session: Some("s1".into()) }]);
    forget_told();
    let typed = format!("/btw {QUESTION}");
    send(cx, handle, &view, &typed);
    assert!(!is_open(cx, &view));
    assert!(said_so().is_empty(), "{:?}", said_so());
    assert_eq!(draft(cx, &view), typed, "nothing was done with the words: they stay");
    assert_eq!(cx.update(|cx| quiet_notes(&terminal, cx)).len(), 1, "one quiet line says why");
}

#[gpui_kit::test]
fn a_thread_of_another_agent_has_no_panel_and_its_btw_is_the_card_of_a_side_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _standing) = thread(cx, true);
    forget_told();
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    assert!(!is_open(cx, &view), "no panel in a Thread that is not omp's");
    assert!(cx.update(|cx| view.read(cx).side_is_open()), "the card of a side, as it was");
    assert!(said_so().iter().all(|input| !matches!(input, Input::Btw { .. } | Input::ReadBtw)), "{:?}", said_so());
}

#[gpui_kit::test]
fn a_thread_of_omp_that_was_started_with_no_flag_has_the_panel_too_for_that_is_how_the_window_starts_omp(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    // The line that the window starts omp with names no protocol: `cursio acp` drives omp over its own protocol by default, and the Thread is omp's by its name.
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.started_as("\"$CURSIO_BIN\" acp --name omp -- omp")));
    forget_told();
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    assert!(is_open(cx, &view));
    // MENDED to the new fact (b2428): the panel is the Thread's side now; what is not there is the card of a fork.
    assert!(cx.update(|cx| view.read(cx).side_phase(cx)).is_none());
    assert!(said_so().contains(&Input::Btw { question: QUESTION.into(), topic: None }), "{:?}", said_so());
}

#[gpui_kit::test]
fn the_card_is_drawn_in_a_wide_pane_and_in_a_narrow_one(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs, in `fn main`.", Status::Complete)]);
    let wide = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(wide.contains_key("chat-btw-card") && wide.contains_key("chat-btw-field") && wide.contains_key("chat-btw-title"), "{:?}", names(&wide));
    let narrow = drawn(cx, handle, &view, 400.0, 600.0);
    assert!(narrow.contains_key("chat-btw-card") && narrow.contains_key("chat-btw-field"), "{:?}", names(&narrow));
}

#[gpui_kit::test]
fn a_list_that_fits_in_the_card_is_not_scrolled_and_its_first_row_begins_under_the_head(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    hear(cx, &terminal, vec![turn("t0", 0, "an old question", "an old answer", Status::Complete), Event::BtwHistory { order: vec!["t0".into()], why: None, lasting: false }]);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete)]);
    let under_the_head = |boxes: &Boxes, name: &str| {
        let (head, row) = (boxes["chat-btw-head"], boxes[name]);
        assert!(row.1 >= head.1 + head.3 - 0.5, "{name} begins under the head, and no scroll that has nowhere to go moved it up beneath it: {row:?} against {head:?}");
    };
    under_the_head(&drawn(cx, handle, &view, 860.0, 700.0), "btw-question-0");
    press_named(cx, handle, "btw-earlier");
    under_the_head(&drawn(cx, handle, &view, 860.0, 700.0), "btw-earlier-label");
}

/// A Thread of omp over its own protocol whose link to the session server is down, as a far computer's is when its link drops: what is said to omp goes nowhere.
fn omp_thread_down(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, false, Vec::new());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.started_as("\"$CURSIO_BIN\" acp --name omp --omp-rpc -- omp");
            terminal.hears(&[Event::Hello { who: "omp".into(), cwd: super::side::work_folder(), ready: true, session: Some("s1".into()) }], cx);
        });
    });
    (guard, handle, terminal, view)
}

#[gpui_kit::test]
fn a_question_that_did_not_go_to_omp_because_the_link_is_down_stays_in_the_field_of_the_card_and_is_not_lost(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread_down(cx);
    forget_told();
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    assert!(is_open(cx, &view), "the panel is open, to say what happened");
    assert!(said_so().contains(&Input::Btw { question: QUESTION.into(), topic: None }), "the question was tried: {:?}", said_so());
    assert!(shown(cx, &view).is_empty(), "it did not go: no question is on the card as asked");
    assert_eq!(cx.update(|cx| view.read(cx).btw_card_entity().and_then(|card| card.read(cx).said_under())), Some(NOT_SENT_RECONNECTING.to_string()), "and the card says so");
    assert_eq!(
        cx.update(|cx| view.read(cx).btw_card_entity().map(|card| card.read(cx).field_words(cx))),
        Some(QUESTION.to_string()),
        "the words are in the field of the card, where Return asks them again: the field of the Thread let them go as a message that was sent does"
    );
}

#[gpui_kit::test]
fn a_stop_that_did_not_go_because_the_link_dropped_leaves_the_square_live_and_a_second_press_asks_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread_down(cx);
    // The link is up while the question goes, and drops while the answer is on its way.
    let link = crate::terminal::pretend_link_up();
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts ", Status::Running)]);
    drawn(cx, handle, &view, 860.0, 700.0);
    drop(link);
    forget_told();
    press_named(cx, handle, "btw-stop");
    assert_eq!(said_so(), [Input::BtwCancel { topic: Some("t1".into()) }], "the stop was tried");
    drawn(cx, handle, &view, 860.0, 700.0);
    press_named(cx, handle, "btw-stop");
    assert_eq!(said_so().len(), 2, "the first stop did not go, so the square is the live one still and a second press asks again: {:?}", said_so());
}

/// A question that waited for an answer and found the link down when the answer was over (b4311), while the person had typed other words in the field of the card: the question cannot go back
/// under their words, and it is not let go of with only `not sent` (b4849): the line under the list names it, and the words they typed are as they were.
#[gpui_kit::test]
fn a_held_question_that_did_not_go_with_other_words_in_the_field_is_named_under_the_list_and_those_words_are_kept(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread_down(cx);
    let link = crate::terminal::pretend_link_up();
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts ", Status::Running)]);
    send(cx, handle, &view, "/btw and the other one?");
    assert!(said_under(cx, &view).is_some_and(|line| line.contains("still being answered")), "it waits: {:?}", said_under(cx, &view));
    // The link drops, and the person types something else in the field of the card while the answer goes on.
    drop(link);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("a different thing", window, cx))).expect("the window is open");
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete)]);
    let line = said_under(cx, &view).expect("the card says what did not go");
    assert!(line.starts_with(NOT_SENT_RECONNECTING), "it begins with why: {line}");
    assert!(line.contains("and the other one?"), "and names the question that did not go: {line}");
    assert_eq!(
        cx.update(|cx| view.read(cx).btw_card_entity().map(|card| card.read(cx).field_words(cx))),
        Some("a different thing".to_string()),
        "the words that were typed meanwhile are the person's and stay"
    );
}

/// A `/btw` typed in the Thread's own field while the link is down, when the field of the card already holds a question that did not go: the new one cannot go and cannot go back under it, so it is not
/// let go of. The Thread's own field keeps it, as where omp cannot be asked yet, and the words that were in the field of the card are as they were.
#[gpui_kit::test]
fn a_btw_that_did_not_go_while_the_field_of_the_card_holds_one_that_did_not_stays_in_the_field_of_the_thread_and_the_first_is_not_written_over(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread_down(cx);
    forget_told();
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    assert_eq!(cx.update(|cx| view.read(cx).btw_card_entity().map(|card| card.read(cx).field_words(cx))), Some(QUESTION.to_string()), "the first did not go: its words are in the field of the card");
    assert_eq!(draft(cx, &view), "", "and the field of the Thread let them go, as it does a message that was sent");
    send(cx, handle, &view, "/btw and the other one?");
    assert_eq!(draft(cx, &view), "/btw and the other one?", "nothing was done with the second: it stays in the field of the Thread, where Return asks it again");
    assert_eq!(said_under(cx, &view), Some(NOT_SENT_RECONNECTING.to_string()), "and the card says why under its list");
    assert_eq!(
        cx.update(|cx| view.read(cx).btw_card_entity().map(|card| card.read(cx).field_words(cx))),
        Some(QUESTION.to_string()),
        "the words that were in the field of the card were written first and are not written over"
    );
    assert!(shown(cx, &view).is_empty(), "and nothing was asked: {:?}", shown(cx, &view));
    assert_eq!(asked_of_omp().len(), 2, "each was tried once and neither was asked again by itself: {:?}", said_so());
}

/// The same while an answer is shown and the person has begun a follow-up of it in the field of the card, and the link dropped meanwhile: the `/btw` stays in the field of the Thread, the follow-up stays in the
/// field of the card, the answer that is shown stays on the card, and when the link is back Return asks the `/btw` once, as a topic of its own.
#[gpui_kit::test]
fn a_btw_that_did_not_go_leaves_the_answer_and_the_follow_up_that_the_person_was_writing_where_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = omp_thread_down(cx);
    let link = crate::terminal::pretend_link_up();
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete)]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("and then?", window, cx))).expect("the window is open");
    drop(link);
    forget_told();
    send(cx, handle, &view, "/btw an unrelated thing");
    assert_eq!(draft(cx, &view), "/btw an unrelated thing", "it could not go: it stays in the field of the Thread");
    assert_eq!(said_under(cx, &view), Some(NOT_SENT_RECONNECTING.to_string()), "and the card says why");
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts in main.rs.".to_string(), "done")], "the answer that was shown is still shown");
    assert_eq!(cx.update(|cx| view.read(cx).btw_card_entity().map(|card| card.read(cx).field_words(cx))), Some("and then?".to_string()), "the follow-up that was being written is as it was");
    // Return in the field of the Thread asks it again, and it goes once, now that the link is back.
    let link = crate::terminal::pretend_link_up();
    forget_told();
    send(cx, handle, &view, "/btw an unrelated thing");
    assert_eq!(asked_of_omp(), [Input::Btw { question: "an unrelated thing".into(), topic: None }], "asked once, as a topic of its own: {:?}", said_so());
    assert_eq!(draft(cx, &view), "", "and the field of the Thread has let go of it");
    drop(link);
}

/// What the pane hears from its session server besides the Thread's own words: the link breaking and being mended.
fn link(cx: &mut TestAppContext, terminal: &Entity<Terminal>, news: Vec<crate::session::Incoming>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_server_in_test(news, cx)));
    cx.run_until_parked();
}

/// What the program tells a window that asks for the Thread again (`window_resend`) before the Thread's rows: the log is made again and the agent says who it is. Nothing of omp's side questions is in it.
fn told_again() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: "omp".into(), cwd: super::side::work_folder(), ready: true, session: Some("s1".into()) }]
}

/// How many times the card asked omp for the topics it keeps since the told inputs were last forgotten.
fn topics_asked() -> usize {
    said_so().iter().filter(|input| **input == Input::ReadBtw).count()
}

/// The link to the Thread's Computer breaks while an answer is being written, omp ends the answer while nobody hears it, and the link is mended. The program tells the Thread again (`Reset` and
/// `Hello`) and says nothing of side questions, which omp keeps, so the card that is open asks omp for its topics once more, and what omp lists settles the answer that the card still showed as at
/// work: the words are whole, the arrow is back in place of the square, and the Thread has no part of it.
#[gpui_kit::test]
fn an_answer_that_ended_while_the_link_was_down_is_settled_by_the_topics_omp_lists_when_the_thread_is_told_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts ", Status::Running)]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts ".to_string(), "writing")]);
    link(cx, &terminal, vec![crate::session::Incoming::Reconnecting]);
    // The rest of the answer and its end are told to nobody. The link is mended and the program tells the Thread again.
    link(cx, &terminal, vec![crate::session::Incoming::Reconnected]);
    forget_told();
    hear(cx, &terminal, told_again());
    assert_eq!(topics_asked(), 1, "the card asks omp for its topics, once: {:?}", said_so());
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts ".to_string(), "writing")], "until omp lists them the card shows what it had");
    // omp lists the topic as it stands now: ended.
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete), Event::BtwHistory { order: vec!["t1".into()], why: None, lasting: false }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts in main.rs.".to_string(), "done")]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("btw-send") && !boxes.contains_key("btw-stop"), "the answer is over: the arrow is back: {:?}", names(&boxes));
    assert_eq!(topics_asked(), 1, "omp was not asked a second time for what it listed: {:?}", said_so());
    assert!(said_so().iter().all(|input| !matches!(input, Input::Say { .. })), "and nothing was said to the model: {:?}", said_so());
}

/// A question that went and whose record the window never heard (the link broke before it) is found among the topics that omp lists when the Thread is told again: the card that waited for it shows
/// the answer, and the question is not asked of omp a second time.
#[gpui_kit::test]
fn a_question_whose_record_was_not_heard_is_found_in_the_topics_omp_lists_when_the_thread_is_told_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")]);
    link(cx, &terminal, vec![crate::session::Incoming::Reconnecting]);
    link(cx, &terminal, vec![crate::session::Incoming::Reconnected]);
    forget_told();
    hear(cx, &terminal, told_again());
    assert_eq!(topics_asked(), 1, "{:?}", said_so());
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete), Event::BtwHistory { order: vec!["t1".into()], why: None, lasting: false }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts in main.rs.".to_string(), "done")], "the answer that omp kept is the one the card shows");
    assert!(asked_of_omp().is_empty(), "the question was not sent again: {:?}", said_so());
}

/// A card that opens after the Thread was told again asks for the topics once, as it does when it opens at any time: the telling again that came before it is no reason to ask a second time.
#[gpui_kit::test]
fn a_card_that_opens_after_the_thread_was_told_again_asks_omp_for_its_topics_once(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    hear(cx, &terminal, told_again());
    forget_told();
    send(cx, handle, &view, "/btw");
    assert!(is_open(cx, &view));
    hear(cx, &terminal, vec![Event::BtwHistory { order: Vec::new(), why: None, lasting: false }]);
    assert_eq!(topics_asked(), 1, "{:?}", said_so());
}

/// The words of the card for a question that never reached omp (`btw_panel::model::LOST`).
const LOST: &str = "The connection broke before omp took the question.";

/// The words of the card for a question whose link was lost for good while it waited (`btw_panel::model::GONE`).
const GONE: &str = "The connection was lost before omp answered.";

/// What a program that has no side questions at all says in its list, worded in a language of its own: the window shows it and never compares it, for it goes by the word that the list carries.
const NO_SIDE_QUESTIONS: &str = "Побочных вопросов в этом Треде нет.";

/// The sentence that the card draws in the place of the answer of a question that omp did not take.
fn refusal_said(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).btw_card_entity().and_then(|card| card.read(cx).refusal_said(cx)))
}

/// The link breaks and is mended, the program tells the Thread again, and omp lists its topics: what the card saw of a Thread whose link went while a question waited.
fn mended_and_listed(cx: &mut TestAppContext, terminal: &Entity<Terminal>, topics: Vec<Event>) {
    link(cx, terminal, vec![crate::session::Incoming::Reconnecting]);
    link(cx, terminal, vec![crate::session::Incoming::Reconnected]);
    forget_told();
    hear(cx, terminal, told_again());
    assert_eq!(topics_asked(), 1, "the card asks omp for its topics once the Thread is told again: {:?}", said_so());
    hear(cx, terminal, topics);
}

/// A question that went and was lost to a break of the link before omp read it, so that no record of it ever comes: the card does not wait for ever, and does not guess. It waits through the break
/// (a break alone says nothing), and when the link is mended and omp lists its topics without the question it says that the question did not reach omp and offers `Try again`. Nothing is asked
/// again unless the person presses it, nothing is said to the model, and the Thread has none of it.
#[gpui_kit::test]
fn a_question_lost_to_a_break_before_any_record_is_said_to_be_lost_by_omps_list_and_is_asked_again_only_by_the_person(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")]);
    link(cx, &terminal, vec![crate::session::Incoming::Reconnecting]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")], "a link that is down says nothing of the question: it may only be slow");
    link(cx, &terminal, vec![crate::session::Incoming::Reconnected]);
    forget_told();
    hear(cx, &terminal, told_again());
    assert_eq!(topics_asked(), 1, "{:?}", said_so());
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")], "until omp lists its topics the card knows nothing more");
    let had = cx.update(|cx| terminal.read(cx).chat().expect("a conversation").describe());
    // omp lists the topics it keeps for the session, and the question is not among them.
    hear(cx, &terminal, vec![Event::BtwHistory { order: Vec::new(), why: None, lasting: false }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "refused")], "the question is shown as one that omp did not take");
    assert_eq!(refusal_said(cx, &view).as_deref(), Some(LOST), "and the sentence says that the connection broke before omp took it");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("btw-failed-0") && boxes.contains_key("btw-retry"), "the sentence and Try again are drawn: {:?}", names(&boxes));
    assert!(boxes.contains_key("btw-send") && !boxes.contains_key("btw-stop"), "nothing is at work: the arrow is back and the square is gone: {:?}", names(&boxes));
    assert_eq!(cx.update(|cx| view.read(cx).btw_card_entity().and_then(|card| card.read(cx).said_under())), None, "the failure card says it; the line under the list says nothing more");
    assert!(asked_of_omp().is_empty(), "the card did not ask again for the person: {:?}", said_so());
    assert!(said_so().iter().all(|input| !matches!(input, Input::Say { .. })), "nothing was said to the model: {:?}", said_so());
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().expect("a conversation").describe()), had, "the Thread has neither the question nor the failure");
    assert_eq!(draft(cx, &view), "");
    // Try again is the person's: the same question goes once, as one that begins a topic, and is waited for with the failure gone.
    forget_told();
    press_named(cx, handle, "btw-retry");
    assert_eq!(said_so(), [Input::Btw { question: QUESTION.into(), topic: None }], "the same question is asked again, once");
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")]);
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete)]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts in main.rs.".to_string(), "done")]);
}

/// A follow-up that was lost: the topic it went on from, the answers that topic had and the words that the person typed in the field meanwhile are what they were; the follow-up is the one that
/// failed, and `Try again` asks it of the same topic, whose next question its record is.
#[gpui_kit::test]
fn a_follow_up_lost_to_a_break_keeps_its_topic_its_answers_and_the_draft_and_is_asked_again_of_the_same_topic(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = answered(cx);
    forget_told();
    ask(cx, handle, &view, "and the tests?");
    assert!(said_so().contains(&Input::Btw { question: "and the tests?".into(), topic: Some("t1".into()) }), "{:?}", said_so());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("a different thing", window, cx))).expect("the window is open");
    mended_and_listed(cx, &terminal, vec![Event::BtwHistory { order: vec!["t1".into()], why: None, lasting: false }]);
    let now = shown(cx, &view);
    assert_eq!(now.len(), 2, "{now:?}");
    assert_eq!(now[0], (QUESTION.to_string(), "It starts in main.rs.".to_string(), "done"), "the topic's own answer is as it was");
    assert_eq!(now[1], ("and the tests?".to_string(), String::new(), "refused"), "and the follow-up is the one that failed");
    assert_eq!(cx.update(|cx| view.read(cx).btw_card_entity().map(|card| card.read(cx).field_words(cx))), Some("a different thing".to_string()), "the words typed meanwhile are the person's and stay");
    assert!(asked_of_omp().is_empty(), "nothing was asked again: {:?}", said_so());
    drawn(cx, handle, &view, 860.0, 700.0);
    press_named(cx, handle, "btw-retry");
    assert_eq!(asked_of_omp(), [Input::Btw { question: "and the tests?".into(), topic: Some("t1".into()) }], "asked once more, of the topic it was asked of");
    assert_eq!(cx.update(|cx| view.read(cx).btw_card_entity().map(|card| card.read(cx).field_words(cx))), Some("a different thing".to_string()), "and the draft is still there");
    hear(cx, &terminal, vec![turn("t1", 1, "and the tests?", "In tests/.", Status::Complete)]);
    let now = shown(cx, &view);
    assert_eq!((now.len(), now[1].1.as_str(), now[1].2), (2, "In tests/.", "done"), "its record is the topic's next question, shown once");
    assert!(said_so().iter().all(|input| !matches!(input, Input::Say { .. })), "{:?}", said_so());
}

/// A slow answer is not a lost one: however long it takes, and whoever asks for the Thread again, a card whose link never broke after its question went does not say the question is lost. The record
/// comes when omp has the answer to write.
#[gpui_kit::test]
fn a_slow_answer_is_never_taken_for_a_lost_question_whatever_the_wait_and_whoever_asks_for_the_thread_again(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    cx.executor().advance_clock(std::time::Duration::from_secs(30 * 60));
    crate::widgets::advance_clock(std::time::Duration::from_secs(30 * 60));
    cx.run_until_parked();
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")], "half an hour is no word on the question");
    // Another window asked for the Thread again: the card asks omp for its topics, and omp has not begun on the question.
    forget_told();
    hear(cx, &terminal, told_again());
    assert_eq!(topics_asked(), 1, "{:?}", said_so());
    hear(cx, &terminal, vec![Event::BtwHistory { order: Vec::new(), why: None, lasting: false }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")], "no break: a list without the question is an answer that is not begun, and the card goes on waiting");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("btw-stop") && !boxes.contains_key("btw-retry"), "the square is still the one that stops it: {:?}", names(&boxes));
    // The answer comes at last, slowly.
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "", Status::Running)]);
    hear(cx, &terminal, vec![Event::BtwDelta { topic: "t1".into(), text: "It starts ".into() }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts ".to_string(), "writing")]);
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete)]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts in main.rs.".to_string(), "done")]);
    assert!(asked_of_omp().is_empty(), "the question was not asked a second time: {:?}", said_so());
}

/// A question that did reach omp before the link broke is found among the topics that omp lists, and is not called lost, even when omp is still writing its answer; an older topic that omp lists
/// is not taken for it.
#[gpui_kit::test]
fn a_question_omp_has_is_found_by_its_words_in_the_list_after_a_break_and_an_older_topic_is_not_taken_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    mended_and_listed(
        cx,
        &terminal,
        vec![
            turn("t0", 0, "an old question", "an old answer", Status::Complete),
            turn("t1", 0, QUESTION, "It starts ", Status::Running),
            Event::BtwHistory { order: vec!["t1".into(), "t0".into()], why: None, lasting: false },
        ],
    );
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts ".to_string(), "writing")], "the topic with the question's words is the one, and the older one that omp listed first is not");
    assert_eq!(earlier(cx, &view), [("an old question".to_string(), "done")]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("btw-stop") && !boxes.contains_key("btw-failed-0"), "{:?}", names(&boxes));
    assert!(asked_of_omp().is_empty(), "{:?}", said_so());
}

/// A stop that went into the break was heard by nobody, and the card does not keep the quiet square for it: once the Thread is told again and omp lists the answer as still at work, the square
/// is the live one, and the press that asks omp to stop it is the person's. Nothing stops it for them.
#[gpui_kit::test]
fn a_stop_that_went_into_a_break_leaves_the_square_live_again_and_is_asked_once_more_only_by_the_person(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts ", Status::Running)]);
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    press_named(cx, handle, "btw-stop");
    assert_eq!(said_so(), [Input::BtwCancel { topic: Some("t1".into()) }]);
    let quiet = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(quiet.contains_key("btw-stopping-mark") && !quiet.contains_key("btw-stop-mark"), "from the press the square is the quiet one: {:?}", names(&quiet));
    // The link breaks with the stop on its way; omp lists the answer as still at work.
    mended_and_listed(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in ", Status::Running), Event::BtwHistory { order: vec!["t1".into()], why: None, lasting: false }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts in ".to_string(), "writing")]);
    assert!(said_so().iter().all(|input| !matches!(input, Input::BtwCancel { .. })), "nothing stopped it for the person: {:?}", said_so());
    let live = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(live.contains_key("btw-stop-mark") && !live.contains_key("btw-stopping-mark"), "the square is the live one again: {:?}", names(&live));
    forget_told();
    press_named(cx, handle, "btw-stop");
    assert_eq!(said_so(), [Input::BtwCancel { topic: Some("t1".into()) }], "the person's press asks omp to stop it once more");
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in ", Status::Cancelled)]);
    assert_eq!(shown(cx, &view)[0].2, "stopped");
    let over = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(over.contains_key("btw-send") && !over.contains_key("btw-stop"), "{:?}", names(&over));
}

/// The record of the first try that comes after the person asked again is the answer to the question that was asked, and is shown once; the second try's own record is a topic of its own, among
/// the earlier ones.
#[gpui_kit::test]
fn a_stale_record_after_a_retry_is_the_answer_and_is_shown_once(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    mended_and_listed(cx, &terminal, vec![Event::BtwHistory { order: Vec::new(), why: None, lasting: false }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "refused")]);
    drawn(cx, handle, &view, 860.0, 700.0);
    forget_told();
    press_named(cx, handle, "btw-retry");
    assert_eq!(asked_of_omp().len(), 1, "{:?}", said_so());
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete)]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts in main.rs.".to_string(), "done")], "the record that came late is the answer");
    hear(cx, &terminal, vec![turn("t2", 0, QUESTION, "It starts in main.rs.", Status::Complete)]);
    assert_eq!(shown(cx, &view).len(), 1, "and the question is not shown twice");
    assert_eq!(earlier(cx, &view), [(QUESTION.to_string(), "done")], "the other record is a topic among the earlier ones");
    assert_eq!(asked_of_omp().len(), 1, "no third asking: {:?}", said_so());
}

/// What was not asked is not taken: another question, asked after a loss, is not answered by the record of the lost one that comes after it.
#[gpui_kit::test]
fn the_record_of_a_lost_question_that_comes_late_is_not_the_answer_to_another_question(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    mended_and_listed(cx, &terminal, vec![Event::BtwHistory { order: Vec::new(), why: None, lasting: false }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "refused")]);
    forget_told();
    ask(cx, handle, &view, "and the tests?");
    assert_eq!(asked_of_omp(), [Input::Btw { question: "and the tests?".into(), topic: None }]);
    hear(cx, &terminal, vec![turn("late", 0, QUESTION, "", Status::Running)]);
    assert_eq!(shown(cx, &view), [("and the tests?".to_string(), String::new(), "waiting")], "the lost question's record is not the answer to this one");
    hear(cx, &terminal, vec![turn("t2", 0, "and the tests?", "In tests/.", Status::Complete)]);
    assert_eq!(shown(cx, &view), [("and the tests?".to_string(), "In tests/.".to_string(), "done")]);
}

/// A question that was lost, asked again of an omp that has no side questions: the refusal is the one sentence that does not last as a refusal to try again, with the way that helps; the card
/// does not offer `Try again` for it.
#[gpui_kit::test]
fn a_lost_question_asked_again_of_an_omp_with_no_side_questions_says_so_and_offers_a_new_thread(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    mended_and_listed(cx, &terminal, vec![Event::BtwHistory { order: Vec::new(), why: None, lasting: false }]);
    drawn(cx, handle, &view, 860.0, 700.0);
    press_named(cx, handle, "btw-retry");
    hear(cx, &terminal, vec![Event::BtwRefused { topic: None, why: IS_OLD.into(), lasting: true }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "unavailable")]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("btw-failed-0") && boxes.contains_key("btw-new-thread-way") && !boxes.contains_key("btw-retry"), "{:?}", names(&boxes));
    assert!(said_so().iter().all(|input| !matches!(input, Input::Say { .. })), "{:?}", said_so());
}

/// A question that waited behind an answer (b4311) and was lost to a break goes on its way when the first is settled by the list; the card names the question that was lost in the line under
/// its list, so that it is not let go of unseen, and the one that goes is asked once.
#[gpui_kit::test]
fn a_held_question_goes_when_the_one_before_it_is_lost_and_the_lost_one_is_named_under_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    send(cx, handle, &view, "/btw and the other one?");
    assert!(said_under(cx, &view).is_some_and(|line| line.contains("still being answered")), "it waits: {:?}", said_under(cx, &view));
    mended_and_listed(cx, &terminal, vec![Event::BtwHistory { order: Vec::new(), why: None, lasting: false }]);
    assert_eq!(asked_of_omp(), [Input::Btw { question: "and the other one?".into(), topic: None }], "the question that waited goes, once: {:?}", said_so());
    assert_eq!(shown(cx, &view), [("and the other one?".to_string(), String::new(), "waiting")]);
    let line = said_under(cx, &view).expect("the card says what was lost");
    assert!(line.starts_with(LOST.trim_end_matches('.')), "it begins with why: {line}");
    assert!(line.contains(QUESTION), "and names the question that was lost: {line}");
    assert!(said_so().iter().all(|input| !matches!(input, Input::Say { .. })), "{:?}", said_so());
}

/// A question whose refusal went into a break, asked of a Thread whose program has no side questions at all: no refusal ever comes, for the program never heard the question, and the list that it gives
/// once the Thread is told again says it by a word of its own. The card ends the wait with the program's sentence as one that lasts: no Try again, the way that helps, nothing asked again and nothing
/// said to the model. A list that was told before the question went (the card asked for it when it opened) is not that word.
#[gpui_kit::test]
fn a_question_whose_refusal_went_into_a_break_is_ended_by_the_list_of_a_program_with_no_side_questions_and_an_older_list_is_not_its_word(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, "/btw");
    assert!(is_open(cx, &view));
    hear(cx, &terminal, vec![Event::BtwHistory { order: Vec::new(), why: Some(NO_SIDE_QUESTIONS.into()), lasting: true }]);
    ask(cx, handle, &view, QUESTION);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")], "the list that was told before the question went is no word on it");
    mended_and_listed(cx, &terminal, vec![Event::BtwHistory { order: Vec::new(), why: Some(NO_SIDE_QUESTIONS.into()), lasting: true }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "unavailable")], "the list that is told after it ends the wait, for good");
    assert_eq!(refusal_said(cx, &view).as_deref(), Some(NO_SIDE_QUESTIONS), "with the program's own sentence, as it was told");
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("btw-failed-0") && boxes.contains_key("btw-new-thread-way") && !boxes.contains_key("btw-retry"), "{:?}", names(&boxes));
    assert!(boxes.contains_key("btw-send") && !boxes.contains_key("btw-stop"), "nothing is at work: the arrow is back: {:?}", names(&boxes));
    assert!(asked_of_omp().is_empty(), "nothing was asked again: {:?}", said_so());
    assert!(said_so().iter().all(|input| !matches!(input, Input::Say { .. })), "nothing was said to the model: {:?}", said_so());
}

/// The link to the Thread's Computer is lost for good while a question waits: nothing will come to the card for it, so the wait ends with the words of a connection that was lost (a break alone, while
/// the link is picked up again, still says nothing). Nothing is asked again and nothing is said to the model; Try again is the person's. When the Thread is back and omp has the question after all,
/// its record takes the failure back and is the answer, shown once, with no question asked a second time.
#[gpui_kit::test]
fn a_link_that_is_lost_for_good_ends_the_wait_of_a_question_and_the_record_that_comes_with_the_thread_takes_the_word_back(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _standing) = omp_thread(cx);
    send(cx, handle, &view, &format!("/btw {QUESTION}"));
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")]);
    link(cx, &terminal, vec![crate::session::Incoming::Reconnecting]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "waiting")], "a link that is picked up again says nothing of the question");
    link(cx, &terminal, vec![crate::session::Incoming::Lost]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), String::new(), "refused")], "the link is lost for good: no record will come, and the wait is over");
    assert_eq!(refusal_said(cx, &view).as_deref(), Some(GONE));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.contains_key("btw-failed-0") && boxes.contains_key("btw-retry"), "the sentence and Try again are drawn: {:?}", names(&boxes));
    assert!(boxes.contains_key("btw-send") && !boxes.contains_key("btw-stop"), "nothing is at work: the arrow is back: {:?}", names(&boxes));
    // The Thread is back, and omp had the question after all.
    link(cx, &terminal, vec![crate::session::Incoming::Reconnected]);
    forget_told();
    hear(cx, &terminal, told_again());
    assert_eq!(topics_asked(), 1, "the card asks omp for its topics once the Thread is told again: {:?}", said_so());
    hear(cx, &terminal, vec![turn("t1", 0, QUESTION, "It starts in main.rs.", Status::Complete), Event::BtwHistory { order: vec!["t1".into()], why: None, lasting: false }]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts in main.rs.".to_string(), "done")], "the record that omp kept takes the failure back");
    assert!(asked_of_omp().is_empty(), "the question was not asked again: {:?}", said_so());
    assert!(said_so().iter().all(|input| !matches!(input, Input::Say { .. })), "nothing was said to the model: {:?}", said_so());
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("btw-failed-0") && !boxes.contains_key("btw-retry"), "{:?}", names(&boxes));
}

/// A loss of the link that is told after the answer came changes nothing: the answer stays as it is, and no failure is drawn for a question that has its answer.
#[gpui_kit::test]
fn a_loss_of_the_link_that_is_told_after_the_answer_came_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = answered(cx);
    link(cx, &terminal, vec![crate::session::Incoming::Lost]);
    assert_eq!(shown(cx, &view), [(QUESTION.to_string(), "It starts in main.rs.".to_string(), "done")]);
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!boxes.contains_key("btw-failed-0") && !boxes.contains_key("btw-retry"), "{:?}", names(&boxes));
}
