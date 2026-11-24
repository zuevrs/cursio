//! One program, two windows on the same conversation: the FIRST answer to a card wins, and a Stop from either window stops the asks in both. The program tells
//! every window what it says (`Engine::window` writes one stream that each attached window is given), so the two windows here are two `ChatLog`s that are
//! given the same events. What these tests add to what `asks.rs` pins already (a wrong number is no answer, a second ask waits behind the first, a window that
//! comes late is told once, a Stop answers every ask with no words and a no) is: the SAME answer said twice, an answer for the ask that has gone while the next
//! one is up, and the card going from BOTH views.
use super::*;

/// How many times the agent was answered for its request `id`.
fn replies_to(talk: &Talk, id: u64) -> usize {
    talk.sent.iter().filter(|value| value["id"] == id && value.get("result").is_some()).count()
}

/// What the engine said since the windows last looked, given to both of them as one stream.
fn tell_both(talk: &mut Talk, left: &mut chat::ChatLog, right: &mut chat::ChatLog) {
    for event in talk.heard() {
        left.apply(event.clone());
        right.apply(event);
    }
}

#[test]
fn the_first_answer_of_two_windows_closes_the_card_in_both_and_the_second_is_no_answer() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.update(call("t1", "Run it", "execute", "in_progress"));
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    let (mut left, mut right) = (chat::ChatLog::default(), chat::ChatLog::default());
    tell_both(&mut talk, &mut left, &mut right);
    let ask = left.asked().expect("the left window has the card").id;
    assert_eq!(right.asked().map(|asked| asked.id), Some(ask), "the right window has the very same card");

    // The left window answers "Always allow": the agent is answered once, and BOTH windows are told that the card is over.
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"], json!({"outcome": "selected", "optionId": "always"}));
    tell_both(&mut talk, &mut left, &mut right);
    assert!(left.asked().is_none(), "the window that answered has no card");
    assert!(right.asked().is_none(), "the other window's card went with the first answer");
    assert_eq!(replies_to(&talk, 42), 1);

    // The right window had not seen it go yet and says "Reject" to the same card: nothing goes to the agent and nothing is told.
    talk.says(chat::Input::Answer { ask, choice: Some(2) });
    assert_eq!(replies_to(&talk, 42), 1, "the agent was answered once: {:?}", talk.sent);
    assert!(talk.heard().is_empty(), "a second answer says nothing to anybody");
    assert!(talk.asks_is_empty());
}

#[test]
fn an_answer_for_the_ask_that_has_gone_is_not_the_answer_to_the_one_that_is_up_now() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.update(call("t1", "Run a", "execute", "in_progress"));
    talk.update(call("t2", "Run b", "execute", "in_progress"));
    talk.heard();
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    talk.hears(permission_request(43, "t2", &ALLOW_OR_NOT));
    let (mut left, mut right) = (chat::ChatLog::default(), chat::ChatLog::default());
    tell_both(&mut talk, &mut left, &mut right);
    let first = left.asked().expect("the first is up").id;

    // The left window answers the first; both windows are told the second.
    talk.says(chat::Input::Answer { ask: first, choice: Some(0) });
    tell_both(&mut talk, &mut left, &mut right);
    let second = left.asked().expect("the second is up").id;
    assert_ne!(first, second);
    assert_eq!(right.asked().map(|asked| asked.id), Some(second));

    // The right window, late, says "Reject" to the FIRST: it is not an answer to the second, which stays asked in both.
    talk.says(chat::Input::Answer { ask: first, choice: Some(2) });
    assert_eq!((replies_to(&talk, 42), replies_to(&talk, 43)), (1, 0), "{:?}", talk.sent);
    assert!(talk.heard().is_empty());
    assert_eq!(left.asked().map(|asked| asked.id), Some(second));
    assert_eq!(right.asked().map(|asked| asked.id), Some(second));
}

