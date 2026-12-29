//! The last exchanges that a Thread shows while Gemini CLI is still starting, read from the END of the chat file that the program keeps (`gemini_sessions::tail_in`), and what is opened to read them.
//!
//! The files are made by the test in a home of its own, in the shape that a real 0.68.0 was SEEN to write (a header, the program's own context as the first record of the user's, a record for each message
//! with its time, `$set` lines that update the header); every word in them is made up. The program is not run, and nothing of a person's own home is read.

use super::gemini_sessions::{can_read, opened_in_test, tail_in};
use super::session_picks_fixture::place;
use crate::chat::PreviewRow;
use crate::sessions::Product;
use crate::sessions::tail::{EXCHANGES, has_preview, preview_here};
use serde_json::json;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

const A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const OTHER: &str = "eeeeeeee-0000-4000-8000-000000000005";

fn header(id: &str, at: &str) -> String {
    json!({"sessionId": id, "projectHash": "0".repeat(64), "startTime": at, "lastUpdated": at, "kind": "main"}).to_string()
}

fn set(at: &str) -> String {
    json!({"$set": {"lastUpdated": at}}).to_string()
}

fn user(at: &str, text: &str) -> String {
    json!({"id": "u1", "timestamp": at, "type": "user", "content": [{"text": text}]}).to_string()
}

/// The first record of the user's in every chat file: the program's own context, which nobody typed.
fn context(at: &str) -> String {
    user(at, "<session_context>\nToday is a made-up day.\nThe folder holds three made-up files.\n</session_context>")
}

fn reply(at: &str, text: &str) -> String {
    json!({"id": "g1", "timestamp": at, "type": "gemini", "model": "gemini-3-flash-preview", "thoughts": [{"subject": "made up", "description": "a made-up thought"}], "tokens": {"input": 1}, "content": text}).to_string()
}

fn millis(at: &str) -> u64 {
    u64::try_from(crate::limits::rfc3339(at).expect("a time")).expect("after 1970") * 1000
}

fn row(user: bool, text: &str, at: &str) -> PreviewRow {
    PreviewRow { user, text: text.to_string(), at: Some(millis(at)) }
}

/// The program's folder for two projects, `work` and `other`, in a home of its own, with files of the program that no reader of a chat has any business with.
struct Home {
    person: PathBuf,
    gemini: PathBuf,
    work: PathBuf,
    other: PathBuf,
}

