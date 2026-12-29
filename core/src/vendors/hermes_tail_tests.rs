//! The tail of a Hermes Agent session, read from its database: the answer of `sqlite3` as rows, and the whole reading against a database that the test makes.
//!
//! The database is made by the `sqlite3` program that the reader itself uses, with the table `messages` as Hermes Agent's own developer guide gives it and as a database that the real agent made in a
//! scratch home on 2026-12-08 has it (the columns that the reader names and some of the ones around them that it must leave alone); every word in it is made up and no person's conversation was read
//! for these. Where there is no `sqlite3`, a test that needs it says so and passes.

use super::*;
use crate::sessions::Product;
use crate::sessions::opencode_fixture::sqlite;
use crate::sessions::tail::{has_preview, preview_here};
use crate::vendors::session_picks_fixture::place;
use serde_json::json;
use std::path::Path;

const MINE: &str = "20261210_101500_a1b2c3";
const OTHER: &str = "20261210_111500_d4e5f6";

/// The table as Hermes Agent 1.0.0 makes it: the columns that the reader names, and the ones that say what a row is (`compacted`, `display_kind`) that it must not be led by.
const NEW_TABLE: &str = "create table messages (id integer primary key autoincrement, session_id text not null, role text not null, content text, tool_call_id text, tool_calls text, tool_name text, \
    timestamp real not null, active integer not null default 1, compacted integer not null default 0, _compressed_summary integer not null default 0, display_kind text);";

/// The table as 1.0.0 makes it when it also keeps the notes of how a row is shown (`display_metadata`, in which a row that is for the model alone says `model_only`).
const SHOWN_TABLE: &str = "create table messages (id integer primary key autoincrement, session_id text not null, role text not null, content text, tool_call_id text, tool_calls text, tool_name text, \
    timestamp real not null, active integer not null default 1, compacted integer not null default 0, _compressed_summary integer not null default 0, display_kind text, display_order integer, display_metadata text);";

/// The table as a Hermes Agent made it before: no column that says whether a row is still in the model's context.
const OLD_TABLE: &str = "create table messages (id integer primary key autoincrement, session_id text not null, role text not null, content text, tool_call_id text, tool_calls text, tool_name text, \
    timestamp real not null);";

fn said_by(rows: &[PreviewRow]) -> Vec<String> {
    rows.iter().map(|row| format!("{}: {}", if row.user { "user" } else { "agent" }, row.text)).collect()
}

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The statements that lay a conversation down in the table.
struct Db {
    sql: String,
    at: u64,
}

impl Db {
    fn new(table: &str) -> Db {
        Db { sql: format!("{table}\n"), at: 1_000 }
    }

    /// A row of `session` with the words `words`.
    fn said(&mut self, session: &str, role: &str, words: &str) -> &mut Db {
        self.raw(session, role, &quote(words), &[])
    }

    /// A row of `session` whose content is the SQL `content` and whose other columns are `columns` (a name and the SQL of its value). Each row is written ten seconds after the one before.
    fn raw(&mut self, session: &str, role: &str, content: &str, columns: &[(&str, &str)]) -> &mut Db {
        self.at += 10;
        let names: String = columns.iter().map(|(name, _)| format!(", {name}")).collect();
        let values: String = columns.iter().map(|(_, value)| format!(", {value}")).collect();
        self.sql.push_str(&format!("insert into messages (session_id, role, content, timestamp{names}) values ('{session}', '{role}', {content}, {}.5{values});\n", self.at));
        self
    }

    /// A question and its answer.
    fn exchange(&mut self, session: &str, number: usize) -> &mut Db {
        self.said(session, "user", &format!("question {number}")).said(session, "assistant", &format!("answer {number}"))
    }

    /// The database at `file`, made by `sqlite3`: false where there is none.
    fn make(&self, file: &Path, test: &str) -> bool {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let made = sqlite(file, &self.sql).is_some();
        if !made {
            eprintln!("SKIPPED {test}: no sqlite3 here to make Hermes Agent's database with");
        }
        made
    }
}

