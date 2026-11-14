//! What the helper frames of omp's RPC come to in the Thread: the facts of a helper's progress (stage, model, cost, context, how far it says it is,
//! retry), the IRC cards that reach it, and its own words. The frames are HAND-MADE, from the field names of omp's `AgentProgress` and of the
//! `subagent_*` frames of its wire (`rpc-wire.generated.ts`, as read in the study of its Agent Hub); no real omp runs here. The order and the volume
//! of a real helper's frames are for a real run to settle.

use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use crate::acp::wire::Message;

/// The frame that says a helper began: it is known from here on, and a progress frame for an id that never began is ignored.
const BEGAN: &str = r#"{"type":"subagent_lifecycle","payload":{"index":0,"id":"Scout","agent":"explore","agentSource":"bundled","status":"running","description":"Look at the loaders","parentToolCallId":"call-1","sessionFile":"/tmp/helper/scout.jsonl"}}"#;

/// A Thread of omp that is in a turn, and the bridge that talks to it.
fn in_a_turn() -> (Talk, OmpRpcBridge) {
    let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    (talk, OmpRpcBridge::new())
}

/// What the Thread was told by one frame of omp's.
fn tell(talk: &mut Talk, bridge: &mut OmpRpcBridge, line: &str) -> Vec<chat::Event> {
    let (_, told) = bridge.from_rpc(line);
    for message in told {
        match message {
            Message::Notice { params, .. } => talk.update(params["update"].clone()),
            other => panic!("{line}: a notice was wanted, not {other:?}"),
        }
    }
    talk.heard()
}

/// A progress frame of omp's: the record of the helper's progress is its `AgentProgress`.
fn progress(record: Value) -> String {
    json!({"type": "subagent_progress", "payload": {"index": 0, "agent": "explore", "agentSource": "bundled", "task": "Scout", "parentToolCallId": "call-1", "progress": record}}).to_string()
}

/// The helpers as the last roster that the window was told has them.
fn last_roster(told: &[chat::Event]) -> Vec<plan::Subagent> {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Subagents { items } => Some(items.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a roster in {told:?}"))
}

/// What the window is told of the helper's glance, as the wire of the window writes it: the keys that are there.
fn glance_of(told: &[chat::Event]) -> Value {
    serde_json::to_value(&last_roster(told)[0].glance).expect("JSON")
}

#[test]
fn the_counts_of_a_progress_frame_reach_the_window_with_the_helper() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let told = tell(&mut talk, &mut bridge, &progress(json!({"id": "Scout", "status": "running", "toolCount": 3, "tokens": 1400, "durationMs": 2500, "currentTool": "grep"})));
    let glance = last_roster(&told)[0].glance.clone().expect("what the helper has done is told");
    assert_eq!((glance.tool_count, glance.tokens, glance.millis, glance.tool.as_deref()), (3, 1400, 2500, Some("grep")));
    // The file of its conversation is the helper's too: a window that comes later asks for the words by it.
    assert_eq!(last_roster(&told)[0].session_file.as_deref(), Some("/tmp/helper/scout.jsonl"));
}

#[test]
fn the_facts_of_a_progress_frame_reach_the_window_with_the_helper() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let told = tell(
        &mut talk,
        &mut bridge,
        &progress(json!({
            "id": "Scout", "status": "running", "toolCount": 3, "tokens": 1400, "durationMs": 2500, "currentTool": "grep",
            "stage": "Reading the loaders", "resolvedModel": "anthropic/claude-sonnet-4-5:high", "cost": 0.0412,
            "contextTokens": 12300, "contextWindow": 200000, "completionPercent": 60,
            "retryState": {"attempt": 2, "maxAttempts": 5, "delayMs": 4000, "errorMessage": "rate limited", "startedAtMs": 1}
        })),
    );
    let glance = glance_of(&told);
    assert_eq!(glance["stage"], "Reading the loaders");
    assert_eq!(glance["model"], "anthropic/claude-sonnet-4-5", "the thinking level that omp adds after a colon is no part of the model's name");
    assert_eq!(glance["cost_micros"], 41_200, "a cost is kept as a whole number of millionths of a dollar");
    assert_eq!(glance["context"], 12_300);
    assert_eq!(glance["percent"], 60);
    assert_eq!(glance["retry"], 2);
}

