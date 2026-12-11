//! The last exchanges of a Hermes Agent session, read from its database the moment a Thread is asked to go back to it, so that the Thread shows what was said at once and not when Hermes, a Python
//! program, has started and told the whole session itself (its `session/load` replays every message before it answers).
//!
//! Hermes keeps no session file: its sessions are rows of `state.db`, a SQLite file in its folder, and what was said in one is the rows of the table `messages` that carry its id: `role` (`user`,
//! `assistant` or `tool`), `content` (the words), `timestamp` (Unix seconds, a real number) and `id` (the ids rise in the order the rows were written). Hermes's own developer guide gives the table, and a
//! database that the real agent made in a scratch home on 2026-12-08 has the columns that the query names (the tests lay down that shape and never a person's conversation). Since 1.0.0 the table also says
//! `active` (0 for a row that is no longer in the model's context: a refused ask, a generation that a compaction replaced) and `_compressed_summary` (1 for the summary that a compaction wrote in the place
//! of the turns it took away); neither is something that was said, so the queries leave them out, and a database that was made before has neither column, which is what the last query is for. A 1.0.0 that
//! also keeps the notes of how a row is shown (`display_metadata`) says in them which rows it keeps for the model alone (`model_only`: what a micro-compaction merged), and the replay that takes the place of this
//! preview does not show those, so the first query leaves them out too (`Shape`). The same replay shows the rows that a compaction took out of the model's context, in their place (`compacted`), which this
//! preview does not: for a session in which fewer exchanges than the preview holds follow its last compaction the oldest rows differ for the moment that the preview stands, and are the replay's afterwards.
//! Content that is more than words (a message that had a picture with it) is stored behind a NUL and a `json:` mark and is not read here: a preview shows words only, as it does for every other agent
//! (`sessions::tail`).
//!
//! One query by `sqlite3`, read-only (`session_picks_read::sqlite_json`), within `WITHIN`. A database of a shape that was not seen, a `sqlite3` that is not here (Windows) and a session that is not in
//! the database find nothing, and the Thread shows what it showed before; where there is no database, or no `sqlite3`, `can_read` says so and the card reads nothing at all.

use super::session_picks_read::{has_sqlite3, is_safe_id, sqlite_json};
use crate::chat::PreviewRow;
use crate::sessions::tail::last_of;
use serde_json::Value;
use std::path::Path;
use std::time::{Duration, Instant};

/// The reading, all told (`sqlite3` starting, the query or both of them, the answer), is given this long. The preview is shown the moment it is read, and a longer wait is a longer empty Thread: a reading
/// that is not done in time finds nothing, and the Thread shows what it showed before.
pub(crate) const WITHIN: Duration = Duration::from_millis(200);

/// What is left of `WITHIN` is no use to a second try below this.
const LEAST_LEFT: Duration = Duration::from_millis(25);

/// How many rows of the session are read at the most, the newest of them: a turn that an agent made in hundreds of steps is not read from its first word, and the answer stays small.
const MOST_ROWS: usize = 400;

/// How many characters of one row's words are read: a row of a preview is cut at six thousand (`tail::last_of`), and a message of a hundred kilobytes is not carried through a pipe to be cut.
const MOST_CHARS: usize = 8_000;

/// Whether there is a database to read here: the program that reads it is on this computer and Hermes Agent has made its database in its folder. Where either is not so (Windows has no `sqlite3`; a
/// computer where Hermes never ran has no database) the card reads nothing at all, and a Thread that goes back to a session has no read to wait for.
pub(crate) fn can_read() -> bool {
    has_sqlite3() && super::session_picks_newer::hermes_db().is_some()
}

/// The last `exchanges` exchanges of the session `session` in the database of this computer: none (an empty list, and no error) where there is no database, no `sqlite3`, the session is not in it, the
/// database has a shape that was not seen, or nothing is said in the session.
pub(crate) fn rows(session: &str, exchanges: usize) -> Vec<PreviewRow> {
    super::session_picks_newer::hermes_db().map(|db| rows_in(&db, session, exchanges)).unwrap_or_default()
}

