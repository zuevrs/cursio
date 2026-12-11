//! The last exchanges that a Thread shows while Droid is still starting, read from the END of the file that the program keeps for each session (`droid_tail::rows_in`).
//!
//! The files are made by the test in a folder of its own, in the shape that the real program was SEEN to write (a `session_start`, messages of the person's and of the program's with a time each, the reminders
//! and the answers of hooks that the program wrote itself, thoughts and tool calls in the blocks of an answer, notes of its own work between the messages); every word in them is made up. The program is not
//! run, and nothing of a person's own folder is read.

use super::{can_read, rows_in};
use crate::vendors::session_picks_fixture::place;
use crate::chat::PreviewRow;
use crate::sessions::Product;
use crate::sessions::tail::{EXCHANGES, has_preview, preview_here};
use serde_json::json;
use std::path::PathBuf;

const A: &str = "7c1f0a52-0000-4000-8000-000000000001";
const OTHER: &str = "7c1f0a52-0000-4000-8000-000000000002";

fn start(id: &str) -> String {
    json!({"type": "session_start", "id": id, "title": "A made-up title", "cwd": "/work", "owner": "a-made-up-owner", "version": 2}).to_string()
}

/// A message that the program wrote itself: its mark says so.
fn reminder(at: &str) -> String {
    json!({"type": "message", "id": "r1", "timestamp": at, "seq": 1, "message": {"role": "user", "visibility": "hidden", "content": [{"type": "text", "text": "<system-reminder>\nA made-up reminder.\n</system-reminder>"}]}}).to_string()
}

fn hook(at: &str) -> String {
    json!({"type": "message", "id": "h1", "timestamp": at, "seq": 2, "message": {"role": "user", "hookEventName": "SessionStart", "hookStatus": "ok", "hookOrder": 0, "content": []}}).to_string()
}

fn notice(at: &str) -> String {
    json!({"type": "message", "id": "n1", "timestamp": at, "seq": 3, "message": {"role": "user", "systemNotice": true, "visibility": "hidden", "content": [{"type": "text", "text": "A made-up summary of what came before."}]}}).to_string()
}

fn user(at: &str, text: &str) -> String {
    json!({"type": "message", "id": "u1", "parentId": "r1", "timestamp": at, "seq": 4, "message": {"role": "user", "interactionMode": "auto", "content": [{"type": "text", "text": text}]}}).to_string()
}

fn reply(at: &str, text: &str) -> String {
    json!({"type": "message", "id": "a1", "parentId": "u1", "timestamp": at, "seq": 5, "message": {"role": "assistant", "modelId": "a-made-up-model", "reasoningEffort": "high", "content": [
        {"type": "thinking", "thinking": "A made-up thought."},
        {"type": "text", "text": text},
    ]}})
    .to_string()
}

fn tool_call(at: &str) -> String {
    json!({"type": "message", "id": "a2", "timestamp": at, "seq": 6, "message": {"role": "assistant", "content": [{"type": "tool_use", "id": "t1", "name": "Read", "input": {"file_path": "/work/made-up.rs"}}]}}).to_string()
}