#[test]
fn the_model_is_the_identity_omp_gives_without_a_level_where_it_gives_one() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    // A model whose own id has a colon in it keeps it: only a level that omp added is cut.
    let told = tell(&mut talk, &mut bridge, &progress(json!({"id": "Scout", "status": "running", "resolvedModelIdentity": "ollama/llama3:8b", "resolvedModel": "ollama/llama3:8b:low"})));
    assert_eq!(glance_of(&told)["model"], "ollama/llama3:8b");
    let told = tell(&mut talk, &mut bridge, &progress(json!({"id": "Scout", "status": "running", "toolCount": 2, "resolvedModel": "ollama/llama3:8b"})));
    assert_eq!(glance_of(&told)["model"], "ollama/llama3:8b", "with no level named after the colon, the colon is the model's own");
}

#[test]
fn a_frame_that_has_none_of_the_facts_tells_none_and_what_is_no_fact_is_left_out() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let told = tell(&mut talk, &mut bridge, &progress(json!({"id": "Scout", "status": "running", "toolCount": 1, "tokens": 10, "durationMs": 100})));
    let glance = glance_of(&told);
    for key in ["stage", "model", "cost_micros", "context", "percent", "retry"] {
        assert!(glance.get(key).is_none(), "a frame that does not say {key} tells none: {glance}");
    }
    // A cost of nothing says nothing, and so does a stage of blanks, a retry that names no attempt, a number that is no number.
    let told = tell(
        &mut talk,
        &mut bridge,
        &progress(json!({
            "id": "Scout", "status": "running", "toolCount": 2, "stage": "  \n ", "resolvedModel": "  ", "cost": 0, "contextTokens": 0,
            "completionPercent": "soon", "retryState": {"maxAttempts": 5}
        })),
    );
    let glance = glance_of(&told);
    for key in ["stage", "model", "cost_micros", "context", "percent", "retry"] {
        assert!(glance.get(key).is_none(), "nothing in the frame is a fact of {key}: {glance}");
    }
    // A cost below zero is none, a percent above a hundred is a hundred, and a stage with control characters in it is one line without them.
    let told = tell(
        &mut talk,
        &mut bridge,
        &progress(json!({"id": "Scout", "status": "running", "toolCount": 3, "cost": -2.5, "completionPercent": 250, "stage": "Reading\u{1b}[2J the\nloaders"})),
    );
    let glance = glance_of(&told);
    assert!(glance.get("cost_micros").is_none(), "{glance}");
    assert_eq!(glance["percent"], 100);
    assert_eq!(glance["stage"], "Reading [2J the loaders");
}

#[test]
fn a_stage_is_cut_whole_at_eighty_letters_and_a_fact_that_is_not_told_again_is_gone() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let told = tell(&mut talk, &mut bridge, &progress(json!({"id": "Scout", "status": "running", "toolCount": 1, "stage": "é".repeat(120), "retryState": {"attempt": 1}})));
    let glance = glance_of(&told);
    assert_eq!(glance["stage"].as_str().map(|stage| stage.chars().count()), Some(80), "eighty, the last of them the mark of the cut: {glance}");
    assert_eq!(glance["retry"], 1);
    // omp clears the retry when it is over and the stage when the helper has none: the next record says neither, and the window is told neither.
    let told = tell(&mut talk, &mut bridge, &progress(json!({"id": "Scout", "status": "running", "toolCount": 2})));
    let glance = glance_of(&told);
    assert!(glance.get("retry").is_none() && glance.get("stage").is_none(), "{glance}");
}

