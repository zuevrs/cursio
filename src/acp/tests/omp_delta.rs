//! omp's long answers, and what `set_event_filter` with `messageUpdates: "delta"` (omp 18.4.5, `rpc-session-events.ts`) saves the bridge. Unless a host
//! asks, omp writes every `message_update` with the message so far TWICE, in `message` and in the `partial` of its event, so the bytes of an answer
//! grow with the square of its length; asked, it writes the message as its role and the event as its increment. The bridge reads an update by the
//! `type` and the `delta` of its event and by nothing else, so it asks for the increment as soon as omp says it is ready. A stand-in writes both
//! shapes as omp's source does (no real agent runs), which is also how the cost of each is measured: `the_longer_an_answer_the_more_the_increment_saves`
//! bounds the bytes of both and prints them with the time (`--nocapture`).

use super::*;
use crate::acp::omp_rpc::{MessageUpdates, OmpRpcBridge, RpcCommand, parse_command};
use crate::acp::wire::Message;
use std::time::{Duration, Instant};

const READY: &str = r#"{"type":"ready","protocolVersion":2}"#;

/// The words of a stand-in answer, one after another with a space, which is how a model's text comes: about six bytes a word.
const WORDS: [&str; 12] = ["the", "bridge", "reads", "every", "update", "and", "tells", "what", "was", "said", "so", "far"];

/// An assistant message that holds `text`, with what omp keeps of one beside it (its model, its usage and its cost).
fn message(text: &str) -> Value {
    json!({
        "role": "assistant",
        "content": [{ "type": "text", "text": text }],
        "api": "anthropic-messages",
        "provider": "anthropic",
        "model": "claude-sonnet-4-5",
        "usage": { "input": 12000, "output": 2400, "cacheRead": 5600, "cacheWrite": 0, "totalTokens": 20000,
                   "cost": { "input": 0.036, "output": 0.036, "cacheRead": 0.0017, "cacheWrite": 0.0, "total": 0.0737 } },
        "stopReason": "stop",
        "timestamp": 1_794_000_000_000_u64,
    })
}

/// One `message_update` of an answer that now holds `said` and has just said `word`, as omp writes it: with the message and the `partial` of the event
/// whole (`messageUpdates: "full"`, which is what omp does unless it is asked) or with the increment only (`"delta"`: the message is its role, the event
/// has no `partial`).
fn update(said: &str, word: &str, delta: bool) -> String {
    let (message, event) = if delta {
        (json!({ "role": "assistant" }), json!({ "type": "text_delta", "contentIndex": 0, "delta": word }))
    } else {
        let whole = message(said);
        (whole.clone(), json!({ "type": "text_delta", "contentIndex": 0, "delta": word, "partial": whole }))
    };
    json!({ "type": "message_update", "messageId": "msg-1", "message": message, "assistantMessageEvent": event }).to_string()
}

/// What the bridge made of an answer of some words that omp wrote in one shape.
struct Cost {
    /// What the window was told.
    told: Vec<Message>,
    /// The bytes of the lines that came in.
    bytes: usize,
    /// The time the bridge took to read them, and nothing of what it took to write them here.
    took: Duration,
}

fn cost_of(words: usize, delta: bool) -> Cost {
    let mut bridge = OmpRpcBridge::new();
    bridge.from_rpc(READY);
    let (mut said, mut cost) = (String::new(), Cost { told: Vec::new(), bytes: 0, took: Duration::ZERO });
    for at in 0..words {
        let word = format!("{} ", WORDS[at % WORDS.len()]);
        said.push_str(&word);
        let line = update(&said, &word, delta);
        cost.bytes += line.len();
        let start = Instant::now();
        let (_, to_window) = bridge.from_rpc(&line);
        cost.took += start.elapsed();
        cost.told.extend(to_window);
    }
    cost
}

/// The command lines among what the bridge wrote to omp, as JSON, of one `type`.
fn commands(lines: &[String], kind: &str) -> Vec<Value> {
    lines.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter(|command| command["type"] == kind).collect()
}

