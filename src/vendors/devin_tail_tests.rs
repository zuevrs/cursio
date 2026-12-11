//! The tail of a Devin session, read from its database: the answer of `sqlite3` as rows, and the whole reading against a database that the test makes.
//!
//! The database is made by the `sqlite3` program that the reader itself uses, with the two tables that the reader names (`sessions` and `message_nodes`) as a copy of the real program's own was SEEN to have
//! them on 2026-12-11 (the columns that the reader names and some of the ones around them that it must leave alone); every word in it is made up and no person's conversation was read for these. Where there is
//! no `sqlite3`, a test that needs it says so and passes.

use super::{can_read, query, rows, rows_in, rows_of};
use crate::chat::PreviewRow;
use crate::sessions::Product;
use crate::sessions::opencode_fixture::{can_run, sqlite};
use crate::sessions::tail::{EXCHANGES, has_preview, preview_here};
use crate::vendors::session_picks_fixture::place;
use serde_json::json;
use std::path::Path;

const MINE: &str = "wistful-vault";
const OTHER: &str = "surf-spur";

const TABLES: &str = "create table sessions (id text primary key, working_directory text not null, backend_type text not null, model text not null, agent_mode text not null, \
    created_at integer not null, last_activity_at integer not null, title text, main_chain_id integer, shell_last_seen_index integer default 0, hidden integer not null default 0, metadata text); \
    create table message_nodes (row_id integer primary key autoincrement, session_id text not null, node_id integer not null, parent_node_id integer, chat_message text not null, \
    created_at integer not null, metadata text, unique(session_id, node_id));\n";

fn said_by(rows: &[PreviewRow]) -> Vec<String> {
    rows.iter().map(|row| format!("{}: {}", if row.user { "user" } else { "agent" }, row.text)).collect()
}

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The statements that lay sessions down in the two tables: a node is a message with its parent, written one second after the one before.
struct Db {
    sql: String,
    at: u64,
}

impl Db {
    fn new() -> Db {
        Db { sql: TABLES.to_string(), at: 1_796_000_000 }
    }

    /// The row of the session `session`, with the node that its chain ends in (`None` for none).
    fn session(&mut self, session: &str, main_chain: Option<u64>) -> &mut Db {
        let main = main_chain.map_or("null".to_string(), |node| node.to_string());
        self.sql.push_str(&format!("insert into sessions (id, working_directory, backend_type, model, agent_mode, created_at, last_activity_at, main_chain_id) values ('{session}', '/work', 'made-up', 'a-made-up-model', 'normal', 1, 2, {main});\n"));
        self
    }

    /// A message of `session` as the program writes it: `message` is the JSON of `chat_message`, or a text that is no JSON.
    fn node(&mut self, session: &str, node: u64, parent: Option<u64>, message: &str) -> &mut Db {
        self.at += 1;
        let parent = parent.map_or("null".to_string(), |parent| parent.to_string());
        self.sql.push_str(&format!("insert into message_nodes (session_id, node_id, parent_node_id, chat_message, created_at) values ('{session}', {node}, {parent}, {}, {});\n", quote(message), self.at));
        self
    }

    fn make(&self, file: &Path, test: &str) -> bool {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        can_run(test) && sqlite(file, &self.sql).is_some()
    }
}

fn person(words: &str) -> String {
    json!({"role": "user", "content": words, "metadata": {"is_user_input": 1}}).to_string()
}

fn agent(words: &str) -> String {
    json!({"role": "assistant", "content": words}).to_string()
}

/// A chain of `count` exchanges in `session`, each a question, a step that only calls a tool, the tool's answer and the words of the answer: node ids from `from`.
fn chain(db: &mut Db, session: &str, from: u64, count: u64) -> u64 {
    let mut node = from;
    let mut parent = if from == 0 { None } else { Some(from - 1) };
    for number in 0..count {
        db.node(session, node, parent, &person(&format!("question {number}")));
        db.node(session, node + 1, Some(node), &json!({"role": "assistant", "content": null, "tool_calls": [{"id": "c1", "name": "read"}]}).to_string());
        db.node(session, node + 2, Some(node + 1), &json!({"role": "tool", "content": "a tool's output", "tool_call_id": "c1"}).to_string());
        db.node(session, node + 3, Some(node + 2), &agent(&format!("answer {number}")));
        parent = Some(node + 3);
        node += 4;
    }
    node - 1
}

