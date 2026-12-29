//! The tail of an OpenCode session, read from its database: the answer of `sqlite3` as rows, and the whole reading against a database that the test makes.
//!
//! The database is made with the real schema of the two tables (`message` and `part`, as OpenCode 1.19.5 made them in a scratch home; no person's conversation was read for
//! these), by the `sqlite3` program that the reader itself uses. Where there is none, or it has no JSON functions, a test that needs it says so and passes.

use super::*;
use crate::sessions::Product;
use crate::sessions::opencode_fixture::{Db, can_run, sqlite};
use crate::testkit::scratch::Scratch;
use serde_json::json;

fn said_by(rows: &[PreviewRow]) -> Vec<String> {
    rows.iter().map(|row| format!("{}: {}", if row.user { "user" } else { "agent" }, row.text)).collect()
}

// ---- the answer of sqlite3 as rows (no program is run) -------------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_answer_is_read_as_rows_oldest_first_with_the_time_of_each() {
    // `sqlite3 -json` gives the newest first, as the query asks.
    let answer = json!([
        {"role": "assistant", "text": "answer 2", "synthetic": null, "ignored": null, "at": 3_000},
        {"role": "user", "text": "  question 2\n", "synthetic": null, "ignored": null, "at": 2_000},
        {"role": "assistant", "text": "answer 1", "synthetic": 0, "ignored": 0, "at": 1_500},
        {"role": "user", "text": "question 1", "synthetic": null, "ignored": null, "at": 1_000},
    ]);
    let rows = rows_of(answer.to_string().as_bytes(), 8);
    assert_eq!(said_by(&rows), ["user: question 1", "agent: answer 1", "user: question 2", "agent: answer 2"]);
    assert_eq!(rows.iter().map(|row| row.at).collect::<Vec<_>>(), [Some(1_000), Some(1_500), Some(2_000), Some(3_000)], "the time of each part, in milliseconds");
}

