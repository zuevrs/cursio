//! The most parts that ONE message of an agent may be made of (`wire::MOST_PARTS`, b1784). A line of twelve megabytes of `[0,0,0` or of short keys that was read held about
//! four hundred megabytes of values at once for as long as the engine took it, and a copy more for the engine. The line with the most parts among the recordings of every
//! agent that this tree keeps has 44, so a bound of a quarter of a million parts (about a hundred megabytes at most) costs no real message anything. A message past it is
//! TALK: it says how it began and why it is no more, and it is never read.

use super::*;
use crate::acp::cli::event_of;
use crate::acp::wire;

/// A message whose `junk` is an object of `count` keys: one part for each key, and the few parts that the rest of the message is made of.
fn keys(count: usize) -> String {
    let mut line = String::with_capacity(count * 12 + 200);
    line.push_str(r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"x"},"junk":{"#);
    for n in 0..count {
        if n > 0 {
            line.push(',');
        }
        line.push_str(&format!("\"k{n}\":0"));
    }
    line.push_str("}}}}");
    line
}

#[test]
fn a_message_of_three_hundred_thousand_parts_is_told_as_talk_and_is_not_read_and_one_of_two_hundred_thousand_still_is() {
    // More than a quarter of a million parts, and a third of what was read before: it is not a message any more.
    let heavy = keys(300_000);
    assert!(!wire::parts_within(&heavy, wire::MOST_PARTS), "300,000 parts are past the most that a message is read with ({})", wire::MOST_PARTS);
    assert!(wire::parse(&heavy).is_none(), "a message of more parts than that is not read");
    match event_of(heavy, false) {
        Ev::Noise(text) => assert!(
            text.contains("a message of more than 262144 parts, it is not read"),
            "the talk says why it is no more, with the number: {}",
            text.chars().take(260).collect::<String>()
        ),
        other => panic!("a message of too many parts is talk and nothing else: {other:?}"),
    }
    // Two hundred thousand parts are fewer than the most: such a message is read as it always was.
    let light = keys(200_000);
    assert!(wire::parts_within(&light, wire::MOST_PARTS), "200,000 parts are within the most");
    assert!(matches!(event_of(light, false), Ev::Agent(Message::Notice { .. })), "a message of fewer parts is read: it is a notice");
}
