//! What a Hermes Agent session that is loaded again says of a write and of a patch, and what its own database adds to it.
//!
//! When a session is loaded (`session/load`) Hermes Agent tells its calls again, and for a write or a patch it tells the words of the call's end (`✅ write_file completed for `notes.txt``, `✅ patch completed for ...`, with the
//! file's place) and none of the text that was put in: that was shown while the Thread was live, as the question the person was asked (`Approve edit`, with its diff), and a replay asks nothing. The row that is loaded is then
//! a file's name with no lines in it. The text is not lost. Hermes keeps the messages of a session as rows of `state.db` (`hermes_tail`), and the row of the model's call holds the arguments it gave the tool, and the row of its
//! result names the same id, so the card reads the arguments of the call by its id and the Thread draws them as the lines that the call put in. SEEN: a `write_file` has `path` and `content` (a real session of 2026-12-11); a
//! `patch` that replaces a text has `path`, `old_string` and `new_string` (a real run of Hermes Agent 1.0.0 of 2026-12-12: `{"new_string":"BETA","old_string":"beta","path":".../notes.txt"}`, in the call whose id is `call_`
//! and 24 hexadecimal digits, the id that the replay tells the call by). The old text of a file that was written over is not kept, so a write over a file shows the new text only; a patch keeps the two strings and no more of the
//! file, so it shows the lines that were taken out and the lines that came in, with none of the lines about them.
//!
//! One query by `sqlite3`, read-only (`session_picks_read::sqlite_json`) and given `WITHIN`, for each write or patch of a session that is told again, and at most `MOST_READS` of them for one session. A database that is not
//! there, a `sqlite3` that is not (Windows), a call that the database does not know, a text that is more than a Thread should carry and a shape that was not seen leave the row as the agent told it.

use super::session_picks_read::{is_safe_id, sqlite_json};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

/// One reading is given this long, all told. A session is loaded while a person waits for it, and a call whose reading is late is left as the agent told it.
const WITHIN: Duration = Duration::from_millis(1_500);

/// The most that a text of a call may be for the row to carry it (the text of a write, the old or the new string of a patch). A larger one is not carried through a pipe to be drawn (what a person reads of a file of that size is its name and its size), and its row stays as it was.
const MOST_WRITTEN: usize = 1 << 20;

/// The most that the arguments of the call may be, as the database keeps them (the text is written between quotes there, so a little more than the text): the query leaves a call with more than this unread.
const MOST_ARGUMENTS: usize = 3 << 20;

/// How many calls of one session are read as it is loaded: a session of hundreds of writes is not read to the end of them one program start after another, and the rows after these are as the agent told them.
const MOST_READS: usize = 60;

/// What is counted of the reads of a session: the session, and how many calls of it were asked for.
struct Reads {
    session: String,
    count: usize,
}

impl Reads {
    const fn new() -> Reads {
        Reads { session: String::new(), count: 0 }
    }

    /// Whether one more call of `session` may be read: the count begins again for a session that is not the one before.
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

/// What a call put into a file, as the database keeps it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Change {
    /// The file as the model named it.
    pub(crate) path: String,
    /// The text that a patch took out (its `old_string`); none for a write, whose old text the database does not keep.
    pub(crate) old: Option<String>,
    /// The text that came in: what a write was given, what a patch put where the old text was (empty where the patch only took text out).
    pub(crate) new: String,
}

/// The query for the name and the arguments of the call `call` of `session`, when that call is a write or a patch. The message that holds the call lists the calls of the turn as JSON; a message whose list is not JSON is read as an
/// empty one, and a call is found by the id that the agent's protocol uses for it (`id`, and `call_id` where the model's API names it so).
pub(crate) fn query(session: &str, call: &str) -> String {
    format!(
        "select json_extract(call.value, '$.function.name') as name, json_extract(call.value, '$.function.arguments') as arguments \
         from messages, json_each(case when json_valid(messages.tool_calls) then messages.tool_calls else '[]' end) as call \
         where messages.session_id = '{session}' and messages.role = 'assistant' \
         and (json_extract(call.value, '$.id') = '{call}' or json_extract(call.value, '$.call_id') = '{call}') \
         and json_extract(call.value, '$.function.name') in ('write_file', 'patch') \
         and length(json_extract(call.value, '$.function.arguments')) <= {MOST_ARGUMENTS} \
         limit 1"
    )
}