// ---- the answer of sqlite3 as rows (no program is run) -------------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_answer_is_read_as_rows_oldest_first_with_the_time_of_each_in_milliseconds() {
    // `sqlite3 -json` gives the newest first, as the query asks, and the time as the database has it, in seconds.
    let answer = json!([
        {"role": "assistant", "text": "answer 2", "at": 1_796_000_030},
        {"role": "user", "text": "  question 2\n", "at": 1_796_000_020},
        {"role": "assistant", "text": "answer 1", "at": 1_796_000_015},
        {"role": "user", "text": "question 1", "at": 1_796_000_010},
    ]);
    let rows = rows_of(answer.to_string().as_bytes(), 8);
    assert_eq!(said_by(&rows), ["user: question 1", "agent: answer 1", "user: question 2", "agent: answer 2"]);
    assert_eq!(rows.iter().map(|row| row.at).collect::<Vec<_>>(), [Some(1_796_000_010_000), Some(1_796_000_015_000), Some(1_796_000_020_000), Some(1_796_000_030_000)]);
    // A time that is in milliseconds already, and one that is none, are told by their size.
    let other = json!([{"role": "assistant", "text": "a", "at": 1_796_000_030_000_i64}, {"role": "user", "text": "q", "at": 5}]);
    assert_eq!(rows_of(other.to_string().as_bytes(), 8).iter().map(|row| row.at).collect::<Vec<_>>(), [None, Some(1_796_000_030_000)]);
}

#[test]
fn a_row_that_is_not_words_of_the_person_or_the_agent_is_left_out_and_an_answer_that_is_not_the_list_asked_for_says_nothing() {
    let answer = json!([
        {"role": "assistant", "text": "the answer", "at": 1_796_000_009},
        {"role": "tool", "text": "the output of a tool", "at": 1_796_000_008},
        {"role": "assistant", "text": "   ", "at": 1_796_000_007},
        {"role": "assistant", "text": null, "at": 1_796_000_006},
        {"role": "assistant", "at": 1_796_000_005},
        {"role": "system", "text": "a role that is neither", "at": 1_796_000_004},
        {"role": "user", "text": "the question", "at": 1_796_000_003},
    ]);
    assert_eq!(said_by(&rows_of(answer.to_string().as_bytes(), 8)), ["user: the question", "agent: the answer"]);
    for answer in ["", "not json", "{}", "[1, 2]", "[{\"role\":", "null", "[{\"role\":\"user\"}]"] {
        assert!(rows_of(answer.as_bytes(), 8).is_empty(), "{answer:?}");
    }
}

#[test]
fn the_query_asks_for_one_chain_of_one_session_from_the_exchanges_th_message_of_the_person_from_the_end() {
    let asked = query("wistful-vault", 8);
    for word in [
        "session_id = 'wistful-vault'",
        "s.main_chain_id",
        "max(node_id)",
        "parent_node_id",
        "limit 8)",
        "order by depth limit 400",
        "json_valid(m.chat_message)",
        "json_type(m.chat_message, '$.content') = 'text'",
        "'$.metadata.is_user_input') = 1",
    ] {
        assert!(asked.contains(word), "{word}: {asked}");
    }
    assert!(query("a-b_c", 3).contains("limit 3)"));
}

