//! The database that a Hermes Agent would have kept of a recording's session, for the second start of the recording.
//!
//! A real Hermes Agent that loads a session again tells a write or a patch by the words of its end and none of the text (`vendors::hermes_written`), and its own database `state.db` keeps the arguments that the
//! model gave the tool. A recording is the lines of the wire and has no database, so a second start of Hermes could never show what the first one did. The database is made here from the two starts: for each write or
//! patch that the first start was asked to approve, the tool and the arguments of its question (`rawInput`, as the real wire has them), kept under the id that the second start tells the call by, in the shape that a
//! real 1.0.0 was SEEN to keep them (`vendors/hermes_written_tests.rs`). It is put in a home of its own for the length of one case, which the card finds where it finds Hermes' own (`HERMES_HOME`).

use super::*;
use crate::sessions::opencode_fixture::sqlite;
use crate::vendors::forced_effort::{EnvPin, pin_environment_in_test};
use crate::vendors::session_picks_fixture::place;
use serde_json::{Value, json};

/// The tool and the arguments of each write or patch that the first start asked to approve, in the order it asked.
fn asked(first: &[Step]) -> Vec<(String, Value)> {
    let mut asked = Vec::new();
    for step in first {
        let Step::Agent(line) = step else { continue };
        if line["method"].as_str() != Some("session/request_permission") {
            continue;
        }
        let input = &line["params"]["toolCall"]["rawInput"];
        let (Some(tool), arguments) = (input["tool"].as_str(), &input["arguments"]) else { continue };
        if matches!(tool, "write_file" | "patch") && arguments.is_object() {
            asked.push((tool.to_string(), arguments.clone()));
        }
    }
    asked
}

/// The ids that the second start tells the calls of an edit by, in the order it tells them.
fn edit_ids(second: &[Step]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for step in second {
        let Step::Agent(line) = step else { continue };
        let update = &line["params"]["update"];
        if update["sessionUpdate"].as_str() == Some("tool_call")
            && update["kind"].as_str() == Some("edit")
            && let Some(id) = update["toolCallId"].as_str()
        {
            ids.push(id.to_string());
        }
    }
    ids
}

/// Whether the recording asked to approve a write or a patch, whose text a second start can only read from the agent's own database.
pub(super) fn needs_a_database(first: &[Step]) -> bool {
    !asked(first).is_empty()
}

/// The home of Hermes with the database of the recording's session in it, pinned for the length of the case: `None` for a recording that has no write or patch to keep, and where there is no `sqlite3` to make it.
pub(super) fn state_home(first: &[Step], second: &[Step], session: &str) -> Option<(std::path::PathBuf, EnvPin)> {
    let calls: Vec<Value> = asked(first)
        .into_iter()
        .zip(edit_ids(second))
        .map(|((tool, arguments), id)| json!({"id": id, "call_id": id, "type": "function", "function": {"name": tool, "arguments": arguments.to_string()}}))
        .collect();
    if calls.is_empty() {
        return None;
    }
    let dir = place("hermes-state-of-a-recording");
    let sql = format!(
        "create table messages (id integer primary key autoincrement, session_id text not null, role text not null, content text, tool_call_id text, tool_calls text, tool_name text, \
         timestamp real not null, active integer not null default 1);\n\
         insert into messages (session_id, role, content, tool_calls, timestamp) values ('{session}', 'assistant', '', '{}', 1.5);\n",
        json!(calls).to_string().replace('\'', "''")
    );
    sqlite(&dir.join("state.db"), &sql)?;
    let home = dir.to_string_lossy().to_string();
    let pinned = pin_environment_in_test(&[("HERMES_HOME", home.as_str())]);
    Some((dir, pinned))
}