#[test]
fn the_facts_are_said_in_one_quiet_line_of_short_words_for_the_ones_that_are_there() {
    let glance = |fields: Value| -> plan::Glance {
        let mut record = json!({"tool_count": 3, "tokens": 1400, "millis": 2500});
        record.as_object_mut().expect("an object").extend(fields.as_object().expect("an object").clone());
        serde_json::from_value(record).expect("a glance")
    };
    let all = glance(json!({"stage": "Reading the loaders", "model": "anthropic/claude-sonnet-4-5", "cost_micros": 41_200, "context": 12_000, "percent": 60, "retry": 2}));
    assert_eq!(all.facts_words(false).as_deref(), Some("Reading the loaders \u{b7} claude-sonnet-4-5 \u{b7} $0.04 \u{b7} 12k tokens \u{b7} 60% \u{b7} retry 2"));
    // One that is over has no step it is at, no way to go and no retry it sleeps in: only what was true of the whole of it.
    assert_eq!(all.facts_words(true).as_deref(), Some("claude-sonnet-4-5 \u{b7} $0.04 \u{b7} 12k tokens"));
    // What is not told is not said, and there is no dash for it.
    assert_eq!(glance(json!({"stage": "Reading", "cost_micros": 41_200})).facts_words(false).as_deref(), Some("Reading \u{b7} $0.04"));
    assert_eq!(glance(json!({})).facts_words(false), None, "the counts of its work are no facts of this line");
    // The model is named by its id; a cost that rounds to nothing is under a cent; a context says its size the way the rest of the window does.
    assert_eq!(glance(json!({"model": "openrouter/anthropic/claude-3.5-sonnet"})).facts_words(false).as_deref(), Some("claude-3.5-sonnet"));
    assert_eq!(glance(json!({"cost_micros": 2_000})).facts_words(false).as_deref(), Some("<$0.01"));
    assert_eq!(glance(json!({"cost_micros": 1_234_560})).facts_words(false).as_deref(), Some("$1.23"));
    assert_eq!(glance(json!({"context": 12_300})).facts_words(false).as_deref(), Some("12.3k tokens"));
    assert_eq!(glance(json!({"context": 900})).facts_words(false).as_deref(), Some("900 tokens"));
}

// ---- the IRC cards (b1541) ---------------------------------------------------------------------------------------------------------------------

/// What omp's `irc-bridge.ts` makes of a message that reaches the agent: `customType` is `irc:incoming`, `content` is an envelope for the model and not
/// for people, and the words are `details.message` (hand-made from that source as the study read it; no real omp ran).
const IRC_IN: &str = r#"{"type":"irc_message","message":{"role":"custom","customType":"irc:incoming","content":"<irc from=\"Scout\">found the loaders</irc>","display":true,"timestamp":1,"details":{"id":"m1","from":"Scout","message":"found the loaders in src/load.rs","replyTo":"main"},"attribution":"agent"}}"#;
/// A relay between two helpers, which the main window sees and omp does not keep: `content` is `[IRC `a` -> `b`] body` and the words are in `details`.
const IRC_RELAY: &str = r#"{"type":"irc_message","message":{"role":"custom","customType":"irc:relay","content":"[IRC `Scout` -> `Reader`] check src/load.rs","display":true,"timestamp":2,"details":{"from":"Scout","to":"Reader","body":"check src/load.rs"},"attribution":"agent"}}"#;

/// The notes that the window was told, in order, by whether they are an error.
fn notes(told: &[chat::Event]) -> Vec<(String, bool)> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad } => Some((text.clone(), *bad)), _ => None }).collect()
}

#[test]
fn an_irc_message_that_reaches_the_agent_is_a_quiet_note_of_the_thread_with_who_sent_it() {
    let (mut talk, mut bridge) = in_a_turn();
    let told = tell(&mut talk, &mut bridge, IRC_IN);
    assert_eq!(notes(&told), [("IRC from Scout: found the loaders in src/load.rs".to_string(), false)], "{told:?}");
}