#[test]
fn text_that_nobody_said_is_left_out() {
    let answer = json!([
        {"role": "assistant", "text": "the answer", "at": 9},
        {"role": "user", "text": "what a file that was read looked like", "synthetic": 1, "at": 8},
        {"role": "user", "text": "a note", "ignored": true, "at": 7},
        {"role": "assistant", "text": "   ", "at": 6},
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
    for answer in ["", "not json", "{}", "[1, 2]", "[{\"role\":", "null", "[{\"role\":\"user\"}]"] {
        assert!(rows_of(answer.as_bytes(), 8).is_empty(), "{answer:?}");
    }
    assert!(rows_of(&[0xff, 0xfe, b'['], 8).is_empty(), "bytes that are no text");
}

#[test]
fn only_the_last_eight_exchanges_are_kept_and_the_first_row_is_the_persons() {
    let mut newest_first = Vec::new();
    for number in (0..12).rev() {
        newest_first.push(json!({"role": "assistant", "text": format!("answer {number}"), "at": number * 10 + 5}));
        newest_first.push(json!({"role": "user", "text": format!("question {number}"), "at": number * 10}));
    }
    let rows = rows_of(json!(newest_first).to_string().as_bytes(), super::super::tail::EXCHANGES);
    assert_eq!(rows.len(), 16);
    assert_eq!(rows.first().map(|row| row.text.as_str()), Some("question 4"));
    assert_eq!(rows.last().map(|row| row.text.as_str()), Some("answer 11"));
    // Words of the agent with no question before them are no exchange.
    let only_agent = json!([{"role": "assistant", "text": "a", "at": 2}, {"role": "assistant", "text": "b", "at": 1}]);
    assert!(rows_of(only_agent.to_string().as_bytes(), 8).is_empty());
}

#[test]
fn a_long_answer_is_cut_as_every_preview_is() {
    let long = "x".repeat(7_000);
    let answer = json!([{"role": "assistant", "text": long, "at": 2}, {"role": "user", "text": "q", "at": 1}]);
    let rows = rows_of(answer.to_string().as_bytes(), 8);
    assert_eq!(rows.len(), 2);
    assert!(rows[1].text.chars().count() <= 6_000, "the row is cut at the length of every row of a preview");
    assert!(rows[1].text.ends_with('\u{2026}'));
}

#[test]
fn the_reader_has_the_time_the_card_says_and_the_query_names_its_tables() {
    assert_eq!(WITHIN, Duration::from_millis(150), "the Thread waits for the read at most this long");
    let query = query("ses_abc-1_2", 8);
    for word in ["from message m join part p on p.message_id = m.id", "m.session_id = 'ses_abc-1_2'", "limit 8", "json_extract(p.data, '$.type') = 'text'"] {
        assert!(query.contains(word), "{word}: {query}");
    }
}

// ---- a database that the test makes -----------------------------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_last_eight_exchanges_of_the_session_are_read_from_its_database_and_nothing_of_another_session() {
    if !can_run("the_last_eight_exchanges") {
        return;
    }
    let dir = Scratch::new("opencode-tail-eight");
    let file = dir.create().join("opencode.db");
    let mut db = Db::new();
    for number in 0..10 {
        db.exchange("ses_mine", number, 1_000_000 + number as u64 * 1_000);
        db.exchange("ses_other", number, 1_000_500 + number as u64 * 1_000);
    }
    assert!(db.make(&file, false));
    let rows = rows_in(&file, "ses_mine", 8);
    let expected: Vec<String> = (2..10).flat_map(|number| [format!("user: question {number}"), format!("agent: answer {number}")]).collect();
    assert_eq!(said_by(&rows), expected, "the words only: no thought, no tool, no step, and not a word of the other session");
    assert_eq!(rows[0].at, Some(1_002_000), "the time that the part was made, in milliseconds");
    assert_eq!(rows[1].at, Some(1_002_103), "the words are the fourth part of the answer");
    assert!(rows_in(&file, "ses_missing", 8).is_empty(), "a session that is not in the database");
    assert!(rows_in(&file, "ses_mine", 0).is_empty(), "none asked for");
    assert_eq!(said_by(&rows_in(&file, "ses_mine", 2)), ["user: question 8", "agent: answer 8", "user: question 9", "agent: answer 9"]);
}

#[test]
fn a_turn_of_many_steps_is_read_whole_after_its_question() {
    if !can_run("a_turn_of_many_steps") {
        return;
    }
    let dir = Scratch::new("opencode-tail-steps");
    let file = dir.create().join("opencode.db");
    let mut db = Db::new();
    db.exchange("ses_s", 0, 1_000_000);
    // One question that OpenCode answered in twelve steps: each step is a message of the agent of its own, with its words.
    db.message("ses_s", "user", 2_000_000, &[json!({"type": "text", "text": "do all of it"})]);
    for step in 0..12 {
        db.message("ses_s", "assistant", 2_000_100 + step * 100, &[json!({"type": "step-start"}), json!({"type": "text", "text": format!("step {step}")})]);
    }
    assert!(db.make(&file, false));
    let rows = said_by(&rows_in(&file, "ses_s", 1));
    assert_eq!(rows.len(), 13, "{rows:?}");
    assert_eq!((rows[0].as_str(), rows[12].as_str()), ("user: do all of it", "agent: step 11"));
    // With two exchanges asked for, the earlier one comes with it and the steps stay in their order.
    let both = said_by(&rows_in(&file, "ses_s", 2));
    assert_eq!(both.len(), 15);
    assert_eq!(both[0], "user: question 0");
    assert_eq!(both[3], "agent: step 0");
}

#[test]
fn text_that_opencode_adds_for_the_model_is_not_a_message_of_the_person() {
    if !can_run("text_that_opencode_adds") {
        return;
    }
    let dir = Scratch::new("opencode-tail-synthetic");
    let file = dir.create().join("opencode.db");
    let mut db = Db::new();
    db.message(
        "ses_y",
        "user",
        1_000,
        &[
            json!({"type": "text", "text": "read the file"}),
            json!({"type": "text", "text": "Called the Read tool with the following input: {}", "synthetic": true}),
            json!({"type": "file", "mime": "text/plain", "filename": "a.txt", "url": "file:///a.txt"}),
        ],
    );
    db.message("ses_y", "assistant", 2_000, &[json!({"type": "text", "text": "it says hello", "ignored": false})]);
    assert!(db.make(&file, false));
    assert_eq!(said_by(&rows_in(&file, "ses_y", 8)), ["user: read the file", "agent: it says hello"]);
}

#[test]
fn a_database_that_was_closed_by_the_last_screen_is_read_as_it_lies() {
    if !can_run("a_database_that_was_closed") {
        return;
    }
    // OpenCode's database is in WAL mode. The system's SQLite leaves the `-shm` file and an empty `-wal` beside it when the last program has closed it, and a SQLite that is built into a program
    // may remove both: a read-only open then fails ("unable to open database file"), and the reading has to be made again as an immutable one. The files are taken away here, as the second
    // way leaves a file. The folder has a `?`, a `#`, a `%` and a space in its name, which the way in has to carry.
    let dir = Scratch::new("opencode tail ?#%wal");
    let file = dir.create().join("opencode.db");
    let mut db = Db::new();
    db.exchange("ses_w", 1, 5_000).exchange("ses_w", 2, 6_000);
    assert!(db.make(&file, true));
    let wal = file.with_file_name("opencode.db-wal");
    let shm = file.with_file_name("opencode.db-shm");
    let _ = std::fs::remove_file(&wal);
    let _ = std::fs::remove_file(&shm);
    assert!(!wal.exists() && !shm.exists(), "the file stands with neither of the two beside it");
    assert_eq!(said_by(&rows_in(&file, "ses_w", 8)), ["user: question 1", "agent: answer 1", "user: question 2", "agent: answer 2"]);
    // And the file is untouched by the reading: no new file stands beside it.
    assert!(!wal.exists() && !shm.exists());
}

#[test]
fn a_database_with_its_files_as_the_system_leaves_them_is_read_the_first_way() {
    if !can_run("a_database_with_its_files_as_the_system_leaves_them") {
        return;
    }
    // Whatever `sqlite3` left beside the file when it closed it (the `-shm` file and an empty `-wal` on this Mac): the rows are read, and no file is added by the reading.
    let dir = Scratch::new("opencode-tail-persisted");
    let file = dir.create().join("opencode.db");
    let mut db = Db::new();
    db.exchange("ses_p", 1, 5_000);
    assert!(db.make(&file, true));
    // The SQLite of Linux removes both files when the connection that wrote the database closes it (the one of the Mac leaves them); one read-only open makes them again, as the program that reads
    // a database in this mode does there, and the files then stand as they do after the system's own SQLite has been at the database.
    let beside = |suffix: &str| file.with_file_name(format!("opencode.db{suffix}"));
    if !beside("-shm").exists() && !beside("-wal").exists() {
        let _ = std::process::Command::new("sqlite3").arg("-readonly").arg(&file).arg("select count(*) from message;").output();
    }
    if !beside("-shm").exists() && !beside("-wal").exists() {
        eprintln!("SKIPPED a_database_with_its_files_as_the_system_leaves_them: no way here to leave the two files beside the database");
        return;
    }
    let names = |folder: &std::path::Path| {
        let mut names: Vec<_> = std::fs::read_dir(folder).unwrap().filter_map(|entry| entry.ok()).map(|entry| entry.file_name()).collect();
        names.sort();
        names
    };
    let before = names(dir.path());
    assert_eq!(said_by(&rows_in(&file, "ses_p", 8)), ["user: question 1", "agent: answer 1"]);
    assert_eq!(names(dir.path()), before, "the reading left the folder as it was");
}

#[test]
fn what_is_only_in_the_log_of_a_database_is_never_left_out_by_reading_the_file_alone() {
    if !can_run("what_is_only_in_the_log_of_a_database") {
        return;
    }
    // A program that was cut off leaves the newest exchange in the write-ahead log and no `-shm` file. Where the open can be made the log is read with the file and all three exchanges are there;
    // where it cannot, the file alone is NOT read as if it were the whole (the `?immutable=1` way reads no log), and nothing is said: the Thread keeps the words it had.
    let dir = Scratch::new("opencode-tail-log");
    let folder = dir.create();
    let mut base = Db::new();
    base.exchange("ses_l", 1, 1_000).exchange("ses_l", 2, 2_000);
    let mut later = Db::after(&base);
    later.exchange("ses_l", 3, 3_000);
    let copy = folder.join("opencode.db");
    if !base.make_left_in_log(&later, &folder.join("made.db"), &copy) {
        eprintln!("SKIPPED what_is_only_in_the_log_of_a_database: no way here to leave a log with frames in it and no shared-memory file beside it");
        return;
    }
    assert!(!crate::vendors::session_picks_read::lies_whole(&copy), "the file has a log with frames in it beside it");
    let rows = said_by(&rows_in(&copy, "ses_l", 8));
    assert!(rows.is_empty() || rows.last().is_some_and(|last| last == "agent: answer 3"), "the newest exchange is there or nothing is guessed at: {rows:?}");
}

#[test]
fn a_database_file_is_all_of_the_database_only_where_no_log_or_journal_has_anything_in_it() {
    use crate::vendors::session_picks_read::lies_whole;
    let dir = Scratch::new("opencode-tail-whole");
    let folder = dir.create();
    let file = folder.join("opencode.db");
    std::fs::write(&file, b"x").unwrap();
    assert!(lies_whole(&file), "a file alone");
    std::fs::write(folder.join("opencode.db-shm"), vec![0u8; 32]).unwrap();
    assert!(lies_whole(&file), "the shared-memory file is only an index of the log");
    std::fs::write(folder.join("opencode.db-wal"), b"").unwrap();
    assert!(lies_whole(&file), "a log with nothing in it is what a program that closed the database may leave");
    std::fs::write(folder.join("opencode.db-wal"), b"frames").unwrap();
    assert!(!lies_whole(&file), "a log with frames in it holds what was written last");
    std::fs::remove_file(folder.join("opencode.db-wal")).unwrap();
    assert!(lies_whole(&file));
    std::fs::write(folder.join("opencode.db-journal"), b"half a transaction").unwrap();
    assert!(!lies_whole(&file), "a rollback journal is a write that was cut off");
}

#[test]
fn a_database_of_a_shape_that_was_not_seen_finds_nothing_and_changes_nothing() {
    if !can_run("a_database_of_a_shape") {
        return;
    }
    let dir = Scratch::new("opencode-tail-shapes");
    let dir = dir.create();
    // The tables are there, with other columns: a later OpenCode that names them otherwise.
    let renamed = dir.join("renamed.db");
    assert!(sqlite(&renamed, "create table message (id text primary key, session text, created integer, data text); create table part (id text primary key, message text, data text); insert into message values ('m', 'ses_r', 1, '{\"role\":\"user\"}');").is_some());
    assert!(rows_in(&renamed, "ses_r", 8).is_empty(), "other columns");
    // Another table altogether.
    let other = dir.join("other.db");
    assert!(sqlite(&other, "create table event (id text primary key, data text);").is_some());
    assert!(rows_in(&other, "ses_r", 8).is_empty(), "no table of ours");
    // A file that is no database, an empty one, and one that is not there.
    let junk = dir.join("junk.db");
    std::fs::write(&junk, b"this is not a database at all, not even the header of one").unwrap();
    assert!(rows_in(&junk, "ses_r", 8).is_empty());
    std::fs::write(dir.join("empty.db"), b"").unwrap();
    assert!(rows_in(&dir.join("empty.db"), "ses_r", 8).is_empty());
    assert!(rows_in(&dir.join("not-there.db"), "ses_r", 8).is_empty());
    assert!(rows_in(dir, "ses_r", 8).is_empty(), "a folder");
    // Parts whose JSON is not what was seen: a text that is a number, a part with no type, a role that is not a word.
    let odd = dir.join("odd.db");
    let mut db = Db::new();
    db.message("ses_o", "user", 100, &[json!({"type": "text", "text": 7}), json!({"text": "no type"}), json!("a string")]);
    db.message("ses_o", "assistant", 200, &[json!({"type": "text", "text": "fine"})]);
    assert!(db.make(&odd, false));
    assert!(rows_in(&odd, "ses_o", 8).is_empty(), "the one question that had words had none that read, and an answer with no question is no exchange");
}

#[test]
fn an_id_that_could_end_the_quotes_is_never_asked_and_nothing_is_dropped() {
    if !can_run("an_id_that_could_end_the_quotes") {
        return;
    }
    let dir = Scratch::new("opencode-tail-injection");
    let file = dir.create().join("opencode.db");
    let mut db = Db::new();
    db.exchange("ses_i", 1, 1_000);
    assert!(db.make(&file, false));
    for hostile in ["x'; drop table message; --", "ses_i' or '1'='1", "", "-r", "a b", "ses_i;", "ses\u{0}i", "../x", "ses_i\n"] {
        assert!(rows_in(&file, hostile, 8).is_empty(), "{hostile:?}");
    }
    assert_eq!(said_by(&rows_in(&file, "ses_i", 8)), ["user: question 1", "agent: answer 1"], "the table that a hostile id named is still there");
}

#[cfg(unix)]
#[test]
fn a_program_that_never_answers_is_given_only_what_the_reading_is_allowed() {
    // A `sqlite3` that sleeps, put first for this test's thread: the reading is given up in time and finds nothing, and the program is gone.
    let first = crate::testkit::programs_first::with(&[]);
    crate::testkit::stage::executable(&first.folder().join("sqlite3"), "#!/bin/sh\nsleep 20\n");
    let dir = Scratch::new("opencode-tail-slow");
    let file = dir.create().join("opencode.db");
    std::fs::write(&file, b"SQLite format 3\0").unwrap();
    let began = std::time::Instant::now();
    assert!(rows_in(&file, "ses_slow", 8).is_empty());
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(3), Duration::from_secs(20)), "{:?}: the reading waited for a program that would not answer", began.elapsed());
}

