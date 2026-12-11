//! What a session of Hermes Agent that is loaded gets of a write from the agent's own database: the text, read by the id of the call.
//!
//! The database is made by the `sqlite3` program that the reader itself uses, with the table `messages` as `hermes_tail_tests` lays it down, and the model's message holds its calls as the agent keeps them (a
//! list of `{id, type, function: {name, arguments}}`, the arguments as JSON text; SEEN in a real session of 2026-12-11). Every word in it is made up. Where there is no `sqlite3`, or one with no JSON functions, a
//! test that needs it says so and passes.

use super::*;
use crate::sessions::opencode_fixture::{can_run, sqlite};
use crate::vendors::forced_effort::pin_environment_in_test;
use crate::vendors::session_picks_fixture::place;
use std::path::PathBuf;

const SESSION: &str = "20261211_120000_abc123";

const TABLE: &str = "create table messages (id integer primary key autoincrement, session_id text not null, role text not null, content text, tool_call_id text, tool_calls text, tool_name text, \
    timestamp real not null, active integer not null default 1);";

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// A call as the agent keeps it in the message of the model that made it.
fn call(id: &str, name: &str, arguments: &Value) -> Value {
    json!({"id": id, "type": "function", "function": {"name": name, "arguments": arguments.to_string()}})
}

/// A database in `folder` (as `state.db`) with one message of the model that holds `calls`, the row of the result of each, a message whose list of calls is no JSON, and one that has none.
fn database(folder: &Path, calls: &[Value]) -> PathBuf {
    let file = folder.join("state.db");
    let mut sql = format!("{TABLE}\n");
    sql.push_str(&format!(
        "insert into messages (session_id, role, content, tool_calls, timestamp) values ('{SESSION}', 'assistant', '', {}, 1.5);\n",
        quote(&json!(calls).to_string())
    ));
    for entry in calls {
        sql.push_str(&format!(
            "insert into messages (session_id, role, content, tool_call_id, tool_name, timestamp) values ('{SESSION}', 'tool', '{{\"bytes_written\": 10}}', {}, {}, 2.5);\n",
            quote(entry["id"].as_str().unwrap()),
            quote(entry["function"]["name"].as_str().unwrap())
        ));
    }
    sql.push_str(&format!("insert into messages (session_id, role, content, tool_calls, timestamp) values ('{SESSION}', 'assistant', 'words', 'this is no JSON at all', 3.5);\n"));
    sql.push_str(&format!("insert into messages (session_id, role, content, timestamp) values ('{SESSION}', 'user', 'a question', 4.5);\n"));
    assert!(sqlite(&file, &sql).is_some(), "sqlite3 made the database");
    file
}

fn write_call(id: &str, path: &str, content: &str) -> Value {
    call(id, "write_file", &json!({"path": path, "content": content}))
}

/// The end of a write as a loaded session of Hermes tells it: the words of the end, the kind `edit`, no change.
fn bare_end(id: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": id,
        "status": "completed",
        "kind": "edit",
        "content": [{"type": "content", "content": {"type": "text", "text": "\u{2705} write_file completed for `notes.txt`\nFiles: `/tmp/work/notes.txt`"}}],
    })
}

#[test]
fn the_text_of_a_write_is_read_by_the_id_of_its_call() {
    if !can_run("the_text_of_a_write_is_read_by_the_id_of_its_call") {
        return;
    }
    let dir = place("hermes-written-by-id");
    let db = database(&dir, &[write_call("call_w1", "notes.txt", "alpha\nbeta\n"), write_call("call_w2", "/tmp/work/other.txt", "gamma 'quoted' \"double\"\n")]);
    assert_eq!(written_in(&db, SESSION, "call_w1"), Some(("notes.txt".to_string(), "alpha\nbeta\n".to_string())));
    assert_eq!(
        written_in(&db, SESSION, "call_w2"),
        Some(("/tmp/work/other.txt".to_string(), "gamma 'quoted' \"double\"\n".to_string())),
        "a quote in the text is no end of anything"
    );
}

