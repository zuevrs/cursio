//! What a tool of a server answered as ONE line of JSON is told to the window as the lines of that JSON (b1695, Tern 0.9.7): the window folds it into entries that open, and a line that the call
//! printed whole would reach it cut at 160 characters, a result that is one such line would be one cut line. What is not a server's tool, and what is not JSON, is told as it was printed.

use super::hostile::at_work;
use super::*;

const ANSWER: &str = r#"{"name":"main.rs","size":1204,"tags":["rust","gui"],"owner":{"id":7,"name":"zuev"},"ok":true}"#;

fn answers(talk: &mut Talk, title: &str, kind: &str, text: &str) {
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "c1", "title": title, "kind": kind, "status": "in_progress"}));
    talk.update(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "c1",
        "status": "completed",
        "content": [{"type": "content", "content": {"type": "text", "text": text}}]
    }));
}

fn words(lines: &[chat::Detail]) -> Vec<String> {
    lines
        .iter()
        .map(|line| match line {
            chat::Detail::Output(text) => text.clone(),
            other => format!("{other:?}"),
        })
        .collect()
}

/// What the window was told that call `c1` printed when it ended, and what it kept whole (none when it kept none).
fn told_of(talk: &mut Talk) -> (Vec<String>, Option<Vec<String>>) {
    let told = talk.heard();
    let ended = told
        .iter()
        .find_map(|event| match event {
            chat::Event::ToolEnded { id, details, .. } if id == "c1" => Some(words(details)),
            _ => None,
        })
        .expect("the call ended");
    let whole = told.iter().find_map(|event| match event {
        chat::Event::Output { id, lines } if id == "c1" => Some(words(lines)),
        _ => None,
    });
    (ended, whole)
}

#[test]
fn a_server_answer_on_one_line_is_told_as_the_lines_of_its_json() {
    for title in ["mcp__files__stat", "Tool: files/stat"] {
        let mut talk = at_work();
        answers(&mut talk, title, "other", ANSWER);
        let (ended, whole) = told_of(&mut talk);
        assert_eq!(
            ended,
            [
                "{",
                "  \"name\": \"main.rs\",",
                "  \"size\": 1204,",
                "  \"tags\": [",
                "    \"rust\",",
                "    \"gui\"",
                "  ],",
                "  \"owner\": {",
                "    \"id\": 7,",
                "    \"name\": \"zuev\"",
                "  },",
                "  \"ok\": true",
                "}"
            ],
            "{title}"
        );
        assert_eq!(whole, None, "thirteen lines are all that a card shows, so nothing more is kept: {title}");
    }
}

#[test]
fn a_long_answer_keeps_all_its_lines_for_the_card_to_open_to() {
    let entries: Vec<String> = (0..50).map(|n| format!("{{\"id\":{n},\"ok\":true}}")).collect();
    let one_line = format!("[{}]", entries.join(","));
    let mut talk = at_work();
    answers(&mut talk, "mcp__files__list", "other", &one_line);
    let (ended, whole) = told_of(&mut talk);
    assert!(ended.len() < 20 && ended.iter().any(|line| line.contains("Left")), "the card shows the head and the tail of it: {ended:?}");
    let whole = whole.expect("what a card shows is cut, so the whole of it is kept");
    assert_eq!(whole.len(), 2 + 50 * 4, "every line of the list: the two brackets and four lines for each entry");
    assert_eq!((whole[0].as_str(), whole[1].as_str(), whole.last().unwrap().as_str()), ("[", "  {", "]"));
    assert_eq!(serde_json::from_str::<Value>(&whole.join("\n")).unwrap(), serde_json::from_str::<Value>(&one_line).unwrap(), "the same JSON that the server answered");
}

#[test]
fn what_is_not_a_server_tool_and_what_is_not_json_is_told_as_it_was_printed() {
    let mut talk = at_work();
    answers(&mut talk, "cargo test", "execute", ANSWER);
    assert_eq!(told_of(&mut talk).0, [ANSWER], "a command that printed JSON printed what it printed");

    let mut talk = at_work();
    answers(&mut talk, "mcp__files__stat", "other", "the file is there and has a size, but no more is known of it");
    assert_eq!(told_of(&mut talk).0, ["the file is there and has a size, but no more is known of it"]);

    let mut talk = at_work();
    answers(&mut talk, "mcp__files__stat", "other", r#"{"ok": true}"#);
    assert_eq!(told_of(&mut talk).0, [r#"{"ok": true}"#], "a result as short as that is no tree worth opening");

    let mut talk = at_work();
    let lines = "{\n  \"a\": 1,\n  \"b\": [1, 2, 3]\n}";
    answers(&mut talk, "mcp__files__stat", "other", lines);
    assert_eq!(told_of(&mut talk).0, lines.lines().collect::<Vec<_>>(), "a result that is lines already is as the server set it");
}
