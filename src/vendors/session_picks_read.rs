//! The readers of `session_picks`: what an agent's own files say that a person did on its screen since the screen began.
//!
//! Every reader takes a time, `since`, in Unix seconds, and counts only what was written at or after it: what stands in a file from before is what the Thread had, which the pane
//! holds already. A line with no time that reads, or one before `since`, is let go of. Every read is bounded (the end of a file, one query with a time to answer in) and any failure finds
//! nothing, which leaves what the pane held to be asked for as it always was. Nothing is written, and no agent is run.

use super::session_picks::{Found, Look, Pick, Record};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

/// A line that is longer than this is let go of: it is a tool's output or a picture, and no pick.
pub(super) const MOST_LINE: usize = 4 << 20;

/// A file of stored picks that was written in the first seconds after the screen began is the screen starting up (it may write its own last model back), not a person's pick:
/// a pick needs the person's hands, and the screen has not been up that long.
pub(super) const STORED_GRACE: u64 = 5;

/// How long `sqlite3` is given to answer.
pub(super) const ANSWER_WITHIN: Duration = Duration::from_millis(1500);

/// What the agent's files say that the person did on the screen of `look.product` since `look.since`.
pub(super) fn read(record: Record, look: &Look) -> Found {
    let since = look.since.duration_since(UNIX_EPOCH).map_or(0, |after| after.as_secs());
    match record {
        Record::OpenCodeStore => opencode(look, since),
        Record::CursorStore => super::session_picks_cursor::read(look, since),
        Record::DshLog => super::session_picks_dsh::read(look, since),
        Record::DroidSettings => super::session_picks_newer::droid(look, since),
        Record::DevinStore => super::session_picks_newer::devin(look, since),
        Record::GrokSession => super::session_picks_newer::grok(look, since),
        Record::GeminiChats => super::session_picks_newer::gemini(look, since),
        Record::HermesStore => super::session_picks_newer::hermes(look, since),
        lines => {
            let Some(file) = crate::sessions::past_here(look.product, look.cwd, look.session).and_then(|past| past.file) else { return Found::default() };
            let Some((bytes, whole_start)) = crate::sessions::tail::tail_of(&file) else { return Found::default() };
            found_in_lines(lines, &bytes, whole_start, since)
        }
    }
}

/// What the lines of a session file (`bytes`, the end of it; `whole_start` says the first line is whole) say that was done at or after `since`, the newest of each kind winning.
pub(super) fn found_in_lines(record: Record, bytes: &[u8], whole_start: bool, since: u64) -> Found {
    let mut found = Found::default();
    for (at, line) in bytes.split(|byte| *byte == b'\n').enumerate() {
        if (at == 0 && !whole_start) || line.is_empty() || line.len() > MOST_LINE || !mentions(record, line) {
            continue;
        }
        let Ok(value) = serde_json::from_slice::<Value>(line) else { continue };
        let Some(when) = value.get("timestamp").and_then(Value::as_str).and_then(crate::limits::rfc3339).and_then(|seconds| u64::try_from(seconds).ok()) else { continue };
        if when < since {
            continue;
        }
        match record {
            Record::PiLines => pi_line(&value, &mut found),
            Record::ClaudeLines => claude_line(&value, &mut found),
            Record::CodexLines => codex_line(&value, &mut found),
            Record::GeminiChats => gemini_line(&value, &mut found),
            Record::OpenCodeStore | Record::CursorStore | Record::DshLog | Record::DroidSettings | Record::DevinStore | Record::GrokSession | Record::HermesStore => {}
        }
    }
    found
}

/// Whether a line can be one that a reader wants, by words that it must hold: most lines of a transcript are a tool's long output and are not parsed.
fn mentions(record: Record, line: &[u8]) -> bool {
    let has = |word: &str| line.windows(word.len()).any(|window| window == word.as_bytes());
    match record {
        Record::PiLines => has("model_change") || has("thinking_level_change"),
        Record::ClaudeLines => has("\"assistant\"") || has("command-name") || has("permissionMode"),
        Record::CodexLines => has("turn_context") || has("thread_settings_applied"),
        Record::GeminiChats => has("\"gemini\""),
        Record::OpenCodeStore | Record::CursorStore | Record::DshLog | Record::DroidSettings | Record::DevinStore | Record::GrokSession | Record::HermesStore => false,
    }
}

