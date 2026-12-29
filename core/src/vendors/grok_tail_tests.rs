//! The last exchanges that a Thread shows while Grok is still starting, read from the END of the `chat_history.jsonl` that the program keeps for each session (`grok_tail::rows_in`).
//!
//! The files are made by the test in a folder of its own, in the shape that the real program was SEEN to write (a `system` line, a `user` line that tells the model about the computer, reminders that the program
//! wrote itself, a `user` line with the number of the prompt and its words between tags, `reasoning` and `assistant` lines); every word in them is made up. The program is not run, and nothing of a person's own
//! folder is read.

use super::{can_read, rows_in};
use crate::vendors::session_picks_fixture::place;
use crate::chat::PreviewRow;
use crate::sessions::Product;
use crate::sessions::tail::{EXCHANGES, has_preview, preview_here};
use serde_json::json;
use std::path::PathBuf;

const A: &str = "01a2141b-53ae-7db1-b11b-180ac0ce79ec";
const OTHER: &str = "01a2141b-53ae-7db1-b11b-000000000002";

fn system() -> String {
    json!({"type": "system", "content": "a made-up prompt of the program"}).to_string()
}

/// The line that tells the model about the computer: a line of the person's by its `type`, with no number of a prompt and no `synthetic_reason`.
fn info() -> String {
    json!({"type": "user", "content": [{"type": "text", "text": "<user_info>\nThe computer is a made-up one.\n</user_info>"}]}).to_string()
}

fn reminder() -> String {
    json!({"type": "user", "synthetic_reason": "system_reminder", "content": [{"type": "text", "text": "<system-reminder>\nA made-up reminder.\n</system-reminder>"}]}).to_string()
}

fn user(index: u64, words: &str) -> String {
    json!({"type": "user", "prompt_index": index, "content": [{"type": "text", "text": format!("<user_query>\n{words}\n</user_query>")}]}).to_string()
}

fn thought() -> String {
    json!({"type": "reasoning", "id": "r1", "status": "completed", "summary": [], "encrypted_content": null}).to_string()
}

fn reply(text: &str) -> String {
    json!({"type": "assistant", "model_id": "a-made-up-model", "model_fingerprint": "f", "reasoning_effort": "high", "content": text}).to_string()
}

/// A line of a kind that the reader does not read, as long as a tool's output may be.
fn output(bytes: usize) -> String {
    json!({"type": "tool_output", "content": "x".repeat(bytes)}).to_string()
}

fn row(user: bool, text: &str) -> PreviewRow {
    PreviewRow { user, text: text.to_string(), at: None }
}

/// The program's folder in a place of its own: `sessions/<the project's folder>/<id>/chat_history.jsonl`.
struct Home {
    person: PathBuf,
    grok: PathBuf,
}