// ---- the card and the preview ------------------------------------------------------------------------------------------------------------------------------------------------

#[test]
fn opencode_has_a_preview_where_there_is_a_database_and_a_program_that_reads_it_and_the_others_are_as_they_were() {
    // A home in which OpenCode never ran: no database, so nothing to read, whatever programs are on the path.
    let none = Scratch::new("opencode-tail-card-none");
    {
        let _pin = crate::procinfo::pin_home_in_test(none.create().to_path_buf());
        assert!(!can_read(), "no database is here");
        assert!(!crate::sessions::tail::has_preview(Product::OpenCode));
    }
    // A home that has one: the card reads where `sqlite3` is, and says it does not where it is not.
    let some = Scratch::new("opencode-tail-card-some");
    let data = some.create().join(".local/share/opencode");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("opencode.db"), b"SQLite format 3\0").unwrap();
    let _pin = crate::procinfo::pin_home_in_test(some.path().to_path_buf());
    assert_eq!(can_read(), crate::agents::on_path("sqlite3").is_absolute());
    assert_eq!(crate::sessions::tail::has_preview(Product::OpenCode), can_read());
    // Mended to the new fact: dsh's card reads its log (`acp::dsh_history::tail_rows`), so it is on the first line and no more on the second.
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Dsh] {
        assert!(crate::sessions::tail::has_preview(product), "{}", product.key());
    }
    // Cursor Agent reads the folder of transcripts of the unified program (`unified_tail`), which this home has not made; dsh is read by its card and is held above.
    assert!(!crate::sessions::tail::has_preview(Product::Cursor), "no folder of transcripts of the unified program is in this home");
    assert!(crate::sessions::tail::preview_here(Product::Cursor, Path::new("/work"), "ses_x").is_empty());
    // Mended to the new fact (b5936, rule 8): Gemini CLI is read by its card where this computer has the folder of its chats (`gemini_sessions::tail_in`), so it is held to that and to nothing else here.
    assert_eq!(crate::sessions::tail::has_preview(Product::Gemini), crate::vendors::gemini_sessions::can_read());
    assert!(crate::sessions::tail::preview_here(Product::Gemini, Path::new("/work"), "ses_x").is_empty());
}