#[test]
fn a_stop_from_one_window_ends_the_asks_in_both() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.update(call("t1", "Run it", "execute", "in_progress"));
    talk.heard();
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    let (mut left, mut right) = (chat::ChatLog::default(), chat::ChatLog::default());
    tell_both(&mut talk, &mut left, &mut right);
    let ask = left.asked().expect("the card").id;
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Answered { id: ask, label: None, ok: false }), "{told:?}");
    for event in told {
        left.apply(event.clone());
        right.apply(event);
    }
    assert!(left.asked().is_none() && right.asked().is_none(), "nobody is asked what the agent no longer waits for");
    // An answer that was already on its way is nothing now.
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(replies_to(&talk, 42), 1, "the agent was told once, by the Stop, and not again: {:?}", talk.sent);
}

// ---- two windows on ONE set of questions, or ONE form that is paged through (b3928) ------------------------------------------------------------------
//
// A set of questions (or a form that a window pages through) is one ask with one number for all its questions. What a window says of it is for the question
// that it is looking at, and two windows may look at different ones for a moment: one has answered, the other has not heard yet. The program takes what is
// said for a question that is not the one asked now as no answer to the one that is.

/// What a window says of the question that it is looking at, as the card of a set or of a paged form says it: with the number of that question, in the
/// words that go to the program (`chat::input_json`).
fn says_at(talk: &mut Talk, at: usize, input: chat::Input) {
    talk.ev(Ev::Key(Key::Chat(chat::input_json(&chat::Input::Placed { at, input: Box::new(input) }))));
}

/// The question that a window is asked: its words and where it is in the set, none where nothing waits.
fn question_of(window: &chat::ChatLog) -> Option<(String, Option<(usize, usize)>)> {
    window.asked().map(|ask| (ask.title.clone(), ask.shape.step))
}

/// What the agent was answered, the last time it was, to its request `id`.
fn answered_with(talk: &Talk, id: u64) -> Option<&Value> {
    talk.sent.iter().rev().find(|value| value["id"] == id && value.get("result").is_some()).map(|value| &value["result"])
}

/// What an agent sends to have a form of two fields filled in (`elicitation/create`).
fn form_of_two(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "Answer 2 questions",
        "requestedSchema": {"type": "object", "properties": {
            "q0": {"type": "string", "title": "Which parser?", "oneOf": [{"const": "hand", "title": "Hand-written"}, {"const": "pest", "title": "pest"}]},
            "q1": {"type": "string", "title": "Which branch?", "oneOf": [{"const": "main", "title": "main"}, {"const": "dev", "title": "dev"}]},
        }},
    }})
}

/// A conversation in which two windows are told what the agent asks (`ask`, its request `rpc`): the number that the windows know it by.
fn asked_of_two_windows(talk: &mut Talk, ask: Value) -> (chat::ChatLog, chat::ChatLog, u64) {
    talk.up();
    talk.heard();
    talk.hears(ask);
    let (mut left, mut right) = (chat::ChatLog::default(), chat::ChatLog::default());
    tell_both(talk, &mut left, &mut right);
    let id = left.asked().expect("the question is asked").id;
    assert_eq!(right.asked().map(|asked| asked.id), Some(id), "and in the other window");
    (left, right, id)
}

#[test]
fn two_windows_that_answer_the_first_question_of_a_set_give_the_agent_one_answer_for_it_and_the_second_is_still_asked() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    let (mut left, mut right, id) = asked_of_two_windows(&mut talk, cursor_asks(50, two_questions()));
    assert_eq!(question_of(&left), Some(("Which mode?".to_string(), Some((0, 2)))));

    // Both windows look at the first question. The left one answers it (Plan): both are told the second.
    says_at(&mut talk, 0, chat::Input::Answer { ask: id, choice: Some(1) });
    tell_both(&mut talk, &mut left, &mut right);
    assert_eq!(question_of(&right), Some(("Run the tests?".to_string(), Some((1, 2)))));

    // The right one has not heard that yet, and answers the first too (Agent): it is not the answer to the second, and the agent has none yet.
    says_at(&mut talk, 0, chat::Input::Answer { ask: id, choice: Some(0) });
    tell_both(&mut talk, &mut left, &mut right);
    assert_eq!(replies_to(&talk, 50), 0, "the agent is answered when the last question is: {:?}", talk.sent);
    assert_eq!(question_of(&left), Some(("Run the tests?".to_string(), Some((1, 2)))), "the second is still asked");
    assert_eq!(question_of(&right), Some(("Run the tests?".to_string(), Some((1, 2)))));

    // The second is answered (Yes): the agent holds ONE answer for the first, the left window's, and this one for the second.
    says_at(&mut talk, 1, chat::Input::Answer { ask: id, choice: Some(0) });
    assert_eq!(replies_to(&talk, 50), 1);
    assert_eq!(
        answered_with(&talk, 50).unwrap()["outcome"]["answers"],
        json!([{"questionId": "mode", "selectedOptionIds": ["plan"]}, {"questionId": "tests", "selectedOptionIds": ["yes"]}])
    );
}