impl Home {
    fn new(name: &str) -> Home {
        let base = crate::os_fs::canonical(place(name)).expect("the scratch folder is there");
        let (person, work, other) = (base.join("person"), base.join("projects/work"), base.join("projects/other"));
        let gemini = person.join(".gemini");
        for folder in [&work, &other, &gemini.join("tmp/work/chats"), &gemini.join("tmp/other/chats")] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let projects = json!({"projects": {work.to_string_lossy(): "work", other.to_string_lossy(): "other"}});
        std::fs::write(gemini.join("projects.json"), projects.to_string()).unwrap();
        std::fs::write(gemini.join("tmp/work/.project_root"), work.to_string_lossy().as_bytes()).unwrap();
        std::fs::write(gemini.join("tmp/other/.project_root"), other.to_string_lossy().as_bytes()).unwrap();
        std::fs::write(gemini.join("oauth_creds.json"), r#"{"access_token":"made-up"}"#).unwrap();
        std::fs::write(gemini.join("google_accounts.json"), r#"{"active":"made-up@example.com"}"#).unwrap();
        std::fs::write(gemini.join("settings.json"), r#"{"security":{"auth":"made-up"}}"#).unwrap();
        Home { person, gemini, work, other }
    }

    /// A chat file of the project `project`, named as the program names one: a time, and the first eight of the id at the end.
    fn chat(&self, project: &str, day: &str, id: &str, lines: &[String]) -> PathBuf {
        let file = self.gemini.join("tmp").join(project).join("chats").join(format!("session-{day}T10-00-{}.jsonl", &id[..8]));
        std::fs::write(&file, lines.iter().map(|line| format!("{line}\n")).collect::<String>()).unwrap();
        file
    }

    fn work_tail(&self, id: &str, exchanges: usize) -> Vec<PreviewRow> {
        tail_in(&self.gemini, &self.work, id, exchanges)
    }
}

/// Three exchanges, the program's context first, a thought, the lines that are no words, and a tool answer that the program tells again as a record of the user's.
fn three_exchanges() -> Vec<String> {
    vec![
        header(A, "2026-12-04T10:00:00.000Z"),
        context("2026-12-04T10:00:01.000Z"),
        user("2026-12-04T10:00:05.000Z", "Add a retry to the fetch helper"),
        reply("2026-12-04T10:00:20.000Z", "I added a retry with a back-off."),
        set("2026-12-04T10:00:21.000Z"),
        user("2026-12-04T10:01:00.000Z", "Now a test for it"),
        json!({"id": "i1", "timestamp": "2026-12-04T10:01:02.000Z", "type": "info", "content": "Request cancelled."}).to_string(),
        reply("2026-12-04T10:01:30.000Z", "Here is the test."),
        user("2026-12-04T10:01:31.000Z", "[Function Response: read_file]"),
        reply("2026-12-04T10:01:32.000Z", "   "),
        user("2026-12-04T10:02:00.000Z", "Why is it slow?"),
        reply("2026-12-04T10:02:40.000Z", "The back-off waits a second."),
        set("2026-12-04T10:02:41.000Z"),
    ]
}

#[test]
fn the_last_exchanges_are_the_words_of_the_person_and_of_the_program_oldest_first_without_its_own_context() {
    let home = Home::new("gemini-tail-rows");
    home.chat("work", "2026-12-04", A, &three_exchanges());
    assert_eq!(
        home.work_tail(A, 2),
        [
            row(true, "Now a test for it", "2026-12-04T10:01:00.000Z"),
            row(false, "Here is the test.", "2026-12-04T10:01:30.000Z"),
            row(true, "Why is it slow?", "2026-12-04T10:02:00.000Z"),
            row(false, "The back-off waits a second.", "2026-12-04T10:02:40.000Z"),
        ],
        "the last two exchanges: no context, no tool answer, no blank answer, no line that is no message"
    );
    let all = home.work_tail(A, EXCHANGES);
    assert_eq!(all.iter().filter(|row| row.user).count(), 3, "all three of them where fewer than the most are there");
    assert_eq!(all[0], row(true, "Add a retry to the fetch helper", "2026-12-04T10:00:05.000Z"));
    assert!(all.iter().all(|row| !row.text.contains("session_context") && !row.text.contains("Function Response")), "{all:?}");
    assert!(home.work_tail(A, 0).is_empty());
}

#[test]
fn a_file_that_a_program_is_still_writing_or_was_killed_in_the_middle_of_is_read_as_far_as_it_goes() {
    let home = Home::new("gemini-tail-torn");
    let file = home.chat("work", "2026-12-04", A, &three_exchanges());
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str(r#"{"id":"u2","timestamp":"2026-12-04T10:03:00.000Z","type":"user","content":[{"text":"half a mes"#);
    std::fs::write(&file, text).unwrap();
    let rows = home.work_tail(A, 1);
    assert_eq!(rows, [row(true, "Why is it slow?", "2026-12-04T10:02:00.000Z"), row(false, "The back-off waits a second.", "2026-12-04T10:02:40.000Z")]);
}

#[test]
fn a_file_longer_than_the_end_that_is_read_is_read_from_its_end_and_the_half_line_at_the_cut_is_none() {
    let home = Home::new("gemini-tail-long");
    // A first question whose text alone is longer than the window: the window begins in the middle of its line.
    let flood = "x".repeat(9 << 20);
    let mut lines = vec![header(A, "2026-12-04T09:00:00.000Z"), context("2026-12-04T09:00:01.000Z"), user("2026-12-04T09:00:05.000Z", &flood), reply("2026-12-04T09:10:00.000Z", "A long answer was given.")];
    lines.extend([user("2026-12-04T10:00:00.000Z", "And the last thing?"), reply("2026-12-04T10:00:30.000Z", "The last answer.")]);
    home.chat("work", "2026-12-04", A, &lines);
    assert_eq!(
        home.work_tail(A, EXCHANGES),
        [row(true, "And the last thing?", "2026-12-04T10:00:00.000Z"), row(false, "The last answer.", "2026-12-04T10:00:30.000Z")],
        "the rows begin with the person's words (the answer before them is no exchange), and the half line of the cut is none"
    );
}

#[test]
fn only_the_folder_that_was_asked_about_and_the_one_file_of_the_session_are_opened() {
    let home = Home::new("gemini-tail-opened");
    home.chat("work", "2026-12-04", A, &three_exchanges());
    home.chat("other", "2026-12-04", OTHER, &[header(OTHER, "2026-12-04T11:00:00.000Z"), context("2026-12-04T11:00:01.000Z"), user("2026-12-04T11:00:05.000Z", "Something else entirely")]);
    let _ = opened_in_test();
    assert!(!home.work_tail(A, 8).is_empty());
    let opened = opened_in_test();
    let names: Vec<String> = opened.iter().map(|path| path.strip_prefix(&home.gemini).unwrap_or(path).to_string_lossy().replace('\\', "/")).collect();
    assert!(names.iter().any(|name| name == "projects.json"), "{names:?}");
    assert!(names.iter().any(|name| name == "tmp/work/chats/session-2026-12-04T10-00-aaaaaaaa.jsonl"), "{names:?}");
    for name in &names {
        assert!(name == "projects.json" || name.starts_with("tmp/work/"), "{name} is none of the folder's own");
        assert!(!name.contains("oauth_creds") && !name.contains("google_accounts") && !name.contains("settings.json"), "{name} is the person's login or settings");
    }
    // The session of the other folder is found by its folder and by no other: asked of `work`, it is not there; asked of `other`, it is.
    assert!(home.work_tail(OTHER, 8).is_empty(), "no chat of another folder is read");
    assert_eq!(tail_in(&home.gemini, &home.other, OTHER, 8), [row(true, "Something else entirely", "2026-12-04T11:00:05.000Z")]);
    // A folder that the program has no row for, an id that is no name, and an id that is shorter than the ending of a file's name.
    assert!(tail_in(&home.gemini, &home.work.parent().unwrap().join("third"), A, 8).is_empty());
    assert!(home.work_tail("../tmp", 8).is_empty());
    assert!(home.work_tail("aaaaaaa", 8).is_empty());
    assert!(home.work_tail("", 8).is_empty());
}

#[test]
fn a_history_that_was_gone_back_to_is_a_second_file_and_the_later_one_is_read() {
    let home = Home::new("gemini-tail-second");
    let first = home.chat("work", "2026-12-04", A, &three_exchanges());
    let mut again = three_exchanges();
    again.push(user("2026-12-05T08:00:00.000Z", "One more thing"));
    again.push(reply("2026-12-05T08:00:20.000Z", "Done."));
    let second = home.chat("work", "2026-12-05", A, &again);
    crate::os_fs::set_modified(&first, SystemTime::now() - Duration::from_secs(86_400)).unwrap();
    crate::os_fs::set_modified(&second, SystemTime::now()).unwrap();
    let rows = home.work_tail(A, 1);
    assert_eq!(rows, [row(true, "One more thing", "2026-12-05T08:00:00.000Z"), row(false, "Done.", "2026-12-05T08:00:20.000Z")]);
}

#[test]
fn a_file_with_nothing_said_in_it_or_nothing_that_reads_is_no_preview() {
    let home = Home::new("gemini-tail-nothing");
    home.chat("work", "2026-12-04", A, &[header(A, "2026-12-04T10:00:00.000Z"), context("2026-12-04T10:00:01.000Z"), set("2026-12-04T10:00:02.000Z")]);
    assert!(home.work_tail(A, 8).is_empty(), "a program that was opened and left");
    home.chat("work", "2026-12-04", A, &["not json at all".to_string(), "{".to_string(), "[1, 2".to_string()]);
    assert!(home.work_tail(A, 8).is_empty(), "lines that are none");
    home.chat("work", "2026-12-04", A, &[header(A, "2026-12-04T10:00:00.000Z"), reply("2026-12-04T10:00:20.000Z", "Words of the program alone")]);
    assert!(home.work_tail(A, 8).is_empty(), "words of the program alone are no exchange");
    std::fs::write(home.gemini.join("tmp/work/chats/session-2026-12-04T10-00-aaaaaaaa.jsonl"), b"").unwrap();
    assert!(home.work_tail(A, 8).is_empty(), "no byte at all");
}

#[test]
fn a_thread_that_goes_back_to_a_gemini_session_is_given_its_rows_by_the_card_where_the_folder_of_chats_is() {
    let home = Home::new("gemini-tail-card");
    home.chat("work", "2026-12-04", A, &three_exchanges());
    let _home = crate::procinfo::pin_home_in_test(home.person.clone());
    let _environment = super::forced_effort::pin_environment_in_test(&[]);
    assert!(can_read());
    assert!(has_preview(Product::Gemini));
    let rows = preview_here(Product::Gemini, &home.work, A);
    assert_eq!(rows.last(), Some(&row(false, "The back-off waits a second.", "2026-12-04T10:02:40.000Z")));
    assert_eq!(rows.iter().filter(|row| row.user).count(), 3);
    // Asked of another folder, or of a session that the files do not have, it says nothing and is no failure.
    assert!(preview_here(Product::Gemini, &home.other, A).is_empty());
    assert!(preview_here(Product::Gemini, &home.work, "bbbbbbbb-0000-4000-8000-000000000002").is_empty());
}

#[test]
fn where_the_program_has_made_no_folder_of_chats_gemini_has_no_preview_and_the_others_are_as_they_were() {
    let none = place("gemini-tail-none");
    let _home = crate::procinfo::pin_home_in_test(none.clone());
    let _environment = super::forced_effort::pin_environment_in_test(&[]);
    assert!(!can_read());
    assert!(!has_preview(Product::Gemini));
    assert!(preview_here(Product::Gemini, &none, A).is_empty());
    // Mended to the new fact (b5936): the card of dsh reads its own log wherever the computer is, so dsh is among the agents that have a preview; the pin put it with Cursor Agent, which has none in a home that has made no folder of transcripts.
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Dsh] {
        assert!(has_preview(product), "{}", product.key());
    }
    assert!(!has_preview(Product::Cursor), "Cursor Agent reads the folder of transcripts of the unified program (`unified_tail`), and this home has not made one");
}
