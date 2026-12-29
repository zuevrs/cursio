//! The first words of an answer that comes after a thought wait a little for more thought, so that the Thread has the thought first and the answer behind it.

use super::stand_in::*;
use super::*;
use std::time::Duration as Time;

/// A run at work, as the records of a run come, whose words wait as long as the test says.
fn at_work(hold: Time) -> Wire {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.take();
    wire.bridge.hold = hold;
    wire
}

/// A wait that nothing in a test outlasts.
const LONG: Time = Time::from_secs(3600);

/// What the updates told of the model, in order: a thought or an answer, and its words.
fn told(updates: &[Value]) -> Vec<(&'static str, String)> {
    updates
        .iter()
        .filter_map(|update| {
            let kind = match update["sessionUpdate"].as_str()? {
                "agent_thought_chunk" => "thought",
                "agent_message_chunk" => "answer",
                _ => return None,
            };
            Some((kind, update["content"]["text"].as_str().unwrap_or_default().to_string()))
        })
        .collect()
}

fn thought(words: &str) -> (&'static str, String) {
    ("thought", words.to_string())
}

fn answer(words: &str) -> (&'static str, String) {
    ("answer", words.to_string())
}

/// A part of a message that pi says with no words of its own: where a block of it begins or ends.
fn part(kind: &str) -> Value {
    json!({"type": "message_update", "message": {"role": "assistant"}, "assistantMessageEvent": {"type": kind, "contentIndex": 0}})
}

fn message_end() -> Value {
    json!({"type": "message_end", "message": {"role": "assistant", "stopReason": "stop", "content": []}})
}

#[test]
fn an_answer_that_begins_while_the_thought_goes_on_is_told_behind_the_whole_of_the_thought() {
    // The reasoning that comes after the answer began, in one block that is not closed first.
    let mut wire = at_work(LONG);
    wire.play(&[thinking_delta("Let me "), text_delta("Hel"), thinking_delta("see."), text_delta("lo"), message_end()]);
    assert_eq!(told(&wire.updates()), [thought("Let me "), thought("see."), answer("Hello")]);
    // The same where each block is closed before the next begins, as pi's providers say them.
    let mut wire = at_work(LONG);
    wire.play(&[
        part("thinking_start"),
        thinking_delta("Let me "),
        part("thinking_end"),
        part("text_start"),
        text_delta("Hel"),
        part("text_end"),
        part("thinking_start"),
        thinking_delta("see."),
        part("thinking_end"),
        part("text_start"),
        text_delta("lo"),
        text_delta(" there"),
        message_end(),
    ]);
    assert_eq!(told(&wire.updates()), [thought("Let me "), thought("see."), answer("Hel"), answer("lo"), answer(" there")]);
}

#[test]
fn the_words_that_wait_are_told_when_the_thought_the_message_or_the_run_ends_and_not_lost() {
    for (end, why) in [
        (part("thinking_end"), "the thought ends"),
        (part("done"), "the stream of the message ends"),
        (part("error"), "the stream of the message fails"),
        (message_end(), "the message ends"),
        (tool_start("t1", "read", json!({"path": "a"})), "a call begins"),
        (agent_end("stop", None), "the run ends"),
    ] {
        let mut wire = at_work(LONG);
        wire.play(&[thinking_delta("hmm"), text_delta("Hi")]);
        assert_eq!(told(&wire.updates()), [thought("hmm")], "the answer waits");
        wire.pi_says(end);
        assert_eq!(told(&wire.updates()), [answer("Hi")], "it is told when {why}");
    }
}

#[test]
fn what_waited_is_told_before_the_turn_it_belongs_to_is_answered() {
    let mut wire = at_work(LONG);
    wire.play(&[thinking_delta("hmm"), text_delta("Hi"), agent_end("stop", None), agent_settled()]);
    let heard = wire.take();
    let words_at = heard.iter().position(|message| matches!(message, Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "agent_message_chunk"));
    let turn_ends_at = heard.iter().position(|message| matches!(message, Message::Response { id, .. } if id == &json!(3)));
    assert!(words_at.is_some() && words_at < turn_ends_at, "the words come first: {heard:?}");
}

#[test]
fn an_answer_with_no_thought_before_it_is_not_held_and_nor_is_one_where_no_time_is_asked() {
    let mut wire = at_work(LONG);
    wire.play(&[text_delta("Hel"), text_delta("lo")]);
    assert_eq!(told(&wire.updates()), [answer("Hel"), answer("lo")]);
    // A thought that was told long ago in another message is no thought of this one.
    wire.play(&[thinking_delta("old"), message_end(), text_delta("New")]);
    assert_eq!(told(&wire.updates()), [thought("old"), answer("New")]);
    let mut wire = at_work(Time::ZERO);
    wire.play(&[thinking_delta("hmm"), text_delta("Hi")]);
    assert_eq!(told(&wire.updates()), [thought("hmm"), answer("Hi")]);
}

#[test]
fn the_words_that_wait_are_told_when_their_time_is_up_at_the_next_word_of_the_message() {
    let mut wire = at_work(Time::from_millis(5));
    wire.play(&[thinking_delta("hmm"), text_delta("Hel")]);
    assert_eq!(told(&wire.updates()), [thought("hmm")]);
    std::thread::sleep(Time::from_millis(40));
    // Any word of the message sees that the time is up: what waited is told first, and what came is told as it comes.
    wire.play(&[text_delta("lo")]);
    assert_eq!(told(&wire.updates()), [answer("Hel"), answer("lo")]);
    // A thought that comes after the time was up is told as it comes, behind the answer: the wait is short and is no promise.
    wire.play(&[thinking_delta("late"), text_delta("x")]);
    std::thread::sleep(Time::from_millis(40));
    wire.play(&[thinking_delta("later")]);
    assert_eq!(told(&wire.updates()), [thought("late"), answer("x"), thought("later")]);
}

#[test]
fn a_flood_of_words_is_not_held() {
    let mut wire = at_work(LONG);
    let many = "b".repeat(MOST_HELD_BYTES);
    wire.play(&[thinking_delta("hmm"), text_delta("a"), text_delta(&many), text_delta("c")]);
    assert_eq!(told(&wire.updates()), [thought("hmm"), answer(&format!("a{many}")), answer("c")]);
    // A first chunk that is large is told at once.
    let mut wire = at_work(LONG);
    wire.play(&[thinking_delta("hmm"), text_delta(&many)]);
    assert_eq!(told(&wire.updates()), [thought("hmm"), answer(&many)]);
}
