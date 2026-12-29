//! The turn of Grok Build 1.0.89 that read a file, from the wire as it REALLY went (b5361): `src/vendors/traces/grok/grok_read.jsonl` is every line the program sent while it read a three-line `notes.txt`
//! (`glm-5.3-flash`, a private home), 106 of them: the handshake, the setup notices, the commands, the thought in pieces, the call of `read_file` and its two updates, the interaction notices that stand round
//! them, the completion with the text `1→alpha line` and the object of its own, the reply in pieces and the notices of the turn's end. `acp::trace_tests` replays the whole file; this one reads it line by line
//! and pins what the card makes of three things the replay only shows: the ROW of the read, the number and the arrow that stand before the first line of what was read, and the interaction notices that are
//! no ask. No Grok runs.

use super::dialect_helpers::{say, state_of, thread_of};
use super::*;
use crate::vendors::VendorId;
use crate::wire::AgentState;

/// The lines of the recording, one JSON object each.
fn lines() -> Vec<Value> {
    let path = crate::testkit::tree::root().join("core/src/vendors/traces/grok/grok_read.jsonl");
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("the recording {}: {why}", path.display()));
    raw.lines().filter(|line| !line.trim().is_empty()).map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// The index of the first line at or after `from` that is a `session_notification` or a `session/update` of this kind.
fn find(lines: &[Value], from: usize, wanted: &str) -> usize {
    let kind = |line: &Value| line.pointer("/params/update/sessionUpdate").and_then(Value::as_str).map(str::to_string);
    from + lines[from..].iter().position(|line| kind(line).as_deref() == Some(wanted)).unwrap_or_else(|| panic!("no `{wanted}` from line {from}"))
}

/// A Thread of Grok that has heard the recording as far as the answer to `session/new` and has then been asked what the recording was made with; and the index of the line that comes next.
fn asked(lines: &[Value]) -> (Talk, usize) {
    let mut talk = Talk::new(thread_of(VendorId::Grok));
    talk.ev(Ev::Start);
    let answered = lines.iter().position(|line| line["id"] == 2 && line.get("method").is_none()).expect("the answer to session/new");
    for line in &lines[..=answered] {
        talk.hears(line.clone());
    }
    assert_eq!(talk.sent_methods()[..2], ["initialize", "session/new"]);
    talk.heard();
    say(&mut talk, "read notes.txt");
    (talk, answered + 1)
}

#[test]
fn the_real_answer_of_the_read_has_the_number_of_its_first_line_and_the_file_as_it_is_beside_it() {
    // What the test below is held against: the card is not asked about a text that has no number. The text of `content` has `1→` before the first line and none before the others, and the object of
    // `rawOutput` has the file whole.
    let lines = lines();
    let done = &lines.iter().find(|line| line.pointer("/params/update/status") == Some(&json!("completed"))).expect("the completion")["params"]["update"];
    assert_eq!(done["content"][0]["content"]["text"], "1\u{2192}alpha line\nbeta line\ngamma line\n");
    assert_eq!(done["rawOutput"]["FileContent"]["raw_output"], "alpha line\nbeta line\ngamma line\n");
}

#[test]
fn the_real_read_of_grok_is_one_row_named_from_its_tool_and_file_that_ends_done_with_the_lines_of_the_file_and_no_number() {
    let lines = lines();
    let (mut talk, from) = asked(&lines);
    for line in &lines[from..] {
        talk.hears(line.clone());
    }
    let told = talk.heard();
    let began: Vec<(&str, &str, &str)> =
        told.iter().filter_map(|event| if let chat::Event::ToolBegan { id, title, kind, .. } = event { Some((id.as_str(), title.as_str(), kind.as_str())) } else { None }).collect();
    assert!(!began.is_empty() && began.iter().all(|(id, ..)| *id == began[0].0), "one call, one row: {began:?}");
    // The row is named at its first mention, from `read_file` and the `target_file` of its input (`Read notes.txt`, kind `read`); the title that comes after it, ``Read `notes.txt` ``, names no more.
    assert!(began.iter().all(|(_, title, kind)| (*title, *kind) == ("Read notes.txt", "read")), "{began:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "nothing was asked for a read: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
    assert_eq!(state_of(&talk), Some(AgentState::Done));
    // What the row holds: the lines of the file, with the number and the arrow of the first line left out (the card's `read_result_without_numbers`), and the reply that came after in pieces.
    let mut log = chat::ChatLog::default();
    for event in told.iter().cloned() {
        log.apply(event);
    }
    let tool = log.items.iter().find_map(|item| if let chat::Item::Tool(tool) = item { Some(tool) } else { None }).expect("the call is a row of the Thread");
    let printed: Vec<&str> = tool.details.iter().filter_map(|detail| if let crate::acp::Detail::Output(line) = detail { Some(line.as_str()) } else { None }).collect();
    assert_eq!(printed, ["alpha line", "beta line", "gamma line"], "the row is the file as it is: {:?}", tool.details);
    let said: String = told.iter().filter_map(|event| if let chat::Event::Said { text, .. } = event { Some(text.as_str()) } else { None }).collect();
    assert_eq!(said, "The second line of notes.txt is \"beta line\".");
}

#[test]
fn the_interaction_notices_around_a_read_that_asked_nothing_are_no_event_and_no_wait_and_nothing_is_said_to_the_agent() {
    let lines = lines();
    let (mut talk, from) = asked(&lines);
    let pending = find(&lines, from, "pending_interaction");
    let resolved = find(&lines, pending, "interaction_resolved");
    assert_eq!((lines[pending]["method"].as_str(), lines[pending]["params"]["update"]["kind"].as_str()), (Some("_x.ai/session_notification"), Some("permission")), "the notice is Grok's own and says `permission`");
    for line in &lines[from..pending] {
        talk.hears(line.clone());
    }
    talk.heard();
    let sent = talk.sent.len();
    // The notice that a permission is pending is no ask (the program did not send `session/request_permission`), and the Thread is not left waiting for one.
    talk.hears(lines[pending].clone());
    assert!(talk.heard().is_empty(), "a notice of Grok's own is no event of the Thread");
    assert_eq!(state_of(&talk), Some(AgentState::Working), "a permission that nobody is asked for is no wait");
    for line in &lines[pending + 1..resolved] {
        talk.hears(line.clone());
    }
    talk.heard();
    talk.hears(lines[resolved].clone());
    assert!(talk.heard().is_empty(), "nor is the notice that it is settled");
    assert_eq!(state_of(&talk), Some(AgentState::Working));
    assert_eq!(talk.sent.len(), sent, "nothing was answered and nothing was asked: {:?}", talk.sent_methods());
}
