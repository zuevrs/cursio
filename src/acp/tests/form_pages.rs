//! The fields of a form that the agent asks as one set (`elicitation/create` with more than one field, where a window is) are paged through
//! as the questions of a kept set are (his A948f): one id for the whole form, what was given to a field held by the program while the person
//! goes on and back with the arrows (`Input::Step`), and ONE reply to the agent at the last field. A form that cannot be held (one field, a
//! secret) is asked a field after the other with an id for each, as it was.

use super::*;

/// What an agent sends to have a form filled in.
fn form(id: u64, properties: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "A few questions",
        "requestedSchema": {"type": "object", "properties": properties},
    }})
}

/// What omp sends for two questions: a choice with a row for words of the person's own, and a choice of any number of rows.
fn two_questions() -> Value {
    form(
        60,
        json!({
            "q0": {"type": "string", "title": "What to work on?",
                   "oneOf": [{"const": "clean", "title": "Clean"}, {"const": "review", "title": "Review"}]},
            "q0__other": {"type": "string", "title": "Other (type your own)"},
            "q1": {"type": "array", "title": "Which parts?",
                   "items": {"anyOf": [{"const": "docs", "title": "Docs"}, {"const": "tests", "title": "Tests"}]}},
            "q1__other": {"type": "string", "title": "Other (type your own)"},
        }),
    )
}

/// A choice, a yes or no, and a line of text.
fn three_kinds() -> Value {
    form(
        61,
        json!({
            "q0": {"type": "string", "title": "Which colour?", "enum": ["red", "blue"]},
            "q1": {"type": "boolean", "title": "Sure?"},
            "q2": {"type": "string", "title": "Whose name?"},
        }),
    )
}

/// A window up on a Thread, with what it was told so far forgotten.
fn a_window_talk() -> Talk {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.heard();
    talk
}

/// The asks among what a window was told, in the order they were told.
fn asks_told(told: &[chat::Event]) -> Vec<(u64, String, chat::Shape)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Ask { id, title, shape, .. } => Some((*id, title.clone(), shape.clone())),
            _ => None,
        })
        .collect()
}

/// The one ask that a window was told, as a form says its next field.
fn the_ask(told: &[chat::Event]) -> (u64, String, chat::Shape) {
    let mut asks = asks_told(told);
    assert_eq!(asks.len(), 1, "one ask in {told:?}");
    asks.pop().unwrap()
}

/// How many of the agent's requests were answered with what: the replies that went to the request `rpc`.
fn replies_to(talk: &Talk, rpc: u64) -> Vec<&Value> {
    talk.sent.iter().filter(|value| value["id"] == rpc && value.get("method").is_none()).collect()
}

fn answered(told: &[chat::Event]) -> Vec<&chat::Event> {
    told.iter().filter(|event| matches!(event, chat::Event::Answered { .. })).collect()
}

#[test]
fn a_form_of_two_fields_comes_as_one_ask_that_is_paged_and_goes_to_the_agent_once() {
    let mut talk = a_window_talk();
    talk.hears(two_questions());
    let (id, title, shape) = the_ask(&talk.heard());
    assert_eq!((title.as_str(), shape.step, shape.paged, shape.kept), ("What to work on?", Some((0, 2)), true, false));
    // A row of the first field is its answer: the second is asked under the same id, and nothing is told as answered or sent.
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    let told = talk.heard();
    assert!(answered(&told).is_empty(), "{told:?}");
    let (second, title, shape) = the_ask(&told);
    assert_eq!((second, title.as_str(), shape.step, shape.paged, shape.multi), (id, "Which parts?", Some((1, 2)), true, true));
    assert!(replies_to(&talk, 60).is_empty(), "the agent waits for all of it");
    // Back to the first field with the arrow: it comes with what it was given, and nothing goes to the agent.
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![], text: None });
    let told = talk.heard();
    let (first, title, shape) = the_ask(&told);
    assert_eq!((first, title.as_str(), shape.step, shape.picked.as_slice(), shape.typed.as_deref()), (id, "What to work on?", Some((0, 2)), &[0][..], None));
    assert!(answered(&told).is_empty() && replies_to(&talk, 60).is_empty(), "{told:?}");
    // It is changed to words of the person's own, and the arrow on carries them: the second field comes, and what the first holds is words now.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![], text: Some("tidy up".into()) });
    let told = talk.heard();
    assert_eq!(the_ask(&told).2.step, Some((1, 2)));
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![], text: None });
    let (_, _, shape) = the_ask(&talk.heard());
    assert_eq!((shape.picked.as_slice(), shape.typed.as_deref()), (&[][..], Some("tidy up")), "words stand in the place of the row");
    // On again to the last field, and the answers of both go in one reply, once.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![], text: Some("tidy up".into()) });
    talk.heard();
    talk.says(chat::Input::Pick { ask: id, chosen: vec![0, 1], text: Some(" and more ".into()) });
    let told = talk.heard();
    assert_eq!(
        answered(&told),
        [&chat::Event::Answered { id, label: Some("tidy up \u{b7} Docs, Tests, and more".into()), ok: true }],
        "the window is told once, with the answer of each field"
    );
    let replies = replies_to(&talk, 60);
    assert_eq!(replies.len(), 1, "one reply: {replies:?}");
    assert_eq!(
        replies[0]["result"],
        json!({"action": "accept", "content": {"q0__other": "tidy up", "q1": ["docs", "tests"], "q1__other": "and more"}})
    );
    assert!(talk.asks_is_empty());
}