pub(super) fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str).map(str::trim).filter(|word| !word.is_empty())
}

// ---- omp and pi ---------------------------------------------------------------------------------------------------------------------

/// omp's `model_change` names the model as `provider/id` in one word (`model`), pi's in two (`provider`, `modelId`); `thinking_level_change` has the level and, in omp's, what was
/// configured (`auto`), which is what its Thread's chip says. A role other than the default one (omp keeps a model for planning and for small things) is no pick of the Thread.
fn pi_line(line: &Value, found: &mut Found) {
    match line.get("type").and_then(Value::as_str) {
        Some("model_change") => {
            if text(line, "role").is_some_and(|role| role != "default") {
                return;
            }
            let model = text(line, "model").map(str::to_string).or_else(|| Some(format!("{}/{}", text(line, "provider")?, text(line, "modelId")?)));
            if let Some(model) = model {
                found.model = Some(Pick::Is(model));
            }
        }
        Some("thinking_level_change") => {
            if let Some(level) = text(line, "configured").or_else(|| text(line, "thinkingLevel")) {
                found.effort = Some(Pick::Is(level.to_string()));
            }
        }
        _ => {}
    }
}

// ---- Claude Code --------------------------------------------------------------------------------------------------------------------

/// A reply of the agent is a model that it ran (`Pick::Ran`: the adapter's answer reads it from the same record), a prompt's `permissionMode` is the mode it ran in (the same), and
/// `/model WORD` or `/effort WORD` typed on the screen says what the person set (`Pick::Is`; a `/model` that opened the picker has no word, and what it chose is not read).
/// What a sub-agent ran (`isSidechain`) and what a program added (`isMeta`) are not the person's.
fn claude_line(line: &Value, found: &mut Found) {
    if line.get("isSidechain").and_then(Value::as_bool) == Some(true) {
        return;
    }
    match line.get("type").and_then(Value::as_str) {
        Some("assistant") => {
            if let Some(model) = line.pointer("/message/model").and_then(Value::as_str).filter(|model| !model.is_empty() && !model.starts_with('<')) {
                found.model = Some(Pick::Ran(model.to_string()));
            }
        }
        Some("user") => {
            if line.get("isMeta").and_then(Value::as_bool) == Some(true) {
                return;
            }
            if let Some(typed) = typed_command(line) {
                match typed {
                    ("/model", word) => found.model = Some(Pick::Is(word)),
                    ("/effort", word) => found.effort = Some(Pick::Is(word.to_ascii_lowercase())),
                    _ => {}
                }
            }
            if let Some(mode) = text(line, "permissionMode") {
                found.mode = Some(Pick::Ran(mode.to_string()));
            }
        }
        _ => {}
    }
}

/// The command and the one word after it of a user row that Claude Code keeps for a slash command (`<command-name>/model</command-name> ... <command-args>opus</command-args>`):
/// none for any other row and for a command typed with no word.
fn typed_command(line: &Value) -> Option<(&'static str, String)> {
    let content = line.pointer("/message/content")?;
    let said = match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts.iter().filter_map(|part| part.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"),
        _ => return None,
    };
    let name = between(&said, "<command-name>", "</command-name>")?;
    let command = ["/model", "/effort"].into_iter().find(|command| *command == name.trim())?;
    let word = between(&said, "<command-args>", "</command-args>")?.split_whitespace().next()?.to_string();
    Some((command, word))
}

fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let from = text.find(open)? + open.len();
    let to = from + text[from..].find(close)?;
    Some(&text[from..to])
}

// ---- Codex --------------------------------------------------------------------------------------------------------------------------

