//! What a Thread that goes back to a session of dsh shows while dsh starts: the last exchanges of dsh's own log, read as the replay of the session reads it (`acp::dsh_history::tail_rows`), and no more
//! than the preview of another agent shows: what the person said and what the agent said, never a tool call, a thought or the mandate of a superagent.

use super::*;
use crate::acp::dsh_history::{parse_jsonl, rows_of};
use crate::testkit::scratch::Scratch;
use serde_json::json;

const CWD: &str = "/w/app";
const ID: &str = "session-7f3c";

fn header() -> String {
    json!({"type": "session", "version": 3, "id": ID, "cwd": CWD}).to_string()
}

fn user(seq: u64, text: &str) -> String {
    json!({"type": "user/message", "seq": seq, "data": {"id": format!("u{seq}"), "source": {"kind": "user"}, "content": [{"type": "text", "text": text}]}}).to_string()
}

fn mandate(seq: u64, text: &str) -> String {
    json!({"type": "user/message", "seq": seq, "data": {"id": format!("m{seq}"), "source": {"kind": "dsh-superagent"}, "content": [{"type": "text", "text": text}]}}).to_string()
}

fn said(seq: u64, blocks: &[&str]) -> String {
    let content: Vec<serde_json::Value> = blocks.iter().map(|text| json!({"type": "text", "text": text})).collect();
    json!({"type": "assistant/message", "seq": seq, "data": {"message": {"id": format!("a{seq}"), "role": "assistant", "content": content}}}).to_string()
}

fn thought(seq: u64) -> String {
    json!({"type": "assistant/message", "seq": seq, "data": {"message": {"id": format!("t{seq}"), "role": "assistant", "content": [{"type": "reasoning", "text": "Weighing the cache first."}]}}})
        .to_string()
}

fn ran(seq: u64) -> String {
    json!({"type": "tool/call", "seq": seq, "data": {"callId": format!("c{seq}"), "name": "bash", "arguments": "{\"command\":\"ls\"}"}}).to_string()
}

fn log(lines: &[String]) -> String {
    lines.join("\n") + "\n"
}

fn rows_in(lines: &[String], exchanges: usize) -> Vec<PreviewRow> {
    rows_of(&parse_jsonl(&log(lines), 500).expect("a log that reads"), exchanges)
}

fn words(rows: &[PreviewRow]) -> Vec<String> {
    rows.iter().map(|row| format!("{}: {}", if row.user { "user" } else { "agent" }, row.text)).collect()
}

#[test]
fn the_preview_of_dsh_is_what_the_person_and_the_agent_said_and_no_tool_call_or_thought() {
    let lines = [
        header(),
        user(1, "make the build faster"),
        thought(2),
        ran(3),
        said(4, &["Looking at the cache first."]),
        user(5, "and the tests"),
        said(6, &["It was the cache.", "The tests run in parallel now."]),
    ];
    let rows = rows_in(&lines, EXCHANGES);
    assert_eq!(
        words(&rows),
        [
            "user: make the build faster",
            "agent: Looking at the cache first.",
            "user: and the tests",
            // The blocks of one message are one row, as they are one message in the Thread.
            "agent: It was the cache.\n\nThe tests run in parallel now.",
        ]
    );
    assert!(rows.iter().all(|row| row.at.is_none()), "the replay of dsh's log carries no time of the record: {rows:?}");
}

#[test]
fn the_mandate_that_a_superagent_gave_a_worker_is_no_message_of_the_person() {
    let beginning = [header(), mandate(1, "Fix the flaky test in tests/net.rs"), said(2, &["On it."])];
    assert!(rows_in(&beginning, EXCHANGES).is_empty(), "no row begins with the person's words, so the Thread shows what it showed before");
    let mut later = beginning.to_vec();
    later.extend([user(3, "also run the lint"), said(4, &["Lint is clean."])]);
    assert_eq!(words(&rows_in(&later, EXCHANGES)), ["user: also run the lint", "agent: Lint is clean."]);
}

#[test]
fn only_the_last_exchanges_are_kept_and_the_older_ones_go_whole() {
    let mut lines = vec![header()];
    for n in 1..=5u64 {
        let answer = format!("answer {n}");
        lines.push(user(n * 2, &format!("question {n}")));
        lines.push(said(n * 2 + 1, &[answer.as_str()]));
    }
    assert_eq!(words(&rows_in(&lines, 2)), ["user: question 4", "agent: answer 4", "user: question 5", "agent: answer 5"]);
    assert_eq!(rows_in(&lines, EXCHANGES).len(), 10);
}

#[test]
fn a_thread_that_goes_back_to_a_session_of_dsh_is_shown_the_log_in_the_home_of_dsh() {
    if std::env::var_os("DSH_HOME").is_some() {
        eprintln!("SKIPPED: DSH_HOME names a folder here, which the test cannot put its own in place of");
        return;
    }
    let home = Scratch::new("dsh-tail-home");
    let _pin = crate::procinfo::pin_home_in_test(home.create().to_path_buf());
    let dir = home.path().join(".dsh").join("sessions").join(crate::asked::dsh_project_key(CWD)).join(crate::asked::dsh_segment(ID));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("session.v3.jsonl"), log(&[header(), user(1, "make the build faster"), said(2, &["Done."])])).unwrap();

    let shown = ["user: make the build faster", "agent: Done."];
    assert!(has_preview(Product::Dsh), "the card of dsh reads its log");
    assert_eq!(words(&preview_here(Product::Dsh, Path::new(CWD), ID)), shown);
    // The log is found by the id when the folder of the Thread is another one, as the replay of the session finds it.
    assert_eq!(words(&preview_here(Product::Dsh, Path::new("/w/other"), ID)), shown);
    // Another session has nothing, and a word that is no id is not looked for.
    assert!(preview_here(Product::Dsh, Path::new(CWD), "session-0000").is_empty());
    assert!(preview_here(Product::Dsh, Path::new(CWD), "../x").is_empty());
}
