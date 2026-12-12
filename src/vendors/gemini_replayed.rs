//! What a Gemini CLI session that is loaded again says of its calls, and what the chat file of the session adds to it.
//!
//! SEEN on Gemini CLI 0.73.0 (a real run of 2026-12-12: a turn that read a file, ran a command and wrote a file, and the session loaded in a second window): `session/load` tells each call ONCE, whole, as a
//! `tool_call` that is already `completed`, titled by the tool's DISPLAY name (`ReadFile`, `Shell`, `WriteFile`), with no place for the read, no command and no words of what it printed for the shell, and the diff
//! of the write with the file as the model named it (`out.txt`). The window that was live had said `Read` and the whole path of the file, the command as the title (`echo done`) with its output (`done`), and
//! `Writing to out.txt` with the whole path. The program keeps all of it in the chat file of the session (`gemini_sessions`): each record of its answers lists its `toolCalls`, each with the tool's `name`, its
//! `displayName`, the `args` the model gave it and, once it ended, the `result` that the model was given (a list of `functionResponse`, the printed words of a command in `response.output` as
//! `<untrusted_context>\nOutput: done\nProcess Group PGID: 85646\n</untrusted_context>`). The card reads the call by its id and tells the three calls that were seen as they were told live. A call that is no one
//! of them (`replace`, a listing, a search, a tool of a server) and a shape of the printed words that was not seen (the program's fields between the output and the process group, which a failed command may
//! add) are left as the agent told them.
//!
//! WHAT IS OPENED, and nothing more (the vendors' accounts are the person's: a login of the program is never read, AGENTS rule 21): what `gemini_sessions::chat_files_in` names, which are `projects.json`, `tmp/<name>/.project_root`,
//! the listing of `tmp/<name>/chats/` and the ONE chat file of the session that is loaded, as a plain file, read only, and whole only when it is at most `MOST_FILE` bytes, within `WITHIN`. Never the program's
//! login or account files, nor its settings, nor a chat of another folder or another session: a file whose header names another id is not read further. Every open goes through `gemini_sessions::touch`,
//! which a test reads back. The file is read once for a session that is told again (`HELD`) and not once for each call, and what is kept of it is bounded (`MOST_CALLS`, `MOST_HELD`, `MOST_OUTPUT`). A file that is
//! not there, one that cannot be read or is too large, a line that is no JSON (a torn last line, a line of another shape), a call that the file does not know and a reading that is late leave the row as the agent told it.

use super::gemini_sessions::{chat_files_in, home, touch};
use super::session_picks_read::is_safe_id;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The longest chat file that is read, whole: a session whose record is larger than this is not read through, and its rows stay as the agent told them.
const MOST_FILE: u64 = 32 << 20;

/// One reading is given this long, all told. A session is loaded while a person waits for it.
const WITHIN: Duration = Duration::from_millis(1_500);

/// How long what was read stays the reading of the session: the replay of a session is a second or two, and a reading that is older is made again.
const FRESH: Duration = Duration::from_secs(5);

/// How many files of the one session (a history that was gone back to is a second file) are tried, the newest first, for the one that is the session's.
const MOST_TWINS: usize = 3;

/// How many calls of a session are kept from a reading, and how many bytes of words in all: the rest of the calls are told as the agent told them.
const MOST_CALLS: usize = 4_000;
const MOST_HELD: usize = 4 << 20;

/// The most that is kept of what one command printed: what the Thread keeps of the words of a call (`transcript::MOST_SAID`).
const MOST_OUTPUT: usize = 64 << 10;

/// The longest file name or command that is told: a path is at most so long, and a command is cut where it is longer.
const MOST_PLACE: usize = 4096;
const MOST_COMMAND: usize = 8 << 10;

/// What the chat file keeps of one call, as much as a row of a loaded Thread says of it.
#[derive(Clone, Default)]
struct Call {
    /// The tool's own name (`read_file`) and the display name that the replay titles the call with (`ReadFile`).
    name: String,
    display: String,
    /// What the model gave the tool: `args.file_path` of a read and of a write, `args.command` of a shell.
    file: Option<String>,
    command: Option<String>,
    /// What a command printed, as the answer that the model was given says it (`printed_of`).
    printed: Option<String>,
}

impl Call {
    /// The bytes of words that the call holds.
    fn size(&self) -> usize {
        [&self.file, &self.command, &self.printed].into_iter().flatten().map(String::len).sum::<usize>() + self.name.len() + self.display.len()
    }
}

/// What one reading of a chat file made, and whose it is.
struct Held {
    home: PathBuf,
    folder: PathBuf,
    session: String,
    looked: Instant,
    calls: HashMap<String, Call>,
}