impl Home {
    fn new(name: &str) -> Home {
        let person = crate::os_fs::canonical(place(name)).expect("the scratch folder is there").join("person");
        let grok = person.join(".grok");
        std::fs::create_dir_all(grok.join("sessions")).unwrap();
        std::fs::write(grok.join("auth.json"), r#"{"made_up":"never read"}"#).unwrap();
        Home { person, grok }
    }

    fn chat(&self, project: &str, id: &str, lines: &[String]) -> PathBuf {
        let dir = self.grok.join("sessions").join(project).join(id);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("chat_history.jsonl");
        std::fs::write(&file, lines.iter().map(|line| format!("{line}\n")).collect::<String>()).unwrap();
        file
    }

    fn tail(&self, id: &str, exchanges: usize) -> Vec<PreviewRow> {
        rows_in(&self.grok, id, exchanges)
    }
}

fn two_exchanges() -> Vec<String> {
    vec![
        system(),
        info(),
        reminder(),
        user(0, "Add a retry to the fetch helper"),
        thought(),
        reply("I added a retry with a back-off."),
        reminder(),
        user(1, "Now a test for it"),
        thought(),
        reply("   "),
        output(300),
        reply("Here is the test."),
    ]
}

#[test]
fn the_last_exchanges_are_the_words_of_the_person_and_of_the_program_oldest_first_and_nothing_that_the_program_wrote_itself() {
    let home = Home::new("grok-tail-rows");
    home.chat("%2Fwork", A, &two_exchanges());
    assert_eq!(
        home.tail(A, 8),
        [
            row(true, "Add a retry to the fetch helper"),
            row(false, "I added a retry with a back-off."),
            row(true, "Now a test for it"),
            row(false, "Here is the test."),
        ]
    );
    assert_eq!(home.tail(A, 1), [row(true, "Now a test for it"), row(false, "Here is the test.")], "the last exchange alone starts at the person's words");
    assert!(home.tail(A, 0).is_empty());
}

#[test]
fn the_words_of_the_person_are_taken_out_of_their_tags_whatever_the_blocks_are() {
    let home = Home::new("grok-tail-blocks");
    let two_blocks = json!({"type": "user", "prompt_index": 0, "content": [
        {"type": "text", "text": "<user_query>\nFirst block of words\n</user_query>"},
        {"type": "image_url", "image_url": {"url": "made-up"}},
        {"type": "text", "text": "<user_query>\nSecond block of words\n</user_query>"},
    ]})
    .to_string();
    let no_tags = json!({"type": "user", "prompt_index": 1, "content": [{"type": "text", "text": "Words with a number and no tags"}]}).to_string();
    let no_number = json!({"type": "user", "content": [{"type": "text", "text": "<user_query>\nWords with tags and no number\n</user_query>"}]}).to_string();
    let a_string = json!({"type": "user", "prompt_index": 3, "content": "<user_query>\nWords that are the whole content\n</user_query>"}).to_string();
    let lines: Vec<String> = [two_blocks, reply("one"), no_tags, reply("two"), no_number, reply("three"), a_string, reply("four")].to_vec();
    home.chat("%2Fwork", A, &lines);
    assert_eq!(
        home.tail(A, 8),
        [
            row(true, "First block of words\n\nSecond block of words"),
            row(false, "one"),
            row(true, "Words with a number and no tags"),
            row(false, "two"),
            row(true, "Words with tags and no number"),
            row(false, "three"),
            row(true, "Words that are the whole content"),
            row(false, "four"),
        ]
    );
}

#[test]
fn a_row_has_no_time_because_the_file_has_none() {
    let home = Home::new("grok-tail-times");
    home.chat("%2Fwork", A, &two_exchanges());
    assert!(home.tail(A, 8).iter().all(|row| row.at.is_none()));
}

#[test]
fn a_last_line_that_is_half_written_and_a_line_that_is_no_json_are_let_go_of() {
    let home = Home::new("grok-tail-half");
    let mut lines = two_exchanges();
    lines.insert(5, "this is no json at all".to_string());
    let file = home.chat("%2Fwork", A, &lines);
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str(r#"{"type": "assistant", "content": "an answer that was being writ"#);
    std::fs::write(&file, text).unwrap();
    let rows = home.tail(A, 8);
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert_eq!(rows.last(), Some(&row(false, "Here is the test.")));
}

#[test]
fn a_long_file_is_read_from_its_end_and_an_end_with_no_words_in_it_is_gone_back_from() {
    let home = Home::new("grok-tail-long");
    // The words are before sixteen megabytes of a tool's output: the end of the file has none, and the windows before it are read until one has.
    let mut before = vec![system(), info(), user(0, "An old question"), reply("An old answer")];
    before.extend(std::iter::repeat_n(output(400 << 10), 40));
    home.chat("%2Fwork", A, &before);
    assert_eq!(home.tail(A, 8), [row(true, "An old question"), row(false, "An old answer")]);
    // The words are at the end and an exchange that is before the megabytes read is not: the file is not read from its top.
    let mut after = vec![system(), user(0, "A question that is out of reach"), reply("An answer that is out of reach")];
    after.extend(std::iter::repeat_n(output(400 << 10), 30));
    after.extend([user(1, "The last question"), reply("The last answer")]);
    home.chat("%2Fwork", OTHER, &after);
    assert_eq!(home.tail(OTHER, 8), [row(true, "The last question"), row(false, "The last answer")]);
}

#[test]
fn the_session_is_found_by_its_id_under_whichever_folder_of_a_project_holds_it_and_an_id_that_is_no_name_finds_nothing() {
    let home = Home::new("grok-tail-ids");
    home.chat("%2Fwork", A, &two_exchanges());
    home.chat("%2Fother%20project", OTHER, &[user(0, "Words in another folder"), reply("An answer in another folder")]);
    assert_eq!(home.tail(OTHER, 8), [row(true, "Words in another folder"), row(false, "An answer in another folder")]);
    assert_eq!(home.tail(A, 8).len(), 4);
    // A session that the program has no folder for, an id that would leave the folder, and none.
    for id in ["01a2141b-53ae-7db1-b11b-ffffffffffff", "../work", "%2Fwork/01a2141b-53ae-7db1-b11b-180ac0ce79ec", "", "a b"] {
        assert!(home.tail(id, 8).is_empty(), "{id:?}");
    }
    // A folder that has no file in it, and a program that has made no folder of sessions.
    std::fs::create_dir_all(home.grok.join("sessions/%2Fwork/01a2141b-53ae-7db1-b11b-000000000009")).unwrap();
    assert!(home.tail("01a2141b-53ae-7db1-b11b-000000000009", 8).is_empty());
    assert!(rows_in(&home.person.join(".nothing"), A, 8).is_empty());
}

#[test]
fn a_file_in_which_the_person_said_nothing_has_no_rows() {
    let home = Home::new("grok-tail-nothing");
    let blank = json!({"type": "user", "prompt_index": 0, "content": [{"type": "text", "text": "<user_query>\n \n</user_query>"}]}).to_string();
    home.chat("%2Fwork", A, &[system(), info(), reminder(), blank, thought(), reply("An answer to nobody")]);
    assert!(home.tail(A, 8).is_empty(), "an answer with no question under it is not a preview, and a message with no words between its tags is no question");
}

#[test]
fn where_the_program_has_a_folder_of_sessions_grok_has_a_preview_and_where_it_has_none_it_has_not() {
    let home = Home::new("grok-tail-card");
    home.chat("%2Fwork", A, &two_exchanges());
    let _home = crate::procinfo::pin_home_in_test(home.person.clone());
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    assert!(can_read());
    assert!(has_preview(Product::Grok));
    let rows = preview_here(Product::Grok, &home.person, A);
    assert_eq!(rows.last(), Some(&row(false, "Here is the test.")));
    assert!(rows.len() <= EXCHANGES * 2);
    assert!(preview_here(Product::Grok, &home.person, OTHER).is_empty());
    // Cursor Agent reads the folder of transcripts of the same program (`unified_tail`), which this home has not made: it has no preview here either.
    assert!(!has_preview(Product::Cursor));

    let none = place("grok-tail-none");
    let _home = crate::procinfo::pin_home_in_test(none.clone());
    assert!(!can_read());
    assert!(!has_preview(Product::Grok));
    assert!(preview_here(Product::Grok, &none, A).is_empty());
}