#[test]
fn a_relay_between_two_helpers_says_from_whom_to_whom() {
    let (mut talk, mut bridge) = in_a_turn();
    let told = tell(&mut talk, &mut bridge, IRC_RELAY);
    assert_eq!(notes(&told), [("IRC Scout -> Reader: check src/load.rs".to_string(), false)], "{told:?}");
}

#[test]
fn the_window_and_the_engine_word_an_irc_message_alike_and_one_with_no_words_is_no_note() {
    use crate::acp::omp_rpc::{RpcEvent, RpcStdoutFrame, parse_stdout_frame, translate_event_to_chat};
    let event = |line: &str| match parse_stdout_frame(line) {
        Some(RpcStdoutFrame::Event(event)) => event,
        other => panic!("{line} is an event of omp's, not {other:?}"),
    };
    assert_eq!(translate_event_to_chat(&event(IRC_IN), 1), [chat::Event::Note { text: "IRC from Scout: found the loaders in src/load.rs".into(), bad: false }]);
    assert!(matches!(event(IRC_RELAY), RpcEvent::IrcMessage { .. }));
    // The envelope is for the model: a card that has no `details` says nothing, and so does a card with no sender or empty words.
    for line in [
        r#"{"type":"irc_message","message":{"role":"custom","customType":"irc:incoming","content":"<irc>hello</irc>","display":true,"timestamp":1}}"#,
        r#"{"type":"irc_message","message":{"role":"custom","customType":"irc:incoming","details":{"from":"Scout","message":"  \n "}}}"#,
        r#"{"type":"irc_message","message":{"role":"custom","customType":"irc:relay","details":{"from":"Scout","to":"Reader"}}}"#,
        r#"{"type":"irc_message"}"#,
    ] {
        let (mut talk, mut bridge) = in_a_turn();
        assert!(notes(&tell(&mut talk, &mut bridge, line)).is_empty(), "{line}");
        assert!(translate_event_to_chat(&event(line), 1).is_empty(), "{line}");
    }
}

#[test]
fn what_a_peer_wrote_is_one_line_without_what_turns_it_round_and_is_cut_whole() {
    let hostile = json!({"type": "irc_message", "message": {"role": "custom", "customType": "irc:incoming", "details": {
        "from": "Sc\u{202e}out\u{7}", "message": format!("first line\nsecond line\u{1b}[2J {}", "word ".repeat(120))
    }}})
    .to_string();
    let (mut talk, mut bridge) = in_a_turn();
    let told = tell(&mut talk, &mut bridge, &hostile);
    let [(said, false)] = <[(String, bool); 1]>::try_from(notes(&told)).expect("one note") else { panic!("{told:?}") };
    assert!(said.starts_with("IRC from Scout: first line second line [2J word word"), "{said:?}");
    assert!(!said.chars().any(|c| crate::wire::is_turning(c) || (c.is_control() && c != ' ')), "{said:?}");
    assert!(said.chars().count() <= 300 && said.ends_with('\u{2026}'), "cut whole, with the mark of the cut: {} {said:?}", said.chars().count());
}

// ---- the helper's own words in its card (b1542) --------------------------------------------------------------------------------------------------

/// A `subagent_event` frame of helper `id`: `payload{id, event}` and nothing else, the event being one of the helper's own session (hand-made, from the
/// table of the study: `message_update` carries the whole partial message as it stands, and the delta that this update added).
fn helper_frame_of(id: &str, event: Value) -> String {
    json!({"type": "subagent_event", "payload": {"id": id, "event": event}}).to_string()
}

fn helper_frame(event: Value) -> String {
    helper_frame_of("Scout", event)
}

/// The growth of the answer (`text_delta`) or of the thinking (`thinking_delta`) of helper `id`: `whole` is the message as it stands, `delta` what this update added.
fn grew_of(id: &str, kind: &str, whole: &str, delta: &str) -> String {
    let block = if kind == "thinking_delta" { json!({"type": "thinking", "thinking": whole}) } else { json!({"type": "text", "text": whole}) };
    helper_frame_of(
        id,
        json!({"type": "message_update", "message": {"role": "assistant", "content": [block]}, "assistantMessageEvent": {"type": kind, "delta": delta, "contentIndex": 0}}),
    )
}

