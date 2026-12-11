//! Tests only: what the reader of an agent's lines and what shows its updates are given by an agent that says what it should not
//! (see `testkit::mutate`): lines that are cut, or long, or deep, or not text, and updates that are not what they say they are.

use super::cli::{MOST_MESSAGE, each_line};
use super::transcript::{Detail, Draw, Transcript};
use super::wire::{self, Message};
use crate::testkit::mutate::{self, INPUTS, Rng, within};
use serde_json::{Value, json};
use std::io::{Cursor, Read};

/// A reader that gives what it has a few bytes at a time, as a pipe does.
struct Drip<'a> {
    bytes: &'a [u8],
    rng: Rng,
}

impl Read for Drip<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = (1 + self.rng.below(7)).min(buf.len()).min(self.bytes.len());
        buf[..n].copy_from_slice(&self.bytes[..n]);
        self.bytes = &self.bytes[n..];
        Ok(n)
    }
}

/// What the lines of `input` are, as text, and whether each was longer than `most`: the text a person would split it into.
fn lines_of(input: &[u8], most: usize) -> Vec<(String, bool)> {
    let mut lines: Vec<&[u8]> = input.split(|byte| *byte == b'\n').collect();
    if lines.last().is_some_and(|last| last.is_empty()) {
        lines.pop();
    }
    lines
        .into_iter()
        .map(|line| {
            // A line that fits has its carriage return taken off; one that is cut is cut at the bound, whatever stands there.
            let (long, kept) = (line.len() > most, &line[..line.len().min(most)]);
            let kept = if long { kept } else { kept.strip_suffix(b"\r").unwrap_or(kept) };
            (String::from_utf8_lossy(kept).into_owned(), long)
        })
        .collect()
}

fn heard(reader: impl Read, most: usize) -> Vec<(String, bool)> {
    let mut lines = Vec::new();
    each_line(reader, most, |line, long| {
        lines.push((line, long));
        true
    });
    lines
}

fn update(update: Value) -> String {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}}).to_string()
}

fn corpus() -> Vec<Vec<u8>> {
    let lines = [
        update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Hello \u{1b}[31mthere\u{1b}[0m"}})),
        update(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "thinking"}})),
        update(json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Edit a.rs", "kind": "edit", "status": "in_progress",
            "content": [{"type": "diff", "path": "/w/a.rs", "oldText": "a\nb\nc\n", "newText": "a\nB\nc\nd\n"}],
            "rawInput": {"command": "ls -la"}})),
        update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed",
            "content": [{"type": "content", "content": {"type": "text", "text": "line 1\nline 2\nline 3"}}], "rawOutput": {"output": "ok", "exit": 0}})),
        update(json!({"sessionUpdate": "plan", "entries": [{"content": "one", "status": "pending"}, {"content": "two", "status": "completed"}]})),
        update(json!({"sessionUpdate": "user_message_chunk", "messageId": "u1", "content": {"type": "text", "text": "what was asked"}})),
        update(json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "init", "description": "make it"}]})),
        update(json!({"sessionUpdate": "usage_update", "used": 1200, "size": 200000})),
        json!({"jsonrpc": "2.0", "id": 1, "result": {"sessionId": "s1", "stopReason": "end_turn"}}).to_string(),
        json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "sign in \u{1b}]52;c;AAAA\u{7}", "data": null}}).to_string(),
        json!({"jsonrpc": "2.0", "id": "r9", "method": "session/request_permission", "params": {"toolCall": {"toolCallId": "t1"}, "options": []}}).to_string(),
    ];
    // Each line, and all of them as one file.
    let mut items: Vec<Vec<u8>> = lines.iter().map(|line| format!("{line}\n").into_bytes()).collect();
    items.push(lines.join("\n").into_bytes());
    items
}

/// The strings that a message is made of, but its id and its keys.
fn strings(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(text) => into.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| strings(item, into)),
        Value::Object(fields) => fields.values().for_each(|field| strings(field, into)),
        _ => {}
    }
}

/// A character that a terminal acts on, which an agent's words have none of once they were read.
fn acts(text: &str) -> Option<char> {
    text.chars().find(|ch| ch.is_control() && *ch != '\n' && *ch != '\t' && !(*ch == '\r' && text.contains("\r\n")))
}