thread_local! {
    // The reading of the session that this thread is telling again: the engine of a Thread tells one session at a time, on its own thread.
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

/// Whether `haystack` holds `needle`: the records that list no call are not read as JSON.
fn holds(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

/// The words that a command printed, as the answer that the program gave its model says them: SEEN on 0.73.0 as `<untrusted_context>\nOutput: done\nProcess Group PGID: 85646\n</untrusted_context>`, the
/// printed words after `Output: ` and the number of the process group last. Words of any other shape, one that has a line of the other fields that older versions of the program write between the two (`Error:`,
/// `Exit Code:`, `Signal:`, `Background PIDs:`: not seen on a wire of 0.73.0) and one with nothing in it are none. The word that the program writes for no output at all (`(empty)`) is none too.
fn printed_of(answer: &str) -> Option<&str> {
    let inside = answer.strip_prefix("<untrusted_context>\nOutput: ")?;
    let (printed, rest) = inside.rsplit_once("\nProcess Group PGID: ")?;
    let group = rest.strip_suffix("\n</untrusted_context>")?;
    let other_field = |line: &str| ["Error: ", "Exit Code: ", "Signal: ", "Background PIDs: "].iter().any(|field| line.starts_with(field));
    let seen = !group.is_empty() && group.bytes().all(|byte| byte.is_ascii_digit()) && !printed.lines().any(other_field);
    (seen && !printed.trim().is_empty() && printed.trim() != "(empty)").then_some(printed.trim_end())
}

/// What the entry `entry` of a record's `toolCalls` says of the call, added to what the earlier records said of it: the program writes a message again each time one of its calls changes, so the last record that
/// lists the call has the whole of it, and a record that has less (the call as it was scheduled) leaves what an earlier one said where it says nothing of it.
fn note(calls: &mut HashMap<String, Call>, held: &mut usize, entry: &Value) {
    let Some(id) = entry.get("id").and_then(Value::as_str).filter(|id| is_safe_id(id)) else { return };
    if !calls.contains_key(id) && (calls.len() >= MOST_CALLS || *held >= MOST_HELD) {
        return;
    }
    let call = calls.entry(id.to_string()).or_default();
    let before = call.size();
    let word = |key: &str| entry.get(key).and_then(Value::as_str).filter(|word| !word.is_empty() && word.len() <= MOST_PLACE);
    if let Some(name) = word("name") {
        call.name = name.to_string();
    }
    if let Some(display) = word("displayName") {
        call.display = display.to_string();
    }
    let args = entry.get("args");
    if let Some(file) = args.and_then(|args| args.get("file_path")).and_then(Value::as_str).filter(|file| !file.is_empty() && file.len() <= MOST_PLACE) {
        call.file = Some(file.to_string());
    }
    if let Some(command) = args.and_then(|args| args.get("command")).and_then(Value::as_str).filter(|command| !command.trim().is_empty()) {
        call.command = Some(crate::graphemes::head_bytes(command, MOST_COMMAND).to_string());
    }
    let answer = entry.get("result").and_then(Value::as_array).and_then(|parts| {
        parts.iter().filter_map(|part| part.get("functionResponse")).find(|response| response.get("id").and_then(Value::as_str) == Some(id))?.pointer("/response/output")?.as_str()
    });
    if let Some(printed) = answer.and_then(printed_of) {
        call.printed = Some(crate::graphemes::head_bytes(printed, MOST_OUTPUT).to_string());
    }
    *held = (*held + call.size()).saturating_sub(before);
}

/// The calls that the chat file `file` keeps for the session `session`, by their ids: none where the file cannot be opened, is not a plain file, is larger than `MOST_FILE`, has a header that names another
/// session, or is read later than `WITHIN` after `started`. A line that is no JSON is passed over.
fn read_calls(file: &Path, session: &str, started: Instant) -> Option<HashMap<String, Call>> {
    touch(file);
    let opened = crate::session_index::open_regular(file)?;
    if opened.metadata().ok()?.len() > MOST_FILE {
        return None;
    }
    let mut bytes = Vec::new();
    opened.take(MOST_FILE + 1).read_to_end(&mut bytes).ok().filter(|read| (*read as u64) <= MOST_FILE)?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let mut lines = bytes.split(|byte| *byte == b'\n').filter(|line| !line.is_empty());
    // The header is the first line that is a JSON object; a file whose header names another id (two sessions that begin alike) is not this session's.
    let header = lines.by_ref().find_map(|line| serde_json::from_slice::<Value>(line).ok().filter(Value::is_object))?;
    if header.get("sessionId").and_then(Value::as_str) != Some(session) {
        return None;
    }
    let (mut calls, mut held) = (HashMap::new(), 0);
    for line in lines {
        if started.elapsed() > WITHIN {
            return None;
        }
        if !holds(line, b"\"toolCalls\"") {
            continue;
        }
        let Ok(record) = serde_json::from_slice::<Value>(line) else { continue };
        for entry in record.get("toolCalls").and_then(Value::as_array).into_iter().flatten() {
            note(&mut calls, &mut held, entry);
        }
    }
    Some(calls)
}

/// What the chat file of the session `session` of `folder` in `home` keeps of its calls. The newest file whose header names the session is the one (`MOST_TWINS` are tried); no file gives no calls.
fn look(home: &Path, folder: &Path, session: &str) -> HashMap<String, Call> {
    let started = Instant::now();
    chat_files_in(home, folder, session).into_iter().take(MOST_TWINS).find_map(|file| read_calls(&file, session, started)).unwrap_or_default()
}

/// What the chat file keeps of the call `id`. The reading is made once for a session that is told again and kept for `FRESH` (an absence too, so that a session with no file is not looked for again by each call).
fn call_of(home: &Path, folder: &Path, session: &str, id: &str) -> Option<Call> {
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        let fresh = held.as_ref().is_some_and(|held| held.home == home && held.folder == folder && held.session == session && held.looked.elapsed() < FRESH);
        if !fresh {
            *held = Some(Held { home: home.to_path_buf(), folder: folder.to_path_buf(), session: session.to_string(), looked: Instant::now(), calls: look(home, folder, session) });
        }
        held.as_ref()?.calls.get(id).cloned()
    })
}

