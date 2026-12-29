//! The usage ring of an agent that says no `usage_update` (`engine/total_tokens.rs`). Grok Build 1.0.89 says the count of tokens that its context holds in the `_meta` beside each update
//! (`params._meta.totalTokens`) and the window of each model in its answer to `session/new` (`models.availableModels[]._meta.totalContextTokens`), and nothing else of usage. The first test
//! lets the recorded turn (`vendors/traces/grok/grok_read.jsonl`) tell it; the others are frames of that shape with one thing changed each, for an agent that is not Grok: the engine reads the
//! two places by what the agent says and not by who it is.

use super::dialect_helpers::{say, thread_of};
use super::*;
use crate::vendors::VendorId;

/// The `(used, size)` of each ring that the window was told, in order.
fn rings(told: &[chat::Event]) -> Vec<(u64, u64)> {
    told.iter().filter_map(|event| if let chat::Event::Usage { used, size, .. } = event { Some((*used, *size)) } else { None }).collect()
}

/// An update as Grok's program writes it: the update, and beside it the `_meta` with the count of tokens.
fn frame(session: &str, update: Value, total: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update, "_meta": {"totalTokens": total, "requestTrimmedTokens": 0}}})
}

/// The update that Grok says first of all, with nothing in it that the ring cares for.
fn commands() -> Value {
    json!({"sessionUpdate": "available_commands_update", "availableCommands": []})
}

/// The `models` of an answer to `session/new`: each model with its window where it says one.
fn models(current: &str, listed: &[(&str, Option<u64>)]) -> Value {
    let list: Vec<Value> = listed
        .iter()
        .map(|(id, window)| match window {
            Some(window) => json!({"modelId": id, "name": id, "_meta": {"totalContextTokens": window, "agentType": "grok-build-plan"}}),
            None => json!({"modelId": id, "name": id}),
        })
        .collect();
    json!({"models": {"currentModelId": current, "availableModels": list}})
}

/// A Thread of an agent that has answered `session/new` with this, and has been told nothing since.
fn thread_with(session: Value) -> Talk {
    let mut talk = Talk::new(chatty());
    talk.up_saying(session);
    talk.heard();
    talk
}

#[test]
fn the_recorded_turn_of_grok_has_a_ring_that_follows_its_count_over_the_window_of_its_model() {
    let path = crate::testkit::tree::root().join("core/src/vendors/traces/grok/grok_read.jsonl");
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("the recording {}: {why}", path.display()));
    let lines: Vec<Value> = raw.lines().filter(|line| !line.trim().is_empty()).map(|line| serde_json::from_str(line).expect("a line of JSON")).collect();
    let answered = lines.iter().position(|line| line["id"] == 2 && line.get("method").is_none()).expect("the answer to session/new");
    let mut talk = Talk::new(thread_of(VendorId::Grok));
    talk.ev(Ev::Start);
    for line in &lines[..=answered] {
        talk.hears(line.clone());
    }
    let mut told = talk.heard();
    assert!(rings(&told).is_empty(), "no count has been said yet: {told:?}");
    say(&mut talk, "read notes.txt");
    told.extend(talk.heard());
    for line in &lines[answered + 1..] {
        talk.hears(line.clone());
        told.extend(talk.heard());
    }
    // 1331 at the first update (and again at the second), 1368 for the thoughts that follow, 12040 when the first request is over, then 12049 and 12097: each is told once, over the 256000 that
    // the model says. The turn's own answer has `_meta.usage` of its own (what the requests of the turn used together), which is no ring: the ring was told, so that is not read.
    assert_eq!(rings(&told), [(1331, 256_000), (1368, 256_000), (12_040, 256_000), (12_049, 256_000), (12_097, 256_000)], "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "the turn ended well: {told:?}");
}

