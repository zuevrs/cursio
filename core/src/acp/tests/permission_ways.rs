//! The ways to answer a permission, for every agent that has a capture of an ask in `src/vendors/traces/` or in `src/acp/tests/captures/`: the Thread tells each option as what the agent's own `kind` of it says, in the agent's order,
//! whichever option is chosen goes back by the id the agent gave it, and a card that is let go of is answered with the option that the agent itself listed for no. Gemini CLI, Grok and Droid have a whole turn of a real ask in `real_asks`
//! and the replays of `trace_tests` answer the three traces that ask with the option that allows once; the frames here are the request of the ask alone, so that every option of it is tried.

use super::dialect_helpers::{say, thread_of};
use super::*;
use crate::vendors::VendorId;

/// The captures that hold a request for a permission, and the agent whose each is. A file of `src/vendors/traces/` has a frame to a line; one of `src/acp/tests/captures/` has `{t, d, line}`.
const CAPTURES: [(VendorId, &str); 11] = [
    (VendorId::Antigravity, "core/src/vendors/traces/antigravity/antigravity_tools.jsonl"),
    (VendorId::Gemini, "core/src/vendors/traces/gemini/gemini_tools.jsonl"),
    (VendorId::Gemini, "core/src/vendors/traces/gemini/gemini_question.jsonl"),
    (VendorId::Gemini, "core/src/vendors/traces/gemini/gemini_question_stop.jsonl"),
    (VendorId::Grok, "core/src/vendors/traces/grok/grok_tools.jsonl"),
    (VendorId::Grok, "core/src/vendors/traces/grok/grok_helper.jsonl"),
    (VendorId::Grok, "core/src/vendors/traces/grok/grok_loop_fire.jsonl"),
    (VendorId::Grok, "core/src/vendors/traces/grok/grok_question.jsonl"),
    (VendorId::Devin, "core/src/acp/tests/captures/devin-3000.14-background-command-cancel.jsonl"),
    (VendorId::Devin, "core/src/acp/tests/captures/devin-3000.14-background-sleep-and-read-shell.jsonl"),
    (VendorId::Hermes, "core/src/acp/tests/captures/hermes-0.23.2-search-run-read-write.jsonl"),
];

/// The frames that the agent sent, in a file of either kind: a frame to a line, or `{t, d, line}` where the agent's own are the lines marked `<`.
fn frames_in(file: &str) -> Vec<Value> {
    let text = std::fs::read_to_string(crate::testkit::tree::root().join(file)).unwrap_or_else(|why| panic!("{file}: {why}"));
    let mut frames = Vec::new();
    for row in text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
        match (row["d"].as_str(), row["line"].as_str()) {
            (Some("<"), Some(line)) => frames.extend(serde_json::from_str::<Value>(line).ok()),
            (Some(_), Some(_)) => {}
            _ => frames.push(row.clone()),
        }
    }
    frames
}

/// The requests for a permission that a capture holds, as the agent sent them.
fn asks_in(file: &str) -> Vec<Value> {
    let asks: Vec<Value> = frames_in(file).into_iter().filter(|frame| frame["method"] == "session/request_permission").collect();
    assert!(!asks.is_empty(), "{file} holds no request for a permission");
    asks
}

/// The options of a request, as the agent worded them.
fn options_of(ask: &Value) -> Vec<Value> {
    ask["params"]["options"].as_array().expect("its options").clone()
}

/// A Thread of the agent, told to go, that has heard the request and waits on it: the Thread, the id that its window knows the ask by, and the way of each offer.
fn waiting(vendor: VendorId, ask: &Value) -> (Talk, u64, Vec<String>) {
    let mut talk = Talk::new(thread_of(vendor));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": []}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": ask["params"]["sessionId"]}}));
    talk.heard();
    say(&mut talk, "go");
    talk.heard();
    talk.hears(ask.clone());
    let told = talk.heard();
    let (id, what, _, _) = ask_of(&told);
    assert_eq!(what, chat::AskKind::Permission, "{told:?}");
    let ways = told.iter().rev().find_map(|event| if let chat::Event::Ask { shape, .. } = event { Some(shape.ways.clone()) } else { None }).expect("an ask");
    (talk, id, ways)
}

#[test]
fn every_option_of_a_captured_ask_is_told_with_the_way_its_own_kind_says_in_the_agents_order() {
    for (vendor, file) in CAPTURES {
        for ask in asks_in(file) {
            let kinds: Vec<String> = options_of(&ask).iter().map(|option| option["kind"].as_str().expect("a kind").to_string()).collect();
            let (_, _, ways) = waiting(vendor, &ask);
            assert_eq!(ways, kinds, "{file}");
        }
    }
}

#[test]
fn whichever_option_of_a_captured_ask_is_chosen_goes_back_by_the_id_the_agent_gave_it() {
    for (vendor, file) in CAPTURES {
        for ask in asks_in(file) {
            for (at, option) in options_of(&ask).iter().enumerate() {
                let (mut talk, id, _) = waiting(vendor, &ask);
                talk.says(chat::Input::Answer { ask: id, choice: Some(at) });
                let sent = talk.sent.last().expect("an answer");
                assert_eq!(sent["id"], ask["id"], "{file}: the answer is to the request");
                assert_eq!(sent["result"]["outcome"], json!({"outcome": "selected", "optionId": option["optionId"]}), "{file}: option {at}");
            }
        }
    }
}

#[test]
fn a_card_of_a_captured_ask_that_is_let_go_of_is_answered_with_the_agents_own_no_and_nothing_is_allowed_by_itself() {
    for (vendor, file) in CAPTURES {
        for ask in asks_in(file) {
            let options = options_of(&ask);
            let (mut talk, id, _) = waiting(vendor, &ask);
            // Nothing went back before the person chose: the Thread does not allow a call of an agent that it was asked about.
            assert!(!talk.sent_methods().contains(&"(answer)".to_string()), "{file}: {:?}", talk.sent_methods());
            talk.says(chat::Input::Answer { ask: id, choice: None });
            let sent = talk.sent.last().expect("an answer");
            // Every captured ask lists a way to say no: it is the one that goes back (an agent that lists none is answered `cancelled`).
            let listed = |kind: &str| options.iter().find(|option| option["kind"] == kind);
            let no = listed("reject_once").or_else(|| listed("reject_always")).expect("the agent listed a way to say no");
            assert_eq!(sent["result"]["outcome"], json!({"outcome": "selected", "optionId": no["optionId"]}), "{file}: let go of is the agent's own no");
        }
    }
}
