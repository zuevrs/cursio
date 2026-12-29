//! The readers of `session_picks` for Droid, Devin, Grok, Gemini CLI and Hermes Agent: what each keeps of a session that says what a person picked on its screen (b5375).
//!
//! What each keeps was SEEN on 2026-12-04 on the real programs, driven over their protocols in private homes (the shapes only, never a person's own files); every reader works on what was seen and on
//! nothing guessed, and what was not seen is left out:
//! - Droid keeps `<its folder>/sessions/<the project's path, every / turned into ->/<session id>.settings.json`: one JSON object that it rewrites whenever the session changes, with the `model`, the
//!   `reasoningEffort` and the `autonomyMode`, which is the Thread's own mode id word for word (`normal`, `spec`, `auto-low`, `auto-medium`, `auto-high`). A pick over the protocol and Shift+Tab, Ctrl+L and
//!   Tab on its own screen were all seen to land in this one file. It holds no time, so the time the file was written says whether the screen touched it.
//! - Devin keeps `~/.local/share/devin/cli/sessions.db` (SQLite), a row of `sessions` for each session: its `model`, its `agent_mode` (the Thread's own mode id, word for word) and `last_activity_at`.
//!   A mode that was picked over the protocol was seen to land in `agent_mode`; the unit of the time was not written down, so the size of the number says it (`seconds_of`).
//! - Grok keeps `<its folder>/sessions/<the folder, percent-encoded>/<session id>/`: `summary.json` has the `current_model_id`, and `events.jsonl` a `turn_started` line for each turn with the `model_id`
//!   that it ran with and its `ts`. Its Thread has no mode, and the one thing that names a permission state (`yolo_mode` of a turn) has no option of the Thread to be laid on, so it is not read. The 2.x program
//!   (Grok's own since 2026-11-30) keeps no such folder: its two small files are under `<its folder>/agent-host/sessions/<session id>/`, and are read by `session_picks_unified` where the folder above has none.
//! - Gemini CLI keeps `<its folder>/tmp/<project>/chats/session-<time>-<first eight of the id>.jsonl`: a line for each message, and the `gemini` ones carry the `model` that answered and a `timestamp`.
//!   That model is a word that the agent RAN with (`Pick::Ran`). Its mode and its level live in the process and are in no file.
//! - Hermes Agent keeps `<its folder>/state.db` (SQLite), a row of `sessions` for each session with its `model` as its own screen names it, the `billing_provider` it ran through and
//!   `last_activity_at`. Its Thread names a model `provider:model` (`custom:glm-5.3-flash`), so the word that is read is written the same way. Its mode and its level leave no trace there.
//!
//! Antigravity has no reader here: its record is protobuf in BLOBs and is not decoded.
//!
//! Every read is bounded as the others are (`session_picks_read`): a file that is not a plain file, one that is larger than a session's can be, a folder with more entries than a person has sessions,
//! a database that does not answer in time, a word that no agent writes, finds NOTHING, and what the pane held is asked for as it always was. Nothing is written and no agent is run. What each file
//! says is only read where it was written at or after the time the screen began (`since`), as the others are.

use super::session_picks::{Found, Look, Pick, Record};
use super::session_picks_read::{ANSWER_WITHIN, MOST_LINE, found_in_lines, is_safe_id, sqlite_json, text};
use crate::sessions::Product;
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// A document that an agent keeps for one session (Droid's settings, Grok's summary) is a few kilobytes; one larger than this is no such file.
const MOST_DOCUMENT: u64 = 1 << 20;

/// How many entries of one of an agent's folders are looked into for a session's own: a person's sessions are some hundreds, and a folder with more is not walked to its end.
const MOST_FOLDERS: usize = 4096;

/// How many files of Gemini CLI's chats are looked at in all.
const MOST_FILES: usize = 20_000;

/// How much of the head of a chat file is read to see whose it is.
const HEAD_BYTES: u64 = 64 << 10;

/// Where Devin keeps its sessions, below the person's home (SEEN on 3000.14.30821); where it keeps them on a PC was not seen.
pub(super) const DEVIN_DB: &str = ".local/share/devin/cli/sessions.db";