#[test]
fn two_windows_that_answer_the_first_field_of_a_form_give_the_agent_one_answer_for_it_and_the_second_is_still_asked() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    let (mut left, mut right, id) = asked_of_two_windows(&mut talk, form_of_two(60));
    assert_eq!(question_of(&left), Some(("Which parser?".to_string(), Some((0, 2)))));

    // The left window picks pest for the first field: both are told the second.
    says_at(&mut talk, 0, chat::Input::Answer { ask: id, choice: Some(1) });
    tell_both(&mut talk, &mut left, &mut right);
    assert_eq!(question_of(&right), Some(("Which branch?".to_string(), Some((1, 2)))));

    // The right one picks the first of its rows for the first field (a late word of a window that had not heard): not an answer to the branch.
    says_at(&mut talk, 0, chat::Input::Answer { ask: id, choice: Some(0) });
    tell_both(&mut talk, &mut left, &mut right);
    assert_eq!(replies_to(&talk, 60), 0, "the form goes to the agent when its last field is given: {:?}", talk.sent);
    assert_eq!(question_of(&left), Some(("Which branch?".to_string(), Some((1, 2)))), "the second field is still asked");
    assert_eq!(question_of(&right), Some(("Which branch?".to_string(), Some((1, 2)))));

    // The branch is given (dev): the agent holds the one answer for the parser, and this for the branch.
    says_at(&mut talk, 1, chat::Input::Answer { ask: id, choice: Some(1) });
    assert_eq!(replies_to(&talk, 60), 1);
    assert_eq!(answered_with(&talk, 60).unwrap(), &json!({"action": "accept", "content": {"q0": "pest", "q1": "dev"}}));
}