// ---- the answer of sqlite3 as rows (no program is run) -------------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_answer_is_read_as_rows_oldest_first_with_the_time_of_each() {
    // `sqlite3 -json` gives the newest first, as the query asks, and the time in milliseconds.
    let answer = json!([
        {"role": "assistant", "text": "answer 2", "at": 3_000},
        {"role": "user", "text": "  question 2\n", "at": 2_000},
        {"role": "assistant", "text": "answer 1", "at": 1_500},
        {"role": "user", "text": "question 1", "at": 1_000},
    ]);
    let rows = rows_of(answer.to_string().as_bytes(), 8);
    assert_eq!(said_by(&rows), ["user: question 1", "agent: answer 1", "user: question 2", "agent: answer 2"]);
    assert_eq!(rows.iter().map(|row| row.at).collect::<Vec<_>>(), [Some(1_000), Some(1_500), Some(2_000), Some(3_000)], "the time of each row, in milliseconds");
}

#[test]
fn a_row_that_is_not_words_of_the_person_or_the_agent_is_left_out() {
    let answer = json!([
        {"role": "assistant", "text": "the answer", "at": 9},
        {"role": "tool", "text": "the output of a tool", "at": 8},
        {"role": "assistant", "text": "   ", "at": 7},
        {"role": "assistant", "text": "", "at": 6},
        {"role": "assistant", "text": null, "at": 5},
        {"role": "assistant", "at": 4},
        {"role": "system", "text": "a role that is neither", "at": 3},
        {"role": null, "text": "no role", "at": 2},
        {"role": "user", "text": "the question", "at": 0},
    ]);
    let rows = rows_of(answer.to_string().as_bytes(), 8);
    assert_eq!(said_by(&rows), ["user: the question", "agent: the answer"]);
    assert_eq!(rows[0].at, None, "a time of nought is no time");
}

#[test]
fn an_answer_that_is_not_the_list_asked_for_says_nothing() {
    // A session with no rows is answered with nothing at all, not with an empty list.
    for answer in ["", "not json", "{}", "[1, 2]", "[{\"role\":", "null", "[{\"role\":\"user\"}]"] {
        assert!(rows_of(answer.as_bytes(), 8).is_empty(), "{answer:?}");
    }
    assert!(rows_of(&[0xff, 0xfe, b'['], 8).is_empty(), "bytes that are no text");
}

#[test]
fn only_the_last_eight_exchanges_are_kept_and_a_long_answer_is_cut_as_every_preview_is() {
    let mut newest_first = Vec::new();
    for number in (0..12).rev() {
        newest_first.push(json!({"role": "assistant", "text": format!("answer {number}"), "at": number * 10 + 5}));
        newest_first.push(json!({"role": "user", "text": format!("question {number}"), "at": number * 10}));
    }
    let rows = rows_of(json!(newest_first).to_string().as_bytes(), crate::sessions::tail::EXCHANGES);
    assert_eq!(rows.len(), 16);
    assert_eq!(rows.first().map(|row| row.text.as_str()), Some("question 4"));
    assert_eq!(rows.last().map(|row| row.text.as_str()), Some("answer 11"));
    // Words of the agent with no question before them are no exchange.
    let only_agent = json!([{"role": "assistant", "text": "a", "at": 2}, {"role": "assistant", "text": "b", "at": 1}]);
    assert!(rows_of(only_agent.to_string().as_bytes(), 8).is_empty());
    let long = json!([{"role": "assistant", "text": "x".repeat(7_000), "at": 2}, {"role": "user", "text": "q", "at": 1}]);
    let cut = rows_of(long.to_string().as_bytes(), 8);
    assert_eq!(cut.len(), 2);
    assert!(cut[1].text.chars().count() <= 6_000 && cut[1].text.ends_with('\u{2026}'), "the row is cut at the length of every row of a preview");
}

