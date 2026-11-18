//! The last exchanges of an OpenCode session, read from its database the moment a Thread is asked to go back to it, so that the Thread shows what a person did on the agent's own screen at
//! once, and not six seconds later when the agent has started and replayed the session (the trip of 2026-11-18: the Thread showed only its old words while OpenCode's `initialize` took 3.6 s and its
//! `session/load` 2.8 s, and what the person had written and been answered on the screen came in one swap at the end).
//!
//! OpenCode keeps no session file: its sessions are rows of `opencode.db`, a SQLite file in its data folder. `message` holds one JSON object for each message (`role`: `user` or `assistant`), and `part`
//! the pieces of each (`type`: `text`, `reasoning`, `tool`, `step-start`, `step-finish`, `file` ...); the same two tables and the same shape of a `text` part were read, with OpenCode 1.19.5, in a database that
//! the real agent made in a scratch home (the tests lay down that shape and never a person's conversation). Only the `text` parts are said, as for the other agents (`sessions::tail`): the words of the
//! person and of the agent, no tool call and no output of one, no thought, no picture. A part that OpenCode marks `synthetic` or `ignored` is text that it adds for the model (what a file that was
//! read looked like, a note): nobody said it, and the replay does not show it as a message of the person.
//!
//! One query by `sqlite3`, read-only (`session_picks_read::sqlite_json`), within `WITHIN`. The reading is gated by its own shape: the query names the tables and the columns it needs and uses SQLite's
//! JSON functions, so a database that has other ones (a version of OpenCode that was not seen) or a `sqlite3` that has none refuses it, nothing is found, and the Thread shows what it showed before.
//! A computer with no `sqlite3` (Windows), or on which OpenCode has made no database, is told by `can_read`, and the card then reads nothing at all.

use super::tail::last_of;
use crate::chat::PreviewRow;
use crate::vendors::session_picks_read::{has_sqlite3, is_safe_id, opencode_db, sqlite_json};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

/// The reading, all told (`sqlite3` starting, the query, the answer), is given this long. The preview is shown the moment it is read, and a longer wait is a longer empty Thread: a reading that is not
/// done in time finds nothing, and the Thread shows what it showed before.
pub(crate) const WITHIN: Duration = Duration::from_millis(150);

/// How many text parts of the session are read at the most, the newest of them: a turn that an agent made in hundreds of steps is not read from its first word, and the answer stays small.
const MOST_PARTS: usize = 600;

/// Whether there is a database to read here: the program that reads it is on this computer and OpenCode has made its database in the person's data folder. Where either is not so (Windows has
/// no `sqlite3`; a computer where OpenCode never ran has no database) the card reads nothing at all, and a Thread that goes back to a session has no read to wait for: it shows at its first
/// frame what it showed before.
pub fn can_read() -> bool {
    has_sqlite3() && opencode_db().is_some()
}

/// The last `exchanges` exchanges of the session `session` in the database of this computer: none (an empty list, and no error) where there is no database, no `sqlite3`, the session is not in it, the
/// database has a shape that was not seen, or nothing is said in the session.
pub fn rows(session: &str, exchanges: usize) -> Vec<PreviewRow> {
    opencode_db().map(|db| rows_in(&db, session, exchanges)).unwrap_or_default()
}

/// The same for a database that is given.
pub(crate) fn rows_in(db: &Path, session: &str, exchanges: usize) -> Vec<PreviewRow> {
    if exchanges == 0 || !is_safe_id(session) || !db.is_file() {
        return Vec::new();
    }
    sqlite_json(db, &query(session, exchanges), WITHIN).map(|answer| rows_of(&answer, exchanges)).unwrap_or_default()
}

/// The query: the text parts of the messages from the `exchanges`-th user message from the end, newest first (so that the cut of `MOST_PARTS` keeps the end), each with the role of its message, its text,
/// the two flags of an added text, and when it was made (milliseconds). The session's id goes between quotes as it stands, and `is_safe_id` has said it has nothing in it that could end them. A part's
/// JSON is looked into only where it says `"type":"text"` somewhere: the output of a tool is long, and most parts are not words.
fn query(session: &str, exchanges: usize) -> String {
    format!(
        "select json_extract(m.data, '$.role') as role, json_extract(p.data, '$.text') as text, json_extract(p.data, '$.synthetic') as synthetic, \
         json_extract(p.data, '$.ignored') as ignored, p.time_created as at \
         from message m join part p on p.message_id = m.id \
         where m.session_id = '{session}' \
         and m.time_created >= coalesce((select min(t) from (select time_created as t from message where session_id = '{session}' \
         and json_extract(data, '$.role') = 'user' order by time_created desc, id desc limit {exchanges})), 0) \
         and p.data like '%\"type\":\"text\"%' and json_extract(p.data, '$.type') = 'text' \
         order by m.time_created desc, m.id desc, p.id desc limit {MOST_PARTS}"
    )
}

/// The rows that `sqlite3`'s JSON answer to `query` says, the oldest first and cut as every preview is (`tail::last_of`): what the person asked and what the agent said to it. A row of another
/// role, with no text, with only blanks, or flagged as added is let go of, and an answer that is not the JSON list that was asked for says nothing.
pub(crate) fn rows_of(answer: &[u8], exchanges: usize) -> Vec<PreviewRow> {
    let Ok(found) = serde_json::from_slice::<Vec<Value>>(answer) else { return Vec::new() };
    let flagged = |row: &Value, key: &str| matches!(row.get(key), Some(Value::Bool(true))) || row.get(key).and_then(Value::as_i64).is_some_and(|flag| flag != 0);
    let mut rows = Vec::new();
    // The answer is the newest first; the preview is the oldest first.
    for row in found.iter().rev() {
        let user = match row.get("role").and_then(Value::as_str) {
            Some("user") => true,
            Some("assistant") => false,
            _ => continue,
        };
        let Some(text) = row.get("text").and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty()) else { continue };
        if flagged(row, "synthetic") || flagged(row, "ignored") {
            continue;
        }
        rows.push(PreviewRow { user, text: text.to_string(), at: row.get("at").and_then(Value::as_u64).filter(|at| *at > 0) });
    }
    last_of(rows, exchanges)
}

#[cfg(test)]
#[path = "opencode_tail_tests.rs"]
mod tests;
