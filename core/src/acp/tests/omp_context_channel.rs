//! What an extension that the person gave omp says the context is made of, by the status line that it writes for this window (`acp::context_parts::omp_status`): the bridge tells it to the engine as a fact
//! that is bound to the session and the model omp is in, the Thread is told it as the estimate of omp for that session and model, and a window that comes later is told it again. The line is never
//! a note of the Thread. A reply that came late (another session, another model, a lower generation), a start that shut extensions out and a line that is not the form tell nothing. The frames are
//! written by hand after omp's own source (`rpc-mode.ts`: `setStatus`); no omp runs and no extension is installed.

use super::*;
use crate::acp::context_parts::omp_status;
use crate::acp::omp_rpc::{OmpRpcBridge, RpcEvent, RpcStdoutFrame, parse_stdout_frame, translate_event_to_acp, translate_event_to_chat};
use crate::acp::wire::Message;
use crate::chat::parts::{Measure, Snapshot, Source};

/// The session and the model of `omp_thread`, which the bridge is in as well.
const SESSION: &str = "s1";
const MODEL: &str = "anthropic/claude-sonnet-4-5";

/// The bridge of omp as it is started with `words`, in the session and the model of the Thread.
fn bridge(words: &str) -> OmpRpcBridge {
    let command: Vec<String> = words.split(' ').map(str::to_string).collect();
    let mut bridge = OmpRpcBridge::for_command(&command);
    bridge.session_id = SESSION.to_string();
    bridge.model = MODEL.to_string();
    bridge
}

/// The text of the line that an extension writes, from omp's own breakdown of a context of 31200 tokens in a window of 200000.
fn reading(session: &str, model: &str, generation: u64) -> Value {
    json!({
        "v": 1, "session": session, "model": model, "generation": generation, "contextWindow": 200000,
        "usedTokens": 31200, "freeTokens": 148800, "autoCompactBufferTokens": 20000,
        "categories": [
            {"id": "systemPrompt", "tokens": 3000},
            {"id": "systemTools", "tokens": 9000},
            {"id": "messages", "tokens": 19200},
        ],
    })
}

/// The frame of omp's RPC mode for `ctx.ui.setStatus(key, text)`.
fn frame(key: &str, text: &str) -> String {
    json!({"type": "extension_ui_request", "id": "u1", "method": "setStatus", "statusKey": key, "statusText": text}).to_string()
}

fn status(line: &Value) -> String {
    frame(omp_status::KEY, &line.to_string())
}

fn event(line: &str) -> RpcEvent {
    match parse_stdout_frame(line) {
        Some(RpcStdoutFrame::Event(event)) => event,
        other => panic!("{line} is an event of omp's and is read, not {other:?}"),
    }
}

/// What the bridge says of one line of omp's: what it sends back to omp, and the update of each notice it tells the engine.
fn bridged(bridge: &mut OmpRpcBridge, line: &str) -> (Vec<String>, Vec<Value>) {
    let (to_omp, to_engine) = bridge.from_rpc(line);
    let updates = to_engine
        .into_iter()
        .map(|message| match message {
            Message::Notice { method, params } => {
                assert_eq!(method, "session/update", "{line}");
                params["update"].clone()
            }
            other => panic!("{line}: a notice was wanted, not {other:?}"),
        })
        .collect();
    (to_omp, updates)
}

/// The generations that the bridge kept of the lines, in order.
fn kept(bridge: &mut OmpRpcBridge, lines: &[Value]) -> Vec<Option<u64>> {
    lines.iter().map(|line| bridged(bridge, &status(line)).1.first().and_then(omp_status::told).map(|reading| reading.generation)).collect()
}

