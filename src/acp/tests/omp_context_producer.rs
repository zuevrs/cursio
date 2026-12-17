//! The extension that makes the status line `cursio.context.v1` (`extensions/omp_context.ts`, put in by `cursio hooks install omp --context`) against the reader that was there first (`omp_status`,
//! `omp_context_channel.rs`): that the two say the same key, the same ids and the same limits, that what the extension said is a whole reading, and what the bridge and the Thread make of the lines of
//! one life of a Thread in the order omp says them, including the first reading of a session that omp says before the bridge has been told that it is in it.
//!
//! The four lines of `recorded_lines.jsonl` are the text of the status frames that the extension said, word for word, when it was run against a stand-in of omp's extension host
//! (`src/plugins/omp_context/stand_in_host.mjs`: the events and the context that omp 19.7.1's extension types describe, with a context of 31200 tokens in a window of 200000): a Thread's first reading, a turn
//! that ended, a compaction, and a resume of another session. No omp runs and nothing is installed; what a real omp says is a fact that this file does not claim. The check that the extension still says exactly
//! those lines runs where `CURSIO_TEST_NODE` names a node (`the_extension_still_says_what_was_recorded_against_the_stand_in_host`).

use super::*;
use crate::acp::context_parts::omp_status;
use crate::acp::omp_rpc::OmpRpcBridge;
use crate::acp::wire::Message;
use crate::chat::parts::{Known, Snapshot};
use crate::plugins::omp_context::SOURCE;

const MODEL: &str = "anthropic/claude-sonnet-4-5";

/// What the extension said, in the order it said it, as the stand-in host printed it (one line each): session `s1` at generation 1001 before any turn, the same generation when a turn ended, 1002 after a
/// compaction, and 1003 for the session `s2` that was resumed.
const RECORDED: &str = include_str!("../../plugins/omp_context/recorded_lines.jsonl");

/// What the Thread is told for the first line, with the moment taken out (`at` is 0): the snapshot that the window tests of the tray and the report draw (`omp_extension_views.rs`).
const FIRST_TOLD: &str = include_str!("../../plugins/omp_context/first_reading_told.json");

/// The line that the extension said `at`th.
fn line(at: usize) -> &'static str {
    RECORDED.lines().nth(at).expect("four lines were recorded")
}

/// The words of a list that a constant of the extension holds: `const NAME = ["a", "b"];`.
fn list_in(source: &str, name: &str) -> Vec<String> {
    let from = source.find(&format!("const {name} = [")).unwrap_or_else(|| panic!("{name} is in the extension"));
    let rest = &source[from..];
    let inside = &rest[rest.find('[').expect("a list") + 1..rest.find(']').expect("a list that ends")];
    inside.split(',').map(|item| item.trim().trim_matches('"').to_string()).filter(|item| !item.is_empty()).collect()
}

/// The number that a constant of the extension holds: `const NAME = 1000;`, `const NAME = 16 * 1024;`.
fn number_in(source: &str, name: &str) -> u64 {
    let head = format!("const {name} = ");
    let from = source.find(&head).unwrap_or_else(|| panic!("{name} is in the extension")) + head.len();
    let words = source[from..].split(';').next().expect("a statement");
    words.split('*').map(|factor| factor.trim().parse::<u64>().unwrap_or_else(|_| panic!("{name}: {words}"))).product()
}

/// A line of the form with a window and one category, for the limits.
fn small(window: u64, tokens: u64) -> String {
    json!({"v": 1, "session": "S", "model": "m/x", "generation": 1, "contextWindow": window, "usedTokens": tokens, "categories": [{"id": "messages", "tokens": tokens}]}).to_string()
}

