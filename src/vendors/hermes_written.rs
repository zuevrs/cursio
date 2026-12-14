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
//! there, a `sqlite3` that is not (Windows), a call that the database does not know, a text that is more than a Thread should carry and a shape that was not seen leave the row as the agent told it. Where the row stays so for
//! the want of the program or of the database, which a person can do nothing about from the row, the Thread says that once, in one note, when the session is up (`record_missing`).

use super::session_picks_read::{has_sqlite3, is_safe_id, sqlite_json};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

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

/// How long it is kept that `sqlite3` and the database were both found here. A loaded session tells the end of every write it made, and an end that stays bare although both are here (a call that the database does not
/// hold, or one past `MOST_READS`) asks the computer again each time: a walk of every folder of the PATH for `sqlite3` (about 8 ms on a Windows PC with 16 folders, and as long as a share that is gone holds a folder
/// for) and a look for the database. Only this answer is kept, for any other gives its words once for the session and ends the asking there; a computer that gets either is seen at the next ask after this time.
const BOTH_HERE_FOR: Duration = Duration::from_secs(30);

/// When `sqlite3` and the database were last found here together (`here_by`).
static BOTH_FOUND: Mutex<Option<Instant>> = Mutex::new(None);

/// What `ask` finds this computer to have, `sqlite3` and the database, except where both were found within `BOTH_HERE_FOR` before `now`: that is said again, and `ask` is not run. The lock is not held while `ask`
/// runs, which may take as long as a folder that does not answer holds it.
fn here_by(found: &Mutex<Option<Instant>>, now: Instant, ask: impl FnOnce() -> (bool, bool)) -> (bool, bool) {
    let kept = found.lock().ok().and_then(|found| *found);
    if kept.is_some_and(|at| now.saturating_duration_since(at) < BOTH_HERE_FOR) {
        return (true, true);
    }
    let here = ask();
    if let Ok(mut found) = found.lock() {
        *found = (here == (true, true)).then_some(now);
    }
    here
}

/// The words that a Thread says once for the writes and the patches of a loaded session that stay a file's name and no lines (`VendorAcpQuirks::replayed_record_missing`), where this computer cannot read the database
/// that holds what they put in: none for an update that is no such end, and none where the program that reads it and the database are both here (a row that is bare then is bare for another reason: a call that the
/// database does not hold, a count of reads that is used up). Whether either is here is asked of the computer (`here_by`).
pub(crate) fn record_missing(update: &Value) -> Option<&'static str> {
    // The computer is asked only for the end of a write: a loaded session tells the end of every call it made, and each ask walks the folders of the PATH for `sqlite3`.
    if !is_the_bare_end_of_a_write(update) {
        return None;
    }
    #[cfg(test)]
    {
        if let Some((sqlite3, database)) = HERE_IN_TEST.with(std::cell::Cell::get) {
            ASKED_IN_TEST.with(|asked| asked.set(asked.get() + 1));
            return record_missing_where(update, sqlite3, database);
        }
    }
    let (sqlite3, database) = here_by(&BOTH_FOUND, Instant::now(), || (has_sqlite3(), super::session_picks_newer::hermes_db().is_some()));
    record_missing_where(update, sqlite3, database)
}

/// `record_missing` for a computer that has `sqlite3` or has none, and has Hermes's database or has none.
pub(crate) fn record_missing_where(update: &Value, sqlite3: bool, database: bool) -> Option<&'static str> {
    if !is_the_bare_end_of_a_write(update) {
        return None;
    }
    if !sqlite3 {
        Some(tr_const!("The writes and patches of this session show only the names of their files: Hermes keeps what they put in a database, and reading it takes sqlite3, which this computer does not have"))
    } else if !database {
        Some(tr_const!("The writes and patches of this session show only the names of their files: Cursio did not find the database in which Hermes keeps what they put in"))
    } else {
        None
    }
}

#[cfg(test)]
thread_local! {
    /// What a test says this computer has, for `record_missing`: whether `sqlite3` is here and whether Hermes's database is. None is to ask the computer.
    static HERE_IN_TEST: std::cell::Cell<Option<(bool, bool)>> = const { std::cell::Cell::new(None) };
    /// How many times `record_missing` has asked what this computer has while a test said it (`HereInTest::asked`): a run that is not a test walks the PATH for `sqlite3` and looks for the database each time, but for the `BOTH_HERE_FOR` that follows a finding of both (`here_by`).
    static ASKED_IN_TEST: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// For a test: until this is dropped `record_missing` takes the computer to have `sqlite3` (or none) and Hermes's database (or none), whatever it has. It holds for the thread of the test and for no other, and
/// what it was before is back when it is dropped, so that one may stand inside another.
#[cfg(test)]
#[must_use = "what a test says the computer has holds until this is dropped"]
pub(crate) struct HereInTest {
    before: Option<(bool, bool)>,
    asked_before: usize,
}

#[cfg(test)]
impl HereInTest {
    pub(crate) fn has(sqlite3: bool, database: bool) -> HereInTest {
        HereInTest { before: HERE_IN_TEST.with(|here| here.replace(Some((sqlite3, database)))), asked_before: ASKED_IN_TEST.with(std::cell::Cell::get) }
    }

    /// How many times the card has asked what the computer has since this was made: each ask is a walk of every folder of the PATH for `sqlite3` and a look for the database on a computer that is not a test's.
    pub(crate) fn asked(&self) -> usize {
        ASKED_IN_TEST.with(std::cell::Cell::get) - self.asked_before
    }
}

#[cfg(test)]
impl Drop for HereInTest {
    fn drop(&mut self) {
        HERE_IN_TEST.with(|here| here.set(self.before));
    }
}

#[cfg(test)]
#[path = "hermes_written_tests.rs"]
mod tests;
