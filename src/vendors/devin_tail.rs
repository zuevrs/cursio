//! The last exchanges of a Devin session, read from its database the moment a Thread is asked to go back to it, so that the Thread shows what was said at once and not when Devin has started and told
//! the session itself.
//!
//! Devin keeps its sessions in one SQLite file, `~/.local/share/devin/cli/sessions.db` (`session_picks_newer::DEVIN_DB`), and what was said in one is the rows of `message_nodes` that carry its id (SEEN on
//! the real program on 2026-12-11 and in a copy of a person's own database, the columns and the kinds of the rows only): `node_id` and `parent_node_id` make a TREE of messages, because a person may go back
//! and say something else, and the branch that the session is on is the chain from the node that `sessions.main_chain_id` names up to the root; `chat_message` is the message as JSON text (`role`, `content`,
//! `metadata`), and `created_at` is Unix seconds. What the program itself puts into its own search of a session is the words of the agent (`role` `assistant`, a `content` that is text) and of the person (`role`
//! `user` with `metadata.is_user_input` of 1): the triggers on `message_nodes` say so, and so does this reader. A tool's answer, a step that only called a tool and a message that the program wrote for
//! the model are none of them.
//!
//! One query by `sqlite3`, read-only (`session_picks_read::sqlite_json`), within `WITHIN`. A database of a shape that was not seen, a `sqlite3` that is not here (Windows, where the place of the database is
//! not known either) and a session that is not in the database find nothing, and the Thread shows what it showed before; where there is no database, or no `sqlite3`, `can_read` says so and the card reads nothing.

use super::session_picks_read::{has_sqlite3, is_safe_id, sqlite_json};
use crate::chat::PreviewRow;
use crate::sessions::tail::last_of;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The reading, all told (`sqlite3` starting, the query, the answer), is given this long. The preview is shown the moment it is read, and a longer wait is a longer empty Thread: a reading that is not done
/// in time finds nothing, and the Thread shows what it showed before.
pub(crate) const WITHIN: Duration = Duration::from_millis(300);

/// How many rows of the session are read at the most, the newest of them: a turn that an agent made in hundreds of steps is not read from its first word, and the answer stays small.
const MOST_ROWS: usize = 400;

/// How many characters of one row's words are read: a row of a preview is cut at six thousand (`tail::last_of`), and a message of a hundred kilobytes is not carried through a pipe to be cut.
const MOST_CHARS: usize = 8_000;

/// How many messages up the chain from the end of the session are looked at: a person's session is some hundreds of messages, and a chain of more is not walked to its root.
const MOST_DEPTH: usize = 5_000;

/// Devin's database, where the program keeps it on this computer: none where the file is not there, and none on Windows, where it is not known where Devin keeps it.
fn database() -> Option<PathBuf> {
    if cfg!(windows) {
        return None;
    }
    crate::procinfo::home().map(|home| crate::os_paths::below(&home, super::session_picks_newer::DEVIN_DB)).filter(|db| db.is_file())
}

/// Whether there is a database to read here: the program that reads it is on this computer and Devin has made its database in the person's home. Where either is not so the card reads nothing at all, and a
/// Thread that goes back to a session has no read to wait for.
pub(crate) fn can_read() -> bool {
    has_sqlite3() && database().is_some()
}

/// The last `exchanges` exchanges of the session `session` in the database of this computer: none (an empty list, and no error) where there is no database, no `sqlite3`, the session is not in it, the
/// database has a shape that was not seen, or nothing is said in the session.
pub(crate) fn rows(session: &str, exchanges: usize) -> Vec<PreviewRow> {
    database().map(|db| rows_in(&db, session, exchanges)).unwrap_or_default()
}

/// The same for a database that is given.
pub(crate) fn rows_in(db: &Path, session: &str, exchanges: usize) -> Vec<PreviewRow> {
    if exchanges == 0 || !is_safe_id(session) || !db.is_file() {
        return Vec::new();
    }
    sqlite_json(db, &query(session, exchanges), WITHIN).map(|answer| rows_of(&answer, exchanges)).unwrap_or_default()
}

/// The query: the messages of the session's own chain (from the node that `main_chain_id` names, or the newest node where it names none that is there, up to the root) that are words, from the `exchanges`-th
/// message of the person from the end, newest first (so that the cut of `MOST_ROWS` keeps the end), each with its role, its words and when it was written. The session's id goes between quotes as it stands,
/// and `is_safe_id` has said it has nothing in it that could end them. A row whose `chat_message` is not JSON is none, and so is one whose `content` is not text (a list of parts is not words).
pub(crate) fn query(session: &str, exchanges: usize) -> String {
    format!(
        "with recursive chain(node, parent, depth) as (\
           select node_id, parent_node_id, 0 from message_nodes where session_id = '{session}' and node_id = coalesce(\
             (select s.main_chain_id from sessions s join message_nodes n on n.session_id = s.id and n.node_id = s.main_chain_id where s.id = '{session}'), \
             (select max(node_id) from message_nodes where session_id = '{session}')) \
           union all \
           select m.node_id, m.parent_node_id, c.depth + 1 from chain c join message_nodes m on m.session_id = '{session}' and m.node_id = c.parent where c.depth < {MOST_DEPTH}\
         ), said as (\
           select c.depth as depth, json_extract(m.chat_message, '$.role') as role, substr(json_extract(m.chat_message, '$.content'), 1, {MOST_CHARS}) as text, m.created_at as at \
             from chain c join message_nodes m on m.session_id = '{session}' and m.node_id = c.node \
            where case when json_valid(m.chat_message) then \
                  json_type(m.chat_message, '$.content') = 'text' and length(json_extract(m.chat_message, '$.content')) > 0 \
                  and (json_extract(m.chat_message, '$.role') = 'assistant' \
                       or (json_extract(m.chat_message, '$.role') = 'user' and json_extract(m.chat_message, '$.metadata.is_user_input') = 1)) \
                  else 0 end\
         ) \
         select role, text, at from said \
          where depth <= coalesce((select max(depth) from (select depth from said where role = 'user' order by depth limit {exchanges})), 1000000) \
          order by depth limit {MOST_ROWS}"
    )
}

/// The rows that `sqlite3`'s JSON answer to `query` says, the oldest first and cut as every preview is (`tail::last_of`): what the person asked and what the agent said to it, with the time that each was
/// written at in milliseconds. A row of another role, with no words or with only blanks is let go of, and an answer that is not the JSON list that was asked for says nothing (a session with no rows is
/// answered with nothing at all).
pub(crate) fn rows_of(answer: &[u8], exchanges: usize) -> Vec<PreviewRow> {
    let Ok(found) = serde_json::from_slice::<Vec<Value>>(answer) else { return Vec::new() };
    let mut rows = Vec::new();
    // The answer is the newest first; the preview is the oldest first.
    for row in found.iter().rev() {
        let user = match row.get("role").and_then(Value::as_str) {
            Some("user") => true,
            Some("assistant") => false,
            _ => continue,
        };
        let Some(text) = row.get("text").and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty()) else { continue };
        // The unit of the time was not written down: the size of the number says it (`session_picks_newer::seconds_of`).
        let at = row.get("at").and_then(Value::as_f64).and_then(super::session_picks_newer::seconds_of).map(|seconds| seconds.saturating_mul(1000));
        rows.push(PreviewRow { user, text: text.to_string(), at });
    }
    last_of(rows, exchanges)
}

#[cfg(test)]
#[path = "devin_tail_tests.rs"]
mod tests;
