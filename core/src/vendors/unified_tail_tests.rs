//! The last exchanges that a Thread shows while the unified program is still starting, read from the END of the transcript that the program keeps for each session (`unified_tail::rows_in`).
//!
//! The files are made by the test in a folder of its own, in the shape that the real program was SEEN to write (`projects/<name of the project's folder>/agent-transcripts/<id>/<id>.jsonl`, a line for each message
//! with its `role` and a list of parts, the person's words after a line of the time and between tags, tool calls among the parts of an answer); every word in them is made up. The program is not run, and nothing of a
//! person's own folder is read.

use super::{can_read, rows_in};
use crate::chat::PreviewRow;
use crate::sessions::Product;
use crate::sessions::tail::{EXCHANGES, has_preview, preview_here};
use crate::vendors::session_picks_fixture::place;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

const A: &str = "0e1f5c7a-6a53-4f0e-9f64-3f0b1b2c0001";
const OTHER: &str = "0e1f5c7a-6a53-4f0e-9f64-3f0b1b2c0002";
const THIRD: &str = "0e1f5c7a-6a53-4f0e-9f64-3f0b1b2c0003";

const STAMP: &str = "<timestamp>Saturday, Dec 12, 2026, 10:00 AM (UTC+3)</timestamp>";

fn user_with(text: String) -> String {
    json!({"role": "user", "message": {"content": [{"type": "text", "text": text}]}}).to_string()
}

/// A message of the person as the program writes it: a line of the time, and the words between tags.
fn person(words: &str) -> String {
    user_with(format!("{STAMP}\n<user_query>\n{words}\n</user_query>"))
}

/// A line of the person's that has the line of the time and nothing after it.
fn stamp_alone() -> String {
    user_with(STAMP.to_string())
}

fn agent(parts: Vec<Value>) -> String {
    json!({"role": "assistant", "message": {"content": parts}}).to_string()
}

fn says(text: &str) -> String {
    agent(vec![json!({"type": "text", "text": text})])
}

fn says_and_calls(text: &str) -> String {
    agent(vec![json!({"type": "text", "text": text}), json!({"type": "tool_use", "id": "t1", "name": "Read", "input": {"path": "/work/made-up.rs"}})])
}

fn calls() -> String {
    agent(vec![json!({"type": "tool_use", "id": "t2", "name": "Shell", "input": {"command": "made-up"}})])
}

fn row(user: bool, text: &str) -> PreviewRow {
    PreviewRow { user, text: text.to_string(), at: None }
}

/// The program's folder in a place of its own: `agent-host/projects/<name>/agent-transcripts/<id>/<id>.jsonl`.
struct Home {
    person: PathBuf,
    grok: PathBuf,
}

impl Home {
    fn new(name: &str) -> Home {
        let person = crate::os_fs::canonical(place(name)).expect("the scratch folder is there").join("person");
        let grok = person.join(".grok");
        std::fs::create_dir_all(grok.join("agent-host").join("projects")).unwrap();
        Home { person, grok }
    }

    fn chat(&self, project: &str, id: &str, lines: &[String]) -> PathBuf {
        let dir = self.grok.join("agent-host").join("projects").join(project).join("agent-transcripts").join(id);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(format!("{id}.jsonl"));
        std::fs::write(&file, lines.iter().map(|line| format!("{line}\n")).collect::<String>()).unwrap();
        file
    }

    fn tail(&self, id: &str, exchanges: usize) -> Vec<PreviewRow> {
        rows_in(&self.grok, id, exchanges)
    }
}

fn two_exchanges() -> Vec<String> {
    vec![
        person("Add a retry to the fetch helper"),
        says_and_calls("I will read the helper first."),
        calls(),
        says("I added a retry with a back-off."),
        stamp_alone(),
        person("Now a test for it"),
        calls(),
        says_and_calls("Here is the test."),
    ]
}

