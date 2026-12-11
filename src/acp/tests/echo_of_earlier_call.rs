//! A word for a call that this turn never saw begin. An agent that says again how a call of the turn before stands, once the person's next message has begun another
//! turn, says nothing of what the call is, and the Thread drew a card called "tool call" in the middle of a turn that did not make the call. A bare word (the call and
//! how it stands, nothing else) for a call that is not known makes no card; a word that says what the call is, or what it printed, still makes the call it names.

use super::*;
use crate::testkit::small::log_of;

/// The bare word for `id`: it names the call and how it stands, and says nothing else of it.
fn bare(id: &str, status: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": status})
}

/// The calls that began in `draws`, as (id, title).
fn began(draws: &[Draw]) -> Vec<(&str, &str)> {
    draws.iter().filter_map(|draw| if let Draw::Began { id, title, .. } = draw { Some((id.as_str(), title.as_str())) } else { None }).collect()
}

/// The ids of the calls that ended in `draws`.
fn ended(draws: &[Draw]) -> Vec<&str> {
    draws.iter().filter_map(|draw| if let Draw::Ended { id, .. } = draw { Some(id.as_str()) } else { None }).collect()
}

/// What the Thread shows of its calls: the id and the title of each row, in order.
fn rows(log: &chat::ChatLog) -> Vec<(String, String)> {
    log.items.iter().filter_map(|item| if let chat::Item::Tool(tool) = item { Some((tool.id.clone(), tool.title.clone())) } else { None }).collect()
}

/// A Thread whose first turn made the call `c1` (it read a file and was told what it read), which ended, and whose person has said something else since:
/// the second turn is at work and has made no call. What the window was told, from the start.
fn second_turn_after_a_call() -> (Talk, Vec<chat::Event>) {
    let mut talk = thread();
    talk.update(call("c1", "Read a.txt", "read", "in_progress"));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "hello"}}],
    }));
    prompt_ends(&mut talk);
    let mut told = talk.heard();
    talk.says(chat::Input::Say { text: "and now another".into(), files: vec![] });
    told.extend(talk.heard());
    (talk, told)
}

#[test]
fn a_bare_end_of_a_call_of_the_turn_before_draws_no_card_in_the_next_turn() {
    let (mut talk, mut told) = second_turn_after_a_call();
    assert_eq!(prompts_sent(&talk).last().map(String::as_str), Some("and now another"), "the second turn is at work");
    talk.update(bare("c1", "completed"));
    told.extend(talk.heard());
    let log = log_of(told);
    assert!(log.items.iter().any(|item| matches!(item, chat::Item::User { text, .. } if text == "and now another")), "the window has the second turn: {:?}", log.items);
    assert_eq!(rows(&log), [("c1".to_string(), "Read a.txt".to_string())], "the call has the one row it had, and the echo made none");
}

#[test]
fn a_bare_word_of_any_status_for_a_call_that_is_not_known_is_left_alone_and_the_call_can_begin_after_it() {
    for status in ["pending", "in_progress", "completed", "failed"] {
        let mut transcript = Transcript::default();
        assert!(transcript.update(&bare("c1", status)).is_empty(), "{status}");
        let first = transcript.update(&call("c1", "Read b.txt", "read", "in_progress"));
        assert_eq!(began(&first), [("c1", "Read b.txt")], "{status}: a call that begins after it is the call, with its own words");
    }
}

#[test]
fn a_bare_end_for_a_call_that_the_turn_before_ended_makes_no_call_once_the_new_turn_began() {
    let mut transcript = Transcript::default();
    transcript.update(&call("c1", "Read a.txt", "read", "in_progress"));
    let first = transcript.update(&bare("c1", "completed"));
    assert_eq!(ended(&first), ["c1"], "the end of the call in its own turn is its end");
    // Told again before the next turn, it is the same call told again, and what is over stays over.
    let again = transcript.update(&bare("c1", "completed"));
    assert!(began(&again).is_empty() && ended(&again).is_empty(), "{again:?}");
    transcript.began_turn();
    assert!(transcript.update(&bare("c1", "completed")).is_empty(), "the call of the turn before is not a call of this one");
    assert!(transcript.update(&bare("c1", "failed")).is_empty());
}

#[test]
fn a_bare_end_for_a_call_that_this_turn_began_still_ends_it() {
    for (status, ok) in [("completed", true), ("failed", false)] {
        let mut transcript = Transcript::default();
        transcript.update(&call("c1", "Read a.txt", "read", "in_progress"));
        let draws = transcript.update(&bare("c1", status));
        assert_eq!(ended(&draws), ["c1"], "{status}");
        assert!(draws.iter().any(|draw| matches!(draw, Draw::Ended { ok: shown, .. } if *shown == ok)), "{status}: {draws:?}");
    }
}

#[test]
fn a_word_that_says_what_the_call_is_or_what_it_printed_still_makes_the_call_it_names() {
    let more = [
        ("a title", json!({"title": "Read a.txt"})),
        ("a kind", json!({"kind": "read"})),
        ("an input", json!({"rawInput": {"path": "a.txt"}})),
        ("an output", json!({"rawOutput": {"output": "hello"}})),
        ("content", json!({"content": [{"type": "content", "content": {"type": "text", "text": "hello"}}]})),
        ("a place", json!({"locations": [{"path": "a.txt"}]})),
        ("a note of its own", json!({"_meta": {"note": "x"}})),
    ];
    for (what, fields) in more {
        let mut update = bare("c1", "completed");
        update.as_object_mut().expect("an object").extend(fields.as_object().expect("an object").clone());
        let mut transcript = Transcript::default();
        let draws = transcript.update(&update);
        assert_eq!(began(&draws).len(), 1, "{what}: it says something of the call, so the call is made: {draws:?}");
        assert_eq!(ended(&draws), ["c1"], "{what}");
    }
}

#[test]
fn a_word_with_only_empty_fields_besides_the_status_is_as_bare_as_one_without_them() {
    let mut update = bare("c1", "completed");
    update.as_object_mut().expect("an object").extend(
        json!({"title": "", "kind": null, "rawInput": null, "rawOutput": null, "content": [], "locations": [], "_meta": {}}).as_object().expect("an object").clone(),
    );
    assert!(Transcript::default().update(&update).is_empty());
}

#[test]
fn the_call_that_a_question_names_is_made_though_it_says_nothing_more_of_itself() {
    // The call of a permission request comes as the object of the request, not as an update: it says no `sessionUpdate`, and the question needs the call.
    let mut transcript = Transcript::default();
    let draws = transcript.tool_call(&json!({"toolCallId": "p1", "status": "pending"}));
    assert_eq!(began(&draws).len(), 1, "{draws:?}");
}
