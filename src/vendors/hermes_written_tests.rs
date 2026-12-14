//! What a session of Hermes Agent that is loaded gets of a write and of a patch from the agent's own database: the text, read by the id of the call.
//!
//! The database is made by the `sqlite3` program that the reader itself uses, with the table `messages` as `hermes_tail_tests` lays it down, and the model's message holds its calls as the agent keeps them (a
//! list of `{id, type, function: {name, arguments}}`, the arguments as JSON text; SEEN in a real session of 2026-12-11, and a patch's `{new_string, old_string, path}` on a real run of Hermes Agent 1.0.0 of 2026-12-12).
//! Every word in it is made up. Where there is no `sqlite3`, or one with no JSON functions, a test that needs it says so and passes.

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

/// A patch as the real run kept it: the arguments are the three that the model gave, `new_string`, `old_string` and `path`.
fn patch_call(id: &str, path: &str, old: &str, new: &str) -> Value {
    call(id, "patch", &json!({"new_string": new, "old_string": old, "path": path}))
}

/// The change as a write tells it: the file and the new text, no old text.
fn written(path: &str, text: &str) -> Change {
    Change { path: path.to_string(), old: None, new: text.to_string() }
}

/// The change as a patch tells it: the file, the text that went and the text that came.
fn patched(path: &str, old: &str, new: &str) -> Change {
    Change { path: path.to_string(), old: Some(old.to_string()), new: new.to_string() }
}

/// The end of a call that put text in, as a loaded session of Hermes tells it: the words of the end, the kind `edit`, no change.
fn bare_end(id: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": id,
        "status": "completed",
        "kind": "edit",
        "content": [{"type": "content", "content": {"type": "text", "text": "\u{2705} write_file completed for `notes.txt`\nFiles: `/tmp/work/notes.txt`"}}],
    })
}

/// The answer of `sqlite3` to the query, for a row of this name with these arguments (as the JSON text that the database keeps).
fn answer(name: &str, arguments: &Value) -> String {
    json!([{"name": name, "arguments": arguments.to_string()}]).to_string()
}

#[test]
fn the_text_of_a_write_is_read_by_the_id_of_its_call() {
    if !can_run("the_text_of_a_write_is_read_by_the_id_of_its_call") {
        return;
    }
    let dir = place("hermes-written-by-id");
    let db = database(&dir, &[write_call("call_w1", "notes.txt", "alpha\nbeta\n"), write_call("call_w2", "/tmp/work/other.txt", "gamma 'quoted' \"double\"\n")]);
    // Mended to the new fact: the reading is a `Change` (the place, the old text that only a patch has, the new text), not a pair of words.
    assert_eq!(written_in(&db, SESSION, "call_w1"), Some(written("notes.txt", "alpha\nbeta\n")));
    assert_eq!(written_in(&db, SESSION, "call_w2"), Some(written("/tmp/work/other.txt", "gamma 'quoted' \"double\"\n")), "a quote in the text is no end of anything");
}

#[test]
fn a_patch_is_read_by_the_id_of_its_call_with_the_two_strings_that_it_gave() {
    if !can_run("a_patch_is_read_by_the_id_of_its_call_with_the_two_strings_that_it_gave") {
        return;
    }
    // The values of the real run (a patch that turns `beta` into `BETA` in a file of three lines), with the id in the shape that the wire showed: `call_` and 24 hexadecimal digits.
    let dir = place("hermes-patched-by-id");
    let db = database(
        &dir,
        &[
            write_call("call_7b6df83e4ef54946a9c0d27a", "/tmp/work/notes.txt", "alpha\nbeta\ngamma\n"),
            patch_call("call_9f726ebf6fb54030a1a5e81c", "/tmp/work/notes.txt", "beta", "BETA"),
            patch_call("call_0123456789abcdef01234567", "/tmp/work/other.txt", "one 'two'\nthree", "x \"y\"\n"),
        ],
    );
    assert_eq!(written_in(&db, SESSION, "call_9f726ebf6fb54030a1a5e81c"), Some(patched("/tmp/work/notes.txt", "beta", "BETA")));
    assert_eq!(written_in(&db, SESSION, "call_0123456789abcdef01234567"), Some(patched("/tmp/work/other.txt", "one 'two'\nthree", "x \"y\"\n")), "quotes and line ends are the text's own");
    assert_eq!(written_in(&db, SESSION, "call_7b6df83e4ef54946a9c0d27a").map(|change| change.old), Some(None), "the write beside it has no old text");
}