#[test]
fn a_thread_that_goes_back_to_an_opencode_session_is_given_its_rows_by_the_card() {
    if !can_run("a_thread_that_goes_back") {
        return;
    }
    let home = Scratch::new("opencode-tail-home");
    let data = home.create().join(".local/share/opencode");
    std::fs::create_dir_all(&data).unwrap();
    let mut db = Db::new();
    db.exchange("ses_card", 1, 7_000).exchange("ses_card", 2, 8_000);
    assert!(db.make(&data.join("opencode.db"), true));
    let _pin = crate::procinfo::pin_home_in_test(home.path().to_path_buf());
    let rows = crate::sessions::tail::preview_here(Product::OpenCode, Path::new("/work"), "ses_card");
    assert_eq!(said_by(&rows), ["user: question 1", "agent: answer 1", "user: question 2", "agent: answer 2"]);
    // The same through the call that is given the homes of the agents (the card has no use for them), and for an id that no session has.
    let homes = crate::sessions::Homes::of(home.path(), None, None, None, None);
    assert_eq!(crate::sessions::tail::preview_in(&homes, Product::OpenCode, Path::new("/work"), "ses_card"), rows);
    assert!(crate::sessions::tail::preview_here(Product::OpenCode, Path::new("/work"), "ses_nobody").is_empty());
    assert!(crate::sessions::tail::preview_here(Product::OpenCode, Path::new("/work"), "bad id").is_empty(), "an id that is no id of a session is not asked");
}

#[test]
fn where_the_agent_has_no_database_the_card_finds_no_rows() {
    let home = Scratch::new("opencode-tail-nohome");
    let _pin = crate::procinfo::pin_home_in_test(home.create().to_path_buf());
    assert!(rows("ses_none", 8).is_empty());
    assert!(crate::sessions::tail::preview_here(Product::OpenCode, Path::new("/work"), "ses_none").is_empty());
}
