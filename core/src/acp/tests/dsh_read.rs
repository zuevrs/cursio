//! The answer of dsh's read tool (0.0.1; the frames are the real ones of `captures/dsh-0.0.1-read.jsonl`): the tags with the path, the number before each line and the note of the end are dsh's own
//! bookkeeping, and the row of the call keeps the lines of the file, as the row of a read of the other agents does. No real agent runs here.

use super::*;

/// The answer of the real program to the read of a file of two lines.
const SEEN: &str = "<path>/tmp/work/hello.txt</path>\n<type>file</type>\n<content>\n1: hello from the fixture\n2: second line\n\n(End of file - total 2 lines)\n</content>";

/// A Thread of dsh on its ACP profile, up and at work on one message.
fn at_work() -> Talk {
    let mut talk = Talk::new(Options { command: ["dsh", "--profile", "acp"].map(String::from).to_vec(), name: Some("dsh".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "read hello.txt and tell me its first line".into(), files: vec![] });
    talk.heard();
    talk
}

/// The call `id` of the tool `tool` of dsh as the real run said it (kind `other`, the name of the tool as its title) and its answer, with what the window was told of the two.
fn calls(talk: &mut Talk, id: &str, tool: &str, input: Value, answer: &str) -> Vec<chat::Event> {
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": tool, "kind": "other", "status": "in_progress", "rawInput": input}));
    let mut told = talk.heard();
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": answer}}],
    }));
    told.extend(talk.heard());
    told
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
fn a_read_of_dsh_is_shown_as_the_lines_of_the_file_with_no_tags_no_numbers_and_no_note() {
    let mut talk = at_work();
    let told = calls(&mut talk, "T1", "read", json!({"file_path": "/tmp/work/hello.txt"}), SEEN);
    assert_eq!(shown(&told, "T1"), ["hello from the fixture", "second line"], "{told:?}");
    let began = told.iter().find_map(|event| match event {
        chat::Event::ToolBegan { id, kind, .. } if id == "T1" => Some(kind.clone()),
        _ => None,
    });
    assert_eq!(began.as_deref(), Some("read"), "the call is told as a read, which is what asks the card: {told:?}");
}

#[test]
fn words_of_another_shape_in_a_read_of_dsh_are_shown_as_they_were_said() {
    let mut talk = at_work();
    // A folder that the tool lists: not the shape of a file, so it is the agent's own sentence, which the row must not cut.
    let folder = "<path>/tmp/work</path>\n<type>directory</type>\n<content>\nhello.txt\n</content>";
    let told = calls(&mut talk, "T2", "read", json!({"file_path": "/tmp/work"}), folder);
    assert_eq!(shown(&told, "T2"), ["<path>/tmp/work</path>", "<type>directory</type>", "<content>", "hello.txt", "</content>"], "{told:?}");
    // A read that dsh cut short says so after the lines: the numbers go, the note that the file goes on stays.
    let cut = "<path>/tmp/work/big.txt</path>\n<type>file</type>\n<content>\n1: a\n2: b\n\n(Showing lines 1-2 of 90. Use offset=3 to continue.)\n</content>";
    let told = calls(&mut talk, "T3", "read", json!({"file_path": "/tmp/work/big.txt"}), cut);
    let lines = shown(&told, "T3");
    assert_eq!(lines.first().map(String::as_str), Some("a"), "{told:?}");
    assert!(lines.iter().any(|line| line.starts_with("(Showing lines 1-2 of 90")), "{told:?}");
}

#[test]
fn a_command_that_prints_the_same_tags_is_a_command_and_what_it_printed_is_shown_as_it_came() {
    let mut talk = at_work();
    let told = calls(&mut talk, "T4", "bash", json!({"command": "cat answer.txt", "description": "Print the answer"}), SEEN);
    let lines = shown(&told, "T4");
    assert!(lines.iter().any(|line| line == "<path>/tmp/work/hello.txt</path>") && lines.iter().any(|line| line == "1: hello from the fixture"), "only the answer of a read is read for tags and numbers: {told:?}");
}