#[test]
fn a_field_that_is_answered_again_has_only_its_new_answer() {
    let mut talk = a_window_talk();
    talk.hears(two_questions());
    let (id, ..) = the_ask(&talk.heard());
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    talk.heard();
    // The first is gone back to and answered with the other row: that is its answer, and it is not what it was before.
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![], text: None });
    talk.heard();
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    let (_, _, shape) = the_ask(&talk.heard());
    assert_eq!(shape.step, Some((1, 2)));
    talk.says(chat::Input::Pick { ask: id, chosen: vec![1], text: None });
    assert_eq!(replies_to(&talk, 60)[0]["result"], json!({"action": "accept", "content": {"q0": "review", "q1": ["tests"]}}));
}

#[test]
fn a_step_that_has_nowhere_to_go_is_refused_and_one_for_another_ask_is_nothing() {
    let mut talk = a_window_talk();
    talk.hears(two_questions());
    let (id, ..) = the_ask(&talk.heard());
    // Past the last field: a note, and the card stays.
    talk.says(chat::Input::Step { ask: id, to: 2, chosen: vec![0], text: None });
    let told = talk.heard();
    assert!(
        told.contains(&chat::Event::Note { text: "the step goes past the last question: this set has 2".into(), bad: true }),
        "{told:?}"
    );
    assert!(asks_told(&told).is_empty());
    // To where it is, the field is told again as it was; for what is not asked, nothing is told at all.
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![0], text: None });
    let (again, _, shape) = the_ask(&talk.heard());
    assert_eq!((again, shape.step), (id, Some((0, 2))));
    talk.says(chat::Input::Step { ask: id + 1000, to: 1, chosen: vec![0], text: None });
    assert!(talk.heard().is_empty());
    assert!(!talk.asks_is_empty() && replies_to(&talk, 60).is_empty());
}

#[test]
fn a_form_is_never_sent_with_a_field_that_has_no_answer_and_each_kind_comes_back_as_it_was_given() {
    let mut talk = a_window_talk();
    talk.hears(three_kinds());
    let (id, _, shape) = the_ask(&talk.heard());
    assert_eq!((shape.step, shape.paged), (Some((0, 3)), true));
    talk.says(chat::Input::Answer { ask: id, choice: Some(1) });
    let (_, title, shape) = the_ask(&talk.heard());
    assert_eq!((title.as_str(), shape.step), ("Sure?", Some((1, 3))));
    // The window lets nobody go on with nothing given, but a step with nothing on it is not a way out of the form: the field is left with no
    // answer, and the form is not sent while it has one without.
    talk.says(chat::Input::Step { ask: id, to: 2, chosen: vec![], text: None });
    let (_, title, shape) = the_ask(&talk.heard());
    assert_eq!((title.as_str(), shape.step), ("Whose name?", Some((2, 3))));
    talk.says(chat::Input::Reply { ask: id, text: "Ada".into() });
    let (back, title, shape) = the_ask(&talk.heard());
    assert_eq!((back, title.as_str(), shape.step), (id, "Sure?", Some((1, 3))), "the field that has no answer is asked before the form is sent");
    assert!(replies_to(&talk, 61).is_empty());
    // A yes or no that is answered goes on to the line, which comes back with the words that were given to it.
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    let (_, title, shape) = the_ask(&talk.heard());
    assert_eq!((title.as_str(), shape.typed.as_deref()), ("Whose name?", Some("Ada")));
    // Back to the yes or no: it holds the row that was given.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![], text: Some("Ada".into()) });
    let (_, title, shape) = the_ask(&talk.heard());
    assert_eq!((title.as_str(), shape.picked.as_slice()), ("Sure?", &[0][..]));
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![0], text: None });
    let (_, _, shape) = the_ask(&talk.heard());
    assert_eq!(shape.picked.as_slice(), &[1][..], "the first holds the row that was given to it");
    // On to the last again, and the form goes out once with everything in it.
    talk.says(chat::Input::Step { ask: id, to: 1, chosen: vec![1], text: None });
    talk.heard();
    talk.says(chat::Input::Step { ask: id, to: 2, chosen: vec![0], text: None });
    talk.heard();
    talk.says(chat::Input::Reply { ask: id, text: "Ada".into() });
    assert_eq!(replies_to(&talk, 61).len(), 1);
    assert_eq!(replies_to(&talk, 61)[0]["result"], json!({"action": "accept", "content": {"q0": "blue", "q1": true, "q2": "Ada"}}));
}