/// The modes that a real Droid offered in `session/new` (SEEN, 1.17.0 on 2026-11-21 and 1.25.0 on 2026-12-04): its `autonomyMode` carries the same word. A word that is none of them is no mode
/// of the Thread, and is not laid over it.
const DROID_MODES: [&str; 5] = ["normal", "spec", "auto-low", "auto-medium", "auto-high"];

/// The agent's own folder on this computer, as its card says it is found (the variable that moves it, else its place in the person's home): none where that is not a full path.
pub(super) fn folder_of(product: Product) -> Option<PathBuf> {
    let folder = product.spec().home_given(|name| super::forced_effort::environment(name).map(std::ffi::OsString::from), crate::procinfo::home());
    folder.is_absolute().then_some(folder)
}

/// Whether the file was written at or after `since` (Unix seconds).
fn written_since(file: &Path, since: u64) -> bool {
    std::fs::metadata(file).ok().and_then(|meta| meta.modified().ok()).and_then(|at| at.duration_since(UNIX_EPOCH).ok()).is_some_and(|at| at.as_secs() >= since)
}

/// The first of the folders below `root` that holds `name` as a plain file (`want_dir` false) or as a folder (true): the place of a session's own record, found by the session's id and not by
/// the way the agent turns the project's path into a name. `name` is made of a session's id (letters, digits, `-` and `_`) and a suffix, so it never leaves the folder it is looked for in.
pub(super) fn in_a_folder_below(root: &Path, name: &str, want_dir: bool) -> Option<PathBuf> {
    std::fs::read_dir(root)
        .ok()?
        .take(MOST_FOLDERS)
        .flatten()
        .map(|entry| entry.path().join(name))
        .find(|candidate| std::fs::metadata(candidate).is_ok_and(|meta| if want_dir { meta.is_dir() } else { meta.is_file() }))
}

/// A JSON document in a plain file that is no larger than a session's can be, with a byte-order mark let go of: none for anything else (a link to a device, a pipe, a file that nobody may read, text that
/// is no JSON).
fn document(file: &Path) -> Option<Value> {
    let meta = std::fs::metadata(file).ok().filter(|meta| meta.is_file() && meta.len() <= MOST_DOCUMENT)?;
    let mut bytes = Vec::with_capacity(usize::try_from(meta.len()).ok()?);
    std::fs::File::open(file).ok()?.take(MOST_DOCUMENT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MOST_DOCUMENT {
        return None;
    }
    serde_json::from_slice(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes)).ok()
}

/// What a model is called in a file of an agent: text with no control character, no longer than any model's id. Whether the Thread offers it is for the one who lays it over (`Found::over`).
fn model_word(from: &Value, key: &str) -> Option<String> {
    let word = text(from, key)?;
    (word.len() <= 200 && !word.chars().any(char::is_control)).then(|| word.to_string())
}

/// What a level of thinking is called: letters, digits, `-`, `_` and `.`, and few of them.
fn level_word(from: &Value, key: &str) -> Option<String> {
    let word = text(from, key)?;
    (word.len() <= 32 && word.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))).then(|| word.to_string())
}

/// A mode, where it is one of the agent's own (`own` says so). A word that is not is no mode of the Thread.
fn mode_word(from: &Value, key: &str, own: impl Fn(&str) -> bool) -> Option<String> {
    text(from, key).filter(|word| own(word)).map(str::to_string)
}

/// Droid: what the session's settings file says, when it was written at or after `since`.
pub(super) fn droid(look: &Look, since: u64) -> Found {
    if !is_safe_id(look.session) {
        return Found::default();
    }
    let Some(sessions) = folder_of(Product::Droid).map(|folder| folder.join("sessions")) else { return Found::default() };
    let Some(file) = in_a_folder_below(&sessions, &format!("{}.settings.json", look.session), false).filter(|file| written_since(file, since)) else { return Found::default() };
    document(&file).map_or_else(Found::default, |settings| found_in_droid(&settings))
}

/// What a settings object of Droid says is in force: its model, its level, and its mode where that is one of the five.
pub(super) fn found_in_droid(settings: &Value) -> Found {
    Found {
        model: model_word(settings, "model").map(Pick::Is),
        effort: level_word(settings, "reasoningEffort").map(Pick::Is),
        mode: mode_word(settings, "autonomyMode", |mode| DROID_MODES.contains(&mode)).map(Pick::Is),
        named: Vec::new(),
    }
}