fn detail_text(detail: &Detail) -> Option<&str> {
    match detail {
        Detail::Output(text) | Detail::File(text) | Detail::Added(text) | Detail::Removed(text) | Detail::Same(text) => Some(text),
        Detail::Skip(_) | Detail::More(_) | Detail::Left(_) | Detail::Exit(_) | Detail::Cut { .. } | Detail::At(_) => None,
    }
}

fn draw_texts(draw: &Draw) -> Vec<&str> {
    match draw {
        Draw::Said { text, .. } | Draw::Thought(text) | Draw::Asked(text, _) => vec![text.as_str()],
        Draw::Began { id, title, kind, .. } | Draw::Info { id, title, kind, .. } => vec![id, title, kind],
        Draw::Ended { id, title, details, .. } => {
            let mut all = vec![id.as_str(), title.as_str()];
            all.extend(details.iter().filter_map(detail_text));
            all
        }
        Draw::Plan(steps) => steps.iter().map(|step| step.what.as_str()).collect(),
        Draw::Output { id, lines } => {
            let mut all = vec![id.as_str()];
            all.extend(lines.iter().filter_map(detail_text));
            all
        }
        Draw::Assigned { id, text } => vec![id.as_str(), text.as_str()],
        Draw::Made { id, path } => vec![id.as_str(), path.as_str()],
        Draw::Ink { id, lines } => {
            let mut all = vec![id.as_str()];
            all.extend(lines.iter().map(|line| line.text.as_str()));
            all
        }
        // The name of the file is made here and is no word of the agent's.
        Draw::Filed { id, .. } => vec![id.as_str()],
    }
}

/// What an agent's lines come to: each is read, and the updates among them are shown, in one conversation.
///
/// What is drawn is held to what was fed, as the agent's words are made no longer by being shown (b154). The words of the user are kept
/// until something else is told and are drawn whole then (`Transcript::user_chunk`, `whole_asked`), so a draw is counted against all
/// the lines since the last draw and not against the one line that happened to end it: input #9784 of seed 0xac8 drew 4,944 bytes out
/// of a line of 188 because a line of 4.9 KB before it had said them. Over the 20,000 inputs of the seed no draw is longer than what
/// was fed since the last one (the least margin is 144 bytes), and all that was drawn is under 1.9 times all that was fed (the ids and
/// the titles that a draw says again); a call told big and then asked after 3,000 times, and a plan, draw a few bytes each time.
fn replay(input: &[u8], most: usize) -> (usize, Transcript) {
    let mut transcript = Transcript::default();
    let (mut drawn, mut fed, mut since, mut shown) = (0, 0usize, 0usize, 0usize);
    each_line(Cursor::new(input), most, |line, long| {
        fed += line.len();
        since += line.len();
        if long {
            return true;
        }
        let Some(message) = wire::parse(&line) else { return true };
        // What an agent says is made inert in what is read of it: there is no escape in any of its words.
        let mut said = Vec::new();
        match &message {
            Message::Notice { params: value, .. } | Message::Request { params: value, .. } => strings(value, &mut said),
            Message::Response { result: Ok(value), .. } => strings(value, &mut said),
            Message::Response { result: Err(failure), .. } => said.push(failure.message.clone()),
        }
        for text in &said {
            assert!(acts(text).is_none(), "a word of an agent that a terminal acts on ({:?}): {text:?}", acts(text));
        }
        if let Message::Notice { method, params } = &message
            && method == "session/update"
            && let Some(update) = params.get("update")
        {
            let draws = transcript.update(update);
            for draw in &draws {
                for text in draw_texts(draw) {
                    assert!(acts(text).is_none(), "a word that was drawn and that a terminal acts on: {text:?}");
                    assert!(text.len() <= since, "{} bytes drawn out of {since} bytes fed since the last draw (the last line is {})", text.len(), line.len());
                    shown += text.len();
                }
            }
            drawn += draws.len();
            if !draws.is_empty() {
                since = 0;
            }
        }
        true
    });
    // Nor does it grow by being told again and again: what was drawn in all is a few times what was fed in all, at the most.
    assert!(shown <= fed * 4 + 4096, "{shown} bytes drawn out of {fed} bytes fed");
    (drawn, transcript)
}

#[test]
fn the_lines_of_an_agent_are_what_a_person_would_split_them_into_however_they_come_and_however_long() {
    let mut rng = Rng::new(0xac91);
    mutate::run("acp lines", &corpus(), INPUTS, 0xac9, |input| {
        for most in [16, 64, MOST_MESSAGE] {
            let expected = lines_of(input, most);
            assert_eq!(heard(Cursor::new(input), most), expected, "whole, most {most}");
            assert_eq!(heard(Drip { bytes: input, rng: Rng::new(rng.word()) }, most), expected, "a few bytes at a time, most {most}");
        }
    });
}