#[test]
fn the_extension_and_the_reader_say_the_same_key_the_same_ids_and_the_same_limits() {
    assert!(SOURCE.lines().next().is_some_and(|first| first.contains("cursio-extension:")), "it says whose it is on its first line");
    assert!(SOURCE.contains(&format!("const KEY = \"{}\";", omp_status::KEY)), "the key that the reader takes is the key that the extension says");
    // Every id that the extension lists is one the reader names: a line with one category of each is read with as many.
    let ids = list_in(SOURCE, "CATEGORIES");
    assert_eq!(ids.len(), 6, "omp's six categories: {ids:?}");
    let each = json!({
        "v": 1, "session": "S", "model": "m/x", "generation": 1, "contextWindow": 200000, "usedTokens": 6000, "freeTokens": 174000, "autoCompactBufferTokens": 20000,
        "categories": ids.iter().map(|id| json!({"id": id, "tokens": 1000})).collect::<Vec<_>>(),
    });
    let reading = omp_status::read(&each.to_string()).expect("a reading");
    assert_eq!(reading.parts.categories.len(), ids.len(), "a category that the reader does not name would be left out: {ids:?}");
    // The extension keeps to the limits that the reader reads a line within: what it would say outside them is no reading there.
    let (least, most, bytes) = (number_in(SOURCE, "LEAST_WINDOW"), number_in(SOURCE, "MOST_TOKENS"), number_in(SOURCE, "MOST_BYTES"));
    assert!(omp_status::read(&small(least, 500)).is_some() && omp_status::read(&small(least - 1, 500)).is_none(), "the smallest window is {least}");
    assert!(omp_status::read(&small(most, 500)).is_some() && omp_status::read(&small(most + 1, 500)).is_none(), "the most that a count may be is {most}");
    let text = small(200_000, 500);
    let padded = |size: u64| format!("{text}{}", " ".repeat(size as usize - text.len()));
    assert!(omp_status::read(&padded(bytes)).is_some() && omp_status::read(&padded(bytes + 1)).is_none(), "the longest line is {bytes} bytes");
}

#[test]
fn every_line_the_extension_said_in_a_life_of_a_thread_is_a_whole_reading() {
    assert_eq!(RECORDED.lines().count(), 4);
    let seen: Vec<_> = RECORDED.lines().map(|text| omp_status::read(text).unwrap_or_else(|| panic!("{text} is a reading"))).collect();
    let said = |at: usize| (seen[at].session.as_str(), seen[at].model.as_str(), seen[at].generation, seen[at].parts.total, seen[at].parts.free, seen[at].parts.buffer);
    assert_eq!(said(0), ("s1", MODEL, 1001, Some(31_200), Some(148_800), Some(20_000)));
    assert_eq!(said(1), ("s1", MODEL, 1001, Some(41_200), Some(138_800), Some(20_000)));
    assert_eq!(said(2), ("s1", MODEL, 1002, Some(20_500), Some(159_500), Some(20_000)));
    assert_eq!(said(3), ("s2", MODEL, 1003, Some(24_000), Some(156_000), Some(20_000)));
    for reading in &seen {
        assert_eq!(reading.parts.window, Some(200_000));
        assert_eq!(reading.parts.categories.len(), 6, "all six of omp's categories");
        let made: u64 = reading.parts.categories.iter().filter_map(|category| category.tokens).sum();
        assert_eq!(Some(made), reading.parts.total, "what the categories make is the total that was said");
    }
    // A turn that ended has more messages than the first reading, and the compaction took them down and left the rest.
    let messages = |at: usize| seen[at].parts.category(Known::CONVERSATION).and_then(|category| category.tokens);
    assert_eq!((messages(0), messages(1), messages(2), messages(3)), (Some(16_700), Some(26_700), Some(6_000), Some(9_500)));
}

/// The frame of omp's RPC mode for `ctx.ui.setStatus(key, text)`.
fn frame(key: &str, text: &str) -> String {
    json!({"type": "extension_ui_request", "id": "u1", "method": "setStatus", "statusKey": key, "statusText": text}).to_string()
}

/// The update of each notice that the bridge told the engine.
fn updates(notices: Vec<Message>) -> Vec<Value> {
    notices
        .into_iter()
        .filter_map(|message| match message {
            Message::Notice { method, params } if method == "session/update" => Some(params["update"].clone()),
            _ => None,
        })
        .collect()
}

/// The readings that what omp sent told the engine, as (session, generation).
fn readings(notices: Vec<Message>) -> Vec<(String, u64)> {
    updates(notices).iter().filter_map(omp_status::told).map(|reading| (reading.session, reading.generation)).collect()
}

fn rpc_bridge() -> OmpRpcBridge {
    OmpRpcBridge::for_command(&["omp".to_string(), "--mode".to_string(), "rpc".to_string()])
}