#[test]
fn a_number_that_does_not_do_is_asked_again_in_its_place_and_one_that_does_comes_back_as_it_was_typed() {
    let mut talk = a_window_talk();
    talk.hears(form(
        62,
        json!({
            "q0": {"type": "integer", "title": "How many?", "minimum": 1, "maximum": 5},
            "q1": {"type": "string", "title": "Which colour?", "enum": ["red", "blue"]},
        }),
    ));
    let (id, _, shape) = the_ask(&talk.heard());
    assert_eq!((shape.step, shape.paged), (Some((0, 2)), true));
    talk.says(chat::Input::Reply { ask: id, text: "nine".into() });
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. } | chat::Event::Ask { .. })), "{told:?}");
    assert_eq!(asks_told(&told).last().map(|(_, title, shape)| (title.as_str(), shape.step)), Some(("How many?", Some((0, 2)))));
    talk.says(chat::Input::Reply { ask: id, text: "3".into() });
    let (_, title, shape) = the_ask(&talk.heard());
    assert_eq!((title.as_str(), shape.step), ("Which colour?", Some((1, 2))));
    // The number comes back as the words it was typed in.
    talk.says(chat::Input::Step { ask: id, to: 0, chosen: vec![], text: None });
    let (_, _, shape) = the_ask(&talk.heard());
    assert_eq!(shape.typed.as_deref(), Some("3"));
}

#[test]
fn a_form_that_cannot_be_held_is_asked_a_field_after_the_other_with_an_id_for_each() {
    // One field is not a set: nothing to page through.
    let mut talk = a_window_talk();
    talk.hears(form(63, json!({"q0": {"type": "string", "title": "Which colour?", "enum": ["red", "blue"]}})));
    let (_, _, shape) = the_ask(&talk.heard());
    assert_eq!((shape.step, shape.paged), (None, false));
    // A secret is typed once and kept nowhere, so it cannot be held to be gone back to: the form is asked as it was, and each answer is told.
    let mut talk = a_window_talk();
    talk.hears(form(
        64,
        json!({
            "q0": {"type": "string", "title": "Which colour?", "enum": ["red", "blue"]},
            "q1": {"type": "string", "title": "The token", "writeOnly": true},
        }),
    ));
    let (first, _, shape) = the_ask(&talk.heard());
    assert_eq!((shape.step, shape.paged, shape.kept), (Some((0, 2)), false, false));
    talk.says(chat::Input::Answer { ask: first, choice: Some(0) });
    let told = talk.heard();
    assert_eq!(answered(&told), [&chat::Event::Answered { id: first, label: Some("red".into()), ok: true }], "{told:?}");
    let (second, _, shape) = the_ask(&told);
    assert_ne!(second, first);
    assert_eq!((shape.step, shape.paged), (Some((1, 2)), false));
    // A step has nothing to go to there.
    talk.says(chat::Input::Step { ask: second, to: 0, chosen: vec![], text: None });
    assert!(talk.heard().is_empty());
    // A set that an agent asks one question at a time (each request alone, as pi asks the dialogs of an extension) is separate asks, each of
    // them alone: the earlier answer is with the agent already, and there is no pager.
    let mut talk = a_window_talk();
    talk.hears(form(65, json!({"q0": {"type": "string", "title": "First?", "enum": ["a", "b"]}})));
    let (first, _, shape) = the_ask(&talk.heard());
    talk.says(chat::Input::Answer { ask: first, choice: Some(0) });
    talk.heard();
    talk.hears(form(66, json!({"q0": {"type": "string", "title": "Second?", "enum": ["a", "b"]}})));
    let (second, _, second_shape) = the_ask(&talk.heard());
    assert_ne!(second, first);
    assert_eq!((shape.paged, shape.kept, shape.step, second_shape.paged, second_shape.kept, second_shape.step), (false, false, None, false, false, None));
}