/// The snapshots that the Thread was told, each with whether it was told as one that a turn has outdated.
fn parts_told(events: &[chat::Event]) -> Vec<(Snapshot, bool)> {
    events
        .iter()
        .filter_map(|event| match event {
            chat::Event::ContextParts { parts, older } => Some((parts.clone(), *older)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_status_line_of_the_extension_is_told_as_a_fact_and_is_no_note_of_the_thread() {
    let mut omp = bridge("omp --mode rpc");
    let line = status(&reading(SESSION, MODEL, 4));
    let (to_omp, updates) = bridged(&mut omp, &line);
    assert!(to_omp.is_empty(), "nothing is asked of omp: {to_omp:?}");
    assert_eq!(updates.len(), 1, "{updates:?}");
    assert_eq!(updates[0]["sessionUpdate"], omp_status::KIND);
    let told = omp_status::told(&updates[0]).expect("a reading");
    assert_eq!((told.session.as_str(), told.model.as_str(), told.generation), (SESSION, MODEL, 4));
    assert_eq!(told.parts.categories.len(), 3);
    // Whichever way the event is worded, the line is no note and no thought of the line.
    assert!(translate_event_to_acp(SESSION, &event(&line), 1).is_empty());
    assert!(translate_event_to_chat(&event(&line), 1).is_empty());
    // A status of any other key is what it always was: a thought of the line, with its key and its words.
    let other = frame("some.other.key", "busy");
    let (_, thoughts) = bridged(&mut bridge("omp --mode rpc"), &other);
    assert_eq!(thoughts.len(), 1, "{thoughts:?}");
    assert_eq!(thoughts[0]["sessionUpdate"], "agent_thought_chunk");
    assert!(thoughts[0]["content"]["text"].as_str().is_some_and(|words| words.contains("some.other.key: busy")), "{thoughts:?}");
    assert_eq!(translate_event_to_chat(&event(&other), 1), [chat::Event::Note { text: "some.other.key: busy".into(), bad: false }]);
}

#[test]
fn a_reply_that_came_late_is_dropped_whatever_it_is_late_for() {
    let mut omp = bridge("omp --mode rpc");
    // The generations that a session and a model have are in order: one that is lower than one kept is a reply that was slow, and one that is the same says it again.
    let lines = [
        reading(SESSION, MODEL, 4),
        reading(SESSION, MODEL, 3),
        reading(SESSION, MODEL, 4),
        reading(SESSION, MODEL, 5),
        reading(SESSION, MODEL, 2),
    ];
    assert_eq!(kept(&mut omp, &lines), [Some(4), None, Some(4), Some(5), None], "a lower generation is dropped");
    // A reading of another session or another model than the ones omp is in is for something that is over.
    assert_eq!(kept(&mut omp, &[reading("s0", MODEL, 9), reading(SESSION, "openai/gpt-5", 9)]), [None, None]);
    // The model is changed: the reading of the old one that was slow is late, and the new one starts its own generations, which may be lower.
    omp.model = "openai/gpt-5".to_string();
    assert_eq!(kept(&mut omp, &[reading(SESSION, MODEL, 9), reading(SESSION, "openai/gpt-5", 1)]), [None, Some(1)]);
    // The session is changed: what was said for the old one is dropped, and the new one begins again at any generation.
    omp.session_id = "s2".to_string();
    assert_eq!(kept(&mut omp, &[reading(SESSION, "openai/gpt-5", 7), reading("s2", "openai/gpt-5", 0)]), [None, Some(0)]);
    // Before the bridge knows its session or its model nothing is bound, so nothing is told at once: the line waits until it does (`omp_context_producer.rs`).
    let mut unknown = OmpRpcBridge::new();
    assert_eq!(kept(&mut unknown, &[reading(SESSION, MODEL, 1)]), [None]);
}

#[test]
fn a_line_that_is_not_the_form_says_nothing_and_is_no_note_either() {
    let mut omp = bridge("omp --mode rpc");
    let mut bad_count = reading(SESSION, MODEL, 1);
    bad_count["categories"][0]["tokens"] = json!("3000");
    let mut other_form = reading(SESSION, MODEL, 1);
    other_form["v"] = json!(2);
    for text in [r#"{"v":1,"session":"s1","#.to_string(), "Context: 31200 of 200000".to_string(), bad_count.to_string(), other_form.to_string(), String::new()] {
        let (to_omp, updates) = bridged(&mut omp, &frame(omp_status::KEY, &text));
        assert!(to_omp.is_empty() && updates.is_empty(), "{text:?} is told as nothing: {to_omp:?} {updates:?}");
    }
    // A status that is cleared (the extension wrote no text) is the same.
    let cleared = json!({"type": "extension_ui_request", "id": "u2", "method": "setStatus", "statusKey": omp_status::KEY}).to_string();
    assert!(bridged(&mut omp, &cleared).1.is_empty());
    // And none of it made a generation: the first good reading is still the first.
    assert_eq!(kept(&mut omp, &[reading(SESSION, MODEL, 0)]), [Some(0)]);
}

#[test]
fn a_start_with_no_extensions_reads_nothing_unless_it_names_one_by_hand() {
    let line = reading(SESSION, MODEL, 1);
    for (words, reads) in [
        ("omp --mode rpc", true),
        ("omp --mode rpc --no-extensions", false),
        ("omp --no-tools --no-extensions --mode rpc", false),
        ("omp --mode rpc --no-extensions -e ./context.ts", true),
        ("omp --mode rpc --no-extensions --extension=./context.ts", true),
    ] {
        let (to_omp, updates) = bridged(&mut bridge(words), &status(&line));
        assert!(to_omp.is_empty(), "{words}: nothing is sent to omp: {to_omp:?}");
        assert_eq!(!updates.is_empty(), reads, "{words}: {updates:?}");
    }
}

/// The update that the bridge tells the engine for a reading, made by the bridge as it would be.
fn told_by_bridge(generation: u64) -> Value {
    let (_, updates) = bridged(&mut bridge("omp --mode rpc"), &status(&reading(SESSION, MODEL, generation)));
    updates.into_iter().next().expect("the bridge kept it")
}

#[test]
fn the_thread_is_told_the_categories_that_omp_estimated_and_a_window_that_comes_later_is_told_them_again() {
    let mut talk = omp_thread();
    talk.update(told_by_bridge(1));
    let told = talk.heard();
    let parts = parts_told(&told);
    assert_eq!(parts.len(), 1, "{told:?}");
    let (snapshot, older) = &parts[0];
    assert!(!older, "a reading that came now is from now");
    assert_eq!((snapshot.source, snapshot.window, snapshot.total, snapshot.free, snapshot.buffer), (Source::Agent, Some(200_000), Some(31_200), Some(148_800), Some(20_000)));
    assert_eq!(snapshot.categories.iter().map(|category| category.id.as_str()).collect::<Vec<_>>(), ["system_prompt", "tools", "conversation"]);
    assert!(snapshot.categories.iter().all(|category| category.measure == Measure::Estimated), "the counts are omp's estimates and say so");
    assert_eq!((snapshot.basis.session.as_deref(), snapshot.basis.model.as_deref()), (Some(SESSION), Some(MODEL)), "it is of this session and this model");
    assert!(snapshot.basis.who.is_some() && snapshot.at > 0, "and for this agent, at the moment it came");
    assert!(told.iter().all(|event| !matches!(event, chat::Event::Note { .. })), "it is no note of the Thread: {told:?}");
    assert!(talk.sent_methods().iter().all(|method| method.as_str() != "session/prompt"), "nothing was asked of omp for it: {:?}", talk.sent_methods());
    // A window that comes later has what the Thread holds at once, as it was made and from now; a message of the person makes it older and does not take it away.
    talk.says(chat::Input::Resend);
    let late = parts_told(&talk.heard());
    assert_eq!(late.len(), 1, "a window that was not there is told what the Thread holds");
    assert_eq!((late[0].0.at, late[0].1), (snapshot.at, false));
    talk.says(chat::Input::Say { text: "and now something else".into(), files: Vec::new() });
    talk.heard();
    talk.says(chat::Input::Resend);
    let after = parts_told(&talk.heard());
    assert_eq!(after.len(), 1);
    assert_eq!((after[0].0.at, after[0].1), (snapshot.at, true), "it is not drawn as if it were the context now");
}

#[test]
fn a_reading_that_is_not_of_this_thread_is_not_held_even_if_the_bridge_let_it_by() {
    let mut talk = omp_thread();
    talk.update(told_by_bridge(1));
    let first = parts_told(&talk.heard());
    assert_eq!(first.len(), 1);
    // The engine and the Thread each bind what they are told to the session and the model: a reading of another one does not take the place of this one's.
    for (session, model) in [("s9", MODEL), (SESSION, "openai/gpt-5")] {
        let foreign = omp_status::read(&reading(session, model, 2).to_string()).expect("a reading");
        talk.update(omp_status::update_of(&foreign));
        talk.heard();
        talk.says(chat::Input::Resend);
        let held = parts_told(&talk.heard());
        assert_eq!(held.len(), 1, "{session} {model}");
        assert_eq!(held[0].0.at, first[0].0.at, "{session} {model}: the reading of this session and model stays");
        assert_eq!((held[0].0.basis.session.as_deref(), held[0].0.basis.model.as_deref()), (Some(SESSION), Some(MODEL)));
    }
}

#[test]
fn only_a_thread_of_omp_reads_it_and_a_fact_with_no_reading_in_it_tells_nothing() {
    let mut other = Talk::new(chatty());
    other.up();
    other.heard();
    other.update(told_by_bridge(1));
    assert!(parts_told(&other.heard()).is_empty(), "the status of omp's extension is no data of another agent");
    let mut talk = omp_thread();
    talk.update(json!({"sessionUpdate": omp_status::KIND}));
    talk.update(json!({"sessionUpdate": omp_status::KIND, "session": SESSION, "model": MODEL, "generation": "1", "parts": {}}));
    assert!(parts_told(&talk.heard()).is_empty(), "an update that has no reading in it tells no parts");
}