#[test]
fn the_updates_of_an_agent_are_shown_as_far_as_they_are_what_they_say_and_no_further() {
    mutate::run("acp updates", &corpus(), INPUTS, 0xac8, |input| {
        let (drawn, transcript) = replay(input, 1 << 20);
        // What is kept is no more than what was said.
        assert!(transcript.tools.len() <= input.len() / 20 + 1, "{} tools kept out of {} bytes", transcript.tools.len(), input.len());
        assert!(drawn <= input.len(), "{drawn} things drawn out of {} bytes", input.len());
    });
}

/// How many bytes the lines came to and how many of text were drawn of them, in one conversation.
fn fed_and_drawn(lines: &[String]) -> (usize, usize) {
    let mut transcript = Transcript::default();
    let (mut fed, mut shown) = (0, 0);
    for line in lines {
        fed += line.len();
        if let Some(Message::Notice { params, .. }) = wire::parse(line)
            && let Some(update) = params.get("update")
        {
            shown += transcript.update(update).iter().flat_map(draw_texts).map(str::len).sum::<usize>();
        }
    }
    (fed, shown)
}

#[test]
fn a_big_thing_that_is_told_once_and_asked_after_three_thousand_times_is_not_drawn_again_each_time() {
    // b154: an agent cannot make a small line draw a big text that it told before: what a small update says of a call, a plan or the words
    // of the user draws a few bytes, and not what was kept of the big one (20 KB, a thousand steps, 6,000 characters), three thousand times.
    let big = "x".repeat(20_000);
    let call = |status: &str, content: Value| update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": status, "content": content}));
    let began = update(json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Run", "kind": "execute", "status": "in_progress"}));
    let steps: Vec<Value> = (0..1000).map(|n| json!({"content": format!("step number {n} of the plan"), "status": "pending"})).collect();
    let scenes = [
        ("a call that printed 20 KB, told complete again", vec![began.clone(), call("completed", json!([{"type": "content", "content": {"type": "text", "text": big}}]))], call("completed", json!([]))),
        ("a call with a diff of 10,000 lines, told in progress again", vec![update(json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Edit", "kind": "edit",
            "status": "in_progress", "content": [{"type": "diff", "path": "/w/a.rs", "oldText": "a\n".repeat(5_000), "newText": "b\n".repeat(5_000)}]}))], call("in_progress", json!([]))),
        ("a plan of a thousand steps, told again with one", vec![update(json!({"sessionUpdate": "plan", "entries": steps}))], update(json!({"sessionUpdate": "plan", "entries": [{"content": "one", "status": "pending"}]}))),
        ("the words of the user, 20 KB, and the first of the answer, then an update of the commands", vec![
            update(json!({"sessionUpdate": "user_message_chunk", "messageId": "m0", "content": {"type": "text", "text": big}})),
            update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Done."}}))],
            update(json!({"sessionUpdate": "available_commands_update", "availableCommands": []}))),
    ];
    for (what, first, again) in scenes {
        let (told_fed, told_drawn) = fed_and_drawn(&first);
        assert!(told_drawn > 0, "{what}: the first telling is read and drawn ({told_fed} bytes fed)");
        let mut all = first.clone();
        all.extend(std::iter::repeat_n(again.clone(), 3000));
        let (fed, drawn) = fed_and_drawn(&all);
        let (small_fed, small_drawn) = (fed - told_fed, drawn - told_drawn);
        assert!(small_fed > 100_000, "{what}: the small ones are many ({small_fed} bytes)");
        assert!(small_drawn <= small_fed / 10, "{what}: {small_drawn} bytes drawn of the {small_fed} bytes of what is said again");
    }
}

#[test]
fn the_conversation_that_is_given_every_cut_of_a_whole_session_shows_what_the_whole_does_up_to_the_cut() {
    // The file of all of the corpus, cut at every line end and in the middle of every line: the lines before the cut are shown as
    // they are, and a line that is cut says nothing (it is not a message).
    let file = corpus().pop().unwrap();
    let (whole, _) = replay(&file, 1 << 20);
    let mut last = 0;
    for cut in 0..=file.len() {
        let (drawn, _) = replay(&file[..cut], 1 << 20);
        assert!(drawn >= last && drawn <= whole, "cut at {cut}: {drawn} things drawn (before: {last}, whole: {whole})");
        last = drawn;
    }
}