#[test]
fn the_query_asks_for_the_newest_rows_of_one_session_and_each_older_shape_leaves_out_what_its_database_has_not() {
    // Mended to the new fact: the query's third word is the shape of the table that it leans on (`Shape`), no longer a flag for the two columns; the first of the three is new and the two before it are as they were.
    let first = query("20261210_101500_a1b2c3", 8, Shape::Shown);
    for word in [
        "from messages where session_id = '20261210_101500_a1b2c3'",
        "limit 8)",
        "order by id desc limit 400",
        "role in ('user', 'assistant')",
        "active = 1",
        "_compressed_summary = 0",
        "json_valid(display_metadata)",
        "'$.model_only'",
    ] {
        assert!(first.contains(word), "{word}: {first}");
    }
    assert_eq!(first.matches("'$.model_only'").count(), 2, "the test is put to the rows and to the rows that the count of exchanges is made from: {first}");
    let second = query("20261210_101500_a1b2c3", 8, Shape::Active);
    assert!(second.contains("active = 1") && second.contains("_compressed_summary = 0"), "{second}");
    assert!(!second.contains("display_metadata") && !second.contains("model_only"), "{second}");
    let third = query("20261210_101500_a1b2c3", 3, Shape::Plain);
    assert!(third.contains("limit 3)") && third.contains("role in ('user', 'assistant')"), "{third}");
    assert!(!third.contains("active") && !third.contains("_compressed_summary") && !third.contains("display_metadata"), "{third}");
}

// ---- a database that the test makes -----------------------------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_last_eight_exchanges_of_the_session_are_read_from_its_database_and_nothing_of_another_session() {
    let dir = place("hermes-tail-eight");
    let file = dir.join("state.db");
    let mut db = Db::new(NEW_TABLE);
    for number in 0..10 {
        db.exchange(MINE, number);
        db.exchange(OTHER, number + 100);
    }
    if !db.make(&file, "the_last_eight_exchanges") {
        return;
    }
    let rows = rows_in(&file, MINE, 8);
    let expected: Vec<String> = (2..10).flat_map(|number| [format!("user: question {number}"), format!("agent: answer {number}")]).collect();
    assert_eq!(said_by(&rows), expected, "the words only, and not a word of the other session");
    assert!(rows[0].at.is_some_and(|at| at > 1_000_000), "the time that the row was written, in milliseconds: {:?}", rows[0].at);
    assert!(rows_in(&file, "20261210_999999_ffffff", 8).is_empty(), "a session that is not in the database");
    assert!(rows_in(&file, MINE, 0).is_empty(), "none asked for");
    assert_eq!(said_by(&rows_in(&file, MINE, 2)), ["user: question 8", "agent: answer 8", "user: question 9", "agent: answer 9"]);
}

#[test]
fn what_hermes_took_out_of_the_models_context_and_what_is_no_words_is_not_among_the_last_exchanges() {
    let dir = place("hermes-tail-not-said");
    let file = dir.join("state.db");
    let mut db = Db::new(NEW_TABLE);
    db.said(MINE, "user", "first question").said(MINE, "assistant", "first answer");
    // A step that only called a tool says no words, and what the tool gave back is not what anybody said.
    db.raw(MINE, "assistant", "''", &[]);
    db.raw(MINE, "assistant", "null", &[("tool_calls", "'[{\"id\":\"c1\"}]'")]);
    db.raw(MINE, "tool", &quote("a tool's output"), &[("tool_call_id", "'c1'"), ("tool_name", "'read_file'")]);
    // A message with a picture is stored behind a NUL and a mark, and is not words; a refused ask has left the model's context; a compaction's summary stands for turns that it took away.
    db.raw(MINE, "user", "char(0) || 'json:[{\"type\":\"text\",\"text\":\"with a picture\"}]'", &[]);
    db.raw(MINE, "user", &quote("a refused ask"), &[("active", "0")]);
    db.raw(MINE, "assistant", &quote("[CONTEXT COMPACTION] a summary of the turns before"), &[("_compressed_summary", "1")]);
    db.said(MINE, "user", "second question").said(MINE, "assistant", "it's \"second\" answer");
    if !db.make(&file, "what_hermes_took_out_of_the_models_context") {
        return;
    }
    let rows = said_by(&rows_in(&file, MINE, 8));
    assert_eq!(rows, ["user: first question", "agent: first answer", "user: second question", "agent: it's \"second\" answer"], "{rows:?}");
}

