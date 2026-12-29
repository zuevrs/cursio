//! Grok's question tool against the engine: the agent asks the client with a request of its own (`_x.ai/ask_user_question`, `id` 0 in the wire that was seen), the Thread puts it
//! to the person as ONE card, and what the person says goes back in the shape that Grok reads, tagged by `outcome` (a bare `answers` is refused by its program). Before the card read
//! the request the engine answered it `-32601`, and the agent went on as if nobody had been asked.
//!
//! No Grok runs here: the frame is the one that a real turn sent, and the answers are what its program takes.

use super::dialect_helpers::{say, thread_of};
use super::grok_dialect::{hello, session};
use super::*;
use crate::vendors::VendorId;

const QUESTION: &str = "What would you like to do next?";

/// A Thread of Grok that is up, with a turn at work: the agent has been given a message, and asks.
fn at_work() -> Talk {
    let mut talk = Talk::new(thread_of(VendorId::Grok));
    talk.ev(Ev::Start);
    talk.hears(hello(1));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session()}));
    say(&mut talk, "ask me something");
    talk.heard();
    talk
}

/// The request as a real Grok sends it: `id` 0, the method of its own namespace, the session and the call, the questions and the mode.
fn request(method: &str, id: u64, questions: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {"sessionId": "s1", "toolCallId": "call_1", "questions": questions, "mode": "default"}})
}

/// The question of the wire that was seen, with four options (the first two are the ones that were seen) and `multi` as its `multiSelect`.
fn next_steps(multi: Value) -> Value {
    json!([{
        "question": QUESTION,
        "options": [
            {"label": "Start a new task (Recommended)", "description": "Begin something from scratch"},
            {"label": "Explore the workspace", "description": "Look around the files first"},
            {"label": "Review recent changes", "description": "Read what changed"},
            {"label": "Nothing for now", "description": "End here"},
        ],
        "multiSelect": multi,
    }])
}

/// The cards that a window was told of: the id, the question, the shape and the words of the offers of each.
fn cards(told: &[chat::Event]) -> Vec<(u64, String, chat::Shape, Vec<String>)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Ask { id, title, shape, offers, .. } => Some((*id, title.clone(), shape.clone(), offers.clone())),
            _ => None,
        })
        .collect()
}

/// The one card that a window was told of.
fn the_card(told: &[chat::Event]) -> (u64, String, chat::Shape, Vec<String>) {
    let mut cards = cards(told);
    assert_eq!(cards.len(), 1, "ONE card for the request: {told:?}");
    cards.pop().unwrap()
}

/// What the agent was answered for its request `id`: the `result` of the line that answers it, or none while it is not answered.
fn answer_to(talk: &Talk, id: u64) -> Option<Value> {
    talk.sent.iter().find(|line| line["id"] == id && line.get("method").is_none()).map(|line| line.get("result").cloned().unwrap_or_else(|| line["error"].clone()))
}

#[test]
fn a_question_of_grok_is_one_card_with_its_options_the_words_of_each_and_a_line_of_the_persons_own() {
    let mut talk = at_work();
    talk.hears(request("_x.ai/ask_user_question", 0, next_steps(Value::Null)));
    let told = talk.heard();
    let (_, title, shape, offers) = the_card(&told);
    assert!(title.contains(QUESTION), "the card asks what Grok asked: {title}");
    assert_eq!(offers, ["Start a new task (Recommended)", "Explore the workspace", "Review recent changes", "Nothing for now"]);
    assert_eq!(shape.notes, ["Begin something from scratch", "Look around the files first", "Read what changed", "End here"], "the words that go with each option");
    assert_eq!(shape.free.as_deref(), Some("Other"), "a line for words of the person's own");
    assert!(!shape.multi, "`multiSelect` that is null is a choice of one");
    assert_eq!(shape.step, None, "one question is one card with no pager");
    assert_eq!(answer_to(&talk, 0), None, "the agent is not answered before the person has said");
    assert_eq!(talk.engine.asks.len(), 1);
}

#[test]
fn a_pick_goes_back_as_the_label_of_the_option_in_the_shape_that_grok_reads() {
    let mut talk = at_work();
    talk.hears(request("_x.ai/ask_user_question", 0, next_steps(Value::Null)));
    let (ask, ..) = the_card(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    assert_eq!(answer_to(&talk, 0), Some(json!({"outcome": "accepted", "answers": {QUESTION: "Explore the workspace"}})));
    assert!(talk.asks_is_empty());
    // A question that says `multiSelect: false` is the same.
    talk.hears(request("_x.ai/ask_user_question", 103, next_steps(json!(false))));
    let (ask, ..) = the_card(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(3) });
    assert_eq!(answer_to(&talk, 103), Some(json!({"outcome": "accepted", "answers": {QUESTION: "Nothing for now"}})));
}