fn grew(kind: &str, whole: &str, delta: &str) -> String {
    grew_of("Scout", kind, whole, delta)
}

/// The end of a message of the helper: omp says the whole message again, and what it holds is already told by the deltas.
fn message_ended_of(id: &str, whole: &str) -> String {
    helper_frame_of(id, json!({"type": "message_end", "message": {"role": "assistant", "content": [{"type": "text", "text": whole}]}}))
}

fn message_ended(whole: &str) -> String {
    message_ended_of("Scout", whole)
}

fn tool_began(id: &str, name: &str, args: Value) -> String {
    helper_frame(json!({"type": "tool_execution_start", "toolCallId": id, "toolName": name, "args": args, "intent": "look"}))
}

fn tool_ended(id: &str, name: &str) -> String {
    helper_frame(json!({"type": "tool_execution_end", "toolCallId": id, "toolName": name, "result": {"content": [{"type": "text", "text": "fn load() {}"}]}, "isError": false}))
}

/// The card of helper `Scout` in the Thread: the call `call-1` began it (the roster has it so), and its rows say `call-1:Scout` is their parent.
const CARD: &str = "call-1:Scout";

/// A row of the helper's card as the Thread was told it: `(kind, id, lines, ok)`, in the order the rows began; a row that ended says what it holds and how.
fn card_rows(told: &[chat::Event]) -> Vec<(String, String, Vec<String>, bool)> {
    let mut rows: Vec<(String, String, Vec<String>, bool)> = Vec::new();
    for event in told {
        match event {
            chat::Event::ToolBegan { id, kind, parent: Some(parent), .. } if parent == CARD => rows.push((kind.clone(), id.clone(), Vec::new(), true)),
            chat::Event::ToolEnded { id, details, ok, .. } => {
                if let Some(row) = rows.iter_mut().find(|row| &row.1 == id) {
                    row.2 = details.iter().filter_map(|detail| if let crate::acp::Detail::Output(line) = detail { Some(line.clone()) } else { None }).collect();
                    row.3 = *ok;
                }
            }
            _ => {}
        }
    }
    rows
}

fn kinds(rows: &[(String, String, Vec<String>, bool)]) -> Vec<&str> {
    rows.iter().map(|row| row.0.as_str()).collect()
}

#[test]
fn what_a_helper_says_is_one_row_of_its_card_made_of_all_its_deltas_and_stands_before_the_tool_it_calls_next() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let (mut told, mut whole) = (Vec::new(), String::new());
    for chunk in ["Found ", "the loaders ", "in src/load.rs."] {
        whole.push_str(chunk);
        told.extend(tell(&mut talk, &mut bridge, &grew("text_delta", &whole, chunk)));
    }
    assert!(card_rows(&told).is_empty(), "a message that has not ended is no row yet, and there is never a row for each delta: {told:?}");
    told.extend(tell(&mut talk, &mut bridge, &tool_began("c1", "read", json!({"path": "src/load.rs"}))));
    told.extend(tell(&mut talk, &mut bridge, &tool_ended("c1", "read")));
    told.extend(tell(&mut talk, &mut bridge, &message_ended(&whole)));
    let rows = card_rows(&told);
    assert_eq!(kinds(&rows), ["helper_text", "read"], "the words came first, and the helper's own tool row after them: {rows:?}");
    assert_eq!(rows[0].2, ["Found the loaders in src/load.rs."], "all the deltas, once");
    assert_eq!(rows[1].1, "Scout:c1");
}