#[test]
fn a_call_that_is_no_write_and_a_call_or_session_that_is_not_there_give_nothing() {
    if !can_run("a_call_that_is_no_write_and_a_call_or_session_that_is_not_there_give_nothing") {
        return;
    }
    let dir = place("hermes-written-none");
    let db = database(&dir, &[write_call("call_w1", "notes.txt", "alpha"), call("call_p1", "patch", &json!({"path": "notes.txt", "old_string": "alpha", "new_string": "beta"}))]);
    assert!(written_in(&db, SESSION, "call_p1").is_none(), "a patch is read by no one yet: its arguments are not seen");
    assert!(written_in(&db, SESSION, "call_w9").is_none(), "a call that the database does not know");
    assert!(written_in(&db, "20261211_999999_ffffff", "call_w1").is_none(), "the call of another session");
    assert!(written_in(&dir.join("none.db"), SESSION, "call_w1").is_none(), "a database that is not there");
}

#[test]
fn a_message_whose_list_of_calls_is_no_json_does_not_stop_the_reading_of_the_others() {
    if !can_run("a_message_whose_list_of_calls_is_no_json_does_not_stop_the_reading_of_the_others") {
        return;
    }
    // `database` adds a message of the model whose list is `this is no JSON at all` and a message of the person with none, after the one that holds the call.
    let dir = place("hermes-written-bad-list");
    let db = database(&dir, &[write_call("call_w1", "notes.txt", "alpha")]);
    assert_eq!(written_in(&db, SESSION, "call_w1").map(|(_, text)| text), Some("alpha".to_string()));
}

#[test]
fn an_id_that_could_end_the_quotes_of_the_query_is_never_asked() {
    // The file is there, so an answer of nothing is the guard's and not the lack of a database.
    let dir = place("hermes-written-unsafe");
    std::fs::write(dir.join("state.db"), b"").unwrap();
    for (session, call) in [("a'; drop table messages; --", "call_w1"), (SESSION, "x' or '1'='1"), ("", "call_w1"), (SESSION, "")] {
        assert!(written_in(&dir.join("state.db"), session, call).is_none(), "{session:?} {call:?}");
    }
}

#[test]
fn the_answer_of_sqlite_is_read_as_the_place_and_the_text_of_the_write() {
    let arguments = json!({"path": "notes.txt", "content": "alpha\nbeta"}).to_string();
    // The arguments as the JSON text that the model gave, and as the object where an agent keeps them so.
    let as_text = json!([{"arguments": arguments}]);
    let as_object = json!([{"arguments": {"path": "notes.txt", "content": "alpha\nbeta"}}]);
    for answer in [as_text, as_object] {
        assert_eq!(written_of(answer.to_string().as_bytes()), Some(("notes.txt".to_string(), "alpha\nbeta".to_string())), "{answer}");
    }
}

#[test]
fn an_answer_that_is_no_write_with_a_place_and_a_text_says_nothing() {
    let args = |value: Value| json!([{"arguments": value.to_string()}]).to_string();
    let wrong = [
        String::new(),
        "not json".to_string(),
        "[]".to_string(),
        "[{}]".to_string(),
        json!([{"arguments": null}]).to_string(),
        json!([{"arguments": "this is no JSON"}]).to_string(),
        args(json!({"path": "notes.txt"})),
        args(json!({"content": "alpha"})),
        args(json!({"path": "", "content": "alpha"})),
        args(json!({"path": "notes.txt", "content": ""})),
        args(json!({"path": "notes.txt", "content": 7})),
        args(json!(["notes.txt", "alpha"])),
    ];
    for answer in wrong {
        assert!(written_of(answer.as_bytes()).is_none(), "{answer}");
    }
}

#[test]
fn a_write_of_more_than_a_row_can_carry_is_left_as_the_agent_told_it() {
    let at_most = "x".repeat(MOST_WRITTEN);
    let one_more = "x".repeat(MOST_WRITTEN + 1);
    let answer = |text: &str| json!([{"arguments": json!({"path": "big.txt", "content": text}).to_string()}]).to_string();
    assert!(written_of(answer(&at_most).as_bytes()).is_some());
    assert!(written_of(answer(&one_more).as_bytes()).is_none());
}