// ---- a database that the test makes -----------------------------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_last_eight_exchanges_of_the_session_are_read_from_its_database_and_nothing_of_another_session() {
    let file = place("devin-tail-eight").join("sessions.db");
    let mut db = Db::new();
    db.session(MINE, None).session(OTHER, None);
    chain(&mut db, MINE, 0, 10);
    chain(&mut db, OTHER, 0, 3);
    if !db.make(&file, "the_last_eight_exchanges") {
        return;
    }
    let expected: Vec<String> = (2..10).flat_map(|number| [format!("user: question {number}"), format!("agent: answer {number}")]).collect();
    let found = rows_in(&file, MINE, 8);
    assert_eq!(said_by(&found), expected, "the words only: no tool's step, no tool's answer, and not a word of the other session");
    assert!(found[0].at.is_some_and(|at| at > 1_796_000_000_000), "the time that the message was written, in milliseconds: {:?}", found[0].at);
    assert_eq!(said_by(&rows_in(&file, MINE, 2)), ["user: question 8", "agent: answer 8", "user: question 9", "agent: answer 9"]);
    assert_eq!(said_by(&rows_in(&file, OTHER, 8)).len(), 6);
    assert!(rows_in(&file, "a-session-that-is-not-here", 8).is_empty());
    assert!(rows_in(&file, MINE, 0).is_empty(), "none asked for");
}

#[test]
fn only_the_branch_that_the_session_is_on_is_read_and_the_newest_node_is_the_end_where_the_row_names_none_that_is_there() {
    let file = place("devin-tail-branch").join("sessions.db");
    let mut db = Db::new();
    db.session(MINE, Some(5)).session(OTHER, Some(77)).session("no-chain-yet", None);
    // Nodes 0 and 1 are a first exchange. The person went back to node 1 and said something else: nodes 2 and 3 are the branch that was left, 4 and 5 the branch that the session is on.
    db.node(MINE, 0, None, &person("first question")).node(MINE, 1, Some(0), &agent("first answer"));
    db.node(MINE, 2, Some(1), &person("a question that was gone back from")).node(MINE, 3, Some(2), &agent("an answer that was gone back from"));
    db.node(MINE, 4, Some(1), &person("second question")).node(MINE, 5, Some(4), &agent("second answer"));
    // The chain of OTHER ends in a node that is not there, and a row that names none has no end: the newest node of each is its end.
    db.node(OTHER, 0, None, &person("another question")).node(OTHER, 1, Some(0), &agent("another answer"));
    db.node("no-chain-yet", 0, None, &person("a question")).node("no-chain-yet", 1, Some(0), &agent("an answer"));
    if !db.make(&file, "only_the_branch_that_the_session_is_on") {
        return;
    }
    assert_eq!(said_by(&rows_in(&file, MINE, 8)), ["user: first question", "agent: first answer", "user: second question", "agent: second answer"]);
    assert_eq!(said_by(&rows_in(&file, OTHER, 8)), ["user: another question", "agent: another answer"]);
    assert_eq!(said_by(&rows_in(&file, "no-chain-yet", 8)), ["user: a question", "agent: an answer"]);
}

#[test]
fn the_chain_that_the_row_names_is_the_one_that_is_read_even_where_a_later_node_is_on_another_branch() {
    let file = place("devin-tail-named").join("sessions.db");
    let mut db = Db::new();
    db.session(MINE, Some(2));
    db.node(MINE, 0, None, &person("first question")).node(MINE, 1, Some(0), &agent("first answer"));
    db.node(MINE, 2, Some(1), &person("the question that the session is on")).node(MINE, 3, Some(1), &person("a later question on a branch that the session is not on"));
    if !db.make(&file, "the_chain_that_the_row_names") {
        return;
    }
    assert_eq!(said_by(&rows_in(&file, MINE, 8)), ["user: first question", "agent: first answer", "user: the question that the session is on"]);
}

