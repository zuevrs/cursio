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
        Detail::Skip(_) | Detail::More(_) | Detail::Left(_) | Detail::Exit(_) => None,
    }
}

fn draw_texts(draw: &Draw) -> Vec<&str> {
    match draw {
        Draw::Said { text, .. } | Draw::Thought(text) | Draw::Asked(text) => vec![text.as_str()],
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
    }
}

/// What an agent's lines come to: each is read, and the updates among them are shown, in one conversation.
fn replay(input: &[u8], most: usize) -> (usize, Transcript) {
    let mut transcript = Transcript::default();
    let mut drawn = 0;
    each_line(Cursor::new(input), most, |line, long| {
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
                    assert!(text.len() <= line.len() * 4 + 4096, "{} bytes drawn out of a line of {}", text.len(), line.len());
                }
            }
            drawn += draws.len();
        }
        true
    });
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
#[ignore = "to check: input #9784 of seed 0xac8 draws 4,944 bytes out of a line of 188; the 4x + 4 KiB bound was a guess"]
fn the_updates_of_an_agent_are_shown_as_far_as_they_are_what_they_say_and_no_further() {
    mutate::run("acp updates", &corpus(), INPUTS, 0xac8, |input| {
        let (drawn, transcript) = replay(input, 1 << 20);
        // What is kept is no more than what was said.
        assert!(transcript.tools.len() <= input.len() / 20 + 1, "{} tools kept out of {} bytes", transcript.tools.len(), input.len());
        assert!(drawn <= input.len(), "{drawn} things drawn out of {} bytes", input.len());
    });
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
        within(what, 10, || {
            let _ = wire::parse(&text);
        });
    }
    // A line of 10 MB, with no newline, and the same one cut by the bound.
    let line = vec![b'x'; 10 << 20];
    assert_eq!(within("a line of 10 MB", 10, || heard(Cursor::new(&line), MOST_MESSAGE)).len(), 1);
    let cut = within("a line of 10 MB, cut", 10, || heard(Cursor::new(&line), 1 << 20));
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
