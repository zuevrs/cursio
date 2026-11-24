//! A choice of several that is sent with nothing ticked (the `Continue` of a card whose boxes are all empty) is an answer of its own, the empty list, and not the `Skip` that lets go of
//! the whole ask, which the agent reads as a no. What is held here is what each way that an agent asks a choice of several is SENT: a question in Cursor's words
//! (`cursor/ask_question`, which is also how Cursio's own tool for the agents that have none of their own reaches the window) and a form (`elicitation/create`, which Claude Code and omp
//! ask). What the agents do with an empty list is not held here: it is theirs.

use super::*;

/// The ask that the window was told of, and the shape it was shown.
fn the_ask(told: &[chat::Event]) -> (u64, chat::Shape) {
    told.iter()
        .find_map(|event| match event {
            chat::Event::Ask { id, shape, .. } => Some((*id, shape.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("an ask in {told:?}"))
}

fn features(multi: bool) -> Value {
    json!([{"id": "features", "prompt": "Pick features", "allowMultiple": multi,
            "options": [{"id": "a", "label": "Alpha"}, {"id": "b", "label": "Beta"}]}])
}

#[test]
fn a_question_of_several_sent_with_nothing_ticked_is_answered_with_the_empty_list_and_not_skipped() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.hears(cursor_asks(70, features(true)));
    let (ask, shape) = the_ask(&talk.heard());
    assert!(shape.multi && shape.picked.is_empty(), "{shape:?}");
    talk.says(chat::Input::Pick { ask, chosen: vec![], text: None });
    let reply = talk.sent.last().expect("the agent is answered");
    assert_eq!(reply["id"], 70);
    assert_eq!(reply["result"]["outcome"]["outcome"], "answered", "{reply}");
    assert_eq!(reply["result"]["outcome"]["answers"], json!([{"questionId": "features", "selectedOptionIds": []}]));
    let told = talk.heard();
    let label = told.iter().find_map(|event| match event {
        chat::Event::Answered { id, label, ok: true } if *id == ask => Some(label.clone()),
        _ => None,
    });
    assert!(matches!(&label, Some(Some(words)) if !words.is_empty()), "the window is told that it was answered, and in some words: {told:?}");
}

#[test]
fn a_question_of_one_sent_with_nothing_is_still_a_skip() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.hears(cursor_asks(70, features(false)));
    let (ask, shape) = the_ask(&talk.heard());
    assert!(!shape.multi);
    talk.says(chat::Input::Pick { ask, chosen: vec![], text: None });
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "skipped", "a single choice has no empty answer");
}

#[test]
fn the_last_question_of_a_set_may_be_sent_with_nothing_and_the_set_is_answered_whole() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.hears(cursor_asks(70, two_questions()));
    let (ask, _) = the_ask(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let (second, shape) = the_ask(&talk.heard());
    assert!(shape.multi, "the second question is the one of several");
    talk.says(chat::Input::Pick { ask: second, chosen: vec![], text: None });
    let reply = talk.sent.last().unwrap();
    assert_eq!(
        reply["result"]["outcome"]["answers"],
        json!([{"questionId": "mode", "selectedOptionIds": ["plan"]}, {"questionId": "tests", "selectedOptionIds": []}]),
        "the one that was answered and the one that was answered with nothing, together"
    );
}

#[test]
fn a_form_of_several_sent_with_nothing_ticked_is_answered_with_the_empty_list() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.hears(json!({"jsonrpc": "2.0", "id": 70, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "Which parts?",
        "requestedSchema": {"type": "object", "properties": {
            "q0": {"type": "array", "title": "Which parts?", "items": {"anyOf": [{"const": "docs", "title": "Docs"}, {"const": "tests", "title": "Tests"}]}},
        }},
    }}));
    let (ask, shape) = the_ask(&talk.heard());
    assert!(shape.multi && shape.picked.is_empty(), "{shape:?}");
    talk.says(chat::Input::Pick { ask, chosen: vec![], text: None });
    assert_eq!(talk.sent.last().unwrap()["id"], 70);
    assert_eq!(talk.sent.last().unwrap()["result"], json!({"action": "accept", "content": {"q0": []}}));
}