/// The place that the model named, as the whole path that the live frame said it by: where the model named it by its name in the folder (`out.txt`), under the folder of the Thread.
fn whole_place(folder: &Path, file: &str) -> String {
    let file = Path::new(file);
    if file.is_absolute() { file.to_string_lossy().into_owned() } else { folder.join(file).to_string_lossy().into_owned() }
}

/// A call of a read as the live frame said it: the file's name as the title and its place in `locations`, which the card words as `Read` and the path (`reword_call`).
fn read_told(update: &Value, folder: &Path, call: &Call) -> Option<Value> {
    let has_none = |key: &str| update.get(key).and_then(Value::as_array).is_none_or(Vec::is_empty);
    if update.get("kind").and_then(Value::as_str) != Some("read") || !has_none("content") || !has_none("locations") {
        return None;
    }
    let place = whole_place(folder, call.file.as_deref()?);
    let name = Path::new(&place).file_name()?.to_str()?.to_string();
    let mut told = update.clone();
    told["title"] = json!(name);
    told["locations"] = json!([{"path": place}]);
    Some(told)
}

/// A call of a shell as the live frame said it: the command as the title and what it printed as the words of its result, none for a command that printed nothing or that the file has no answer of.
fn shell_told(update: &Value, call: &Call) -> Option<Value> {
    let empty = update.get("content").and_then(Value::as_array).is_none_or(Vec::is_empty);
    if update.get("kind").and_then(Value::as_str) != Some("execute") || !empty {
        return None;
    }
    let mut told = update.clone();
    told["title"] = json!(call.command.as_deref()?);
    if let Some(printed) = &call.printed {
        told["content"] = json!([{"type": "content", "content": {"type": "text", "text": printed}}]);
    }
    Some(told)
}

/// A call of a write as the live frame said it: `Writing to` and the file as the folder of the Thread has it, and the diff with the file's whole path where the replay said the name that the model gave.
fn write_told(update: &Value, folder: &Path, call: &Call) -> Option<Value> {
    if update.get("kind").and_then(Value::as_str) != Some("edit") {
        return None;
    }
    let place = whole_place(folder, call.file.as_deref()?);
    let shown = Path::new(&place).strip_prefix(folder).ok().and_then(|inside| inside.to_str()).filter(|inside| !inside.is_empty()).unwrap_or(&place).to_string();
    let mut told = update.clone();
    told["title"] = json!(format!("Writing to {shown}"));
    for block in told.get_mut("content").and_then(Value::as_array_mut).into_iter().flatten() {
        if block.get("type").and_then(Value::as_str) != Some("diff") {
            continue;
        }
        let Some(path) = block.get("path").and_then(Value::as_str).filter(|path| Path::new(path).is_relative()).map(|path| whole_place(folder, path)) else { continue };
        block["path"] = json!(path);
    }
    if update.get("locations").and_then(Value::as_array).is_none_or(Vec::is_empty) {
        told["locations"] = json!([{"path": place}]);
    }
    Some(told)
}

/// The call that `session/load` told by its display name, as the chat file in `home` says it was told live (`VendorAcpQuirks::replayed_call`): none for a frame that is not a call that ended, whose title is not the
/// display name that the file keeps for it, for a call that the file does not know, for a tool that was not seen told (`read_file`, `run_shell_command` and `write_file` are), and for a frame that already has
/// what would be put in it.
pub(crate) fn told_in(home: &Path, folder: &Path, session: &str, update: &Value) -> Option<Value> {
    let word = |key: &str| update.get(key).and_then(Value::as_str);
    if word("sessionUpdate") != Some("tool_call") || word("status") != Some("completed") || !is_safe_id(session) {
        return None;
    }
    let id = word("toolCallId").filter(|id| is_safe_id(id))?;
    let call = call_of(home, folder, session, id)?;
    if call.display.is_empty() || word("title") != Some(call.display.as_str()) {
        return None;
    }
    match call.name.as_str() {
        "read_file" => read_told(update, folder, &call),
        "run_shell_command" => shell_told(update, &call),
        "write_file" => write_told(update, folder, &call),
        _ => None,
    }
}

/// The call as `session/load` told it, with what the chat file of this computer keeps for it (`VendorAcpQuirks::replayed_call`).
pub(crate) fn told_again(session: &str, folder: &Path, update: &Value) -> Option<Value> {
    told_in(&home()?, folder, session, update)
}

#[cfg(test)]
#[path = "gemini_replayed_tests.rs"]
mod tests;