#[test]
fn a_call_that_is_neither_a_write_nor_a_patch_and_a_call_or_session_that_is_not_there_give_nothing() {
    if !can_run("a_call_that_is_neither_a_write_nor_a_patch_and_a_call_or_session_that_is_not_there_give_nothing") {
        return;
    }
    let dir = place("hermes-written-none");
    // Mended to the new fact: a patch is read now (it was left alone while its arguments had not been seen), so the call that is read by no one is another tool's.
    let db = database(&dir, &[write_call("call_w1", "notes.txt", "alpha"), call("call_t1", "terminal", &json!({"command": "ls", "path": "notes.txt", "content": "x", "old_string": "a", "new_string": "b"}))]);
    assert!(written_in(&db, SESSION, "call_t1").is_none(), "a tool that is neither: its arguments say a path and texts, and are not read");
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
    let db = database(&dir, &[write_call("call_w1", "notes.txt", "alpha"), patch_call("call_p1", "notes.txt", "alpha", "beta")]);
    assert_eq!(written_in(&db, SESSION, "call_w1").map(|change| change.new), Some("alpha".to_string()));
    assert_eq!(written_in(&db, SESSION, "call_p1").map(|change| change.new), Some("beta".to_string()));
}

#[test]
fn a_call_whose_arguments_the_database_keeps_as_no_json_or_not_at_all_is_left_as_the_agent_told_it() {
    if !can_run("a_call_whose_arguments_the_database_keeps_as_no_json_or_not_at_all_is_left_as_the_agent_told_it") {
        return;
    }
    let dir = place("hermes-patched-hostile-database");
    // Three patches whose arguments are not the three strings: text that is no JSON, a call with no arguments at all, and an object whose `old_string` is a number.
    let calls = [
        json!({"id": "call_p1", "type": "function", "function": {"name": "patch", "arguments": "this is no JSON"}}),
        json!({"id": "call_p2", "type": "function", "function": {"name": "patch"}}),
        json!({"id": "call_p3", "type": "function", "function": {"name": "patch", "arguments": json!({"path": "notes.txt", "old_string": 7, "new_string": "b"}).to_string()}}),
        patch_call("call_p4", "notes.txt", "", "b"),
        patch_call("call_p5", "notes.txt", "a", "b"),
    ];
    let db = database(&dir, &calls);
    for id in ["call_p1", "call_p2", "call_p3", "call_p4"] {
        assert!(written_in(&db, SESSION, id).is_none(), "{id}");
    }
    assert_eq!(written_in(&db, SESSION, "call_p5"), Some(patched("notes.txt", "a", "b")), "the one patch that is whole is read among them");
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
    // The arguments as the JSON text that the model gave, and as the object where an agent keeps them so.
    let as_text = answer("write_file", &json!({"path": "notes.txt", "content": "alpha\nbeta"}));
    let as_object = json!([{"name": "write_file", "arguments": {"path": "notes.txt", "content": "alpha\nbeta"}}]).to_string();
    for answer in [as_text, as_object] {
        assert_eq!(written_of(answer.as_bytes()), Some(written("notes.txt", "alpha\nbeta")), "{answer}");
    }
}

#[test]
fn the_answer_of_sqlite_is_read_as_the_place_and_the_two_strings_of_the_patch() {
    let as_text = answer("patch", &json!({"new_string": "BETA", "old_string": "beta", "path": "notes.txt"}));
    let as_object = json!([{"name": "patch", "arguments": {"new_string": "BETA", "old_string": "beta", "path": "notes.txt"}}]).to_string();
    for answer in [as_text, as_object] {
        assert_eq!(written_of(answer.as_bytes()), Some(patched("notes.txt", "beta", "BETA")), "{answer}");
    }
    // A patch that only takes text out has an empty new text, and is read: it is a change of a file.
    assert_eq!(written_of(answer("patch", &json!({"new_string": "", "old_string": "beta\n", "path": "notes.txt"})).as_bytes()), Some(patched("notes.txt", "beta\n", "")));
    // The other things that the tool says (`replace_all`, a mode) are left unread.
    assert_eq!(
        written_of(answer("patch", &json!({"new_string": "B", "old_string": "b", "path": "notes.txt", "replace_all": true, "mode": "replace"})).as_bytes()),
        Some(patched("notes.txt", "b", "B"))
    );
}

