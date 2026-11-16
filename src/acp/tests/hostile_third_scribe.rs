//! The third pass of the audit `night_wire_hostile_agent` (2026-11-15), the second item, the last two modules that a message of an agent reaches only through
//! something else: `write` (the one question that is put to an agent that has no Thread: `Scribe` hears its replies in four steps and keeps no more than a fixed
//! part of what it says) and `own_files` (the read of a file that Cursio itself kept: the call names paths and the file system is asked about them).
//!
//! The cells are `Matrix` cells (a run with `--nocapture` prints the table); the matrices of messages run one in `STRIDE` of their variants unless
//! `CURSIO_HOSTILE_ALL=1`.

use super::hostile_third::need;
use super::*;
use crate::acp::wire::{Message, parse};
use crate::acp::write::Scribe;
use crate::testkit::alloc::asked_by;
use crate::testkit::confuse::{confusions, judged};
use crate::testkit::matrix::Matrix;

fn heard(value: &Value) -> Option<Message> {
    parse(&value.to_string())
}

/// A chunk of the answer, as an agent says it while it writes.
fn says(words: &str) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {
        "sessionId": "s1",
        "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": words}},
    }})
}

/// What an agent says in the one question, in order: the answer to `initialize` (request 1), the session (request 2), the words, and the end of the turn
/// (request 3).
fn the_whole_way() -> [Value; 4] {
    [
        json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {"sessionCapabilities": {"delete": {}}}}}),
        json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1", "models": {"availableModels": [{"modelId": "m1", "name": "One"}], "currentModelId": "m1"}}}),
        says("Add the thing"),
        json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}),
    ]
}

/// A scribe that has said `initialize` and heard the first `steps` of the whole way, put right.
fn scribe_after(steps: usize) -> Scribe {
    let mut scribe = Scribe::new("/tmp/folder-of-its-own", "q");
    let _ = scribe.begin();
    for message in the_whole_way().iter().take(steps) {
        let _ = scribe.hear(heard(message).expect("a message"));
    }
    scribe
}

/// The one question, with `variant` heard in place of step `step` of the whole way: whatever it was, the question ends in words (an answer within its bound, or a
/// sentence for a person) and what is said to the agent is a handful of lines and no more.
fn ends_in_words(step: usize, variant: &Value) -> Result<(), String> {
    let mut scribe = Scribe::new("/tmp/folder-of-its-own", "q");
    let _ = scribe.begin();
    for (at, valid) in the_whole_way().iter().enumerate() {
        let message = if at == step { variant } else { valid };
        let Some(message) = heard(message) else { continue };
        let lines = scribe.hear(message);
        need(lines.len() <= 6, || format!("{} lines were said to the agent at step {at}", lines.len()))?;
    }
    scribe.timed_out(Duration::from_secs(60));
    match scribe.finish() {
        Ok(answer) => need(answer.len() <= 72 * 1024, || format!("an answer of {} bytes", answer.len())),
        Err(why) => need(!why.trim().is_empty(), || "the question ended with no words".to_string()),
    }
}

#[test]
fn the_replies_of_an_agent_to_the_one_question_are_taken_whatever_part_of_them_is_of_another_kind() {
    let mut matrix = Matrix::new("one question");
    for (step, label) in ["the answer to initialize", "the session", "the words", "the end of the turn"].into_iter().enumerate() {
        let variants = confusions(label, &the_whole_way()[step], 60);
        let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
        matrix.cell(&format!("{label}, {} variants", variants.len()), size, || judged(&variants, |variant| ends_in_words(step, variant)));
    }
    matrix.end();
}

#[test]
fn an_agent_that_says_more_than_the_question_keeps_is_kept_to_the_bound_of_its_answer() {
    let mut matrix = Matrix::new("one question flood");
    matrix.cell("10 MB said in 10,000 chunks", 10 << 20, || {
        let mut scribe = scribe_after(2);
        let chunk = says(&"x".repeat(1024)).to_string();
        for _ in 0..10_000 {
            let _ = scribe.hear(parse(&chunk).expect("a message"));
        }
        let _ = scribe.hear(heard(&the_whole_way()[3]).expect("a message"));
        match scribe.finish() {
            Ok(answer) => need(answer.len() <= 72 * 1024, || format!("an answer of {} bytes was kept of 10 MB", answer.len())),
            Err(why) => need(!why.trim().is_empty(), || "no words".to_string()),
        }
    });
    // The line is made, written, read and kept by the cell too: six copies of the 10 MB are the cell's own, and the answer that is kept is judged by its length.
    matrix.cell_costing("10 MB said in one chunk", 10 << 20, 1, 8, || {
        let mut scribe = scribe_after(2);
        let _ = scribe.hear(heard(&says(&"y".repeat(10 << 20))).expect("a message"));
        let _ = scribe.hear(heard(&the_whole_way()[3]).expect("a message"));
        match scribe.finish() {
            Ok(answer) => need(answer.len() <= 72 * 1024, || format!("an answer of {} bytes was kept of 10 MB", answer.len())),
            Err(why) => need(!why.trim().is_empty(), || "no words".to_string()),
        }
    });
    // A request is a hundred microseconds and more of this program (a hundred thousand are eleven to thirteen seconds on a quiet laptop, more than the CPU that a cell is
    // given, and two or three times that on a busy machine), and most of it is the cell's own: the message is made, written and read before the engine hears it. So the cell
    // holds the engine to what it DOES with each request, counted, and the CPU is printed and is no bound: it says no to each once (`refused`), in one line, and asks the
    // allocator for no more than a few kilobytes (a copy of what it has kept so far, which grows with the requests, is a hundred thousand times what one request asks for).
    matrix.cell_counted("100,000 requests of the agent before it answers", 6 << 20, 3, || {
        let mut scribe = scribe_after(2);
        let (mut said, mut asked) = (0_usize, 0_u64);
        for n in 0..100_000_u64 {
            let ask = json!({"jsonrpc": "2.0", "id": 1000 + n, "method": "session/request_permission", "params": {"sessionId": "s1", "toolCall": {"toolCallId": format!("t{n}"), "title": "Run it", "kind": "execute"}, "options": [{"optionId": "a", "name": "Allow", "kind": "allow_always"}]}});
            if let Some(message) = heard(&ask) {
                let (lines, bytes) = asked_by(|| scribe.hear(message));
                said += lines.len();
                asked += bytes;
            }
        }
        eprintln!("MEASURE one question flood | 100,000 requests of the agent | {said} lines said, {} told no, {asked} bytes asked of the allocator by the engine", scribe.refused());
        need(said <= 100_000 * 2, || format!("{said} lines were said to answer 100,000 requests"))?;
        need(scribe.refused() == 100_000, || format!("{} of 100,000 requests were told no", scribe.refused()))?;
        need(asked < 100_000 * 8_192, || format!("the engine asked the allocator for {asked} bytes to answer 100,000 requests: more than 8 KiB for each"))
    });
    matrix.end();
}

