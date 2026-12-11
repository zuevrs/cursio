//! What a Hermes Agent session that is loaded again says of a write, and what its own database adds to it.
//!
//! When a session is loaded (`session/load`) Hermes Agent tells its calls again, and for a write it tells the words of the call's end (`✅ write_file completed for `notes.txt``, with the file's place) and none of the
//! text that was written: that was shown while the Thread was live, as the question the person was asked (`Approve edit`, with its diff), and a replay asks nothing. The row that is loaded is then a file's name with no
//! lines in it. The text is not lost. Hermes keeps the messages of a session as rows of `state.db` (`hermes_tail`), and the row of the model's call holds the arguments it gave the tool (`write_file`: `path` and
//! `content`, SEEN in a real session of 2026-12-11, and the row of its result names the same id), so the card reads the arguments of the call by its id, and the Thread draws `content` as the lines that the write
//! put in. The old text of a file that was written over is not kept, so a write over a file shows the new text only.
//!
//! One query by `sqlite3`, read-only (`session_picks_read::sqlite_json`) and given `WITHIN`, for each write of a session that is told again, and at most `MOST_READS` of them for one session. A database that is not
//! there, a `sqlite3` that is not (Windows), a call that the database does not know, a write whose text is more than a Thread should carry and a shape that was not seen leave the row as the agent told it.

use super::session_picks_read::{is_safe_id, sqlite_json};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

/// One reading is given this long, all told. A session is loaded while a person waits for it, and a write whose reading is late is left as the agent told it.
const WITHIN: Duration = Duration::from_millis(1_500);

/// The most that a written text may be for the row to carry it. A larger one is not carried through a pipe to be drawn (what a person reads of a file of that size is its name and its size), and its row stays as it was.
const MOST_WRITTEN: usize = 1 << 20;

/// The most that the arguments of the call may be, as the database keeps them (the text is written between quotes there, so a little more than the text): the query leaves a call with more than this unread.
const MOST_ARGUMENTS: usize = 3 << 20;

/// How many writes of one session are read as it is loaded: a session of hundreds of writes is not read to the end of them one program start after another, and the rows after these are as the agent told them.
const MOST_READS: usize = 60;

/// What is counted of the reads of a session: the session, and how many writes of it were asked for.
struct Reads {
    session: String,
    count: usize,
}

impl Reads {
    const fn new() -> Reads {
        Reads { session: String::new(), count: 0 }
    }

    /// Whether one more write of `session` may be read: the count begins again for a session that is not the one before.
    fn allow(&mut self, session: &str) -> bool {
        if self.session != session {
            *self = Reads { session: session.to_string(), count: 0 };
        }
        self.count += 1;
        self.count <= MOST_READS
    }
}

static READS: Mutex<Reads> = Mutex::new(Reads::new());

fn may_read_more(session: &str) -> bool {
    READS.lock().is_ok_and(|mut reads| reads.allow(session))
}

/// The query for the arguments of the call `call` of `session`, when that call is a write. The message that holds the call lists the calls of the turn as JSON; a message whose list is not JSON is read as an
/// empty one, and a call is found by the id that the agent's protocol uses for it (`id`, and `call_id` where the model's API names it so).
pub(crate) fn query(session: &str, call: &str) -> String {
    format!(
        "select json_extract(call.value, '$.function.arguments') as arguments \
         from messages, json_each(case when json_valid(messages.tool_calls) then messages.tool_calls else '[]' end) as call \
         where messages.session_id = '{session}' and messages.role = 'assistant' \
         and (json_extract(call.value, '$.id') = '{call}' or json_extract(call.value, '$.call_id') = '{call}') \
         and json_extract(call.value, '$.function.name') = 'write_file' \
         and length(json_extract(call.value, '$.function.arguments')) <= {MOST_ARGUMENTS} \
         limit 1"
    )
}

/// The file and the text that the answer of `sqlite3` to `query` says the write handed over: none for an answer that has no row, for arguments that are no JSON object, for a call with no place or no text, and for a
/// text that is more than `MOST_WRITTEN`.
pub(crate) fn written_of(answer: &[u8]) -> Option<(String, String)> {
    let rows: Vec<Value> = serde_json::from_slice(answer).ok()?;
    let arguments = rows.first()?.get("arguments")?;
    // The arguments are the JSON text that the model gave the tool; where an agent keeps them as the object itself, that is read too.
    let arguments: Value = match arguments {
        Value::String(text) => serde_json::from_str(text).ok()?,
        other => other.clone(),
    };
    let path = arguments.get("path").and_then(Value::as_str).filter(|path| !path.is_empty())?;
    let content = arguments.get("content").and_then(Value::as_str).filter(|content| !content.is_empty() && content.len() <= MOST_WRITTEN)?;
    Some((path.to_string(), content.to_string()))
}

/// What the database `db` keeps of the write `call` of `session`: the file as the model named it, and the text that it was given to write.
pub(crate) fn written_in(db: &Path, session: &str, call: &str) -> Option<(String, String)> {
    if !is_safe_id(session) || !is_safe_id(call) || !db.is_file() {
        return None;
    }
    written_of(&sqlite_json(db, &query(session, call), WITHIN)?)
}

/// Whether `update` is the end of a write that went well and that holds no change of its own: a call of the kind `edit` that completed, whose content has words and no `diff`.
fn is_the_bare_end_of_a_write(update: &Value) -> bool {
    let word = |key: &str| update.get(key).and_then(Value::as_str);
    let holds_a_diff = update.get("content").and_then(Value::as_array).is_some_and(|blocks| blocks.iter().any(|block| block.get("type").and_then(Value::as_str) == Some("diff")));
    word("sessionUpdate") == Some("tool_call_update") && word("status") == Some("completed") && word("kind") == Some("edit") && !holds_a_diff
}

/// The update with the change put into its content as the `diff` that the question of a live write holds (the file, and the new text with no old text, so that every line of it is a line that was put in).
pub(crate) fn with_change(update: &Value, path: &str, content: &str) -> Value {
    let mut told = update.clone();
    let mut blocks = told.get("content").and_then(Value::as_array).cloned().unwrap_or_default();
    blocks.push(json!({"type": "diff", "path": path, "newText": content}));
    told["content"] = Value::Array(blocks);
    told
}

/// The end of a write as `session/load` told it, with the change that the database of this computer keeps for it (`VendorAcpQuirks::replayed_change`): none for anything that is not the bare end of a write, where
/// the reading is over its count, and where the database knows no such write.
pub(crate) fn told_again(session: &str, update: &Value) -> Option<Value> {
    if !is_the_bare_end_of_a_write(update) {
        return None;
    }
    let call = update.get("toolCallId").and_then(Value::as_str)?;
    if !is_safe_id(call) || !may_read_more(session) {
        return None;
    }
    let db = super::session_picks_newer::hermes_db()?;
    let (path, content) = written_in(&db, session, call)?;
    Some(with_change(update, &path, &content))
}

#[cfg(test)]
#[path = "hermes_written_tests.rs"]
mod tests;