#[test]
fn an_answer_that_is_no_write_with_a_place_and_a_text_says_nothing() {
    let args = |value: Value| answer("write_file", &value);
    let wrong = [
        String::new(),
        "not json".to_string(),
        "[]".to_string(),
        "[{}]".to_string(),
        json!([{"name": "write_file", "arguments": null}]).to_string(),
        json!([{"name": "write_file", "arguments": "this is no JSON"}]).to_string(),
        json!([{"arguments": json!({"path": "notes.txt", "content": "alpha"}).to_string()}]).to_string(),
        args(json!({"path": "notes.txt"})),
        args(json!({"content": "alpha"})),
        args(json!({"path": "", "content": "alpha"})),
        args(json!({"path": "notes.txt", "content": ""})),
        args(json!({"path": "notes.txt", "content": 7})),
        args(json!(["notes.txt", "alpha"])),
        answer("terminal", &json!({"path": "notes.txt", "content": "alpha"})),
        answer("read_file", &json!({"path": "notes.txt", "content": "alpha"})),
    ];
    for answer in wrong {
        assert!(written_of(answer.as_bytes()).is_none(), "{answer}");
    }
}

#[test]
fn an_answer_that_is_no_patch_with_a_place_and_the_two_strings_says_nothing() {
    let args = |value: Value| answer("patch", &value);
    let wrong = [
        // No arguments, or none that are JSON.
        json!([{"name": "patch"}]).to_string(),
        json!([{"name": "patch", "arguments": null}]).to_string(),
        json!([{"name": "patch", "arguments": "{\"old_string\": \"a\", "}]).to_string(),
        json!([{"name": "patch", "arguments": "[1, 2]"}]).to_string(),
        // An old text that is not there, is empty or is not words: a patch that replaces nothing says nothing of a file.
        args(json!({"path": "notes.txt", "new_string": "b"})),
        args(json!({"path": "notes.txt", "old_string": "", "new_string": "b"})),
        args(json!({"path": "notes.txt", "old_string": null, "new_string": "b"})),
        args(json!({"path": "notes.txt", "old_string": ["a"], "new_string": "b"})),
        // A new text that is not there or is not words (an empty one is a patch that took text out, and is read).
        args(json!({"path": "notes.txt", "old_string": "a"})),
        args(json!({"path": "notes.txt", "old_string": "a", "new_string": null})),
        args(json!({"path": "notes.txt", "old_string": "a", "new_string": 7})),
        // No place, or an empty one.
        args(json!({"old_string": "a", "new_string": "b"})),
        args(json!({"path": "", "old_string": "a", "new_string": "b"})),
        args(json!({"path": 7, "old_string": "a", "new_string": "b"})),
    ];
    for answer in wrong {
        assert!(written_of(answer.as_bytes()).is_none(), "{answer}");
    }
}

#[test]
fn a_write_of_more_than_a_row_can_carry_is_left_as_the_agent_told_it() {
    let at_most = "x".repeat(MOST_WRITTEN);
    let one_more = "x".repeat(MOST_WRITTEN + 1);
    let of = |text: &str| answer("write_file", &json!({"path": "big.txt", "content": text}));
    assert!(written_of(of(&at_most).as_bytes()).is_some());
    assert!(written_of(of(&one_more).as_bytes()).is_none());
}

#[test]
fn a_patch_with_a_string_of_more_than_a_row_can_carry_is_left_as_the_agent_told_it() {
    let at_most = "x".repeat(MOST_WRITTEN);
    let one_more = "x".repeat(MOST_WRITTEN + 1);
    let of = |old: &str, new: &str| answer("patch", &json!({"path": "big.txt", "old_string": old, "new_string": new}));
    assert!(written_of(of(&at_most, &at_most).as_bytes()).is_some(), "each string may be as long as the most");
    assert!(written_of(of(&one_more, "b").as_bytes()).is_none(), "an old text that is too long");
    assert!(written_of(of("a", &one_more).as_bytes()).is_none(), "a new text that is too long");
    assert!(written_of(of(&one_more, &one_more).as_bytes()).is_none());
}

#[test]
fn the_change_is_put_after_the_words_of_the_end_as_the_diff_that_a_question_holds() {
    let told = with_change(&bare_end("call_w1"), &written("notes.txt", "alpha\nbeta"));
    let blocks = told["content"].as_array().unwrap();
    assert_eq!(blocks.len(), 2, "the words stay, the change comes after them");
    assert_eq!(blocks[0]["type"], "content");
    assert_eq!(blocks[1], json!({"type": "diff", "path": "notes.txt", "newText": "alpha\nbeta"}));
    assert_eq!(told["toolCallId"], "call_w1");
    assert_eq!(told["status"], "completed");
    // An end that had no content at all is given one.
    let mut none = bare_end("call_w1");
    none.as_object_mut().unwrap().remove("content");
    assert_eq!(with_change(&none, &written("notes.txt", "alpha"))["content"].as_array().map(Vec::len), Some(1));
}