// ---- a read of a file that Cursio kept for the message

#[cfg(unix)]
fn folder() -> std::path::PathBuf {
    use std::os::unix::fs::DirBuilderExt as _;
    let dir = chat::context_dir();
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).unwrap();
    dir
}

/// A Thread in which the agent says a read that names `paths` and asks leave for it: whether the person was asked (the read was not taken for one of Cursio's
/// own files), and the events that the window was told.
#[cfg(unix)]
fn read_asked(paths: &[String]) -> bool {
    let first = paths.first().cloned().unwrap_or_default();
    let places: Vec<Value> = paths.iter().map(|path| json!({"path": path, "line": 0})).collect();
    let call = json!({"toolCallId": "r1", "title": "Read a file", "kind": "read", "status": "pending", "rawInput": {"file_path": first}, "locations": places});
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    let mut announced = call.clone();
    announced["sessionUpdate"] = json!("tool_call");
    talk.update(announced);
    let options = [("allow_always", "Always Allow", "allow_always"), ("allow", "Allow", "allow_once"), ("reject", "Reject", "reject_once")];
    talk.hears(json!({"jsonrpc": "2.0", "id": 60, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": call,
        "options": options.iter().map(|(id, name, kind)| json!({"optionId": id, "name": name, "kind": kind})).collect::<Vec<_>>(),
    }}));
    let told = talk.heard();
    told.iter().any(|event| matches!(event, chat::Event::Ask { .. })) && !talk.asks_is_empty()
}

#[cfg(unix)]
#[test]
fn a_read_that_names_a_pipe_a_path_of_megabytes_or_a_hundred_thousand_places_is_asked_of_the_person_and_not_taken_for_one_of_cursios_own_files() {
    let mut matrix = Matrix::new("own file read");
    matrix.cell("a pipe that stands in the folder of Cursio's own files", 1 << 10, || {
        let pipe = folder().join(format!("paste-pipe-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&pipe);
        let c = std::ffi::CString::new(pipe.to_string_lossy().as_bytes()).unwrap();
        // SAFETY: a valid, nul-terminated path; mkfifo makes a file and touches nothing else.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let asked = read_asked(&[pipe.to_string_lossy().into_owned()]);
        let _ = std::fs::remove_file(&pipe);
        need(asked, || "a read of a pipe was allowed at once as a read of Cursio's own file".to_string())
    });
    // The two cells below are judged by what the engine DOES (the person is asked, nothing hangs); what they hold is told and not bounded by the size of the
    // call: the permission's way through the engine copies a call's parts many times (a place is one object of two parts, and a part costs 16 to 30 times its
    // text as a `Value`), and the bound of that is `wire::MOST_PARTS` for one message.
    matrix.cell_costing("a path of 4 MB of separators", 8 << 20, 1, 80, || {
        let path = format!("/{}", "a/".repeat(2 << 20));
        need(read_asked(&[path]), || "a read of a path of 4 MB was taken for one of Cursio's own files".to_string())
    });
    // Mended to the new fact in b1784: a place is three parts of a message (its object, its two members and the comma of the list), a message of more than `wire::MOST_PARTS`
    // (262,144, it was a million) is told as talk and not read, so the largest call that is still read names 80,000 places (240,000 parts); the one that is not read is
    // pinned by `hostile_wire_parts`. The name of this test keeps the number of before.
    matrix.cell_costing("a call that names 80,000 places", 8 << 20, 1, 80, || {
        let paths: Vec<String> = (0..80_000).map(|n| format!("/tmp/x/{n}")).collect();
        need(read_asked(&paths), || "a read of 80,000 places was taken for one of Cursio's own files".to_string())
    });
    matrix.end();
}