/// The change that the answer of `sqlite3` to `query` says the call made: none for an answer that has no row, for a call that is neither a write nor a patch, for arguments that are no JSON object, for a call with no place,
/// a write with no text, a patch with no old text or no new text (an empty new text is a patch that only took text out), and for any text that is more than `MOST_WRITTEN`.
pub(crate) fn written_of(answer: &[u8]) -> Option<Change> {
    let rows: Vec<Value> = serde_json::from_slice(answer).ok()?;
    let row = rows.first()?;
    let arguments = row.get("arguments")?;
    // The arguments are the JSON text that the model gave the tool; where an agent keeps them as the object itself, that is read too.
    let arguments: Value = match arguments {
        Value::String(text) => serde_json::from_str(text).ok()?,
        other => other.clone(),
    };
    let word = |key: &str| arguments.get(key).and_then(Value::as_str).filter(|text| text.len() <= MOST_WRITTEN);
    let path = word("path").filter(|path| !path.is_empty())?.to_string();
    match row.get("name").and_then(Value::as_str)? {
        "write_file" => Some(Change { path, old: None, new: word("content").filter(|content| !content.is_empty())?.to_string() }),
        "patch" => Some(Change { path, old: Some(word("old_string").filter(|old| !old.is_empty())?.to_string()), new: word("new_string")?.to_string() }),
        _ => None,
    }
}

/// What the database `db` keeps of the write or patch `call` of `session`.
pub(crate) fn written_in(db: &Path, session: &str, call: &str) -> Option<Change> {
    if !is_safe_id(session) || !is_safe_id(call) || !db.is_file() {
        return None;
    }
    written_of(&sqlite_json(db, &query(session, call), WITHIN)?)
}

/// Whether `update` is the end of a write or a patch that went well and that holds no change of its own: a call of the kind `edit` that completed, whose content has words and no `diff`.
fn is_the_bare_end_of_a_write(update: &Value) -> bool {
    let word = |key: &str| update.get(key).and_then(Value::as_str);
    let holds_a_diff = update.get("content").and_then(Value::as_array).is_some_and(|blocks| blocks.iter().any(|block| block.get("type").and_then(Value::as_str) == Some("diff")));
    word("sessionUpdate") == Some("tool_call_update") && word("status") == Some("completed") && word("kind") == Some("edit") && !holds_a_diff
}

/// The update with the change put into its content as the `diff` that the question of a live call holds: a write says the file and the new text with no old text, so that every line of it is a line that was put in; a patch
/// says the text it took out as well, so that its lines are the ones that went and the ones that came.
pub(crate) fn with_change(update: &Value, change: &Change) -> Value {
    let mut told = update.clone();
    let mut blocks = told.get("content").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut diff = json!({"type": "diff", "path": change.path, "newText": change.new});
    if let Some(old) = &change.old {
        diff["oldText"] = Value::String(old.clone());
    }
    blocks.push(diff);
    told["content"] = Value::Array(blocks);
    told
}

/// The end of a write or a patch as `session/load` told it, with the change that the database of this computer keeps for it (`VendorAcpQuirks::replayed_change`): none for anything that is not the bare end of such a call,
/// where the reading is over its count, and where the database knows no such call.
pub(crate) fn told_again(session: &str, update: &Value) -> Option<Value> {
    if !is_the_bare_end_of_a_write(update) {
        return None;
    }
    let call = update.get("toolCallId").and_then(Value::as_str)?;
    if !is_safe_id(call) || !may_read_more(session) {
        return None;
    }
    let db = super::session_picks_newer::hermes_db()?;
    let change = written_in(&db, session, call)?;
    Some(with_change(update, &change))
}

#[cfg(test)]
#[path = "hermes_written_tests.rs"]
mod tests;
