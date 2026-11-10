//! What a command printed in colour reaches the window as the words of each line and where its colours stand, and nothing that a terminal acts on goes with them (`build227`,
//! L5). The words of every call are plain, as they always were: the colours are told beside them (`wire::INK`, `Draw::Ink`, `Event::Ink`), for the lines that the card of the call
//! shows. What the reader keeps and leaves out is pinned where it is (`escapes::colours`).

use super::*;
use crate::escapes::{Fg, Inked, Style};

const ESC: &str = "\u{1b}";

/// A Thread begun, with what the window was told so far taken away.
fn thread() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// The last word of a command that printed `output`.
fn printed(id: &str, output: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": output}}]})
}

/// What the line of the agent says, as the reader makes it of it.
fn read(update: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": update}}).to_string();
    let Some(Message::Notice { params, .. }) = parse(&line) else { panic!("a notice") };
    params["update"].clone()
}

fn red() -> Style {
    Style { fg: Fg::Ansi(1), ..Style::default() }
}

/// Every string of a value.
fn strings(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(text) => into.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| strings(item, into)),
        Value::Object(fields) => fields.values().for_each(|field| strings(field, into)),
        _ => {}
    }
}

/// What the window was told of the colours, as `(call, lines)`.
fn inked(told: &[chat::Event]) -> Vec<(String, Vec<Inked>)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Ink { id, lines } => Some((id.clone(), lines.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn the_colours_of_a_line_are_kept_beside_its_words_and_no_escape_goes_with_them() {
    for end in ["\u{7}", "\u{1b}\\"] {
        let text = format!("{ESC}[31mred {ESC}]52;c;SGVsbG8={end}still red{ESC}[0m plain");
        let update = read(printed("k1", &text));
        assert_eq!(update["content"][0]["content"]["text"], "red still red plain", "the words are plain, and the clipboard code is gone");
        let table: Vec<Inked> = serde_json::from_value(update[crate::acp::wire::INK].clone()).expect("the table is beside the words");
        assert_eq!(table, vec![Inked { text: "red still red plain".to_string(), runs: vec![(0, 13, red())] }]);
        // Nothing in the whole of it is a character that a terminal acts on.
        let mut all = Vec::new();
        strings(&update, &mut all);
        for text in all {
            assert!(!text.chars().any(|ch| ch.is_control() && ch != '\n' && ch != '\t'), "{text:?}");
        }
    }
}

#[test]
fn words_with_no_colour_have_no_table_and_a_table_that_the_agent_sent_itself_is_taken_away() {
    let update = read(printed("k1", "plain words\nand more"));
    assert!(update.get(crate::acp::wire::INK).is_none(), "{update}");
    let mut own = printed("k1", "plain words");
    own[crate::acp::wire::INK] = json!([{"text": "plain words", "runs": [[0, 5, {"fg": {"Ansi": 1}, "bold": true, "dim": false, "italic": false, "underline": false}]]}]);
    assert!(read(own).get(crate::acp::wire::INK).is_none(), "the table is only what the reader made of the words");
    // And a message that is no update of a session has none.
    let line = json!({"jsonrpc": "2.0", "id": 7, "result": {"text": format!("{ESC}[31mred{ESC}[0m")}}).to_string();
    let Some(Message::Response { result: Ok(result), .. }) = parse(&line) else { panic!("an answer") };
    assert_eq!(result["text"], "red");
    assert!(result.get(crate::acp::wire::INK).is_none());
}

#[test]
fn a_command_that_printed_in_colour_tells_the_window_its_lines_after_its_end() {
    let mut talk = thread();
    talk.update(call("k1", "cargo test", "execute", "in_progress"));
    talk.update(printed("k1", &format!("plain line\n{ESC}[1;32mtest ok{ESC}[0m: 3 passed\n{ESC}[31mFAILED{ESC}[0m")));
    let told = talk.heard();
    let ended = told.iter().position(|event| matches!(event, chat::Event::ToolEnded { id, .. } if id == "k1")).expect("the call ended");
    let ink = told.iter().position(|event| matches!(event, chat::Event::Ink { id, .. } if id == "k1")).expect("and its colours came");
    assert!(ended < ink, "the colours come after the end of the call: {told:?}");
    // The words of the call are plain.
    let chat::Event::ToolEnded { details, .. } = &told[ended] else { unreachable!() };
    let words: Vec<&str> = details.iter().filter_map(|detail| if let crate::acp::Detail::Output(text) = detail { Some(text.as_str()) } else { None }).collect();
    assert_eq!(words, ["plain line", "test ok: 3 passed", "FAILED"]);
    // The table says which of them have colours and where.
    let table = inked(&told);
    assert_eq!(table.len(), 1);
    let lines = &table[0].1;
    assert_eq!(lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), ["test ok: 3 passed", "FAILED"]);
    assert_eq!(lines[0].runs, vec![(0, 7, Style { fg: Fg::Ansi(2), bold: true, ..Style::default() })]);
    assert_eq!(lines[1].runs, vec![(0, 6, red())]);
}

#[test]
fn colour_that_is_not_in_a_line_of_what_the_call_shows_is_not_told() {
    // A title in colour is a title, and the call printed nothing in colour: there is nothing for the card to draw.
    let mut talk = thread();
    talk.update(json!({"sessionUpdate": "tool_call", "toolCallId": "k2", "title": format!("{ESC}[31mcargo{ESC}[0m test"), "kind": "execute", "status": "in_progress"}));
    talk.update(printed("k2", "plain output"));
    assert!(inked(&talk.heard()).is_empty());
    // The lines of a call that printed nothing in colour tell none, and a call tells its own and no other's.
    talk.update(call("k3", "ls", "execute", "in_progress"));
    talk.update(printed("k3", "a\nb"));
    talk.update(call("k4", "make", "execute", "in_progress"));
    talk.update(printed("k4", &format!("{ESC}[33mwarning{ESC}[0m")));
    let told = inked(&talk.heard());
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0, "k4");
}