#[test]
fn what_is_deep_or_long_or_no_text_is_let_go_of_or_read_and_does_not_end_the_program() {
    for (what, text) in [
        ("1,000,000 arrays", "[".repeat(1_000_000)),
        ("1,000,000 objects", "{\"a\":".repeat(1_000_000)),
        ("a string with no end", format!("{{\"method\":\"{}", "x".repeat(10 << 20))),
        ("a string of 10 MB", format!("{{\"jsonrpc\":\"2.0\",\"method\":\"m\",\"params\":{{\"a\":\"{}\"}}}}", "x".repeat(10 << 20))),
        ("10 MB of escapes in a string", format!("{{\"id\":1,\"result\":\"{}\"}}", "\\u001b[31m".repeat(1 << 20))),
    ] {
        within(what, 2, || {
            let _ = wire::parse(&text);
        });
    }
    // A line of 10 MB, with no newline, and the same one cut by the bound.
    let line = vec![b'x'; 10 << 20];
    assert_eq!(within("a line of 10 MB", 2, || heard(Cursor::new(&line), MOST_MESSAGE)).len(), 1);
    let cut = within("a line of 10 MB, cut", 2, || heard(Cursor::new(&line), 1 << 20));
    assert_eq!((cut.len(), cut[0].0.len(), cut[0].1), (1, 1 << 20, true));
    // Valid at the depth that is allowed, and refused a level deeper: a line is not a stack.
    let nested = |depth: usize| format!("{{\"id\":1,\"result\":{}0{}}}", "[".repeat(depth), "]".repeat(depth));
    assert!(wire::parse(&nested(100)).is_some());
    assert!(wire::parse(&nested(200)).is_none());
}

#[test]
fn an_agent_that_starts_tools_and_never_ends_them_is_not_held_for_ever() {
    let mut transcript = Transcript::default();
    let mut notes = 0;
    for n in 0..200_000 {
        let started = update(json!({"sessionUpdate": "tool_call", "toolCallId": format!("t{n}"), "title": "x", "kind": "execute", "status": "in_progress"}));
        let Some(Message::Notice { params, .. }) = wire::parse(&started) else { panic!("{started}") };
        for draw in transcript.update(&params["update"]) {
            if matches!(draw, Draw::Said { .. }) {
                notes += 1;
            }
        }
    }
    assert!(transcript.tools.len() <= 100_000, "{} tools held that were begun and never ended", transcript.tools.len());
    assert_eq!(notes, 1, "told once in the transcript when the cap is reached");
}

// ---- omp --mode rpc translator and bridge (omp_rpc) + dialect normalizers (dialect) ----------------------------------