/// A time that a database writes as a number, in Unix seconds. The unit was not written down, so the size of the number says it: seconds are ten digits from 2001 on, milliseconds thirteen,
/// microseconds sixteen and nanoseconds nineteen. None for a number that is no time of a person's sessions (before 2001, or beyond any unit).
pub(super) fn seconds_of(number: f64) -> Option<u64> {
    if !number.is_finite() || number < 1e9 {
        return None;
    }
    let seconds = match number {
        n if n >= 1e17 => n / 1e9,
        n if n >= 1e14 => n / 1e6,
        n if n >= 1e11 => n / 1e3,
        n => n,
    };
    (seconds < 1e11).then_some(seconds as u64)
}

/// The first row of the answer that `sqlite3 -json` gave.
fn first_row(answer: &[u8]) -> Option<Value> {
    serde_json::from_slice::<Vec<Value>>(answer).ok()?.into_iter().next()
}

/// Whether the row was last active at or after `since`: its `at` read as a time in whatever unit it is written in.
fn active_since(row: &Value, since: u64) -> bool {
    row.get("at").and_then(Value::as_f64).and_then(seconds_of).is_some_and(|at| at >= since)
}

/// Devin: what its database says of the session's row, when the row was active at or after `since`.
pub(super) fn devin(look: &Look, since: u64) -> Found {
    if cfg!(windows) || !is_safe_id(look.session) {
        return Found::default();
    }
    let Some(db) = crate::procinfo::home().map(|home| crate::os_paths::below(&home, DEVIN_DB)).filter(|db| db.is_file()) else { return Found::default() };
    let query = format!("select model, agent_mode, last_activity_at as at from sessions where id = '{}' limit 1", look.session);
    sqlite_json(&db, &query, ANSWER_WITHIN).map_or_else(Found::default, |answer| found_in_devin(&answer, since))
}

/// What the answer of `sqlite3 -json` to the query of `devin` says: the row's model, and its `agent_mode` where that is one of the modes that Devin's card names.
pub(super) fn found_in_devin(answer: &[u8], since: u64) -> Found {
    let Some(row) = first_row(answer).filter(|row| active_since(row, since)) else { return Found::default() };
    let own = |word: &str| Product::Devin.spec().power.mode_power.iter().any(|mode| mode.id == word);
    Found { model: model_word(&row, "model").map(Pick::Is), mode: mode_word(&row, "agent_mode", own).map(Pick::Is), ..Found::default() }
}

/// Hermes Agent's database, where the agent keeps it on this computer (`state.db` in its folder): none where the file is not there.
pub(super) fn hermes_db() -> Option<PathBuf> {
    folder_of(Product::Hermes).map(|folder| folder.join("state.db")).filter(|db| db.is_file())
}

/// Hermes Agent: what its database says of the session's row, when the row was active at or after `since`.
pub(super) fn hermes(look: &Look, since: u64) -> Found {
    if !is_safe_id(look.session) {
        return Found::default();
    }
    let Some(db) = hermes_db() else { return Found::default() };
    let query = format!("select model, billing_provider as provider, last_activity_at as at from sessions where id = '{}' limit 1", look.session);
    sqlite_json(&db, &query, ANSWER_WITHIN).map_or_else(Found::default, |answer| found_in_hermes(&answer, since))
}

/// What the answer of `sqlite3 -json` to the query of `hermes` says: the model as the Thread names it, `provider:model`, or the model alone where the row names no provider.
pub(super) fn found_in_hermes(answer: &[u8], since: u64) -> Found {
    let Some(row) = first_row(answer).filter(|row| active_since(row, since)) else { return Found::default() };
    let Some(model) = model_word(&row, "model") else { return Found::default() };
    let provider = level_word(&row, "provider");
    let word = match provider {
        Some(provider) if !model.starts_with(&format!("{provider}:")) => format!("{provider}:{model}"),
        _ => model,
    };
    Found { model: Some(Pick::Is(word)), ..Found::default() }
}

