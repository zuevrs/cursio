//! What an agent says, thinks and calls its tools reads from the left, as it was written (CVE-2021-42574): the nine characters that turn a line round
//! (`wire::is_turning`) are not in the rows of a Thread. One of them in `invoice` + override + `fdp.exe` draws the end of the name backwards, so the row
//! showed a file or a command in another order than the one that was sent. What a tool printed is shown as the program wrote it.

use super::*;
use crate::testkit::small::log_of;
use crate::wire::is_turning;

/// The embeddings, the overrides, the isolates and their ends.
const NINE: [char; 9] = ['\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'];

fn began(id: &str, title: &str, args: Option<&str>) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: args.map(str::to_string) }
}

#[test]
fn an_answer_a_thought_and_a_call_are_kept_without_what_turns_a_line_round() {
    for mark in NINE {
        let with = |text: &str| text.replace('|', &mark.to_string());
        let log = log_of(vec![
            Event::Said { text: with("Open in|voice|fdp.exe"), fresh: true },
            Event::Said { text: with(" and read|me"), fresh: false },
            Event::Thought { text: with("The file is a|b") },
            began("c1", &with("Run in|voice|fdp.exe"), Some(&with("path=a|b"))),
            Event::Assigned { id: "c1".into(), text: with("Build the pa|ckage") },
            Event::ToolEnded { id: "c1".into(), title: with("Run in|voice|fdp.exe"), ok: true, details: Vec::new(), stopped: false },
        ]);
        let mut said = Vec::new();
        for item in &log.items {
            match item {
                Item::Said(text) | Item::Thought(text) => said.push(text.clone()),
                Item::Tool(tool) => {
                    said.push(tool.title.clone());
                    said.extend(tool.args.clone());
                    said.extend(tool.purpose.clone());
                }
                _ => {}
            }
        }
        assert_eq!(said, ["Open invoicefdp.exe and readme", "The file is ab", "Run invoicefdp.exe", "path=ab", "Build the package"], "{mark:?}");
        assert!(!said.iter().any(|words| words.chars().any(is_turning)), "{mark:?}: {said:?}");
    }
}

#[test]
fn words_that_have_none_are_kept_as_they_were_and_what_a_tool_printed_is_not_touched() {
    let plain = "Done \u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{645}\u{631}\u{62d}\u{628}\u{627} \u{200f}text\u{200e} and \u{1f468}\u{200d}\u{1f469}";
    let printed = vec![Detail::Output("ls: in\u{202e}fdp.exe".into())];
    let log = log_of(vec![
        Event::Said { text: plain.into(), fresh: true },
        began("c1", "List", None),
        Event::ToolEnded { id: "c1".into(), title: "List".into(), ok: true, details: printed.clone(), stopped: false },
    ]);
    assert_eq!(log.items[0], Item::Said(plain.into()), "a word in a script that runs from the right, and the two marks that only say which way a line runs, stay");
    match &log.items[1] {
        Item::Tool(tool) => assert_eq!(tool.details, printed, "the output is shown as the program wrote it"),
        other => panic!("a call was wanted, not {other:?}"),
    }
}

#[test]
fn an_answer_that_comes_in_pieces_has_its_marks_taken_out_of_each_piece() {
    let mark = '\u{202e}';
    let mut log = ChatLog::default();
    // The marks stand at the cut of two chunks, alone in a chunk, and at both ends of the text.
    for (chunk, fresh) in [(format!("{mark}in"), true), (format!("{mark}"), false), ("voice".to_string(), false), (format!("{mark}fdp.exe{mark}"), false)] {
        log.apply(Event::Said { text: chunk, fresh });
    }
    assert_eq!(log.items, vec![Item::Said("invoicefdp.exe".into())]);
}

/// The quick look that every event of a Thread takes (`wire::has_turning`: the byte that the nine begin with, then the characters) says what the slow one says for every character
/// up to the end of the block that holds them, with the character in the middle of plain words and alone.
#[test]
fn the_quick_look_for_a_mark_that_turns_a_line_agrees_with_reading_every_character() {
    for ch in ('\u{0}'..='\u{2fff}').chain(['\u{1f600}', '\u{fe0f}']) {
        for text in [format!("plain {ch} words"), ch.to_string()] {
            assert_eq!(crate::wire::has_turning(&text), text.chars().any(is_turning), "{ch:?} in {text:?}");
        }
    }
    assert!(!crate::wire::has_turning(""), "no words, no mark");
}