#[test]
fn a_question_of_several_is_answered_with_the_list_of_the_labels_that_were_ticked() {
    let mut talk = at_work();
    talk.hears(request("_x.ai/ask_user_question", 0, next_steps(json!(true))));
    let (ask, _, shape, _) = the_card(&talk.heard());
    assert!(shape.multi, "`multiSelect: true` is a card of ticks");
    talk.says(chat::Input::Pick { ask, chosen: vec![0, 2], text: None });
    assert_eq!(
        answer_to(&talk, 0),
        Some(json!({"outcome": "accepted", "answers": {QUESTION: ["Start a new task (Recommended)", "Review recent changes"]}}))
    );
}

#[test]
fn words_of_the_persons_own_are_the_label_other_with_the_words_in_the_notes() {
    let mut talk = at_work();
    talk.hears(request("_x.ai/ask_user_question", 0, next_steps(Value::Null)));
    let (ask, ..) = the_card(&talk.heard());
    talk.says(chat::Input::Reply { ask, text: "  something else entirely ".into() });
    assert_eq!(
        answer_to(&talk, 0),
        Some(json!({"outcome": "accepted", "answers": {QUESTION: "Other"}, "annotations": {QUESTION: {"notes": "something else entirely"}}}))
    );
    // A choice of several takes them beside the options that were ticked.
    talk.hears(request("_x.ai/ask_user_question", 104, next_steps(json!(true))));
    let (ask, ..) = the_card(&talk.heard());
    talk.says(chat::Input::Pick { ask, chosen: vec![1], text: Some("and the tests".into()) });
    assert_eq!(
        answer_to(&talk, 104),
        Some(json!({"outcome": "accepted", "answers": {QUESTION: ["Explore the workspace", "Other"]}, "annotations": {QUESTION: {"notes": "and the tests"}}}))
    );
}

#[test]
fn an_option_of_grok_that_is_called_other_is_the_row_for_words_and_is_answered_by_its_own_label() {
    let mut talk = at_work();
    let questions = json!([{
        "question": "Which one?",
        "options": [{"label": "Left", "description": "the left one"}, {"label": "Other", "description": "none of these"}],
    }]);
    talk.hears(request("_x.ai/ask_user_question", 0, questions));
    let (ask, _, shape, offers) = the_card(&talk.heard());
    // Grok's own `Other` is not shown beside the line of the person's own: the one row stands for both.
    assert_eq!(offers, ["Left"]);
    assert_eq!(shape.free.as_deref(), Some("Other"));
    talk.says(chat::Input::Reply { ask, text: "the middle one".into() });
    assert_eq!(
        answer_to(&talk, 0),
        Some(json!({"outcome": "accepted", "answers": {"Which one?": "Other"}, "annotations": {"Which one?": {"notes": "the middle one"}}}))
    );
}

