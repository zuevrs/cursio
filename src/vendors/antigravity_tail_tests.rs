//! The last exchanges that a Thread shows while Antigravity is still starting, read from the END of the log that the program writes for each conversation (`antigravity_tail::rows_in`).
//!
//! The files are made by the test in a folder of its own, in the shape that the real program was SEEN to write (a `USER_INPUT` line whose words are between `<USER_REQUEST>` tags and followed by a block of
//! the program's own notes, `PLANNER_RESPONSE` lines that answer or call a tool, the output of the tools, errors, messages and checkpoints of the program, a time on each); every word in them is made up. The
//! program is not run, and nothing of a person's own folder is read.

use super::{can_read, rows_in};
use crate::vendors::session_picks_fixture::place;
use crate::chat::PreviewRow;
use crate::sessions::Product;
use crate::sessions::tail::{EXCHANGES, has_preview, preview_here};
use serde_json::json;
use std::path::PathBuf;

const A: &str = "c24c9cba-c9a7-4513-b65a-2617c7a1100f";
const OTHER: &str = "c24c9cba-c9a7-4513-b65a-000000000002";

fn user(at: &str, words: &str) -> String {
    let content = format!("<USER_REQUEST>\n{words}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nThe made-up time is ten past ten.\n</ADDITIONAL_METADATA>");
    json!({"type": "USER_INPUT", "source": "USER_EXPLICIT", "status": "DONE", "step_index": 0, "created_at": at, "content": content}).to_string()
}

fn answer(at: &str, text: &str) -> String {
    json!({"type": "PLANNER_RESPONSE", "source": "MODEL", "status": "DONE", "step_index": 2, "created_at": at, "model": "a-made-up-model", "input_tokens": 1, "output_tokens": 1, "cache_read_tokens": 0, "content": text}).to_string()
}

fn tool_call(at: &str) -> String {
    json!({"type": "PLANNER_RESPONSE", "source": "MODEL", "status": "DONE", "step_index": 1, "created_at": at, "model": "a-made-up-model", "thinking": "A made-up thought.", "tool_calls": [{"name": "view_file", "args": {"path": "/work/made-up.rs"}}]}).to_string()
}

fn tool_output(at: &str, text: &str) -> String {
    json!({"type": "GENERIC", "source": "MODEL", "status": "DONE", "step_index": 3, "created_at": at, "content": text}).to_string()
}

fn error(at: &str) -> String {
    json!({"type": "ERROR_MESSAGE", "source": "SYSTEM", "status": "DONE", "step_index": 4, "created_at": at, "error": "A made-up error."}).to_string()
}

fn message(at: &str) -> String {
    json!({"type": "SYSTEM_MESSAGE", "source": "SYSTEM", "status": "DONE", "step_index": 5, "created_at": at, "content": "A made-up message of the program."}).to_string()
}

fn checkpoint(at: &str) -> String {
    json!({"type": "CHECKPOINT", "source": "SYSTEM", "status": "DONE", "step_index": 6, "created_at": at, "content": "A made-up checkpoint."}).to_string()
}

fn millis(at: &str) -> u64 {
    u64::try_from(crate::limits::rfc3339(at).expect("a time")).expect("after 1970") * 1000
}

fn row(user: bool, text: &str, at: &str) -> PreviewRow {
    PreviewRow { user, text: text.to_string(), at: Some(millis(at)) }
}

/// The program's folder in a place of its own: `brain/<id>/.system_generated/logs/`, with the other things that the program keeps and that no reader of a log has any business with.
struct Home {
    person: PathBuf,
    agy: PathBuf,
}

