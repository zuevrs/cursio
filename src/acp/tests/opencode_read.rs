//! The answer of OpenCode 2's read tool (2.4.4; the frames are the ones of a real run, with the path shortened): a header that says the path and the lines that were read, then the lines of the file
//! each after its number. The call has its path in `locations` already, so the row shows the lines of the file and not the header or the numbers. No real agent runs here.

use super::*;

const CALL: &str = "call_56dc1b750ba941dd8897a9e2";

/// A Thread of OpenCode, up and at work on one message.
fn at_work() -> Talk {
    let mut talk = Talk::new(Options { command: vec!["opencode".into(), "acp".into()], ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "read notes.txt and tell me the second line".into(), files: vec![] });
    talk.heard();
    talk
}

/// The three updates of a read as the real run said them, with `answer` for the words of the result, and what the window was told of them.
fn reads(talk: &mut Talk, id: &str, answer: &str) -> Vec<chat::Event> {
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": id, "name": "read", "title": "read", "kind": "read", "status": "pending", "locations": [], "rawInput": {}}));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "in_progress", "kind": "read", "title": "read",
        "locations": [{"path": "/work/notes.txt"}], "rawInput": {"path": "/work/notes.txt"},
    }));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed", "locations": [{"path": "/work/notes.txt"}],
        "content": [{"type": "content", "content": {"type": "text", "text": answer}}],
        "rawOutput": {"metadata": {"truncated": false}},
    }));
    talk.heard()
}

/// The lines that the row of the call `id` was ended with.
fn shown(told: &[chat::Event], id: &str) -> Vec<String> {
    let details = told.iter().find_map(|event| match event {
        chat::Event::ToolEnded { id: said, details, .. } if said == id => Some(details),
        _ => None,
    });
    let details = details.unwrap_or_else(|| panic!("the call ended: {told:?}"));
    details.iter().filter_map(|detail| if let chat::Detail::Output(line) = detail { Some(line.clone()) } else { None }).collect()
}

#[test]
fn a_read_of_opencode_2_is_shown_as_the_lines_of_the_file_with_no_header_and_no_numbers() {
    let mut talk = at_work();
    let told = reads(&mut talk, CALL, "Read file /work/notes.txt, lines 1-3\n1: alpha one\n2: beta two\n3: gamma three");
    assert_eq!(shown(&told, CALL), ["alpha one", "beta two", "gamma three"], "{told:?}");
    let began = told.iter().rev().find_map(|event| match event {
        chat::Event::ToolBegan { id, title, kind, .. } if id == CALL => Some((title.clone(), kind.clone())),
        _ => None,
    });
    let (title, kind) = began.unwrap_or_else(|| panic!("the call began: {told:?}"));
    assert_eq!(kind, "read");
    assert!(title.contains("notes.txt"), "the row says the file from the call's own path: {title}");
}

#[test]
fn words_of_another_shape_in_a_read_of_opencode_are_shown_as_they_were_said() {
    let mut talk = at_work();
    // A header with lines that are not numbered, the 1 line's tags, and a read that said nothing of its lines: each is the agent's own sentence, which the row must not cut.
    let unnumbered = "Read file /work/notes.txt, lines 1-3\nalpha one\nbeta two";
    let tagged = "<path>/work/notes.txt</path>\n<type>file</type>\n<content>\n1: alpha one\n</content>";
    for (n, said) in [unnumbered, tagged].into_iter().enumerate() {
        let id = format!("call_other_{n}");
        let told = reads(&mut talk, &id, said);
        assert_eq!(shown(&told, &id).join("\n"), said, "{told:?}");
    }
}