#[test]
fn the_place_is_one_more_field_of_the_answer_so_a_window_that_says_none_and_a_program_that_does_not_read_it_still_talk() {
    let pick = chat::Input::Pick { ask: 7, chosen: vec![0, 2], text: Some("and more".into()) };
    let placed = chat::Input::Placed { at: 1, input: Box::new(pick.clone()) };
    let json = chat::input_json(&placed);
    assert!(json.contains(r#""at":1"#) && json.contains(r#""t":"pick""#), "{json}");
    // A program that does not know the field reads the input as it always did, and this one reads the place with it.
    assert_eq!(serde_json::from_str::<chat::Input>(&json).unwrap(), pick);
    assert_eq!(chat::input_of(&json), Some(placed));
    // A window that says none (an older one, or a card that has no pager) is read as it always was.
    for plain in [pick.clone(), chat::Input::Answer { ask: 7, choice: Some(1) }, chat::Input::Reply { ask: 7, text: "mine".into() }] {
        assert_eq!(chat::input_json(&plain), serde_json::to_string(&plain).unwrap());
        assert_eq!(chat::input_of(&chat::input_json(&plain)), Some(plain));
    }
    // What is no number is no place, and the `at` that other inputs have of their own is theirs.
    assert_eq!(chat::input_of(r#"{"t":"reply","ask":7,"text":"a","at":"x"}"#), Some(chat::Input::Reply { ask: 7, text: "a".into() }));
    assert_eq!(chat::input_of(r#"{"t":"answer","ask":7,"choice":0,"at":-1}"#), Some(chat::Input::Answer { ask: 7, choice: Some(0) }));
    assert_eq!(chat::input_of(r#"{"t":"unqueue","at":2,"text":"a"}"#), Some(chat::Input::Unqueue { at: 2, text: "a".into() }));
    assert_eq!(chat::input_of("not json"), None);
}

// ---- an ask that meets a new ask of its number: the program was run again and its numbers begin at 1 (b3929) ------------------------------------------
//
// A window that heard the old program end (`Event::Over`) or begin again (`Event::Reset`) starts from nothing of its asks. One that heard neither (the link was
// cut, and what tells it is a program that was run again) starts from what it had, and the new program's first ask has the number that its first had.

fn permission(id: u64, title: &str) -> chat::Event {
    chat::Event::Ask { id, what: chat::AskKind::Permission, title: title.into(), details: Vec::new(), offers: vec!["Allow once".into(), "Reject".into()], shape: chat::Shape::default() }
}

fn hello(ready: bool) -> chat::Event {
    chat::Event::Hello { who: "Fake Agent".into(), cwd: "/work/project".into(), ready, session: None }
}

/// The asks that the Thread of a window holds, in order: what each says and whether it was answered.
fn asks_held(window: &chat::ChatLog) -> Vec<(String, bool)> {
    window
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Ask(ask) => Some((ask.title.clone(), ask.answer.is_some())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_window_that_heard_an_ask_answered_is_asked_the_ask_of_the_same_number_that_the_program_run_again_tells() {
    let mut window = chat::ChatLog::default();
    for event in [hello(false), hello(true), permission(1, "Run a"), chat::Event::Answered { id: 1, label: Some("Allow once".into()), ok: true }] {
        window.apply(event);
    }
    assert!(window.asked().is_none());
    // The program is run again and counts from 1: this window never heard the other end (no `Over`, no `Reset`).
    for event in [hello(false), hello(true), permission(1, "Run b")] {
        window.apply(event);
    }
    assert_eq!(window.asked().map(|ask| ask.title.as_str()), Some("Run b"), "the new ask is asked, though an answered one had its number: {:?}", asks_held(&window));
    assert_eq!(asks_held(&window), [("Run a".to_string(), true), ("Run b".to_string(), false)], "what was answered stays as it was");
    // Its answer is the new ask's.
    window.apply(chat::Event::Answered { id: 1, label: Some("Reject".into()), ok: false });
    assert!(window.asked().is_none());
    assert_eq!(asks_held(&window), [("Run a".to_string(), true), ("Run b".to_string(), true)]);
}

#[test]
fn a_set_that_is_told_again_after_it_was_answered_is_the_same_ask_and_an_ask_of_another_kind_with_its_number_is_not() {
    let set = |at: usize| chat::Event::Ask {
        id: 2,
        what: chat::AskKind::Question,
        title: format!("Question {}", at + 1),
        details: Vec::new(),
        offers: vec!["Yes".into(), "No".into()],
        shape: chat::Shape { step: Some((at, 2)), kept: true, ..chat::Shape::default() },
    };
    let mut window = chat::ChatLog::default();
    for event in [hello(true), set(0), set(1), chat::Event::Answered { id: 2, label: Some("Yes \u{b7} No".into()), ok: true }] {
        window.apply(event);
    }
    // What is told of the set after it was answered, at any of its questions, changes nothing.
    window.apply(set(0));
    assert!(window.asked().is_none(), "{:?}", asks_held(&window));
    assert_eq!(asks_held(&window), [("Question 2".to_string(), true)]);
    // A permission that has its number is another ask.
    window.apply(permission(2, "Run c"));
    assert_eq!(window.asked().map(|ask| ask.title.as_str()), Some("Run c"), "{:?}", asks_held(&window));
    assert_eq!(asks_held(&window), [("Question 2".to_string(), true), ("Run c".to_string(), false)]);
}

#[test]
fn a_window_that_waits_for_an_answer_is_asked_the_ask_of_the_same_number_that_the_program_run_again_tells_in_its_place() {
    let mut window = chat::ChatLog::default();
    for event in [hello(false), hello(true), permission(1, "Run a")] {
        window.apply(event);
    }
    assert_eq!(window.asked().map(|ask| ask.title.as_str()), Some("Run a"));
    for event in [hello(false), hello(true), permission(1, "Run b")] {
        window.apply(event);
    }
    assert_eq!(window.asked().map(|ask| ask.title.as_str()), Some("Run b"), "the card that waited now says the new ask");
    assert_eq!(asks_held(&window), [("Run b".to_string(), false)], "and there is one card, not two");
}