#[test]
fn the_last_exchanges_are_the_words_of_the_person_and_of_the_agent_oldest_first_and_no_tool_call() {
    let home = Home::new("unified-tail-rows");
    home.chat("Users-me-work", A, &two_exchanges());
    assert_eq!(
        home.tail(A, 8),
        [
            row(true, "Add a retry to the fetch helper"),
            row(false, "I will read the helper first."),
            row(false, "I added a retry with a back-off."),
            row(true, "Now a test for it"),
            row(false, "Here is the test."),
        ]
    );
    assert_eq!(home.tail(A, 1), [row(true, "Now a test for it"), row(false, "Here is the test.")], "the last exchange alone starts at the person's words");
    assert!(home.tail(A, 0).is_empty());
    assert!(home.tail(A, 8).iter().all(|row| row.at.is_none()), "a line has no time that reads, and a row never takes the time that the file was read");
}

#[test]
fn the_words_of_the_person_are_taken_out_of_the_markup_and_the_tags_are_never_words() {
    let home = Home::new("unified-tail-markup");
    let plain = user_with(format!("{STAMP}\nWords after the time with no tags"));
    let no_stamp = user_with("<user_query>\nWords with tags and no time\n</user_query>".to_string());
    let quoting = user_with(format!("{STAMP}\n<user_query>\nWhy does <user_query> show twice in </user_query> this?\n</user_query>"));
    let not_closed = user_with(format!("{STAMP}\n<user_query>\nWords of a part that was cut short"));
    let after_a_block = user_with(format!("{STAMP}\n<attached_files>\nA made-up file.\n</attached_files>\n<user_query>\nWords after a block\n</user_query>"));
    let a_string = json!({"role": "user", "message": {"content": format!("{STAMP}\n<user_query>\nWords that are the whole content\n</user_query>")}}).to_string();
    let two_parts = json!({"role": "user", "message": {"content": [
        {"type": "text", "text": STAMP},
        {"type": "image", "source": "made-up"},
        {"type": "text", "text": "Words in a part of their own"},
    ]}})
    .to_string();
    let lines: Vec<String> =
        [plain, says("one"), no_stamp, says("two"), quoting, says("three"), not_closed, says("four"), after_a_block, says("five"), a_string, says("six"), two_parts, says("seven")].to_vec();
    home.chat("Users-me-work", A, &lines);
    assert_eq!(
        home.tail(A, 8),
        [
            row(true, "Words after the time with no tags"),
            row(false, "one"),
            row(true, "Words with tags and no time"),
            row(false, "two"),
            row(true, "Why does <user_query> show twice in </user_query> this?"),
            row(false, "three"),
            row(true, "Words of a part that was cut short"),
            row(false, "four"),
            row(true, "Words after a block"),
            row(false, "five"),
            row(true, "Words that are the whole content"),
            row(false, "six"),
            row(true, "Words in a part of their own"),
            row(false, "seven"),
        ]
    );
}