fn tool_result(at: &str) -> String {
    json!({"type": "message", "id": "u2", "timestamp": at, "seq": 7, "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "A made-up file."}]}}).to_string()
}

fn outcome() -> String {
    json!({"type": "agent_turn_outcome", "turnId": "t1", "reason": "done", "resultKind": "a-made-up-kind"}).to_string()
}

fn compaction() -> String {
    json!({"type": "compaction_state", "id": "c1", "summaryText": "A made-up summary", "summaryKind": "a-made-up-kind", "removedCount": 3}).to_string()
}

fn output(bytes: usize) -> String {
    json!({"type": "tool_output", "content": "x".repeat(bytes)}).to_string()
}

fn millis(at: &str) -> u64 {
    u64::try_from(crate::limits::rfc3339(at).expect("a time")).expect("after 1970") * 1000
}

fn row(user: bool, text: &str, at: &str) -> PreviewRow {
    PreviewRow { user, text: text.to_string(), at: Some(millis(at)) }
}

/// The program's folder in a place of its own: `sessions/<the project's path>/<id>.jsonl`, with the file of settings that it keeps beside each.
struct Home {
    person: PathBuf,
    droid: PathBuf,
}

impl Home {
    fn new(name: &str) -> Home {
        let person = crate::os_fs::canonical(place(name)).expect("the scratch folder is there").join("person");
        let droid = person.join(".factory");
        std::fs::create_dir_all(droid.join("sessions")).unwrap();
        std::fs::write(droid.join("auth.v2.file"), "made-up and never read").unwrap();
        Home { person, droid }
    }

    fn chat(&self, project: &str, id: &str, lines: &[String]) -> PathBuf {
        let dir = self.droid.join("sessions").join(project);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{id}.settings.json")), r#"{"model":"a-made-up-model","autonomyMode":"normal"}"#).unwrap();
        let file = dir.join(format!("{id}.jsonl"));
        std::fs::write(&file, lines.iter().map(|line| format!("{line}\n")).collect::<String>()).unwrap();
        file
    }

    fn tail(&self, id: &str, exchanges: usize) -> Vec<PreviewRow> {
        rows_in(&self.droid, id, exchanges)
    }
}

fn two_exchanges() -> Vec<String> {
    vec![
        start(A),
        hook("2026-12-11T10:00:00.000Z"),
        reminder("2026-12-11T10:00:01.000Z"),
        user("2026-12-11T10:00:05.000Z", "Add a retry to the fetch helper"),
        tool_call("2026-12-11T10:00:10.000Z"),
        tool_result("2026-12-11T10:00:12.000Z"),
        reply("2026-12-11T10:00:20.000Z", "I added a retry with a back-off."),
        outcome(),
        notice("2026-12-11T10:00:21.000Z"),
        compaction(),
        user("2026-12-11T10:01:00.000Z", "Now a test for it"),
        reply("2026-12-11T10:01:30.000Z", "   "),
        reply("2026-12-11T10:01:40.000Z", "Here is the test."),
        outcome(),
    ]
}

#[test]
fn the_last_exchanges_are_the_words_of_the_person_and_of_the_program_oldest_first_with_their_times_and_nothing_that_the_program_wrote_itself() {
    let home = Home::new("droid-tail-rows");
    home.chat("-work", A, &two_exchanges());
    assert_eq!(
        home.tail(A, 8),
        [
            row(true, "Add a retry to the fetch helper", "2026-12-11T10:00:05.000Z"),
            row(false, "I added a retry with a back-off.", "2026-12-11T10:00:20.000Z"),
            row(true, "Now a test for it", "2026-12-11T10:01:00.000Z"),
            row(false, "Here is the test.", "2026-12-11T10:01:40.000Z"),
        ]
    );
    assert_eq!(home.tail(A, 1), [row(true, "Now a test for it", "2026-12-11T10:01:00.000Z"), row(false, "Here is the test.", "2026-12-11T10:01:40.000Z")]);
    assert!(home.tail(A, 0).is_empty());
}

#[test]
fn a_message_that_has_no_time_that_reads_has_none_and_never_the_time_that_it_was_read() {
    let home = Home::new("droid-tail-times");
    let mut question = serde_json::from_str::<serde_json::Value>(&user("2026-12-11T10:00:05.000Z", "A question with a bad time")).unwrap();
    question["timestamp"] = json!("yesterday at noon");
    let mut answer = serde_json::from_str::<serde_json::Value>(&reply("2026-12-11T10:00:20.000Z", "An answer with no time")).unwrap();
    answer.as_object_mut().unwrap().remove("timestamp");
    home.chat("-work", A, &[start(A), question.to_string(), answer.to_string()]);
    assert_eq!(
        home.tail(A, 8),
        [PreviewRow { user: true, text: "A question with a bad time".to_string(), at: None }, PreviewRow { user: false, text: "An answer with no time".to_string(), at: None }]
    );
}

#[test]
fn the_text_blocks_of_a_message_are_one_row_and_a_message_with_no_text_is_none() {
    let home = Home::new("droid-tail-blocks");
    let two_blocks = json!({"type": "message", "timestamp": "2026-12-11T10:00:20.000Z", "message": {"role": "assistant", "content": [
        {"type": "text", "text": "First block."},
        {"type": "tool_use", "id": "t1", "name": "Read", "input": {}},
        {"type": "text", "text": "Second block."},
    ]}})
    .to_string();
    home.chat("-work", A, &[start(A), user("2026-12-11T10:00:05.000Z", "A question"), tool_call("2026-12-11T10:00:10.000Z"), two_blocks]);
    assert_eq!(home.tail(A, 8), [row(true, "A question", "2026-12-11T10:00:05.000Z"), row(false, "First block.\n\nSecond block.", "2026-12-11T10:00:20.000Z")]);
}

#[test]
fn a_last_line_that_is_half_written_and_a_line_that_is_no_json_are_let_go_of() {
    let home = Home::new("droid-tail-half");
    let mut lines = two_exchanges();
    lines.insert(4, "this is no json at all".to_string());
    let file = home.chat("-work", A, &lines);
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str(r#"{"type": "message", "message": {"role": "assistant", "content": [{"type": "text", "text": "an answer that was being writ"#);
    std::fs::write(&file, text).unwrap();
    let rows = home.tail(A, 8);
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert_eq!(rows.last(), Some(&row(false, "Here is the test.", "2026-12-11T10:01:40.000Z")));
}

#[test]
fn a_long_file_is_read_from_its_end_and_an_end_with_no_words_in_it_is_gone_back_from() {
    let home = Home::new("droid-tail-long");
    let mut before = vec![start(A), user("2026-12-11T10:00:05.000Z", "An old question"), reply("2026-12-11T10:00:20.000Z", "An old answer")];
    before.extend(std::iter::repeat_n(output(400 << 10), 40));
    home.chat("-work", A, &before);
    assert_eq!(home.tail(A, 8), [row(true, "An old question", "2026-12-11T10:00:05.000Z"), row(false, "An old answer", "2026-12-11T10:00:20.000Z")]);
    let mut after = vec![start(OTHER), user("2026-12-11T10:00:05.000Z", "A question that is out of reach"), reply("2026-12-11T10:00:20.000Z", "An answer that is out of reach")];
    after.extend(std::iter::repeat_n(output(400 << 10), 30));
    after.extend([user("2026-12-11T10:09:00.000Z", "The last question"), reply("2026-12-11T10:09:30.000Z", "The last answer")]);
    home.chat("-work", OTHER, &after);
    assert_eq!(home.tail(OTHER, 8), [row(true, "The last question", "2026-12-11T10:09:00.000Z"), row(false, "The last answer", "2026-12-11T10:09:30.000Z")]);
}

#[test]
fn the_session_is_found_by_its_id_under_whichever_folder_of_a_project_holds_it_and_an_id_that_is_no_name_finds_nothing() {
    let home = Home::new("droid-tail-ids");
    home.chat("-work", A, &two_exchanges());
    home.chat("-other-project", OTHER, &[start(OTHER), user("2026-12-11T10:00:05.000Z", "Words in another folder"), reply("2026-12-11T10:00:20.000Z", "An answer in another folder")]);
    assert_eq!(home.tail(OTHER, 8).len(), 2);
    assert_eq!(home.tail(A, 8).len(), 4);
    // A session that the program has no file for, an id that would leave the folder, and none; and the file of settings is not the session.
    let settings = format!("{A}.settings");
    for id in ["7c1f0a52-0000-4000-8000-ffffffffffff", "../-work/7c1f0a52-0000-4000-8000-000000000001", "-work/7c1f0a52", "", "a b", settings.as_str()] {
        assert!(home.tail(id, 8).is_empty(), "{id:?}");
    }
    assert!(rows_in(&home.person.join(".nothing"), A, 8).is_empty());
}

#[test]
fn a_file_in_which_the_person_said_nothing_has_no_rows() {
    let home = Home::new("droid-tail-nothing");
    home.chat("-work", A, &[start(A), hook("2026-12-11T10:00:00.000Z"), reminder("2026-12-11T10:00:01.000Z"), notice("2026-12-11T10:00:02.000Z"), reply("2026-12-11T10:00:20.000Z", "An answer to nobody")]);
    assert!(home.tail(A, 8).is_empty(), "an answer with no question under it is not a preview");
}

#[test]
fn where_the_program_has_a_folder_of_sessions_droid_has_a_preview_and_where_it_has_none_it_has_not() {
    let home = Home::new("droid-tail-card");
    home.chat("-work", A, &two_exchanges());
    let _home = crate::procinfo::pin_home_in_test(home.person.clone());
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    assert!(can_read());
    assert!(has_preview(Product::Droid));
    let rows = preview_here(Product::Droid, &home.person, A);
    assert_eq!(rows.last(), Some(&row(false, "Here is the test.", "2026-12-11T10:01:40.000Z")));
    assert!(rows.len() <= EXCHANGES * 2);
    assert!(preview_here(Product::Droid, &home.person, OTHER).is_empty());

    let none = place("droid-tail-none");
    let _home = crate::procinfo::pin_home_in_test(none.clone());
    assert!(!can_read());
    assert!(!has_preview(Product::Droid));
    assert!(preview_here(Product::Droid, &none, A).is_empty());
}