/// A bridge that is in the session `session` and in the model of the Thread, as `get_state` says them.
fn bridge_in(session: &str) -> OmpRpcBridge {
    let mut bridge = rpc_bridge();
    state(&mut bridge, session);
    bridge
}

/// What omp answers to `get_state`: the session it is in and its model.
fn state(bridge: &mut OmpRpcBridge, session: &str) -> Vec<Message> {
    let answer = json!({"id": "rpc_1", "type": "response", "command": "get_state", "success": true, "data": {"sessionId": session, "model": {"provider": "anthropic", "id": "claude-sonnet-4-5"}}});
    bridge.from_rpc(&answer.to_string()).1
}

fn said(bridge: &mut OmpRpcBridge, text: &str) -> Vec<Message> {
    bridge.from_rpc(&frame(omp_status::KEY, text)).1
}

fn parts_told(told: &[chat::Event]) -> Vec<(Snapshot, bool)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::ContextParts { parts, older } => Some((parts.clone(), *older)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_life_of_a_thread_is_kept_in_order_and_what_came_late_or_for_another_session_is_dropped() {
    let mut omp = bridge_in("s1");
    assert_eq!(readings(said(&mut omp, line(0))), [("s1".to_string(), 1001)], "the first reading, before a turn");
    assert_eq!(readings(said(&mut omp, line(1))), [("s1".to_string(), 1001)], "a turn that ended says its newer numbers in the same generation");
    assert_eq!(readings(said(&mut omp, line(2))), [("s1".to_string(), 1002)], "a compaction raises the generation");
    assert!(readings(said(&mut omp, line(1))).is_empty(), "the reading that was asked for before the compaction and came after it is a late reply");
    assert!(readings(said(&mut omp, line(3))).is_empty(), "the bridge is in s1 and is not asked to go to s2: a reading of s2 is of nothing it is in");
    // The Thread is told what the bridge kept, as the estimate of omp for this session and this model, and it holds the newest.
    let mut talk = omp_thread();
    let mut kept = bridge_in("s1");
    for text in [line(0), line(1), line(2), line(1)] {
        for update in updates(said(&mut kept, text)) {
            talk.update(update);
        }
    }
    let told = talk.heard();
    let messages = |parts: &Snapshot| parts.category(Known::CONVERSATION).and_then(|category| category.tokens);
    let seen: Vec<_> = parts_told(&told).iter().map(|(parts, older)| (parts.total, messages(parts), *older)).collect();
    assert_eq!(seen, [(Some(31_200), Some(16_700), false), (Some(41_200), Some(26_700), false), (Some(20_500), Some(6_000), false)], "three readings told, and the late one told no more");
    assert!(told.iter().all(|event| !matches!(event, chat::Event::Note { .. })), "none of it is a note of the Thread: {told:?}");
    talk.says(chat::Input::Resend);
    let held = parts_told(&talk.heard());
    assert_eq!(held.len(), 1, "a window that comes later is told what the Thread holds");
    assert_eq!((held[0].0.total, messages(&held[0].0), held[0].1), (Some(20_500), Some(6_000), false), "which is what the compaction left");
}

#[test]
fn the_snapshot_that_the_thread_is_told_for_the_first_line_is_the_one_the_window_tests_draw() {
    let mut talk = omp_thread();
    let mut omp = bridge_in("s1");
    for update in updates(said(&mut omp, line(0))) {
        talk.update(update);
    }
    let told = parts_told(&talk.heard());
    assert_eq!(told.len(), 1);
    let mut parts = told[0].0.clone();
    assert!(parts.at > 0, "it is stamped with the moment it came");
    parts.at = 0;
    let recorded: Snapshot = serde_json::from_str(FIRST_TOLD).expect("the snapshot that the window tests read");
    assert_eq!(
        parts,
        recorded,
        "the snapshot of the first line changed: put this in first_reading_told.json\n{}",
        serde_json::to_string_pretty(&parts).unwrap_or_default()
    );
}

#[test]
fn an_ordinary_status_is_what_it_was_beside_the_status_of_the_extension() {
    let mut omp = bridge_in("s1");
    let beside = frame("some.other.key", "busy");
    for text in [line(0), line(2)] {
        let before = updates(omp.from_rpc(&beside).1);
        let ours = updates(said(&mut omp, text));
        let after = updates(omp.from_rpc(&beside).1);
        for notices in [before, after] {
            assert_eq!(notices.len(), 1, "an ordinary status is one thought of the line: {notices:?}");
            assert_eq!(notices[0]["sessionUpdate"], "agent_thought_chunk");
            assert!(notices[0]["content"]["text"].as_str().is_some_and(|words| words.contains("some.other.key: busy")), "{notices:?}");
        }
        assert!(ours.iter().all(|update| update["sessionUpdate"] == omp_status::KIND), "what the extension says is never a thought or a note: {ours:?}");
    }
}

/// The `type` of each command that went to omp.
#[cfg(unix)]
fn types(lines: &[String]) -> Vec<String> {
    lines.iter().filter_map(|text| serde_json::from_str::<Value>(text).ok()).filter_map(|value| value["type"].as_str().map(str::to_string)).collect()
}

/// The Thread goes to the session `s2` by its file: the bridge asks omp to switch, and the extension says its first reading of the new session as it is there, before omp answers the switch.
#[cfg(unix)]
fn going_to_s2() -> OmpRpcBridge {
    let mut omp = bridge_in("s1");
    let load = json!({"jsonrpc": "2.0", "id": 7, "method": "session/load", "params": {"sessionId": "/h/.omp/agent/sessions/--w--/s2.jsonl", "cwd": "/w", "mcpServers": []}});
    let (sent, _) = omp.from_engine(&load.to_string());
    assert!(types(&sent).iter().any(|kind| kind == "switch_session"), "{sent:?}");
    omp
}

#[cfg(unix)]
#[test]
fn the_first_reading_of_a_session_that_omp_says_before_the_bridge_knows_it_is_kept_until_it_does() {
    let mut omp = going_to_s2();
    assert!(readings(said(&mut omp, line(3))).is_empty(), "the bridge is between two sessions: nothing is told yet");
    let (_, told) = omp.from_rpc(r#"{"id":"rpc_2","type":"response","command":"switch_session","success":true,"data":{"cancelled":false}}"#);
    assert!(readings(told).is_empty(), "the switch is not the state");
    let (_, told) = omp.from_rpc(r#"{"id":"rpc_3","type":"response","command":"get_messages","success":true,"data":{"messages":[]}}"#);
    assert!(readings(told).is_empty());
    let told = state(&mut omp, "s2");
    let answered = told.iter().position(|message| matches!(message, Message::Response { id, .. } if id == &json!(7)));
    let first = told.iter().position(|message| readings(vec![message.clone()]).len() == 1);
    assert!(first.is_some(), "the state says the session, and the reading that waited for it is told then: {told:?}");
    assert!(answered.is_some() && answered < first, "the open is answered before the first reading of the session it opened: {told:?}");
    assert_eq!(readings(told), [("s2".to_string(), 1003)]);
    // It is told once.
    assert!(readings(omp.from_rpc(&json!({"type": "agent_start"}).to_string()).1).is_empty());
}

#[cfg(unix)]
#[test]
fn a_reading_that_waited_for_a_session_is_dropped_when_the_bridge_ends_in_another() {
    let mut omp = going_to_s2();
    assert!(readings(said(&mut omp, line(3))).is_empty());
    // omp answers the switch, and the session that the bridge is in when it has read the state is not the one that was asked for.
    let (_, told) = omp.from_rpc(r#"{"id":"rpc_2","type":"response","command":"switch_session","success":true,"data":{"cancelled":false}}"#);
    assert!(readings(told).is_empty(), "the switch is not the state");
    assert!(readings(state(&mut omp, "s3")).is_empty(), "the bridge is in s3, and the reading is of s2");
    assert!(readings(state(&mut omp, "s2")).is_empty(), "and it is not kept for a later time that the bridge is in s2");
}

#[cfg(unix)]
#[test]
fn what_waited_for_a_switch_that_omp_would_not_make_is_dropped_with_it() {
    let mut omp = going_to_s2();
    assert!(readings(said(&mut omp, line(3))).is_empty());
    let (_, told) = omp.from_rpc(r#"{"id":"rpc_2","type":"response","command":"switch_session","success":true,"data":{"cancelled":true}}"#);
    assert!(readings(told).is_empty());
    // The bridge went back to the session it was in, and says it is in it: what was said for the other one is not told.
    assert!(readings(state(&mut omp, "s1")).is_empty());
    assert_eq!(readings(said(&mut omp, line(0))), [("s1".to_string(), 1001)], "and the session it is in is read as it was");
}

#[test]
fn a_reading_of_another_session_that_comes_when_the_bridge_waits_for_nothing_is_not_kept() {
    let mut omp = bridge_in("s1");
    assert!(readings(said(&mut omp, line(3))).is_empty());
    assert!(readings(state(&mut omp, "s2")).is_empty(), "a bridge that was not between two sessions has no reading to give when its state changes");
}

#[test]
fn the_first_reading_of_a_start_that_comes_before_the_first_state_is_told_with_it() {
    let mut omp = rpc_bridge();
    assert!(readings(said(&mut omp, line(0))).is_empty(), "omp has not said its session or its model yet");
    assert_eq!(readings(state(&mut omp, "s1")), [("s1".to_string(), 1001)]);
}

#[test]
fn only_the_newest_few_lines_wait_and_each_is_read_as_it_would_have_been_when_it_came() {
    let mut omp = rpc_bridge();
    // Six lines before the first state: the oldest two are let go, and of the rest a lower generation after a higher one is a late reply as always.
    for text in [line(0), line(0), line(0), line(0), line(2), line(1)] {
        assert!(readings(said(&mut omp, text)).is_empty());
    }
    let told = readings(state(&mut omp, "s1"));
    assert_eq!(told, [("s1".to_string(), 1001), ("s1".to_string(), 1001), ("s1".to_string(), 1002)], "{told:?}");
}

#[test]
fn a_reading_for_a_model_that_the_state_does_not_say_is_not_told() {
    let mut omp = rpc_bridge();
    omp.session_id = "s1".to_string();
    assert!(readings(said(&mut omp, line(0))).is_empty(), "the model is not known yet");
    let other = json!({"id": "rpc_1", "type": "response", "command": "get_state", "success": true, "data": {"sessionId": "s1", "model": {"provider": "openai", "id": "gpt-5"}}});
    assert!(readings(omp.from_rpc(&other.to_string()).1).is_empty(), "a reading of another model is not this one's");
}

#[test]
fn a_start_that_shuts_extensions_out_keeps_no_line_to_tell_later() {
    let mut omp = OmpRpcBridge::for_command(&["omp".to_string(), "--mode".to_string(), "rpc".to_string(), "--no-extensions".to_string()]);
    assert!(readings(said(&mut omp, line(0))).is_empty());
    assert!(readings(state(&mut omp, "s1")).is_empty(), "the key is not read at all: nothing waited");
}

/// The node that runs the stand-in host: the one that `CURSIO_TEST_NODE` names. Nothing else is searched for, so that a machine with no such word runs the same tests as before.
fn node() -> Option<std::path::PathBuf> {
    std::env::var_os("CURSIO_TEST_NODE").map(std::path::PathBuf::from).filter(|path| !path.as_os_str().is_empty())
}

#[test]
fn the_extension_still_says_what_was_recorded_against_the_stand_in_host() {
    let Some(node) = node() else {
        eprintln!("CURSIO_TEST_NODE names no node: the stand-in host did not run; the lines of the recording are read by the tests above");
        return;
    };
    let folder = crate::testkit::scratch::fresh("omp_context_host");
    std::fs::write(folder.join("extension.mjs"), SOURCE).expect("the extension as a file");
    std::fs::write(folder.join("host.mjs"), include_str!("../../plugins/omp_context/stand_in_host.mjs")).expect("the host as a file");
    let run = std::process::Command::new(node).current_dir(&folder).args(["host.mjs", "extension.mjs"]).output().expect("node runs");
    let (out, err) = (String::from_utf8_lossy(&run.stdout).to_string(), String::from_utf8_lossy(&run.stderr).to_string());
    assert!(run.status.success(), "the stand-in host found a fault in the extension:\n{err}\n{out}");
    let said: Vec<&str> = out.lines().filter(|text| text.starts_with('{')).collect();
    assert_eq!(said, RECORDED.lines().collect::<Vec<_>>(), "the extension says other lines than the ones that were recorded: put these in recorded_lines.jsonl\n{out}");
    assert!(out.lines().filter(|text| text.starts_with("ok ")).count() >= 10, "the scenarios of the host ran:\n{out}");
}
