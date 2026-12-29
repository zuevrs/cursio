//! A step of a set of questions says which question it is from (b4021). A window that pages through a set says its answers for the question it looks at (`Input::Placed`), and the
//! program takes what is said for a question that is not the one asked now as no answer to the one that is. The step that leaves a question is the same: a window that has not heard yet
//! that the set went on says a step from a question that is behind, and what it picked in that one is no pick of the one that is asked now.
use super::*;

/// Three questions of Cursor's: a choice of one, a choice of several, and a choice of one.
fn three() -> Value {
    json!([
        {"id": "mode", "prompt": "Which mode?", "options": [{"id": "agent", "label": "Agent"}, {"id": "plan", "label": "Plan"}]},
        {"id": "parts", "prompt": "Which parts?", "allowMultiple": true,
         "options": [{"id": "docs", "label": "Docs"}, {"id": "tests", "label": "Tests"}, {"id": "lint", "label": "Lint"}]},
        {"id": "run", "prompt": "Run the tests?", "options": [{"id": "yes", "label": "Yes"}, {"id": "no", "label": "No"}]},
    ])
}

/// What a window says of the question that it is looking at, in the words that go to the program (`chat::input_json`).
fn says_at(talk: &mut Talk, at: usize, input: chat::Input) {
    talk.ev(Ev::Key(Key::Chat(chat::input_json(&chat::Input::Placed { at, input: Box::new(input) }))));
}

/// Every ask that a window was told, as (title, place in the set).
fn asks_told(told: &[chat::Event]) -> Vec<(String, Option<(usize, usize)>)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Ask { title, shape, .. } => Some((title.clone(), shape.step)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_step_from_a_question_that_is_not_the_one_asked_now_keeps_nothing_and_moves_nothing() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk.hears(cursor_asks(80, three()));
    let (id, ..) = ask_of(&talk.heard());
    // The set is at its third question: the first was answered (Plan), and the second (Docs).
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0], text: None });
    let told = talk.heard();
    assert_eq!(asks_told(&told).last(), Some(&("Run the tests?".to_string(), Some((2, 3)))), "{told:?}");

    // A window that has not heard of that looks at the first question, and goes on from it to the second with a pick of its own (Agent).
    says_at(&mut talk, 0, chat::Input::Step { ask: id, to: 1, chosen: vec![0], text: None });
    let told = talk.heard();
    assert!(asks_told(&told).is_empty(), "the set did not move for a step from a question that is behind: {told:?}");

    // The third question is still the one asked, and nothing of the stale step is in what the agent is given: Plan, Docs, and this answer (Yes).
    says_at(&mut talk, 2, chat::Input::Answer { ask: id, choice: Some(0) });
    let answered = talk.sent.iter().rev().find(|value| value["id"] == 80 && value.get("result").is_some()).expect("the agent was answered");
    assert_eq!(
        answered["result"]["outcome"]["answers"],
        json!([
            {"questionId": "mode", "selectedOptionIds": ["plan"]},
            {"questionId": "parts", "selectedOptionIds": ["docs"]},
            {"questionId": "run", "selectedOptionIds": ["yes"]},
        ])
    );
    assert!(talk.asks_is_empty());
}