/// The same for a database that is given.
pub(crate) fn rows_in(db: &Path, session: &str, exchanges: usize) -> Vec<PreviewRow> {
    if exchanges == 0 || !is_safe_id(session) || !db.is_file() {
        return Vec::new();
    }
    let started = Instant::now();
    // The query for a database of the newest shape first. One made before lacks a column that it names, `sqlite3` refuses the query for it, and it is asked again of the shape before with what is left of the time.
    for shape in [Shape::Shown, Shape::Active, Shape::Plain] {
        let Some(left) = WITHIN.checked_sub(started.elapsed()).filter(|left| *left >= LEAST_LEFT) else { break };
        if let Some(answer) = sqlite_json(db, &query(session, exchanges, shape), left) {
            return rows_of(&answer, exchanges);
        }
    }
    Vec::new()
}

/// How much of the table's shape a query leans on, from what Hermes Agent writes now to what it wrote first: `rows_in` asks them in this order and takes the first that the database answers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Shape {
    /// The shape of 1.0.0 with the notes of how a row is shown: a row that Hermes keeps for the model alone (`model_only` in its `display_metadata`, the same test as its own replay's) is left out.
    Shown,
    /// The shape of 1.0.0 without those notes: `active` and `_compressed_summary`.
    Active,
    /// A database that was made before: no column that says what a row is.
    Plain,
}

/// The test of Hermes's own replay for a row that is for the model alone: the same words as its query, so that a row is left out here exactly where the replay leaves it out. A note that is no JSON, or says nothing of
/// `model_only`, is a row that is shown.
const NOT_FOR_THE_MODEL_ALONE: &str = "coalesce(json_extract(case when json_valid(display_metadata) then display_metadata else json_object() end, '$.model_only'), 0) = 0";

/// The query: the rows of the session that are words, from the `exchanges`-th message of the person from the end, newest first (so that the cut of `MOST_ROWS` keeps the end), each with its role, its words and
/// when it was written (milliseconds). The session's id goes between quotes as it stands, and `is_safe_id` has said it has nothing in it that could end them. `length` of a text counts the characters before its
/// first NUL, so content behind the NUL of the mark of structured content is as long as an empty one and none are: only words are left.
pub(crate) fn query(session: &str, exchanges: usize, shape: Shape) -> String {
    let said = match shape {
        Shape::Shown => format!("role in ('user', 'assistant') and length(content) > 0 and active = 1 and _compressed_summary = 0 and {NOT_FOR_THE_MODEL_ALONE}"),
        Shape::Active => "role in ('user', 'assistant') and length(content) > 0 and active = 1 and _compressed_summary = 0".to_string(),
        Shape::Plain => "role in ('user', 'assistant') and length(content) > 0".to_string(),
    };
    format!(
        "select role, substr(content, 1, {MOST_CHARS}) as text, cast(timestamp * 1000 as integer) as at from messages where session_id = '{session}' and {said} \
         and id >= coalesce((select min(id) from (select id from messages where session_id = '{session}' and role = 'user' and {said} order by id desc limit {exchanges})), 0) \
         order by id desc limit {MOST_ROWS}"
    )
}

/// The rows that `sqlite3`'s JSON answer to `query` says, the oldest first and cut as every preview is (`tail::last_of`): what the person asked and what the agent said to it. A row of another role, with
/// no words or with only blanks is let go of, and an answer that is not the JSON list that was asked for says nothing (a session with no rows is answered with nothing at all).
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
        rows.push(PreviewRow { user, text: text.to_string(), at: row.get("at").and_then(Value::as_u64).filter(|at| *at > 0) });
    }
    last_of(rows, exchanges)
}

#[cfg(test)]
#[path = "hermes_tail_tests.rs"]
mod tests;