#[test]
fn what_the_program_wrote_for_the_model_and_what_is_no_text_and_a_row_that_is_no_json_are_not_among_the_last_exchanges() {
    let file = place("devin-tail-not-said").join("sessions.db");
    let mut db = Db::new();
    db.session(MINE, None);
    db.node(MINE, 0, None, &person("first question")).node(MINE, 1, Some(0), &agent("first answer"));
    // A message of the user's that is no input of the person's, an answer that is a list of parts, a row that is no JSON, a step with no words and a tool's answer.
    db.node(MINE, 2, Some(1), &json!({"role": "user", "content": "a made-up note for the model", "metadata": {"is_user_input": 0}}).to_string());
    db.node(MINE, 3, Some(2), &json!({"role": "user", "content": "a made-up note with no metadata"}).to_string());
    db.node(MINE, 4, Some(3), &json!({"role": "assistant", "content": [{"type": "text", "text": "parts that are no words"}]}).to_string());
    db.node(MINE, 5, Some(4), "this is no json at all");
    db.node(MINE, 6, Some(5), &json!({"role": "assistant", "content": ""}).to_string());
    db.node(MINE, 7, Some(6), &json!({"role": "tool", "content": "a tool's output"}).to_string());
    db.node(MINE, 8, Some(7), &person("it's the \"second\" question")).node(MINE, 9, Some(8), &agent("it's the \"second\" answer"));
    if !db.make(&file, "what_the_program_wrote_for_the_model") {
        return;
    }
    let found = said_by(&rows_in(&file, MINE, 8));
    assert_eq!(found, ["user: first question", "agent: first answer", "user: it's the \"second\" question", "agent: it's the \"second\" answer"], "{found:?}");
}

#[test]
fn a_turn_of_many_steps_is_read_whole_after_its_question() {
    let file = place("devin-tail-steps").join("sessions.db");
    let mut db = Db::new();
    db.session(MINE, None);
    let end = chain(&mut db, MINE, 0, 1);
    db.node(MINE, end + 1, Some(end), &person("do all of it"));
    let first = end + 1;
    for step in 0..12 {
        let parent = first + step;
        db.node(MINE, parent + 1, Some(parent), &agent(&format!("step {step}")));
    }
    if !db.make(&file, "a_turn_of_many_steps") {
        return;
    }
    let found = said_by(&rows_in(&file, MINE, 1));
    assert_eq!(found.len(), 13, "{found:?}");
    assert_eq!((found[0].as_str(), found[12].as_str()), ("user: do all of it", "agent: step 11"));
    assert_eq!(said_by(&rows_in(&file, MINE, 2)).len(), 15);
}

#[test]
fn a_database_that_has_no_such_table_says_nothing_and_a_session_id_that_could_end_the_quotes_is_never_put_into_a_query() {
    let dir = place("devin-tail-hostile");
    let file = dir.join("sessions.db");
    let mut db = Db::new();
    db.session(MINE, None);
    chain(&mut db, MINE, 0, 1);
    if !db.make(&file, "a_database_that_has_no_such_table") {
        return;
    }
    for hostile in ["x' or '1'='1", "x'; drop table message_nodes; --", "a b", "a\"b", "", "x\u{0}y", "../sessions"] {
        assert!(rows_in(&file, hostile, 8).is_empty(), "{hostile:?}");
    }
    assert_eq!(said_by(&rows_in(&file, MINE, 8)), ["user: question 0", "agent: answer 0"], "the table is as it was");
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
fn a_thread_that_goes_back_to_a_session_of_devin_shows_its_last_exchanges_from_the_database_in_the_home_of_the_person() {
    let home = place("devin-tail-card");
    let mut db = Db::new();
    db.session(MINE, None).session(OTHER, None);
    chain(&mut db, MINE, 0, 2);
    chain(&mut db, OTHER, 0, 1);
    if !db.make(&home.join(".local/share/devin/cli/sessions.db"), "a_thread_that_goes_back_to_a_session_of_devin") {
        return;
    }
    let _home = crate::procinfo::pin_home_in_test(home.clone());
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    assert!(can_read() && has_preview(Product::Devin), "the program and the database are here");
    let found = preview_here(Product::Devin, Path::new("/work/app"), MINE);
    assert_eq!(said_by(&found), ["user: question 0", "agent: answer 0", "user: question 1", "agent: answer 1"]);
    assert!(found.len() <= EXCHANGES * 2);
    assert!(preview_here(Product::Devin, Path::new("/work/app"), "a-session-that-is-not-here").is_empty());
}

#[test]
fn where_devin_has_made_no_database_it_has_no_preview() {
    let home = place("devin-tail-none");
    let _home = crate::procinfo::pin_home_in_test(home.clone());
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    assert!(!can_read());
    assert!(!has_preview(Product::Devin));
    assert!(preview_here(Product::Devin, Path::new("/work/app"), MINE).is_empty());
    assert!(rows(MINE, 8).is_empty());
}