#[test]
fn a_row_that_hermes_keeps_for_the_model_alone_is_not_among_the_last_exchanges_and_a_note_that_says_otherwise_or_nothing_is_a_row_that_is_shown() {
    let dir = place("hermes-tail-model-only");
    let file = dir.join("state.db");
    let mut db = Db::new(SHOWN_TABLE);
    let noted = |db: &mut Db, role: &str, words: &str, note: &str| {
        let note = quote(note);
        db.raw(MINE, role, &quote(words), &[("display_metadata", note.as_str())]);
    };
    db.said(MINE, "user", "first question");
    noted(&mut db, "assistant", "merged by a micro-compaction", "{\"model_only\": true}");
    noted(&mut db, "assistant", "a row that says it is shown", "{\"model_only\": false}");
    noted(&mut db, "assistant", "a row with a note about something else", "{\"other\": 1}");
    noted(&mut db, "assistant", "a row whose note is no JSON", "model_only");
    db.said(MINE, "assistant", "a row with no note");
    db.said(MINE, "user", "second question").said(MINE, "assistant", "second answer");
    // A message of the person's that is for the model alone is no question either, so it is not the start of the last exchange: the exchanges are counted from the messages that are shown.
    noted(&mut db, "user", "a nudge that only the model sees", "{\"model_only\": true}");
    if !db.make(&file, "a_row_that_hermes_keeps_for_the_model_alone") {
        return;
    }
    let rows = said_by(&rows_in(&file, MINE, 8));
    assert_eq!(
        rows,
        [
            "user: first question",
            "agent: a row that says it is shown",
            "agent: a row with a note about something else",
            "agent: a row whose note is no JSON",
            "agent: a row with no note",
            "user: second question",
            "agent: second answer"
        ],
        "{rows:?}"
    );
    assert_eq!(said_by(&rows_in(&file, MINE, 1)), ["user: second question", "agent: second answer"], "the nudge is not the last exchange");
}

#[test]
fn a_database_with_the_two_columns_and_no_display_notes_is_read_by_the_second_query() {
    let dir = place("hermes-tail-no-notes");
    let file = dir.join("state.db");
    let mut db = Db::new(NEW_TABLE);
    db.exchange(MINE, 1).exchange(MINE, 2);
    db.raw(MINE, "user", &quote("a refused ask"), &[("active", "0")]);
    if !db.make(&file, "a_database_with_the_two_columns_and_no_display_notes") {
        return;
    }
    assert_eq!(said_by(&rows_in(&file, MINE, 8)), ["user: question 1", "agent: answer 1", "user: question 2", "agent: answer 2"]);
}

#[test]
fn a_turn_of_many_steps_is_read_whole_after_its_question() {
    let dir = place("hermes-tail-steps");
    let file = dir.join("state.db");
    let mut db = Db::new(NEW_TABLE);
    db.exchange(MINE, 0);
    // One question that Hermes answered in twelve steps, each with the words that it said before its next tool.
    db.said(MINE, "user", "do all of it");
    for step in 0..12 {
        db.said(MINE, "assistant", &format!("step {step}"));
    }
    if !db.make(&file, "a_turn_of_many_steps") {
        return;
    }
    let rows = said_by(&rows_in(&file, MINE, 1));
    assert_eq!(rows.len(), 13, "{rows:?}");
    assert_eq!((rows[0].as_str(), rows[12].as_str()), ("user: do all of it", "agent: step 11"));
    let both = said_by(&rows_in(&file, MINE, 2));
    assert_eq!((both.len(), both[0].as_str(), both[3].as_str()), (15, "user: question 0", "agent: step 0"));
}

