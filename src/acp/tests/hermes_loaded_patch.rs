//! A patch that Hermes Agent made, in a session that is loaded again, is told as the lines that went and the lines that came. Its replay says `✅ patch completed for ...` and none of the text
//! (the question that held it is not asked again), and its own database keeps the two strings that the model gave the tool (`hermes_written`); the card puts them into the end of the call as a diff,
//! as it does the text of a write. The frames are those of the real run of 2026-12-12 (Hermes Agent 1.0.0: a write of `alpha`, `beta`, `gamma`, then a patch of `beta` into `BETA`), with the folder
//! and the session renamed; the database is made here with the arguments the real one kept.

use super::*;
use crate::sessions::opencode_fixture::{can_run, sqlite};
use crate::vendors::forced_effort::pin_environment_in_test;
use crate::vendors::session_picks_fixture::place;
use crate::vendors::VendorId;

const SESSION: &str = "local-2cecc65b633124384fba5de3678602537d7d3c7f4719b7ffb099c06c072bf6b0";
const WRITE: &str = "call_7b6df83e4ef54946a9c0d27a";
const PATCH: &str = "call_9f726ebf6fb54030a1a5e81c";
const FILE: &str = "/tmp/work/notes.txt";

/// The two calls of the run as the model's message keeps them: `arguments` is the JSON text that the model gave.
fn calls() -> Value {
    json!([
        {"id": WRITE, "call_id": WRITE, "response_item_id": "fc_7b6df83e4ef54946a9c0d27a", "type": "function",
         "function": {"name": "write_file", "arguments": json!({"content": "alpha\nbeta\ngamma\n", "path": FILE}).to_string()}},
        {"id": PATCH, "call_id": PATCH, "response_item_id": "fc_9f726ebf6fb54030a1a5e81c", "type": "function",
         "function": {"name": "patch", "arguments": json!({"new_string": "BETA", "old_string": "beta", "path": FILE}).to_string()}},
    ])
}

/// Hermes' own home with the database of the session in it, pinned for the length of the test; `None` where there is no `sqlite3` to make it.
fn home(name: &str) -> Option<(std::path::PathBuf, crate::vendors::forced_effort::EnvPin)> {
    let dir = place(name);
    let sql = format!(
        "create table messages (id integer primary key autoincrement, session_id text not null, role text not null, content text, tool_call_id text, tool_calls text, tool_name text, \
         timestamp real not null, active integer not null default 1);\n\
         insert into messages (session_id, role, content, tool_calls, timestamp) values ('{SESSION}', 'assistant', '', '{}', 1.5);\n",
        calls().to_string().replace('\'', "''")
    );
    sqlite(&dir.join("state.db"), &sql)?;
    let home = dir.to_string_lossy().to_string();
    let pinned = pin_environment_in_test(&[("HERMES_HOME", home.as_str())]);
    Some((dir, pinned))
}

/// The call as a loaded session tells it: the first words, then the end with a tick line, as the wire had them.
fn replayed(id: &str, tool: &str, did: &str) -> [Value; 2] {
    [
        json!({
            "sessionUpdate": "tool_call", "toolCallId": id, "title": format!("{tool}: {FILE}"), "kind": "edit", "locations": [{"path": FILE}],
            "content": [{"type": "content", "content": {"type": "text", "text": format!("Preparing {did} for {FILE}. Approval prompt shows the diff.")}}],
        }),
        json!({
            "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed", "kind": "edit",
            "content": [{"type": "content", "content": {"type": "text", "text": format!("\u{2705} {tool} completed for `{FILE}`\nFiles: `{FILE}`")}}],
        }),
    ]
}

/// What a window is told of the end of the call when the engine has asked the card of Hermes about each frame, as it does while a session is loaded.
fn end_of_the_replayed(id: &str, tool: &str, did: &str) -> Vec<Detail> {
    let card = VendorId::Hermes.spec().acp_quirks;
    let mut transcript = Transcript::default();
    let mut ended = Vec::new();
    for frame in replayed(id, tool, did) {
        let told = if frame["sessionUpdate"] == "tool_call_update" { card.replayed_change(SESSION, &frame) } else { None };
        for draw in transcript.update(told.as_ref().unwrap_or(&frame)) {
            if let Draw::Ended { details, .. } = draw {
                ended.push(details);
            }
        }
    }
    assert_eq!(ended.len(), 1, "the call ends once: {ended:?}");
    ended.remove(0)
}

/// The lines told as put in and as taken out, in the order they are told.
fn lines_of(details: &[Detail]) -> (Vec<&str>, Vec<&str>) {
    let added = details.iter().filter_map(|detail| if let Detail::Added(line) = detail { Some(line.as_str()) } else { None }).collect();
    let removed = details.iter().filter_map(|detail| if let Detail::Removed(line) = detail { Some(line.as_str()) } else { None }).collect();
    (added, removed)
}

#[test]
fn a_patch_that_a_loaded_session_tells_is_the_line_that_went_and_the_line_that_came() {
    if !can_run("a_patch_that_a_loaded_session_tells_is_the_line_that_went_and_the_line_that_came") {
        return;
    }
    let Some(_home) = home("hermes-loaded-patch") else { return };
    let details = end_of_the_replayed(PATCH, "patch", "replace edit");
    assert_eq!(lines_of(&details), (vec!["BETA"], vec!["beta"]), "{details:?}");
    assert!(details.iter().any(|detail| matches!(detail, Detail::File(file) if file == FILE)), "the file the patch changed is on the row: {details:?}");
}

#[test]
fn a_write_that_a_loaded_session_tells_stays_every_line_of_it_put_in_and_none_taken_out() {
    if !can_run("a_write_that_a_loaded_session_tells_stays_every_line_of_it_put_in_and_none_taken_out") {
        return;
    }
    let Some(_home) = home("hermes-loaded-write-beside-patch") else { return };
    let details = end_of_the_replayed(WRITE, "write_file", "write");
    assert_eq!(lines_of(&details), (vec!["alpha", "beta", "gamma"], vec![]), "{details:?}");
}

#[test]
fn a_patch_that_the_database_does_not_know_is_told_as_the_agent_told_it_with_no_lines() {
    // A home with a database of other calls: the patch is left as the replay said it, a file's name and no lines.
    let dir = place("hermes-loaded-patch-unknown");
    let home = dir.to_string_lossy().to_string();
    let _pinned = pin_environment_in_test(&[("HERMES_HOME", home.as_str())]);
    let details = end_of_the_replayed(PATCH, "patch", "replace edit");
    assert_eq!(lines_of(&details), (vec![], vec![]), "{details:?}");
}