#[test]
fn what_a_helper_thinks_is_a_row_of_its_own_kind_before_its_answer_and_a_message_with_no_deltas_is_read_whole() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let mut told = tell(&mut talk, &mut bridge, &grew("thinking_delta", "Where are they?", "Where are they?"));
    told.extend(tell(&mut talk, &mut bridge, &grew("text_delta", "In src/load.rs.", "In src/load.rs.")));
    told.extend(tell(&mut talk, &mut bridge, &message_ended("In src/load.rs.")));
    let rows = card_rows(&told);
    assert_eq!(kinds(&rows), ["helper_thought", "helper_text"], "{rows:?}");
    assert_eq!((rows[0].2.clone(), rows[1].2.clone()), (vec!["Where are they?".to_string()], vec!["In src/load.rs.".to_string()]));
    // A message that omp ended without a delta of it (the event filter of a host may leave them out) is read from the message that the end carries.
    let told = tell(&mut talk, &mut bridge, &message_ended("It said it whole."));
    assert_eq!(card_rows(&told).iter().map(|row| row.2.clone()).collect::<Vec<_>>(), [vec!["It said it whole.".to_string()]], "{told:?}");
}

#[test]
fn a_long_paragraph_is_kept_whole_in_lines_that_the_transcript_does_not_cut_and_the_card_joins_them_again() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let paragraph = "the loaders read a line and a word ".repeat(30).trim_end().to_string();
    let first = "Second paragraph.";
    let said = format!("{paragraph}\n\n{first}");
    let mut told = tell(&mut talk, &mut bridge, &grew("text_delta", &said, &said));
    told.extend(tell(&mut talk, &mut bridge, &message_ended(&said)));
    let rows = card_rows(&told);
    assert_eq!(kinds(&rows), ["helper_text"], "{rows:?}");
    assert!(rows[0].2.len() > 3 && rows[0].2.iter().all(|line| line.chars().count() <= 160), "no line is cut at the 160 letters that the transcript keeps: {:?}", rows[0].2);
    let details: Vec<crate::acp::Detail> = rows[0].2.iter().cloned().map(crate::acp::Detail::Output).collect();
    assert_eq!(crate::chat_tools::paragraphs(&details), [paragraph, first.to_string()], "the lines of a paragraph are one paragraph again, and the paragraphs are two");
}

#[test]
fn a_message_of_many_lines_is_rows_that_the_transcript_does_not_cut_in_their_middle() {
    // The transcript keeps the first six lines of what a call printed and the last ten, and says how many are left between: a row holds at most the sixteen
    // that it keeps whole, and a message that is longer is several rows, whose lines go on.
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let paragraph = "the loaders read a line and a word ".repeat(170).trim_end().to_string();
    let mut told = tell(&mut talk, &mut bridge, &grew("text_delta", &paragraph, &paragraph));
    told.extend(tell(&mut talk, &mut bridge, &message_ended(&paragraph)));
    let rows = card_rows(&told);
    assert!(rows.len() >= 3 && kinds(&rows).iter().all(|kind| *kind == "helper_text"), "{} rows: {:?}", rows.len(), kinds(&rows));
    assert!(rows.iter().all(|row| (1..=16).contains(&row.2.len())), "at most sixteen lines in a row: {:?}", rows.iter().map(|row| row.2.len()).collect::<Vec<_>>());
    let all: Vec<crate::acp::Detail> = rows.iter().flat_map(|row| row.2.iter().cloned().map(crate::acp::Detail::Output)).collect();
    assert_eq!(crate::chat_tools::paragraphs(&all), [paragraph], "the lines of the rows go on from one to the next, and are one paragraph again");
}

#[test]
fn a_helper_is_given_at_most_two_hundred_rows_of_words_and_its_card_says_so_once() {
    // A transcript keeps 2,000 calls of a turn: a helper that never stops talking must not use them up for the calls of the others.
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let mut told = Vec::new();
    for n in 0..230 {
        let said = format!("note {n}");
        told.extend(tell(&mut talk, &mut bridge, &grew("text_delta", &said, &said)));
        told.extend(tell(&mut talk, &mut bridge, &message_ended(&said)));
    }
    let rows = card_rows(&told);
    assert_eq!(rows.iter().filter(|row| row.0 == "helper_text").count(), 200, "{} rows", rows.len());
    let last = rows.iter().rposition(|row| row.0 == "helper_text").expect("rows");
    assert_eq!(rows[last].2, ["note 199"], "the first two hundred are kept, and what comes after them is left out");
    let left_out: Vec<_> = rows.iter().filter(|row| row.2 == ["More words of this helper are left out."]).collect();
    assert_eq!(left_out.len(), 1, "said once: {:?}", rows.iter().map(|row| row.2.clone()).collect::<Vec<_>>().len());
}