/// `turn_context` is what a turn ran with (`payload.model`, `payload.effort`), and `thread_settings_applied` what a change took effect as (`thread_settings.model`,
/// `thread_settings.reasoning_effort`), which a `/model` makes at once, with no turn: both are what is in force.
fn codex_line(line: &Value, found: &mut Found) {
    let payload = line.get("payload");
    let (model, effort) = match line.get("type").and_then(Value::as_str) {
        Some("turn_context") => (payload.and_then(|payload| text(payload, "model")), payload.and_then(|payload| text(payload, "effort"))),
        Some("event_msg") if payload.and_then(|payload| text(payload, "type")) == Some("thread_settings_applied") => {
            let settings = payload.and_then(|payload| payload.get("thread_settings"));
            (settings.and_then(|settings| text(settings, "model")), settings.and_then(|settings| text(settings, "reasoning_effort")))
        }
        _ => return,
    };
    if let Some(model) = model {
        found.model = Some(Pick::Is(model.to_string()));
    }
    if let Some(effort) = effort {
        found.effort = Some(Pick::Is(effort.to_string()));
    }
}

// ---- Gemini CLI ---------------------------------------------------------------------------------------------------------------------

/// A `gemini` line of a chat file is a reply, and its `model` is the one that answered: a word that the agent RAN with (`Pick::Ran`), which changes a held pick only where it names another choice of
/// the Thread's own list. The `user` lines, the first `main` line and the `$set` lines that only move `lastUpdated` say no model.
fn gemini_line(line: &Value, found: &mut Found) {
    if line.get("type").and_then(Value::as_str) != Some("gemini") {
        return;
    }
    if let Some(model) = text(line, "model") {
        found.model = Some(Pick::Ran(model.to_string()));
    }
}

// ---- OpenCode -----------------------------------------------------------------------------------------------------------------------

/// What the newest user message of a session says it ran with.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Said {
    /// When it was written, in Unix seconds.
    pub at: u64,
    /// `provider/model`.
    pub model: Option<String>,
    /// The variant (the level of thinking), where the message has one.
    pub variant: Option<String>,
    /// The agent, which the Thread calls its mode (`build`, `plan`).
    pub agent: Option<String>,
}

/// What `model.json` in the state folder says: the model picked last and the variant of each model, and when the file was written (Unix seconds).
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Stored {
    pub at: u64,
    pub model: Option<String>,
    pub variant: Option<String>,
}

/// The folders of OpenCode's data (the database) and state (`model.json`): `XDG_DATA_HOME` and `XDG_STATE_HOME` where they say one, else under the person's home, as the agent finds them.
fn folders() -> Option<(PathBuf, PathBuf)> {
    let below = |variable: &str, otherwise: &str| {
        super::forced_effort::environment(variable)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| crate::procinfo::home().map(|home| crate::os_paths::below(&home, otherwise)))
            .map(|base| base.join("opencode"))
    };
    Some((below("XDG_DATA_HOME", ".local/share")?, below("XDG_STATE_HOME", ".local/state")?))
}

/// What the variable `name` says where the agent is started: the process's own word and, where it has none, the one that the person's login shell exports (`moved_homes`), which a window that was opened
/// from the Dock does not have. An empty word is no word.
fn word_of(name: &str) -> Option<String> {
    super::forced_effort::environment(name)
        .or_else(|| crate::moved_homes::from_the_shell(name).and_then(|way| way.into_string().ok()))
        .filter(|word| !word.is_empty())
}

/// OpenCode's database as the agent finds it, for its data folder `data` and what its own variable says (`opencode::DATABASE_VARIABLE`): no word is `opencode.db` in `data`, `:memory:` is a database that
/// no file holds (so none to read), and any other word is the file, which is below `data` where it is not from the root.
pub(super) fn database_in(data: &Path, word: Option<&str>) -> Option<PathBuf> {
    match word.filter(|word| !word.is_empty()) {
        None => Some(data.join("opencode.db")),
        Some(":memory:") => None,
        Some(word) => Some(data.join(word)),
    }
}

/// The database of the agent on this computer, in the data folder `data`: where its variable puts it (`database_in`).
fn database(data: &Path) -> Option<PathBuf> {
    database_in(data, word_of(super::opencode::DATABASE_VARIABLE).as_deref())
}

fn opencode(look: &Look, since: u64) -> Found {
    let Some((data, state)) = folders() else { return Found::default() };
    let said = database(&data).and_then(|db| newest_user_message(&db, look.session)).filter(|said| said.at >= since);
    // `model.json` is one file for every screen of the agent on the machine: with another screen up it is not known to be this one's (`Look::alone`).
    let stored = stored_picks(&state.join("model.json")).filter(|stored| look.alone && stored.at >= since + STORED_GRACE);
    found_in_store(said, stored)
}