/// Grok: the model that its session's folder says, from the summary where it was written at or after `since`, else from the newest turn that began at or after it.
pub(super) fn grok(look: &Look, since: u64) -> Found {
    if !is_safe_id(look.session) {
        return Found::default();
    }
    let Some(folder) = folder_of(Product::Grok) else { return Found::default() };
    // The 2.x program (Grok's own since 2026-11-30, and what `cursor-agent` is on a computer it has updated) keeps a session as two small files under `agent-host/sessions/<id>/` and no folder below `sessions/`:
    // the layout of 1.0.89 is looked for first, and the other only where it has no folder for the session.
    let Some(dir) = in_a_folder_below(&folder.join("sessions"), look.session, true) else {
        return super::session_picks_unified::read_in(&folder.join("agent-host").join("sessions").join(look.session), since);
    };
    let summary = dir.join("summary.json");
    let from_summary = if written_since(&summary, since) { document(&summary).and_then(|summary| model_word(&summary, "current_model_id")) } else { None };
    let model = from_summary.or_else(|| crate::sessions::tail::tail_of(&dir.join("events.jsonl")).and_then(|(bytes, whole_start)| model_of_newest_turn(&bytes, whole_start, since)));
    Found { model: model.map(Pick::Is), ..Found::default() }
}

/// The model of the newest `turn_started` line of the end of `events.jsonl` (`bytes`; `whole_start` says its first line is whole), when that turn began at or after `since`. The lines are in the
/// order they were written, so the first one from the end that has a time is the newest: if it is before the screen began, so is every other.
pub(super) fn model_of_newest_turn(bytes: &[u8], whole_start: bool, since: u64) -> Option<String> {
    let has = |line: &[u8], word: &str| line.windows(word.len()).any(|window| window == word.as_bytes());
    for (at, line) in bytes.split(|byte| *byte == b'\n').enumerate().collect::<Vec<_>>().into_iter().rev() {
        if (at == 0 && !whole_start) || line.is_empty() || line.len() > MOST_LINE || !has(line, "turn_started") {
            continue;
        }
        let Ok(value) = serde_json::from_slice::<Value>(line) else { continue };
        if text(&value, "type") != Some("turn_started") {
            continue;
        }
        let Some(when) = text(&value, "ts").and_then(crate::limits::rfc3339).and_then(|seconds| u64::try_from(seconds).ok()) else { continue };
        return if when >= since { model_word(&value, "model_id") } else { None };
    }
    None
}

/// Gemini CLI: the model of the newest reply of the session's chat file that was written at or after `since`.
pub(super) fn gemini(look: &Look, since: u64) -> Found {
    if !is_safe_id(look.session) {
        return Found::default();
    }
    let Some(projects) = folder_of(Product::Gemini).map(|folder| folder.join("tmp")) else { return Found::default() };
    let Some(file) = chat_file(&projects, look.session) else { return Found::default() };
    let Some((bytes, whole_start)) = crate::sessions::tail::tail_of(&file) else { return Found::default() };
    found_in_lines(Record::GeminiChats, &bytes, whole_start, since)
}

/// The chat file of the session below the folder of projects: a file of a project's `chats` whose name ends with the first eight characters of the session's id, and whose own first lines
/// name the whole id (a name alone is not trusted). None where there is none, or where the folders and files are more than a person has.
fn chat_file(projects: &Path, session: &str) -> Option<PathBuf> {
    let ending = format!("-{}.jsonl", session.get(..8)?);
    let mut looked = 0usize;
    for project in std::fs::read_dir(projects).ok()?.take(MOST_FOLDERS).flatten() {
        let Ok(chats) = std::fs::read_dir(project.path().join("chats")) else { continue };
        for entry in chats.flatten() {
            looked += 1;
            if looked > MOST_FILES {
                return None;
            }
            let name = entry.file_name();
            if name.to_str().is_some_and(|name| name.starts_with("session-") && name.ends_with(&ending)) && names_session(&entry.path(), session) {
                return Some(entry.path());
            }
        }
    }
    None
}

/// Whether one of the first lines of the chat file says that the session is this one (`sessionId`, in the `main` line that Gemini CLI writes first).
fn names_session(file: &Path, session: &str) -> bool {
    if !std::fs::metadata(file).is_ok_and(|meta| meta.is_file()) {
        return false;
    }
    let mut head = Vec::new();
    if std::fs::File::open(file).and_then(|file| file.take(HEAD_BYTES).read_to_end(&mut head)).is_err() {
        return false;
    }
    let head = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&head);
    head.split(|byte| *byte == b'\n').take(4).filter_map(|line| serde_json::from_slice::<Value>(line).ok()).any(|line| text(&line, "sessionId") == Some(session))
}