impl Home {
    fn new(name: &str) -> Home {
        let person = crate::os_fs::canonical(place(name)).expect("the scratch folder is there").join("person");
        let agy = person.join(".gemini/antigravity-cli");
        std::fs::create_dir_all(agy.join("brain")).unwrap();
        std::fs::create_dir_all(agy.join("conversations")).unwrap();
        std::fs::write(agy.join("settings.json"), r#"{"trustedWorkspaces":[]}"#).unwrap();
        Home { person, agy }
    }

    fn logs(&self, id: &str) -> PathBuf {
        let logs = self.agy.join("brain").join(id).join(".system_generated/logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(self.agy.join("conversations").join(format!("{id}.db")), "not a database, and never opened").unwrap();
        logs
    }

    fn write(&self, id: &str, name: &str, lines: &[String]) -> PathBuf {
        let file = self.logs(id).join(name);
        std::fs::write(&file, lines.iter().map(|line| format!("{line}\n")).collect::<String>()).unwrap();
        file
    }

    fn chat(&self, id: &str, lines: &[String]) -> PathBuf {
        self.write(id, "transcript_full.jsonl", lines)
    }

    fn tail(&self, id: &str, exchanges: usize) -> Vec<PreviewRow> {
        rows_in(&self.agy, id, exchanges)
    }
}

fn two_exchanges() -> Vec<String> {
    vec![
        user("2026-12-11T10:00:05Z", "Add a retry to the fetch helper"),
        tool_call("2026-12-11T10:00:10Z"),
        tool_output("2026-12-11T10:00:12Z", "A made-up file."),
        error("2026-12-11T10:00:13Z"),
        answer("2026-12-11T10:00:20Z", "I added a retry with a back-off."),
        message("2026-12-11T10:00:21Z"),
        checkpoint("2026-12-11T10:00:22Z"),
        user("2026-12-11T10:01:00Z", "Now a test for it"),
        answer("2026-12-11T10:01:30Z", "   "),
        answer("2026-12-11T10:01:40Z", "Here is the test."),
    ]
}

#[test]
fn the_last_exchanges_are_the_words_of_the_person_and_of_the_program_oldest_first_with_their_times_and_nothing_that_its_tools_or_it_wrote_itself() {
    let home = Home::new("agy-tail-rows");
    home.chat(A, &two_exchanges());
    assert_eq!(
        home.tail(A, 8),
        [
            row(true, "Add a retry to the fetch helper", "2026-12-11T10:00:05Z"),
            row(false, "I added a retry with a back-off.", "2026-12-11T10:00:20Z"),
            row(true, "Now a test for it", "2026-12-11T10:01:00Z"),
            row(false, "Here is the test.", "2026-12-11T10:01:40Z"),
        ]
    );
    assert_eq!(home.tail(A, 1), [row(true, "Now a test for it", "2026-12-11T10:01:00Z"), row(false, "Here is the test.", "2026-12-11T10:01:40Z")]);
    assert!(home.tail(A, 0).is_empty());
}

#[test]
fn the_words_of_the_person_are_what_stands_between_the_tags_and_a_message_that_quotes_a_tag_is_whole() {
    let home = Home::new("agy-tail-tags");
    let at = "2026-12-11T10:00:05Z";
    let quoting = user(at, "Please explain what </USER_REQUEST> means in the log");
    let multiline = user(at, "First line\n\nSecond line after a gap");
    let blank = user(at, "  ");
    let bare = json!({"type": "USER_INPUT", "source": "USER_EXPLICIT", "status": "DONE", "created_at": at, "content": "Words that the program did not put between its tags"}).to_string();
    let not_theirs = json!({"type": "USER_INPUT", "source": "SYSTEM", "status": "DONE", "created_at": at, "content": "<USER_REQUEST>\nA request that nobody typed\n</USER_REQUEST>"}).to_string();
    home.chat(A, &[quoting, answer(at, "one"), multiline, answer(at, "two"), blank, answer(at, "three"), bare, answer(at, "four"), not_theirs, answer(at, "five")]);
    let rows = home.tail(A, 8);
    assert_eq!(rows[0], row(true, "Please explain what </USER_REQUEST> means in the log", at));
    assert_eq!(rows[2], row(true, "First line\n\nSecond line after a gap", at));
    // What has no tags, no words between them or another source is no message of the person's, and the answers that follow it have no question to stand under: they follow the one before.
    assert_eq!(rows.iter().filter(|row| row.user).count(), 2, "{rows:?}");
    assert!(rows.iter().all(|row| !row.text.contains("<ADDITIONAL_METADATA>") && !row.text.contains("Words that the program did not put") && !row.text.contains("nobody typed")), "{rows:?}");
}

#[test]
fn the_log_that_holds_the_whole_of_every_message_is_read_first_and_the_other_where_it_is_not_there() {
    let home = Home::new("agy-tail-which");
    let at = "2026-12-11T10:00:05Z";
    home.write(A, "transcript.jsonl", &[user(at, "A question that was cut short"), answer(at, "An answer that was cut short")]);
    assert_eq!(home.tail(A, 8), [row(true, "A question that was cut short", at), row(false, "An answer that was cut short", at)], "the short log is read where there is no other");
    home.write(A, "transcript_full.jsonl", &[user(at, "A question in its whole length"), answer(at, "An answer in its whole length")]);
    assert_eq!(home.tail(A, 8), [row(true, "A question in its whole length", at), row(false, "An answer in its whole length", at)]);
}

#[test]
fn a_line_with_no_time_that_reads_has_none_and_never_the_time_that_it_was_read() {
    let home = Home::new("agy-tail-times");
    let mut question = serde_json::from_str::<serde_json::Value>(&user("2026-12-11T10:00:05Z", "A question with a bad time")).unwrap();
    question["created_at"] = json!("a while ago");
    let mut reply = serde_json::from_str::<serde_json::Value>(&answer("2026-12-11T10:00:20Z", "An answer with no time")).unwrap();
    reply.as_object_mut().unwrap().remove("created_at");
    home.chat(A, &[question.to_string(), reply.to_string()]);
    assert_eq!(
        home.tail(A, 8),
        [PreviewRow { user: true, text: "A question with a bad time".to_string(), at: None }, PreviewRow { user: false, text: "An answer with no time".to_string(), at: None }]
    );
}

#[test]
fn a_last_line_that_is_half_written_and_a_line_that_is_no_json_are_let_go_of() {
    let home = Home::new("agy-tail-half");
    let mut lines = two_exchanges();
    lines.insert(2, "this is no json at all".to_string());
    let file = home.chat(A, &lines);
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str(r#"{"type": "PLANNER_RESPONSE", "source": "MODEL", "content": "an answer that was being writ"#);
    std::fs::write(&file, text).unwrap();
    let rows = home.tail(A, 8);
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert_eq!(rows.last(), Some(&row(false, "Here is the test.", "2026-12-11T10:01:40Z")));
}

#[test]
fn a_long_log_is_read_from_its_end_and_an_end_with_no_words_in_it_is_gone_back_from() {
    let home = Home::new("agy-tail-long");
    let big = tool_output("2026-12-11T10:00:30Z", &"x".repeat(400 << 10));
    let mut before = vec![user("2026-12-11T10:00:05Z", "An old question"), answer("2026-12-11T10:00:20Z", "An old answer")];
    before.extend(std::iter::repeat_n(big.clone(), 40));
    home.chat(A, &before);
    assert_eq!(home.tail(A, 8), [row(true, "An old question", "2026-12-11T10:00:05Z"), row(false, "An old answer", "2026-12-11T10:00:20Z")]);
    let mut after = vec![user("2026-12-11T10:00:05Z", "A question that is out of reach"), answer("2026-12-11T10:00:20Z", "An answer that is out of reach")];
    after.extend(std::iter::repeat_n(big, 30));
    after.extend([user("2026-12-11T10:09:00Z", "The last question"), answer("2026-12-11T10:09:30Z", "The last answer")]);
    home.chat(OTHER, &after);
    assert_eq!(home.tail(OTHER, 8), [row(true, "The last question", "2026-12-11T10:09:00Z"), row(false, "The last answer", "2026-12-11T10:09:30Z")]);
}

#[test]
fn an_id_that_is_no_name_a_conversation_with_no_log_and_a_log_in_which_the_person_said_nothing_find_nothing() {
    let home = Home::new("agy-tail-ids");
    home.chat(A, &two_exchanges());
    assert_eq!(home.tail(A, 8).len(), 4);
    for id in ["c24c9cba-c9a7-4513-b65a-ffffffffffff", "../brain/c24c9cba-c9a7-4513-b65a-2617c7a1100f", "a/b", "", "a b"] {
        assert!(home.tail(id, 8).is_empty(), "{id:?}");
    }
    // A conversation whose folder has no log, and one whose log has an answer and no question.
    std::fs::create_dir_all(home.agy.join("brain/c24c9cba-c9a7-4513-b65a-000000000009/.system_generated")).unwrap();
    assert!(home.tail("c24c9cba-c9a7-4513-b65a-000000000009", 8).is_empty());
    home.chat(OTHER, &[message("2026-12-11T10:00:21Z"), answer("2026-12-11T10:00:20Z", "An answer to nobody")]);
    assert!(home.tail(OTHER, 8).is_empty(), "an answer with no question under it is not a preview");
    assert!(rows_in(&home.person.join(".nothing"), A, 8).is_empty());
}

#[test]
fn where_the_program_has_a_folder_of_conversations_antigravity_has_a_preview_and_where_it_has_none_it_has_not() {
    let home = Home::new("agy-tail-card");
    home.chat(A, &two_exchanges());
    let _home = crate::procinfo::pin_home_in_test(home.person.clone());
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    assert!(can_read());
    assert!(has_preview(Product::Antigravity));
    let rows = preview_here(Product::Antigravity, &home.person, A);
    assert_eq!(rows.last(), Some(&row(false, "Here is the test.", "2026-12-11T10:01:40Z")));
    assert!(rows.len() <= EXCHANGES * 2);
    assert!(preview_here(Product::Antigravity, &home.person, OTHER).is_empty());

    let none = place("agy-tail-none");
    let _home = crate::procinfo::pin_home_in_test(none.clone());
    assert!(!can_read());
    assert!(!has_preview(Product::Antigravity));
    assert!(preview_here(Product::Antigravity, &none, A).is_empty());
}