/// What the message and the stored picks say together. The newer of the two says the model and the level: a pick made on the screen after the last message is in `model.json` only,
/// a message sent after the pick says the same and more. The mode is the message's agent: a Tab on the screen is in no file until a message is sent.
pub(super) fn found_in_store(said: Option<Said>, stored: Option<Stored>) -> Found {
    let mut found = Found::default();
    if let Some(said) = &said {
        found.mode = said.agent.clone().map(Pick::Is);
    }
    let (model, variant) = match (&said, &stored) {
        (Some(said), Some(stored)) if stored.at >= said.at => (stored.model.clone(), stored.variant.clone()),
        (Some(said), _) => (said.model.clone(), said.variant.clone()),
        (None, Some(stored)) => (stored.model.clone(), stored.variant.clone()),
        (None, None) => return found,
    };
    found.model = model.map(Pick::Is);
    // A model that has no variant is at the level that the agent calls `default`.
    if found.model.is_some() {
        found.effort = Some(Pick::Is(variant.unwrap_or_else(|| "default".to_string())));
    }
    found
}

/// The newest user message of the session in OpenCode's database, read by `sqlite3` when there is one to run. The session's id is checked before it goes into the query.
fn newest_user_message(db: &Path, session: &str) -> Option<Said> {
    if !db.is_file() || !is_safe_id(session) {
        return None;
    }
    let query = format!("select time_created as at, data from message where session_id = '{session}' and data like '%\"role\":\"user\"%' order by time_created desc limit 1");
    said_in(&sqlite_json(db, &query, ANSWER_WITHIN)?)
}

/// Whether a session's id may go into a query between quotes as it stands: letters, digits, `_` and `-` only (OpenCode's are `ses_` and letters and digits).
pub(crate) fn is_safe_id(session: &str) -> bool {
    !session.is_empty() && session.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
}

/// OpenCode's database, where the agent keeps it on this computer (`OPENCODE_DB` where that says one, else `opencode.db` in the data folder that `XDG_DATA_HOME` or the person's home gives): none where
/// the file is not there.
pub(crate) fn opencode_db() -> Option<PathBuf> {
    folders().and_then(|(data, _)| database(&data)).filter(|db| db.is_file())
}

/// Whether the program that reads the database is on this computer (the Mac has one; Windows has none, and the card then says it reads nothing).
pub(crate) fn has_sqlite3() -> bool {
    crate::agents::on_path("sqlite3").is_absolute()
}

/// What `sqlite3` answers, as JSON, to `query` on the database `db`: read-only, within `within` all told, and none where there is no `sqlite3`, the file cannot be opened, the query is refused
/// (a table or a column that is not there) or the answer is late. Nothing is written and no agent is run.
///
/// OpenCode keeps its database in WAL mode, and a read-only open of such a database FAILS where neither its `-shm` nor its `-wal` file is beside it (seen with `sqlite3` 3.51: "unable to open
/// database file", for a read-only connection does not make them). The system's own SQLite leaves both after the last program has closed the database, so the open mostly works; where they are
/// gone it is made again as an immutable one (`?immutable=1`), which reads the file as it lies and needs neither. That is right only where the file is ALL of the database: a log with frames in
/// it holds what was written last, and an immutable open does not read it, so with such a log (or a rollback journal) beside the file nothing is read at all (`lies_whole`) and the Thread
/// keeps the words it had, rather than a tail that lacks the newest exchange.
///
/// Where neither side file stands and the file lies whole, the immutable open is the FIRST way, not the second: a SQLite from 3.22 on (the one of Linux, seen on a hosted runner) does not fail
/// there, it MAKES the two files beside the agent's database, and a reading would leave the agent's folder changed.
pub(crate) fn sqlite_json(db: &Path, query: &str, within: Duration) -> Option<Vec<u8>> {
    let started = std::time::Instant::now();
    let program = crate::agents::on_path("sqlite3");
    let ask = |target: &std::ffi::OsStr, within: Duration| {
        let mut command = crate::os_exec::command(&program);
        command.args(["-readonly", "-json"]).arg(target).arg(query);
        crate::sessions::codex::run_within(command, within)
    };
    if !stands_beside(db, "-wal")
        && !stands_beside(db, "-shm")
        && lies_whole(db)
        && let Some(uri) = immutable_uri(db)
    {
        return ask(uri.as_ref(), within);
    }
    if let Some(answer) = ask(db.as_os_str(), within) {
        return Some(answer);
    }
    if !lies_whole(db) {
        return None;
    }
    // A first try that used up the time leaves none for a second.
    let left = within.checked_sub(started.elapsed()).filter(|left| *left >= Duration::from_millis(25))?;
    ask(immutable_uri(db)?.as_ref(), left)
}