#[test]
fn the_words_of_a_helper_that_was_never_seen_to_begin_have_no_card_to_stand_in_and_are_left_out() {
    let (mut talk, mut bridge) = in_a_turn();
    let told = tell(&mut talk, &mut bridge, &grew_of("Ghost", "text_delta", "Who am I?", "Who am I?"));
    let told: Vec<_> = told.into_iter().chain(tell(&mut talk, &mut bridge, &message_ended_of("Ghost", "Who am I?"))).collect();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::ToolBegan { kind, .. } if kind.starts_with("helper_"))), "{told:?}");
}

#[test]
fn the_words_of_two_helpers_are_rows_of_their_own_cards() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    tell(&mut talk, &mut bridge, &BEGAN.replace("Scout", "Reader").replace("/tmp/helper/scout.jsonl", "/tmp/helper/reader.jsonl"));
    let mut told = tell(&mut talk, &mut bridge, &grew_of("Scout", "text_delta", "From Scout.", "From Scout."));
    told.extend(tell(&mut talk, &mut bridge, &grew_of("Reader", "text_delta", "From Reader.", "From Reader.")));
    told.extend(tell(&mut talk, &mut bridge, &message_ended_of("Reader", "From Reader.")));
    told.extend(tell(&mut talk, &mut bridge, &message_ended_of("Scout", "From Scout.")));
    let parents: Vec<(String, Option<String>)> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::ToolBegan { kind, parent, .. } if kind == "helper_text" => Some((kind.clone(), parent.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(parents, [("helper_text".to_string(), Some("call-1:Reader".to_string())), ("helper_text".to_string(), Some("call-1:Scout".to_string()))], "{told:?}");
}

#[test]
fn an_irc_card_inside_a_helper_is_a_note_row_of_its_card_and_no_note_of_the_thread() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let message = serde_json::from_str::<Value>(IRC_IN).expect("JSON")["message"].clone();
    let mut told = tell(&mut talk, &mut bridge, &grew("text_delta", "Looking.", "Looking."));
    told.extend(tell(&mut talk, &mut bridge, &helper_frame(json!({"type": "irc_message", "message": message}))));
    let rows = card_rows(&told);
    assert_eq!(kinds(&rows), ["helper_text", "helper_note"], "what the helper had said stands before the card that came after it: {rows:?}");
    assert_eq!(rows[1].2, ["IRC from Scout: found the loaders in src/load.rs"]);
    assert!(notes(&told).is_empty(), "the helper's IRC is in its card, not among the Thread's own notes: {told:?}");
}

#[test]
fn a_helper_that_ends_says_what_it_had_said_and_has_no_row_for_what_it_never_said() {
    let (mut talk, mut bridge) = in_a_turn();
    tell(&mut talk, &mut bridge, BEGAN);
    let mut told = tell(&mut talk, &mut bridge, &grew("text_delta", "Done: the loader is in src/load.rs.", "Done: the loader is in src/load.rs."));
    told.extend(tell(&mut talk, &mut bridge, &BEGAN.replace("\"running\"", "\"completed\"")));
    assert_eq!(card_rows(&told).iter().map(|row| row.2.clone()).collect::<Vec<_>>(), [vec!["Done: the loader is in src/load.rs.".to_string()]], "{told:?}");
    // Blank words are no row, and a helper that began and ended with none has none.
    let told = tell(&mut talk, &mut bridge, &grew("text_delta", "  \n ", "  \n "));
    let told: Vec<_> = told.into_iter().chain(tell(&mut talk, &mut bridge, &message_ended("  "))).collect();
    assert!(card_rows(&told).is_empty(), "{told:?}");
}