#[test]
fn the_change_is_put_after_the_words_of_the_end_as_the_diff_that_a_question_holds() {
    let told = with_change(&bare_end("call_w1"), "notes.txt", "alpha\nbeta");
    let blocks = told["content"].as_array().unwrap();
    assert_eq!(blocks.len(), 2, "the words stay, the change comes after them");
    assert_eq!(blocks[0]["type"], "content");
    assert_eq!(blocks[1], json!({"type": "diff", "path": "notes.txt", "newText": "alpha\nbeta"}));
    assert_eq!(told["toolCallId"], "call_w1");
    assert_eq!(told["status"], "completed");
    // An end that had no content at all is given one.
    let mut none = bare_end("call_w1");
    none.as_object_mut().unwrap().remove("content");
    assert_eq!(with_change(&none, "notes.txt", "alpha")["content"].as_array().map(Vec::len), Some(1));
}

#[test]
fn only_the_bare_end_of_a_write_that_went_well_is_given_a_change() {
    // None of these reads a database: the card turns each of them down before it looks for one, so no environment is pinned.
    let mut with_a_diff = bare_end("call_w1");
    with_a_diff["content"].as_array_mut().unwrap().push(json!({"type": "diff", "path": "notes.txt", "newText": "alpha"}));
    let mut failed = bare_end("call_w1");
    failed["status"] = json!("failed");
    let mut a_read = bare_end("call_w1");
    a_read["kind"] = json!("read");
    let mut begun = bare_end("call_w1");
    begun["sessionUpdate"] = json!("tool_call");
    let mut unsafe_id = bare_end("call_w1'; --");
    unsafe_id["toolCallId"] = json!("call_w1'; --");
    let mut no_id = bare_end("call_w1");
    no_id.as_object_mut().unwrap().remove("toolCallId");
    for update in [with_a_diff, failed, a_read, begun, unsafe_id, no_id] {
        assert!(told_again(SESSION, &update).is_none(), "{update}");
    }
}

#[test]
fn the_end_of_a_write_that_a_loaded_session_tells_is_given_the_text_that_the_database_keeps() {
    if !can_run("the_end_of_a_write_that_a_loaded_session_tells_is_given_the_text_that_the_database_keeps") {
        return;
    }
    let dir = place("hermes-written-whole");
    database(&dir, &[write_call("call_w1", "notes.txt", "alpha\nbeta\ngamma")]);
    let home = dir.to_string_lossy().to_string();
    let _environment = pin_environment_in_test(&[("HERMES_HOME", home.as_str())]);
    let told = told_again(SESSION, &bare_end("call_w1")).expect("the database knows the call");
    assert_eq!(told["content"].as_array().and_then(|blocks| blocks.last()), Some(&json!({"type": "diff", "path": "notes.txt", "newText": "alpha\nbeta\ngamma"})));
    assert!(told_again(SESSION, &bare_end("call_w2")).is_none(), "a call that the database does not know is left as it was told");
    // Hermes' own home that has no database in it (a computer where it never ran) leaves the end as it was told.
    let empty = place("hermes-written-no-database");
    let home = empty.to_string_lossy().to_string();
    let _environment = pin_environment_in_test(&[("HERMES_HOME", home.as_str())]);
    assert!(told_again(SESSION, &bare_end("call_w1")).is_none());
}

#[test]
fn a_session_is_read_for_at_most_so_many_of_its_writes_and_a_new_session_begins_the_count_again() {
    let mut reads = Reads::new();
    for number in 1..=MOST_READS {
        assert!(reads.allow("one"), "read {number}");
    }
    assert!(!reads.allow("one"), "the next one is left as the agent told it");
    assert!(!reads.allow("one"));
    assert!(reads.allow("two"), "another session has its own count");
    assert!(reads.allow("one"), "and the first, asked again after another, begins again");
}
