//! The words of a call of the turn before, told again once the person's next message has begun another turn. The bare end word of such a call draws no card (`echo_of_earlier_call.rs`); an agent that says
//! again how a call stands with the call's own title, kind, input and output in it drew a second row for it, in a turn that did not make the call. The words that only say again what the call said in its
//! own turn are no call of this one, and a word that says anything else of it still is.

use super::*;
use crate::testkit::small::log_of;

/// What the call `c1` said of itself in its turn: how it began and how it came out.
fn began() -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "Read a.txt", "kind": "read", "status": "in_progress", "rawInput": {"path": "a.txt"}})
}

fn ended() -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": "hello"}}], "rawOutput": {"output": "hello"},
    })
}

/// The whole of what that call said, as an agent that says again how it stands tells it.
fn said_again() -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed", "title": "Read a.txt", "kind": "read", "rawInput": {"path": "a.txt"},
        "content": [{"type": "content", "content": {"type": "text", "text": "hello"}}], "rawOutput": {"output": "hello"}, "locations": [],
    })
}

/// The ids of the calls that began in `draws`.
fn calls(draws: &[Draw]) -> Vec<&str> {
    draws.iter().filter_map(|draw| if let Draw::Began { id, .. } = draw { Some(id.as_str()) } else { None }).collect()
}

/// The ids of the rows that the Thread shows for its calls, in order.
fn rows(log: &chat::ChatLog) -> Vec<String> {
    log.items.iter().filter_map(|item| if let chat::Item::Tool(tool) = item { Some(tool.id.clone()) } else { None }).collect()
}

/// A transcript whose first turn made the call `c1`, and whose next turn has begun.
fn next_turn_after_the_call() -> Transcript {
    let mut transcript = Transcript::default();
    transcript.update(&began());
    transcript.update(&ended());
    transcript.began_turn();
    transcript
}

#[test]
fn the_whole_of_what_a_call_of_the_turn_before_said_of_itself_makes_no_call_in_the_next_turn() {
    let mut transcript = next_turn_after_the_call();
    let draws = transcript.update(&said_again());
    assert!(draws.is_empty(), "the call told again is not a call of this turn: {draws:?}");
}

#[test]
fn a_part_of_it_makes_no_call_either_and_the_status_it_carries_is_of_no_account() {
    for status in ["pending", "in_progress", "completed", "failed"] {
        for part in [json!({"title": "Read a.txt"}), json!({"rawInput": {"path": "a.txt"}}), json!({"rawOutput": {"output": "hello"}, "kind": "read"})] {
            let mut transcript = next_turn_after_the_call();
            let mut update = json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": status});
            update.as_object_mut().expect("an object").extend(part.as_object().expect("an object").clone());
            let draws = transcript.update(&update);
            assert!(draws.is_empty(), "{status} {part}: {draws:?}");
        }
    }
}

#[test]
fn a_word_that_says_anything_that_the_call_did_not_say_is_still_a_call_of_this_turn() {
    let other = [
        ("another title", json!({"title": "Read b.txt"})),
        ("another input", json!({"rawInput": {"path": "b.txt"}})),
        ("another output", json!({"rawOutput": {"output": "goodbye"}})),
        ("other content", json!({"content": [{"type": "content", "content": {"type": "text", "text": "goodbye"}}]})),
        ("another kind", json!({"kind": "execute"})),
        ("a place that it did not name", json!({"locations": [{"path": "a.txt"}]})),
        ("a note of its own", json!({"_meta": {"note": "x"}})),
    ];
    for (what, fields) in other {
        let mut transcript = next_turn_after_the_call();
        let mut update = said_again();
        update.as_object_mut().expect("an object").extend(fields.as_object().expect("an object").clone());
        let draws = transcript.update(&update);
        assert_eq!(calls(&draws).len(), 1, "{what}: it says something that the call did not, so the call is made: {draws:?}");
    }
}

#[test]
fn a_call_that_begins_in_the_next_turn_under_the_same_id_with_the_same_words_is_a_call_of_that_turn() {
    // An agent may number its calls afresh in each turn, and run the same command twice: what begins is never taken for the echo of what began before.
    let mut transcript = next_turn_after_the_call();
    let first = transcript.update(&began());
    assert_eq!(calls(&first), ["c1"], "the beginning is a call of this turn");
    // Its own words after it are the call's, and say again what the call of the turn before said.
    let after = transcript.update(&said_again());
    assert!(calls(&after).is_empty(), "the call is known to this turn, so its words are no second row: {after:?}");
}

#[test]
fn what_an_agent_says_again_of_a_call_in_the_turn_that_made_it_is_the_one_call_as_it_was() {
    let mut transcript = Transcript::default();
    transcript.update(&began());
    transcript.update(&ended());
    assert!(calls(&transcript.update(&said_again())).is_empty(), "in the same turn the words say the same call again");
}

#[test]
fn a_turn_that_made_no_call_of_its_own_does_not_lose_the_words_of_the_calls_before_it() {
    let mut transcript = next_turn_after_the_call();
    transcript.began_turn();
    assert!(transcript.update(&said_again()).is_empty(), "a turn that made no call of its own does not make the one that was told again before it");
}

#[test]
fn the_thread_shows_the_one_row_of_the_call_when_its_words_are_told_again_in_the_next_turn() {
    let mut talk = thread();
    talk.update(began());
    talk.update(ended());
    prompt_ends(&mut talk);
    let mut told = talk.heard();
    talk.says(chat::Input::Say { text: "and now another".into(), files: vec![] });
    told.extend(talk.heard());
    talk.update(said_again());
    told.extend(talk.heard());
    let log = log_of(told);
    assert!(log.items.iter().any(|item| matches!(item, chat::Item::User { text, .. } if text == "and now another")), "the window has the second turn: {:?}", log.items);
    assert_eq!(rows(&log), ["c1"], "the call has the one row it had, and the words told again made none");
}