#[test]
fn omp_is_asked_for_the_increment_of_an_update_as_soon_as_it_says_it_is_ready() {
    let mut bridge = OmpRpcBridge::new();
    let (to_omp, _) = bridge.from_rpc(READY);
    let asked = commands(&to_omp, "set_event_filter");
    assert_eq!(asked.len(), 1, "one `set_event_filter`: {to_omp:?}");
    let asked = &asked[0];
    assert!(asked["id"].as_str().is_some_and(|id| id.starts_with("rpc_")), "it has an id like every command of the bridge, so that omp's answer is told: {asked}");
    assert_eq!(asked.get("events"), Some(&Value::Null), "every event is wanted, and omp wants the word `null` for that and not a missing key: {asked}");
    assert_eq!(asked["messageUpdates"], "delta", "{asked}");
    assert!(to_omp[0].contains(r#""type":"set_ask_dialog""#), "the ask dialog is still the first thing it says: {to_omp:?}");

    // An omp that began again says ready again, and has forgotten what it was asked.
    let (again, _) = bridge.from_rpc(READY);
    assert_eq!(commands(&again, "set_event_filter").len(), 1, "asked again: {again:?}");
}

#[test]
fn the_command_is_written_as_omp_reads_it_and_a_line_that_names_it_is_read_back() {
    let all_as_increments = RpcCommand::SetEventFilter { events: None, message_updates: Some(MessageUpdates::Delta) };
    let line = all_as_increments.clone().into_frame("rpc_9").to_json_line();
    assert_eq!(line, r#"{"id":"rpc_9","type":"set_event_filter","events":null,"messageUpdates":"delta"}"#);
    assert_eq!(parse_command(&line).map(|frame| frame.command), Some(all_as_increments));
    // A host that wants some of the events says which, and leaves the other word out when it has none to say.
    let some = RpcCommand::SetEventFilter { events: Some(vec!["message_update".to_string()]), message_updates: None };
    assert_eq!(some.clone().into_frame("rpc_10").to_json_line(), r#"{"id":"rpc_10","type":"set_event_filter","events":["message_update"]}"#);
    assert_eq!(parse_command(r#"{"id":"rpc_10","type":"set_event_filter","events":["message_update"]}"#).map(|frame| frame.command), Some(some));
    let whole = RpcCommand::SetEventFilter { events: None, message_updates: Some(MessageUpdates::Full) }.into_frame("rpc_11").to_json_line();
    assert!(whole.contains(r#""messageUpdates":"full""#), "{whole}");
}

#[test]
fn both_shapes_of_an_update_tell_the_window_the_same_words() {
    let (full, delta) = (cost_of(300, false), cost_of(300, true));
    assert!(!full.told.is_empty(), "the words of an answer reach the window");
    assert_eq!(full.told, delta.told, "the words are in the increment and in nothing else that the bridge reads");
}

#[test]
fn an_omp_that_does_not_know_the_command_is_not_blamed_for_it() {
    let mut bridge = OmpRpcBridge::new();
    let (to_omp, _) = bridge.from_rpc(READY);
    let asked = commands(&to_omp, "set_event_filter");
    assert_eq!(asked.len(), 1, "the command was sent: {to_omp:?}");
    let id = asked[0]["id"].clone();
    // omp before 18.4.5 does not know the command and says so; one that does answers with what it holds. Neither is anything for the Thread.
    for answer in [
        json!({ "id": id, "type": "response", "command": "set_event_filter", "success": false, "error": "Unknown command: set_event_filter" }),
        json!({ "id": id, "type": "response", "command": "set_event_filter", "success": true, "data": { "events": null, "messageUpdates": "delta" } }),
    ] {
        let (to_omp, to_window) = bridge.from_rpc(&answer.to_string());
        assert!(to_omp.is_empty() && to_window.is_empty(), "{answer}: {to_omp:?} {to_window:?}");
    }
}

#[test]
fn an_update_that_has_only_the_increment_is_a_small_part_of_one_that_has_the_message() {
    let (full, delta) = (cost_of(1_000, false), cost_of(1_000, true));
    assert!(delta.bytes * 20 < full.bytes, "a thousand words: {} bytes in the increment, {} in the whole", delta.bytes, full.bytes);
}

/// How the two shapes grow with the length of an answer. The bytes of the whole message grow with the square of the length and the bytes of the
/// increment with the length, so the longer the answer, the more the increment saves: measured with this stand-in at 5,000 words (the same words
/// told either way) the whole shape was 131.5 MB and the increment 0.78 MB, 170 times fewer. The sizes here are those that cost a tenth of a second,
/// and the table is printed for a run that asks for it (`--nocapture`). Only bytes are bounded: they are the same on every machine, a time is not.
#[test]
fn the_longer_an_answer_the_more_the_increment_saves() {
    let mut times_fewer = Vec::new();
    for words in [250, 500, 1_000] {
        let (full, delta) = (cost_of(words, false), cost_of(words, true));
        assert_eq!(full.told, delta.told, "{words} words: the same words either way");
        println!(
            "{words} words: full {:.2} MB in {:.0} ms, delta {:.2} MB in {:.0} ms ({:.0} times fewer bytes)",
            full.bytes as f64 / 1e6,
            full.took.as_secs_f64() * 1e3,
            delta.bytes as f64 / 1e6,
            delta.took.as_secs_f64() * 1e3,
            full.bytes as f64 / delta.bytes as f64,
        );
        times_fewer.push(full.bytes as f64 / delta.bytes as f64);
    }
    assert!(times_fewer.windows(2).all(|pair| pair[1] > pair[0] * 1.3), "twice the words should save well over a third as much again: {times_fewer:?}");
}