fn omp_rpc_corpus() -> Vec<Vec<u8>> {
    let lines = [
        r#"{"type":"agent_start"}"#,
        r#"{"type":"message_update","messageId":"m1","message":{"role":"assistant"},"assistantMessageEvent":{"type":"text_delta","delta":"Hello ✓"}}"#,
        r#"{"type":"message_update","messageId":"m1","message":{"role":"assistant"},"assistantMessageEvent":{"type":"thinking_delta","delta":"Checking bounds"}}"#,
        r#"{"type":"tool_execution_start","toolCallId":"tc_1","toolName":"edit","args":{"path":"src/main.rs","line":42},"intent":"Edit main.rs"}"#,
        r#"{"type":"tool_execution_update","toolCallId":"tc_1","toolName":"bash","args":{"command":"cargo test"},"partialResult":{"content":[{"type":"text","text":"running 1 test"}]}}"#,
        r#"{"type":"tool_execution_end","toolCallId":"tc_1","toolName":"bash","result":{"content":[{"type":"text","text":"ok"}]},"isError":false}"#,
        r#"{"type":"auto_compaction_start","reason":"threshold"}"#,
        r#"{"type":"auto_compaction_end","result":{"tokensBefore":64000},"aborted":false,"willRetry":false}"#,
        r#"{"type":"auto_retry_start","attempt":1,"maxAttempts":3,"delayMs":500,"errorMessage":"429"}"#,
        r#"{"type":"auto_retry_end","success":false,"attempt":3,"finalError":"overloaded"}"#,
        r#"{"type":"extension_ui_request","id":"u1","method":"select","title":"Choose","options":["a","b"],"optionDetails":[{"description":"first"},{"description":"second"}]}"#,
        r#"{"type":"extension_ui_request","id":"u2","method":"confirm","title":"Proceed?","message":"Deploy now"}"#,
        r#"{"type":"extension_ui_request","id":"u3","method":"input","title":"Branch","placeholder":"main"}"#,
        r#"{"type":"prompt_result","status":"completed"}"#,
        r#"{"id":"rpc_1","type":"response","command":"get_state","success":true,"data":{"sessionId":"s-1","thinkingLevel":"xhigh","model":{"provider":"anthropic","id":"claude-sonnet-4-6","contextWindow":200000}}}"#,
        r#"{"id":"rpc_2","type":"response","command":"get_session_stats","success":true,"data":{"tokens":{"total":12000},"cost":0.03}}"#,
        r#"{"type":"prompt","id":"req_9","message":"fix bug","streamingBehavior":"steer"}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"session/prompt","params":{"sessionId":"s-1","prompt":[{"type":"text","text":"!cargo check"}]}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"session/set_config_option","params":{"sessionId":"s-1","configId":"thinking","value":"xhigh"}}"#,
        // Protocol 2: the first two pieces of a frame that omp cut in six (`rpc_chunk`), one line after the other as omp writes them. What the mutations cut and change of the numbers and
        // of the base64 reaches the code that puts the pieces together (`Pieces::put`), which holds a piece that fits the ones before it and lets go of the one that does not.
        concat!(
            r#"{"type":"rpc_chunk","chunkId":"rpc-1","index":0,"count":6,"byteLength":1500000,"data":"eyJ0eXBlIjoibWVzc2FnZV91cGRhdGUiLCJtZXNzYWdlSWQiOiJtMSIsIm1lc3NhZ2UiOnsicm9sZSI6ImFzc2lzdGFudCJ9LCJhc3Npc3RhbnRNZXNzYWdlRXZlbnQiOnsidHlwZSI6InRleHRfZGVsdGEiLCJkZWx0YSI6Ig=="}"#,
            "\n",
            r#"{"type":"rpc_chunk","chunkId":"rpc-1","index":1,"count":6,"byteLength":1500000,"data":"YSBsb25nIGFuc3dlciB0aGF0IGdvZXMgb24gcGFzdCB0aGUgZmlyc3QgcGllY2Ug4pyTLCBhbmQgcGFzdCB0aGUgc2Vjb25k"}"#
        ),
    ];
    lines.into_iter().map(|l| l.as_bytes().to_vec()).collect()
}

/// What omp writes in protocol 2 for a frame of more than 1 MiB is a frame in pieces (`rpc_chunk`), one after another: the corpus has the first two pieces of one, so that what is cut
/// and changed of them reaches the code that puts the pieces together. The bridge holds pieces that fit the ones before them and tells nothing until the last has come.
#[test]
fn the_corpus_of_omp_has_two_pieces_of_a_frame_that_omp_cut_and_the_bridge_holds_them_and_tells_nothing() {
    use super::omp_rpc::{OmpRpcBridge, RpcStdoutFrame, parse_stdout_frame};
    let pieces = omp_rpc_corpus()
        .into_iter()
        .filter_map(|entry| String::from_utf8(entry).ok())
        .find(|entry| entry.lines().count() > 1 && entry.lines().all(|line| matches!(parse_stdout_frame(line), Some(RpcStdoutFrame::Chunk(_)))))
        .expect("the corpus has pieces of a frame that omp cut (`rpc_chunk`): two lines, each a piece of the same frame");
    let mut bridge = OmpRpcBridge::new();
    for line in pieces.lines() {
        let (to_rpc, to_engine) = bridge.from_rpc(line);
        assert!(to_rpc.is_empty() && to_engine.is_empty(), "a piece that fits the ones before it is held and nothing is told: {line}");
    }
}