#[test]
fn the_preview_of_the_option_that_was_chosen_goes_back_with_the_answer() {
    let mut talk = at_work();
    let questions = json!([{
        "question": "Which layout?",
        "options": [{"label": "Rows", "description": "one under the other", "preview": "| a |\n| b |"}, {"label": "Columns", "description": "side by side"}],
        "multiSelect": false,
    }]);
    talk.hears(request("_x.ai/ask_user_question", 0, questions.clone()));
    let (ask, ..) = the_card(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(
        answer_to(&talk, 0),
        Some(json!({"outcome": "accepted", "answers": {"Which layout?": "Rows"}, "annotations": {"Which layout?": {"preview": "| a |\n| b |"}}}))
    );
    // An option that has none says nothing of one.
    talk.hears(request("_x.ai/ask_user_question", 105, questions));
    let (ask, ..) = the_card(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    assert_eq!(answer_to(&talk, 105), Some(json!({"outcome": "accepted", "answers": {"Which layout?": "Columns"}})));
}

#[test]
fn a_card_that_is_dismissed_and_a_stop_are_answered_cancelled() {
    let mut talk = at_work();
    talk.hears(request("_x.ai/ask_user_question", 0, next_steps(Value::Null)));
    let (ask, ..) = the_card(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: None });
    assert_eq!(answer_to(&talk, 0), Some(json!({"outcome": "cancelled"})), "Escape on the card lets the questions go");
    assert!(talk.asks_is_empty());

    // A Stop answers what waits, after it tells the agent to stop.
    talk.hears(request("_x.ai/ask_user_question", 106, next_steps(Value::Null)));
    assert_eq!(cards(&talk.heard()).len(), 1);
    talk.says(chat::Input::Cancel);
    assert_eq!(answer_to(&talk, 106), Some(json!({"outcome": "cancelled"})));
    assert_eq!(cancels(&talk), 1);
}

#[test]
fn two_questions_are_one_card_that_is_paged_and_one_answer_has_both() {
    let mut talk = at_work();
    let questions = json!([
        {"question": "Which colour?", "options": [{"label": "Green"}, {"label": "Red"}]},
        {"question": "Which parts?", "options": [{"label": "Docs"}, {"label": "Tests"}], "multiSelect": true},
    ]);
    talk.hears(request("_x.ai/ask_user_question", 0, questions));
    let told = talk.heard();
    let (ask, _, shape, _) = the_card(&told);
    assert_eq!(shape.step, Some((0, 2)), "which of how many");
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    assert_eq!(answer_to(&talk, 0), None, "nothing goes to the agent before the last question is answered");
    let told = talk.heard();
    let (ask, _, shape, _) = cards(&told).pop().expect("the second question is asked");
    assert_eq!(shape.step, Some((1, 2)));
    talk.says(chat::Input::Pick { ask, chosen: vec![0, 1], text: None });
    assert_eq!(answer_to(&talk, 0), Some(json!({"outcome": "accepted", "answers": {"Which colour?": "Red", "Which parts?": ["Docs", "Tests"]}})));
}

#[test]
fn a_question_with_no_options_is_a_line_of_text_whose_words_are_the_notes_of_other() {
    let mut talk = at_work();
    talk.hears(request("_x.ai/ask_user_question", 0, json!([{"question": "What should the branch be called?"}])));
    let told = talk.heard();
    let (ask, _, shape, offers) = the_card(&told);
    assert!(offers.is_empty() && shape.free.is_some(), "a line to type on: {told:?}");
    talk.says(chat::Input::Reply { ask, text: "tidy-up".into() });
    assert_eq!(
        answer_to(&talk, 0),
        Some(json!({"outcome": "accepted", "answers": {"What should the branch be called?": "Other"}, "annotations": {"What should the branch be called?": {"notes": "tidy-up"}}}))
    );
}

#[test]
fn a_request_with_nothing_to_ask_is_answered_cancelled_at_once_and_no_card_is_made() {
    let mut talk = at_work();
    for (id, questions) in [(0, json!([])), (107, json!([{"options": [{"label": "A"}]}])), (108, json!("nothing")), (109, Value::Null)] {
        talk.hears(request("_x.ai/ask_user_question", id, questions));
        assert_eq!(answer_to(&talk, id), Some(json!({"outcome": "cancelled"})), "request {id}");
    }
    assert!(cards(&talk.heard()).is_empty());
    assert!(talk.asks_is_empty());
}

#[test]
fn the_name_without_the_underscore_is_taken_and_any_other_unknown_name_is_still_refused() {
    let mut talk = at_work();
    talk.hears(request("x.ai/ask_user_question", 110, next_steps(Value::Null)));
    let (ask, ..) = the_card(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(answer_to(&talk, 110), Some(json!({"outcome": "accepted", "answers": {QUESTION: "Start a new task (Recommended)"}})));
    // A name that is not the question tool is no question, whatever it carries: the request is refused as it always was.
    for (id, method) in [(111, "_x.ai/ask_user_questions"), (112, "_x.ai/session/setup"), (113, "ask_user_question")] {
        talk.hears(request(method, id, next_steps(Value::Null)));
        let answer = answer_to(&talk, id).expect("answered");
        assert_eq!(answer["code"], -32601, "{method}: {answer}");
    }
    assert!(cards(&talk.heard()).is_empty());
    // A notice of the name has nobody to answer, and asks nobody.
    let before = talk.sent.len();
    talk.hears(json!({"jsonrpc": "2.0", "method": "_x.ai/ask_user_question", "params": {"sessionId": "s1", "questions": next_steps(Value::Null)}}));
    assert!(cards(&talk.heard()).is_empty());
    assert_eq!(talk.sent.len(), before, "nothing was said to the agent");
}