#[test]
fn the_colours_of_a_call_are_kept_for_every_line_of_it_that_the_card_opens_to() {
    // Output that comes in pieces (a stream) is told once at its end: every piece's coloured lines are in the table.
    let mut talk = thread();
    talk.update(call("k5", "build", "execute", "in_progress"));
    for piece in [format!("{ESC}[31mfirst{ESC}[0m\n"), format!("{ESC}[32msecond{ESC}[0m\n")] {
        talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "k5", "status": "in_progress", "_meta": {"terminal_output": {"data": piece}}}));
    }
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "k5", "status": "completed"}));
    let told = inked(&talk.heard());
    assert_eq!(told.len(), 1, "{told:?}");
    let mut words: Vec<&str> = told[0].1.iter().map(|line| line.text.as_str()).collect();
    words.sort_unstable();
    assert_eq!(words, ["first", "second"]);
}

#[test]
fn the_log_keeps_the_lines_of_a_call_by_its_id_to_a_bound_and_the_conversation_told_again_takes_them_away() {
    let one = |text: &str| Inked { text: text.to_string(), runs: vec![(0, 1, red())] };
    let mut log = chat::ChatLog::default();
    log.apply(chat::Event::Ink { id: "k1".into(), lines: vec![one("a")] });
    assert_eq!(log.inks["k1"], vec![one("a")]);
    log.apply(chat::Event::Ink { id: "k1".into(), lines: vec![one("b")] });
    assert_eq!(log.inks["k1"], vec![one("b")], "told again, it is what was told last");
    for n in 0..chat::MOST_INKED_CALLS + 50 {
        log.apply(chat::Event::Ink { id: format!("call{n}"), lines: vec![one("x")] });
    }
    assert_eq!(log.inks.len(), chat::MOST_INKED_CALLS, "a Thread that ran more keeps the first calls");
    assert!(log.inks.contains_key("k1"));
    log.apply(chat::Event::Reset);
    assert!(log.inks.is_empty());
}