#[test]
fn a_count_beside_an_update_is_a_ring_over_the_window_of_the_model_the_session_holds_and_the_same_count_is_told_once() {
    let mut talk = thread_with(models("m1", &[("m1", Some(256_000))]));
    talk.hears(frame("s1", commands(), json!(1368)));
    let told = talk.heard();
    assert_eq!(rings(&told), [(1368, 256_000)]);
    assert!(told.contains(&chat::Event::Usage { used: 1368, size: 256_000, cost: None }), "no cost is said: {told:?}");
    talk.hears(frame("s1", commands(), json!(1368)));
    talk.hears(frame("s1", json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "hm"}}), json!(1368)));
    assert!(rings(&talk.heard()).is_empty(), "what the ring says is not told again");
    talk.hears(frame("s1", commands(), json!(12_040)));
    assert_eq!(rings(&talk.heard()), [(12_040, 256_000)]);
    // A count that falls (the context was compacted) is told, and the ring holds the last reading until a second report in a row says the same lower count (`chat::readout::hold`).
    talk.hears(frame("s1", commands(), json!(3_000.0)));
    assert_eq!(rings(&talk.heard()), [(3_000, 256_000)]);
    // A count of nothing is none (the program has just compacted and knows no size yet): the ring keeps its last reading, and the next count moves it.
    talk.hears(frame("s1", commands(), json!(0)));
    assert!(rings(&talk.heard()).is_empty(), "a count of nothing leaves the ring as it was");
    // The ring was not moved by the first report of the fall, so the same count after the nothing is the second one: it is told once more, and the ring falls with it.
    talk.hears(frame("s1", commands(), json!(3_000)));
    assert_eq!(rings(&talk.heard()), [(3_000, 256_000)], "the second report of the same lower count is told");
    talk.hears(frame("s1", commands(), json!(3_000)));
    assert!(rings(&talk.heard()).is_empty(), "what the ring says is not told again");
    talk.hears(frame("s1", commands(), json!(4_000)));
    assert_eq!(rings(&talk.heard()), [(4_000, 256_000)]);
}

#[test]
fn where_the_window_is_not_known_there_is_no_ring() {
    for (why, session) in [
        ("no list of models at all", json!({})),
        ("a model that says no window", models("m1", &[("m1", None)])),
        ("a window that belongs to another model than the one held", models("m2", &[("m1", Some(256_000)), ("m2", None)])),
        ("a window of nothing", models("m1", &[("m1", Some(0))])),
        ("a list that names no model as the one held", json!({"models": {"availableModels": [{"modelId": "m1", "name": "m1", "_meta": {"totalContextTokens": 256_000}}]}})),
        ("a window that is no number", json!({"models": {"currentModelId": "m1", "availableModels": [{"modelId": "m1", "name": "m1", "_meta": {"totalContextTokens": "256000"}}]}})),
    ] {
        let mut talk = thread_with(session);
        talk.hears(frame("s1", commands(), json!(1368)));
        talk.hears(frame("s1", commands(), json!(12_040)));
        assert!(rings(&talk.heard()).is_empty(), "{why}");
    }
}