#[test]
fn a_database_that_was_made_before_the_two_columns_is_read_by_the_second_query() {
    let dir = place("hermes-tail-older");
    let file = dir.join("state.db");
    let mut db = Db::new(OLD_TABLE);
    db.exchange(MINE, 1).exchange(MINE, 2);
    db.raw(MINE, "tool", &quote("a tool's output"), &[]);
    if !db.make(&file, "a_database_that_was_made_before_the_two_columns") {
        return;
    }
    assert_eq!(said_by(&rows_in(&file, MINE, 8)), ["user: question 1", "agent: answer 1", "user: question 2", "agent: answer 2"]);
}

#[test]
fn a_database_that_has_no_such_table_says_nothing_and_a_session_id_that_could_end_the_quotes_is_never_put_into_a_query() {
    let dir = place("hermes-tail-hostile");
    let file = dir.join("state.db");
    let mut db = Db::new(NEW_TABLE);
    db.exchange(MINE, 1);
    if !db.make(&file, "a_database_that_has_no_such_table") {
        return;
    }
    for hostile in ["x' or '1'='1", "x'; drop table messages; --", "a b", "a\"b", "", "x\u{0}y", "../state"] {
        assert!(rows_in(&file, hostile, 8).is_empty(), "{hostile:?}");
    }
    assert_eq!(said_by(&rows_in(&file, MINE, 8)), ["user: question 1", "agent: answer 1"], "the table is as it was");
    // A database of another program, or one that is no database, finds nothing and is no failure.
    let other = dir.join("other.db");
    assert!(sqlite(&other, "create table sessions (id text); insert into sessions values ('a');").is_some());
    assert!(rows_in(&other, MINE, 8).is_empty());
    let junk = dir.join("junk.db");
    std::fs::write(&junk, b"this is not a database at all").unwrap();
    assert!(rows_in(&junk, MINE, 8).is_empty());
    assert!(rows_in(&dir.join("missing.db"), MINE, 8).is_empty());
}

// ---- the card ---------------------------------------------------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_thread_that_goes_back_to_a_session_of_hermes_shows_its_last_exchanges_from_the_database_in_its_folder() {
    let home = place("hermes-tail-card");
    let mut db = Db::new(NEW_TABLE);
    db.exchange(MINE, 1).exchange(MINE, 2).exchange(OTHER, 3);
    if !db.make(&home.join(".hermes/state.db"), "a_thread_that_goes_back_to_a_session_of_hermes") {
        return;
    }
    let _home = crate::procinfo::pin_home_in_test(home.clone());
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    assert!(can_read() && has_preview(Product::Hermes), "the program and the database are here");
    let rows = preview_here(Product::Hermes, Path::new("/work/app"), MINE);
    assert_eq!(said_by(&rows), ["user: question 1", "agent: answer 1", "user: question 2", "agent: answer 2"]);
    assert!(preview_here(Product::Hermes, Path::new("/work/app"), "20261210_999999_ffffff").is_empty());
}

#[test]
fn where_hermes_has_made_no_database_it_has_no_preview() {
    let home = place("hermes-tail-none");
    let _home = crate::procinfo::pin_home_in_test(home.clone());
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    assert!(!can_read());
    assert!(!has_preview(Product::Hermes));
    assert!(preview_here(Product::Hermes, Path::new("/work/app"), MINE).is_empty());
    assert!(rows(MINE, 8).is_empty());
}