/// Whether a file named `db` plus `suffix` stands beside the database at all (empty or not, a link too).
fn stands_beside(db: &Path, suffix: &str) -> bool {
    let mut name = db.as_os_str().to_os_string();
    name.push(suffix);
    std::fs::symlink_metadata(PathBuf::from(name)).is_ok()
}

/// Whether the database file is all of the database: no write-ahead log beside it with anything in it, and no rollback journal (what a program that was cut off in the middle of a write leaves).
/// Only such a file may be read as it lies (`immutable_uri`); the `-shm` file is only an index of the log and says nothing either way.
pub(crate) fn lies_whole(db: &Path) -> bool {
    let beside = |suffix: &str| {
        let mut name = db.as_os_str().to_os_string();
        name.push(suffix);
        std::fs::metadata(PathBuf::from(name)).map_or(0, |meta| meta.len())
    };
    beside("-wal") == 0 && beside("-journal") == 0
}

/// `db` as the URI that opens it immutable: every byte that is not a plain path letter is `%XX`, so that a `?` or a `#` in a folder's name is not taken for the URI's own, and a drive and its
/// backslashes (`C%3A%5C...`) come back to what they were when SQLite reads the URI, which a `sqlite3` that a PC has opens as it does on a Unix. None where the path is not text.
fn immutable_uri(db: &Path) -> Option<String> {
    let mut uri = String::from("file:");
    for byte in db.to_str()?.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'.' | b'_' | b'-' | b'~' => uri.push(byte as char),
            other => uri.push_str(&format!("%{other:02X}")),
        }
    }
    uri.push_str("?immutable=1");
    Some(uri)
}

/// The message in `sqlite3`'s JSON answer to the query: the row's `at` (milliseconds) and the JSON of its `data`.
pub(super) fn said_in(answer: &[u8]) -> Option<Said> {
    let rows: Vec<Value> = serde_json::from_slice(answer).ok()?;
    let row = rows.first()?;
    let at = row.get("at").and_then(Value::as_u64)? / 1000;
    let data: Value = serde_json::from_str(row.get("data").and_then(Value::as_str)?).ok()?;
    if data.get("role").and_then(Value::as_str) != Some("user") {
        return None;
    }
    let model = data.get("model").and_then(|model| Some(format!("{}/{}", text(model, "providerID")?, text(model, "modelID")?)));
    // Where the variant stands in a message was not seen on a real one: at the top, or inside the model.
    let variant = text(&data, "variant").or_else(|| data.get("model").and_then(|model| text(model, "variant"))).map(str::to_string);
    let agent = text(&data, "agent").map(str::to_string);
    Some(Said { at, model, variant, agent })
}

/// `model.json` of the state folder: `recent` (the model picked last first, each `providerID` and `modelID`) and `variant` (the level by `provider/model`).
fn stored_picks(file: &Path) -> Option<Stored> {
    let meta = std::fs::metadata(file).ok().filter(|meta| meta.is_file() && meta.len() <= 1 << 20)?;
    let at = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    stored_in(&std::fs::read_to_string(file).ok()?, at)
}

pub(super) fn stored_in(json: &str, at: u64) -> Option<Stored> {
    let value: Value = serde_json::from_str(json).ok()?;
    let model = value.get("recent").and_then(Value::as_array).and_then(|recent| recent.first()).and_then(|model| Some(format!("{}/{}", text(model, "providerID")?, text(model, "modelID")?)));
    let variant = model.as_deref().and_then(|model| text(value.get("variant")?, model)).map(str::to_string);
    Some(Stored { at, model, variant })
}

#[cfg(test)]
mod uri_tests;