#[test]
fn omp_rpc_and_dialect_normalizers_are_fuzzed_against_arbitrary_mutations_and_edge_cases() {
    use super::dialect;
    use super::omp_rpc::{OmpRpcBridge, RpcStdoutFrame, parse_command, parse_stdout_frame, translate_acp_to_rpc, translate_event_to_acp, translate_event_to_chat};

    mutate::run("omp_rpc & dialect", &omp_rpc_corpus(), INPUTS, 0x097c, |input| {
        let text = String::from_utf8_lossy(input);
        let mut bridge = OmpRpcBridge::new();
        for line in text.lines() {
            let _ = parse_command(line);
            if let Some(frame) = parse_stdout_frame(line)
                && let RpcStdoutFrame::Event(ev) = &frame
            {
                let _ = translate_event_to_acp("s1", ev, 1);
                let _ = translate_event_to_chat(ev, 1);
            }
            let _ = bridge.from_rpc(line);
            let _ = bridge.from_engine(line);
            if let Some(msg) = wire::parse(line) {
                let _ = translate_acp_to_rpc(&msg, true);
                let _ = translate_acp_to_rpc(&msg, false);
            }
        }
        // Exercise dialect normalizers on the mutated string and JSON values.
        let val = serde_json::from_str::<Value>(&text).ok();
        let str_val = Value::String(text.to_string());
        let target_val = val.as_ref().unwrap_or(&str_val);
        let _ = dialect::canonical_kind(Some(&text), Some(&text), &text, Some(target_val));
        let _ = dialect::file_span_of(Some(target_val), Some(target_val));
        let _ = dialect::normalize_title("read", &text, Some(&text), Some(target_val), Some(target_val));
        let _ = dialect::diffs_of(Some(target_val), Some(target_val), "completed");
        let _ = dialect::phases_of(target_val);
        let _ = dialect::subagents_of(target_val);
        let _ = dialect::todo_phases_of(target_val, &text);
        let _ = dialect::task_agents_of(target_val, Some(&text));
        let _ = dialect::shown_of(std::slice::from_ref(target_val), Some(target_val), Some(target_val), "completed");
    });

    // Explicit adversarial edge cases:
    // 1. Multi-byte UTF-8 boundary cuts around dialect prefix slices ("todos", "subagents", diff headers, line numbers).
    for tricky in [
        "todos🔥: [1/2] step",
        "todo🎉\n- [x] αβγ\n- [ ] δεζ",
        "subagents🚀:\n- worker_1 (running): checking 🔍",
        "@@ -1,3 +1,3 @@ src/🔥.rs\n-old\n+new 🚀",
        " 10 | fn main() { /* 🔥 */ }",
        "src/acp/omp_rpc.rs:42:10",
        "src/🔥.rs#L10-L20",
    ] {
        for cut in 0..=tricky.len() {
            let sub = String::from_utf8_lossy(&tricky.as_bytes()[..cut]);
            let val = json!({"content": [{"type": "text", "text": sub.as_ref()}], "rawOutput": {"output": sub.as_ref()}, "rawInput": {"patch": sub.as_ref()}});
            let _ = dialect::normalize_title("read", &sub, Some(&sub), Some(&val), Some(&val));
            let _ = dialect::diffs_of(Some(&val), Some(&val), "completed");
            let _ = dialect::phases_of(&val);
            let _ = dialect::subagents_of(&val);
            let _ = dialect::todo_phases_of(&val, &sub);
            let _ = dialect::task_agents_of(&val, Some(&sub));
            let _ = dialect::shown_of(std::slice::from_ref(&val), Some(&val), Some(&val), "completed");
        }
    }

    // 2. Deeply nested JSON (300 levels) and 1 MB single lines.
    let deep = format!("{{\"type\":\"tool_execution_start\",\"args\":{}0{}}}", "[".repeat(300), "]".repeat(300));
    assert!(parse_stdout_frame(&deep).is_none());
    assert!(parse_command(&deep).is_none());

    let one_mb = format!(r#"{{"type":"message_update","assistantMessageEvent":{{"type":"text_delta","delta":"{}"}}}}"#, "x".repeat(1 << 20));
    within("1 MB omp_rpc stdout frame & dialect", 2, || {
        let mut bridge = OmpRpcBridge::new();
        let (_, msgs) = bridge.from_rpc(&one_mb);
        assert_eq!(msgs.len(), 1);
        let big_val = json!({"content": [{"type": "text", "text": "y".repeat(1 << 20)}]});
        let _ = dialect::diffs_of(Some(&big_val), Some(&big_val), "completed");
        let _ = dialect::phases_of(&big_val);
        let _ = dialect::subagents_of(&big_val);
        let _ = dialect::todo_phases_of(&big_val, "todo");
        let _ = dialect::task_agents_of(&big_val, Some("task"));
    });
}