#[test]
fn the_change_of_a_patch_is_a_diff_with_the_old_text_and_the_new() {
    let told = with_change(&bare_end("call_p1"), &patched("notes.txt", "beta", "BETA"));
    let blocks = told["content"].as_array().unwrap();
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[1], json!({"type": "diff", "path": "notes.txt", "oldText": "beta", "newText": "BETA"}));
    // A patch that took text out says an empty new text, and keeps the old one (a diff with no old text is a file that was made).
    let told = with_change(&bare_end("call_p1"), &patched("notes.txt", "beta\n", ""));
    assert_eq!(told["content"][1], json!({"type": "diff", "path": "notes.txt", "oldText": "beta\n", "newText": ""}));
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
fn the_end_of_a_patch_that_a_loaded_session_tells_is_given_the_two_strings_that_the_database_keeps() {
    if !can_run("the_end_of_a_patch_that_a_loaded_session_tells_is_given_the_two_strings_that_the_database_keeps") {
        return;
    }
    let dir = place("hermes-patched-whole");
    database(&dir, &[write_call("call_7b6df83e4ef54946a9c0d27a", "/tmp/work/notes.txt", "alpha\nbeta\ngamma\n"), patch_call("call_9f726ebf6fb54030a1a5e81c", "/tmp/work/notes.txt", "beta", "BETA")]);
    let home = dir.to_string_lossy().to_string();
    let _environment = pin_environment_in_test(&[("HERMES_HOME", home.as_str())]);
    let mut end = bare_end("call_9f726ebf6fb54030a1a5e81c");
    end["content"][0]["content"]["text"] = json!("\u{2705} patch completed for `/tmp/work/notes.txt`\nFiles: `/tmp/work/notes.txt`");
    let told = told_again(SESSION, &end).expect("the database knows the patch");
    assert_eq!(told["content"].as_array().and_then(|blocks| blocks.last()), Some(&json!({"type": "diff", "path": "/tmp/work/notes.txt", "oldText": "beta", "newText": "BETA"})));
    assert_eq!(told["content"].as_array().map(Vec::len), Some(2), "the tick line stays, the diff comes after it");
}

/// What `here_by` asks of a computer that is said to have `here`, and how many times it was asked.
fn asked_of(here: (bool, bool), asked: &std::cell::Cell<usize>) -> impl FnOnce() -> (bool, bool) + '_ {
    move || {
        asked.set(asked.get() + 1);
        here
    }
}

#[test]
fn a_computer_that_has_both_is_asked_once_for_a_while_and_a_computer_that_lacks_one_is_asked_every_time() {
    let (found, asked, start) = (Mutex::new(None), std::cell::Cell::new(0), Instant::now());
    assert_eq!(here_by(&found, start, asked_of((true, true), &asked)), (true, true));
    assert_eq!(here_by(&found, start + Duration::from_secs(1), asked_of((true, true), &asked)), (true, true));
    assert_eq!(asked.get(), 1, "the second end of a loaded session is told what the first found: no second walk of the PATH");
    assert_eq!(here_by(&found, start + BOTH_HERE_FOR, asked_of((true, true), &asked)), (true, true));
    assert_eq!(asked.get(), 2, "after the time it is asked again");
    // Any other answer ends the asking of the session by its words, and is not kept: a computer that gets `sqlite3` is seen by the next ask.
    for lacks in [(false, true), (true, false), (false, false)] {
        let (found, asked) = (Mutex::new(None), std::cell::Cell::new(0));
        assert_eq!(here_by(&found, start, asked_of(lacks, &asked)), lacks);
        assert_eq!(here_by(&found, start, asked_of((true, true), &asked)), (true, true), "{lacks:?}: what is found now is told, not what was found before");
        assert_eq!(asked.get(), 2, "{lacks:?}: asked each time");
    }
    // Once the time has passed, a database that was taken away is not told to be there, and the answer that finds it gone is not kept either.
    let (found, asked) = (Mutex::new(None), std::cell::Cell::new(0));
    here_by(&found, start, asked_of((true, true), &asked));
    assert_eq!(here_by(&found, start + BOTH_HERE_FOR, asked_of((true, false), &asked)), (true, false), "the database that was taken away is not told to be there");
    assert_eq!(here_by(&found, start + BOTH_HERE_FOR, asked_of((true, true), &asked)), (true, true), "and the next ask finds what the computer has then");
    assert_eq!(asked.get(), 3, "each of the three asked the computer");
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