#[test]
fn a_line_that_the_program_wrote_itself_and_a_line_with_no_words_are_no_message() {
    let home = Home::new("unified-tail-nothing");
    let reminder = user_with(format!("{STAMP}\n<system_reminder>\nA made-up reminder.\n</system_reminder>"));
    let empty_tags = user_with(format!("{STAMP}\n<user_query>\n \n</user_query>"));
    let unclosed_stamp = user_with("<timestamp>Saturday, Dec 12, 2026, 10:00 AM".to_string());
    let tool_result = json!({"role": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": "A made-up file."}]}}).to_string();
    let other_role = json!({"role": "system", "message": {"content": [{"type": "text", "text": "A made-up prompt"}]}}).to_string();
    let no_message = json!({"role": "user"}).to_string();
    let blank_answer = says("   ");
    home.chat("Users-me-work", A, &[reminder, says("An answer to nobody"), empty_tags, unclosed_stamp, tool_result, other_role, no_message, blank_answer, calls()]);
    assert!(home.tail(A, 8).is_empty(), "an answer with no question under it is not a preview, and a message with no words is no question");
}

#[test]
fn an_empty_file_and_a_file_cut_in_the_middle_of_a_line_are_no_preview_and_no_error() {
    let home = Home::new("unified-tail-half");
    // A session that left an empty file, one that left only half a line, and one with no byte of JSON in it.
    let empty = home.chat("Users-me-work", A, &[]);
    assert_eq!(std::fs::metadata(&empty).unwrap().len(), 0);
    assert!(home.tail(A, 8).is_empty());
    let half = home.chat("Users-me-work", OTHER, &[]);
    std::fs::write(&half, r#"{"role": "user", "message": {"content": [{"type": "text", "text": "<user_query>\nA question that was being writ"#).unwrap();
    assert!(home.tail(OTHER, 8).is_empty());
    let junk = home.chat("Users-me-work", THIRD, &[]);
    std::fs::write(&junk, b"this is no json at all\n{\n[1, 2\n\0\0").unwrap();
    assert!(home.tail(THIRD, 8).is_empty());

    // Whole lines, a line that is no JSON between them and half a line at the end: the half line is let go of, and what stands before it is read.
    let mut lines = two_exchanges();
    lines.insert(2, "this is no json at all".to_string());
    let file = home.chat("Users-me-work", A, &lines);
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str(r#"{"role": "assistant", "message": {"content": [{"type": "text", "text": "an answer that was being writ"#);
    std::fs::write(&file, text).unwrap();
    let rows = home.tail(A, 8);
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert_eq!(rows.last(), Some(&row(false, "Here is the test.")));
}

#[test]
fn the_session_is_found_by_its_id_under_whatever_name_the_folder_of_its_project_has_and_an_id_that_is_no_name_finds_nothing() {
    let home = Home::new("unified-tail-ids");
    // Three names for a project's folder: one with its dots and underscores turned into dashes, one that keeps them, and one that is a path of a Mac's temporary folder. The id decides, never the name.
    home.chat("Users-me-code-project", A, &two_exchanges());
    home.chat("Users-me-.cursio_par-pack_1212", OTHER, &[person("Words in a folder with a dot"), says("An answer in it")]);
    home.chat("private-var-folders-x-T-scratch", THIRD, &[person("Words in a temporary folder"), says("An answer there")]);
    assert_eq!(home.tail(OTHER, 8), [row(true, "Words in a folder with a dot"), row(false, "An answer in it")]);
    assert_eq!(home.tail(THIRD, 8), [row(true, "Words in a temporary folder"), row(false, "An answer there")]);
    assert_eq!(home.tail(A, 8).len(), 5);
    // A session that the program has no folder for, an id that would leave the folder, and none.
    for id in ["0e1f5c7a-6a53-4f0e-9f64-ffffffffffff", "../Users-me-code-project", "agent-transcripts/0e1f5c7a-6a53-4f0e-9f64-3f0b1b2c0001", "", "a b"] {
        assert!(home.tail(id, 8).is_empty(), "{id:?}");
    }
    // A folder of a session that has no file in it, a file that stands one level too high, and a program that has made no folder of projects.
    std::fs::create_dir_all(home.grok.join("agent-host/projects/Users-me-work/agent-transcripts/0e1f5c7a-6a53-4f0e-9f64-000000000009")).unwrap();
    assert!(home.tail("0e1f5c7a-6a53-4f0e-9f64-000000000009", 8).is_empty());
    std::fs::write(home.grok.join("agent-host/projects/Users-me-work/0e1f5c7a-6a53-4f0e-9f64-000000000008.jsonl"), format!("{}\n{}\n", person("Words in the wrong place"), says("An answer there"))).unwrap();
    assert!(home.tail("0e1f5c7a-6a53-4f0e-9f64-000000000008", 8).is_empty());
    assert!(rows_in(&home.person.join(".nothing"), A, 8).is_empty());
}

#[test]
fn a_session_under_two_names_of_one_folder_is_read_from_the_file_that_has_words_and_then_from_the_newer_and_then_from_the_first_name() {
    let home = Home::new("unified-tail-twice");
    // One folder reached by two ways (`/var` and `/private/var`) is two names, and the session has a folder under each. The one left empty says nothing, whatever it was written last.
    let with_words = home.chat("private-var-folders-x-T-scratch", A, &[person("Words of the session"), says("Its answer")]);
    let left_empty = home.chat("var-folders-x-T-scratch", A, &[]);
    let (long_ago, now) = (SystemTime::now() - Duration::from_secs(86_400), SystemTime::now());
    crate::os_fs::set_modified(&with_words, long_ago).unwrap();
    crate::os_fs::set_modified(&left_empty, now).unwrap();
    assert_eq!(home.tail(A, 8), [row(true, "Words of the session"), row(false, "Its answer")]);

    // Two that have words: the newer is the one that the session went on in.
    let older = home.chat("private-var-folders-x-T-other", OTHER, &[person("Older words"), says("Older answer")]);
    let newer = home.chat("var-folders-x-T-other", OTHER, &[person("Newer words"), says("Newer answer")]);
    crate::os_fs::set_modified(&older, long_ago).unwrap();
    crate::os_fs::set_modified(&newer, now).unwrap();
    assert_eq!(home.tail(OTHER, 8), [row(true, "Newer words"), row(false, "Newer answer")]);

    // The same second: the name that sorts first, so that the same two folders always say the same words.
    let first = home.chat("a-work", THIRD, &[person("Words of the first name"), says("Answer of the first name")]);
    let second = home.chat("b-work", THIRD, &[person("Words of the second name"), says("Answer of the second name")]);
    crate::os_fs::set_modified(&first, now).unwrap();
    crate::os_fs::set_modified(&second, now).unwrap();
    assert_eq!(home.tail(THIRD, 8), [row(true, "Words of the first name"), row(false, "Answer of the first name")]);
}

#[test]
fn the_note_that_the_app_puts_before_the_first_words_is_not_shown_as_the_persons() {
    let home = Home::new("unified-tail-note");
    let note = crate::acp::first_turn_note_with(Some("You run in Cursio. You can read the panes beside you."), "Answer in French.");
    home.chat("Users-me-work", A, &[person(&format!("{note}\n\nPlease add a retry")), says("Done, with a back-off."), person("And a test")]);
    assert_eq!(home.tail(A, 8), [row(true, "Please add a retry"), row(false, "Done, with a back-off."), row(true, "And a test")]);
}

#[test]
fn where_the_program_has_a_folder_of_transcripts_cursor_agent_and_grok_have_a_preview_and_where_it_has_none_they_have_not() {
    let home = Home::new("unified-tail-cards");
    home.chat("Users-me-work", A, &two_exchanges());
    let _home = crate::procinfo::pin_home_in_test(home.person.clone());
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    assert!(can_read());
    for product in [Product::Cursor, Product::Grok] {
        assert!(has_preview(product), "{}", product.key());
        let rows = preview_here(product, &home.person, A);
        assert_eq!(rows.last(), Some(&row(false, "Here is the test.")), "{}", product.key());
        assert!(rows.len() <= EXCHANGES * 2);
        assert!(preview_here(product, &home.person, OTHER).is_empty(), "{}: a session that the program has no transcript of", product.key());
    }
    // A session that Grok's older program wrote is still read from its own folder, through the same card, and the id says which of the two folders holds a session.
    let old = home.grok.join("sessions/%2Fwork").join(OTHER);
    std::fs::create_dir_all(&old).unwrap();
    let older_lines = [
        json!({"type": "user", "prompt_index": 0, "content": [{"type": "text", "text": "<user_query>\nWords of the older program\n</user_query>"}]}).to_string(),
        json!({"type": "assistant", "content": "Answer of the older program"}).to_string(),
    ];
    std::fs::write(old.join("chat_history.jsonl"), older_lines.iter().map(|line| format!("{line}\n")).collect::<String>()).unwrap();
    assert_eq!(preview_here(Product::Grok, &home.person, OTHER), [row(true, "Words of the older program"), row(false, "Answer of the older program")]);
    assert_eq!(preview_here(Product::Grok, &home.person, A).last(), Some(&row(false, "Here is the test.")));
    assert!(preview_here(Product::Cursor, &home.person, OTHER).is_empty(), "Cursor Agent has no folder of the older program to read");

    // The older program's folder alone gives Grok a preview and Cursor Agent none; a home with neither gives neither.
    let older = place("unified-tail-older");
    std::fs::create_dir_all(older.join(".grok/sessions")).unwrap();
    let _older = crate::procinfo::pin_home_in_test(older.clone());
    assert!(!can_read());
    assert!(has_preview(Product::Grok) && !has_preview(Product::Cursor));
    let none = place("unified-tail-none");
    let _none = crate::procinfo::pin_home_in_test(none.clone());
    assert!(!has_preview(Product::Grok) && !has_preview(Product::Cursor));
    assert!(preview_here(Product::Cursor, &none, A).is_empty());
}