#[test]
fn where_no_count_is_said_or_it_is_none_there_is_no_ring_whatever_is_beside_the_update() {
    let mut talk = thread_with(models("m1", &[("m1", Some(256_000))]));
    talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": commands()}}));
    for total in [json!("1368"), json!(-5), json!(null), json!([1368]), json!({"n": 1368}), json!(true), json!(-0.25), json!(0), json!(0.0)] {
        talk.hears(frame("s1", commands(), total.clone()));
        assert!(rings(&talk.heard()).is_empty(), "{total}");
    }
    for meta in [json!("totalTokens"), json!([1368]), json!(null), json!(7), json!({"totalTokens": {"n": 1}}), json!({"total_tokens": 1368})] {
        talk.hears(json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": commands(), "_meta": meta.clone()}}));
        assert!(rings(&talk.heard()).is_empty(), "{meta}");
    }
    // The count that the update carries in itself, or in its own `_meta`, is not what Grok says beside it: only the place the recording has is read.
    let mut own = commands();
    own["_meta"] = json!({"totalTokens": 4_000});
    own["totalTokens"] = json!(5_000);
    talk.update(own);
    assert!(rings(&talk.heard()).is_empty());
}

#[test]
fn a_model_chosen_later_has_the_window_that_it_said() {
    let mut talk = thread_with(models("m1", &[("m1", Some(256_000)), ("m2", Some(128_000)), ("m3", None)]));
    talk.hears(frame("s1", commands(), json!(1_000)));
    assert_eq!(rings(&talk.heard()), [(1_000, 256_000)]);
    let options = |current: &str| {
        json!({"sessionUpdate": "config_option_update", "configOptions": [{"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": current,
            "options": [{"value": "m1", "name": "m1"}, {"value": "m2", "name": "m2"}, {"value": "m3", "name": "m3"}]}]})
    };
    talk.update(options("m2"));
    talk.heard();
    talk.hears(frame("s1", commands(), json!(2_000)));
    assert_eq!(rings(&talk.heard()), [(2_000, 128_000)], "the count is over the window of the model that is held now");
    // A model that says no window has no ring; what was told stays where it was.
    talk.update(options("m3"));
    talk.heard();
    talk.hears(frame("s1", commands(), json!(2_500)));
    assert!(rings(&talk.heard()).is_empty());
}

#[test]
fn an_agent_that_says_a_usage_update_is_read_once_and_by_that_alone() {
    let said = |used: u64, size: u64| json!({"sessionUpdate": "usage_update", "used": used, "size": size});
    // The first update that has the count and the usage both: the usage is the ring, and the count beside it is no second one.
    let mut talk = thread_with(models("m1", &[("m1", Some(256_000))]));
    talk.hears(frame("s1", said(5_000, 200_000), json!(9_000)));
    assert_eq!(rings(&talk.heard()), [(5_000, 200_000)], "one ring, the agent's own");
    talk.hears(frame("s1", commands(), json!(9_500)));
    talk.hears(frame("s1", json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "x"}}), json!(9_600)));
    assert!(rings(&talk.heard()).is_empty(), "the count of `_meta` is not read where the agent says its usage");
    talk.hears(frame("s1", said(6_000, 200_000), json!(9_700)));
    assert_eq!(rings(&talk.heard()), [(6_000, 200_000)]);
    // A count that was read before the agent said its first usage is what the ring said until then, and the usage takes its place.
    let mut talk = thread_with(models("m1", &[("m1", Some(256_000))]));
    talk.hears(frame("s1", commands(), json!(700)));
    assert_eq!(rings(&talk.heard()), [(700, 256_000)]);
    talk.hears(frame("s1", said(5_000, 200_000), json!(5_100)));
    assert_eq!(rings(&talk.heard()), [(5_000, 200_000)]);
    talk.hears(frame("s1", commands(), json!(800)));
    assert!(rings(&talk.heard()).is_empty(), "from then on the count is not read");
}

#[test]
fn the_count_that_an_update_of_a_helper_says_is_the_helpers_and_no_ring() {
    let mut talk = thread_with(models("m1", &[("m1", Some(256_000))]));
    talk.hears(frame("s1", commands(), json!(1_000)));
    assert_eq!(rings(&talk.heard()), [(1_000, 256_000)]);
    talk.hears(frame("s1:subagent:a", json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "Read a file", "kind": "read", "status": "pending"}), json!(999)));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::ToolBegan { .. })), "the helper's call was taken: {told:?}");
    assert!(rings(&told).is_empty(), "{told:?}");
    // An update of another session that is no helper's is not the Thread's at all.
    talk.hears(frame("elsewhere", commands(), json!(50)));
    assert!(rings(&talk.heard()).is_empty());
}

#[test]
fn a_list_of_forty_thousand_models_gives_the_window_of_the_one_held_wherever_it_was_listed() {
    let list: Vec<Value> = (0..40_000)
        .map(|n| json!({"modelId": format!("m{n}"), "name": format!("Model {n}"), "_meta": {"totalContextTokens": if n == 39_999 { 123_456 } else { 256_000 }}}))
        .collect();
    let mut talk = thread_with(json!({"models": {"currentModelId": "m39999", "availableModels": list}}));
    talk.hears(frame("s1", commands(), json!(777)));
    assert_eq!(rings(&talk.heard()), [(777, 123_456)]);
}
