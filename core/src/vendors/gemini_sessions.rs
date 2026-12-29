//! The sessions that Gemini CLI keeps as files of its own, read for the Sessions panel.
//!
//! A real Gemini CLI 0.68.0 lists no sessions over ACP: its `initialize` has no `sessionCapabilities` and a `session/list` is answered `Method not found` (-32601), so the lister stops at `acp::NO_LIST` and
//! the asked list of a project was empty for ever, though the program keeps every conversation as a file of its own (SEEN on 0.68.0, 2026-11-21 and 2026-12-04):
//! `<home>/tmp/<name>/chats/session-<time>-<first eight of the id>.jsonl`, one JSON for each line. The header is `{kind: "main", sessionId, projectHash, startTime, lastUpdated}`; each message is a
//! record (`type` `user` with `content` a list of `{text}` parts, the FIRST of them the program's own context that nobody typed; `type` `gemini` with `content` a string); and lines of the shape
//! `{"$set": {"lastUpdated": ...}}`, which update the header, may stand anywhere. `<name>` is what `<home>/projects.json` says of the project's folder (`{"projects": {"/abs/folder": "name"}}`), and
//! `<home>/tmp/<name>/.project_root` holds that folder's path.
//!
//! `fill` puts the sessions of the folder that was asked about in place of the list that Gemini could not give, so that the one cache of what each agent said (`asked.rs`) shows them: titled by what the
//! person asked first, the newest first, and a click goes back with `gemini --resume ID` (`Product::resume`). A session whose file has no words of the person's (a program that was opened and left) is left
//! out, a file whose last line was torn is read as far as it goes, and a folder that `projects.json` has no row for lists nothing and says nothing.
//!
//! `tail_in` reads the END of one chat file for a Thread that goes back to a session (`sessions::tail`): what the person typed and what the program answered, the last exchanges, so that the Thread shows them while
//! the program is still starting and has not yet replayed the rest. It finds the file of the folder that the Thread is in, by the first eight letters of the session's id that end its name.
//!
//! WHAT IS OPENED, and nothing more (the vendors' accounts are the person's: a login of the program is never read): `projects.json`, `tmp/<name>/.project_root` and the files of `tmp/<name>/chats/` of the ONE
//! folder asked about. Never the program's `oauth_creds.json`, `google_accounts.json`, `settings.json` (the card reads its model from that, and only that) or any other file of its home, and no chat of
//! another folder. Every open goes through `touch`, which a test reads back.

use super::VendorAcpQuirks;
use crate::asked::Said;
use crate::chat::PreviewRow;
use crate::sessions::Product;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// `projects.json` is a line for each folder that the program was ever run in; one larger than this is no such file.
const MOST_DOCUMENT: u64 = 1 << 20;

/// How many entries of a folder of chats are looked at: a person's sessions of one folder are some hundreds, and a folder with more is not walked to its end.
const MOST_FILES: usize = 20_000;

/// How many chat files are read, the newest ones (by the time the file was written): the panel shows what is recent, and a refresh that reads thousands of files is not made for it.
const MOST_CHATS: usize = 400;

/// How many sessions are kept for a folder.
const MOST_ROWS: usize = 200;

/// How much of the head of a chat file is read: the header and the first words of the person's are there, after the program's own context.
const HEAD: u64 = 1 << 20;

/// How much of the end of a long chat file is read for the last time that is written in it.
const TAIL: u64 = 256 << 10;

/// The longest that the file that says whose a folder of chats is can be: a path.
const MOST_ROOT: u64 = 4096;

/// How much of one chat file is read for what was typed in it, from its beginning (`typed_in`).
const MOST_TYPED_BYTES: u64 = 32 << 20;

/// How long a line of a chat file may be and still be a message of the person's: the line of a tool that printed a book is nobody's words.
const MOST_TYPED_LINE: usize = 1 << 20;

// What this reader opened, on this test thread, in order.
#[cfg(any(test, test_support))]
thread_local! {
    static OPENED: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Notes that `path` is about to be opened or listed (a test reads the notes back: `opened_in_test`).
#[cfg(any(test, test_support))]
pub(super) fn touch(path: &Path) {
    OPENED.with(|opened| opened.borrow_mut().push(path.to_path_buf()));
}

#[cfg(not(any(test, test_support)))]
pub(super) fn touch(_path: &Path) {}

/// Every path that this reader touched on this test thread since the last call, in order.
#[cfg(any(test, test_support))]
pub fn opened_in_test() -> Vec<PathBuf> {
    OPENED.with(|opened| std::mem::take(&mut *opened.borrow_mut()))
}

/// The folder of Gemini CLI on this computer: `.gemini` in the home that `GEMINI_CLI_HOME` names, as the program treats that variable (`gemini::gemini_folder` reads it so), else `.gemini` in the person's own home.
pub fn home() -> Option<PathBuf> {
    let spec = Product::Gemini.spec();
    let moved = super::forced_effort::environment("GEMINI_CLI_HOME").or_else(|| crate::moved_homes::from_the_shell("GEMINI_CLI_HOME").and_then(|way| way.into_string().ok()));
    let home = match moved.filter(|root| !root.is_empty()) {
        Some(root) => spec.default_home_in(Path::new(&root)),
        None => spec.home_given(|_| None, crate::procinfo::home()),
    };
    home.is_absolute().then_some(home)
}

/// Puts the sessions that the files of the program have for `root` in place of the list that Gemini CLI answered `Method not found` to (`acp::NO_LIST`). Any other answer is left as it was: a program
/// that did not start is a failure that the person is told, and a list that a newer Gemini gives is its own.
pub fn fill(said: &mut Result<Vec<Said>, String>, root: &Path) {
    if !matches!(said, Err(why) if why == crate::acp::NO_LIST) {
        return;
    }
    let Some(home) = home() else { return };
    let sessions = sessions_in(&home, root);
    if !sessions.is_empty() {
        *said = Ok(sessions);
    }
}

/// The sessions that Gemini CLI kept in `home` for the folder `root`, the newest first. Nothing where the program has no row for the folder, or where the row is of another folder.
pub fn sessions_in(home: &Path, root: &Path) -> Vec<Said> {
    let Some(name) = project_name(home, root) else { return Vec::new() };
    let project = home.join("tmp").join(name);
    if !is_the_folder_of(&project, root) {
        return Vec::new();
    }
    let mut sessions: Vec<Said> = Vec::new();
    for file in newest_chats(&project.join("chats")) {
        let Some(chat) = read_chat(&file) else { continue };
        let said = Said { agent: String::new(), id: chat.id, cwd: root.to_string_lossy().into_owned(), title: Some(chat.title), at: chat.at };
        // A history that was gone back to is a second file of the program's: one row for an id, the later one.
        match sessions.iter_mut().find(|known| known.id == said.id) {
            Some(known) if said.at > known.at => *known = said,
            Some(_) => {}
            None => sessions.push(said),
        }
    }
    sessions.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    sessions.truncate(MOST_ROWS);
    sessions
}

/// A JSON document in a plain file of at most `most` bytes, with a byte-order mark let go of: none for anything else.
fn document(file: &Path, most: u64) -> Option<Value> {
    touch(file);
    let mut bytes = Vec::new();
    crate::session_index::open_regular(file)?.take(most + 1).read_to_end(&mut bytes).ok().filter(|read| (*read as u64) <= most)?;
    serde_json::from_slice(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes)).ok()
}

/// The short name that `projects.json` gives the folder `root`, as it says the folder (or as the real place of the folder says it: the program writes the real path, and a project may be opened
/// through a link). It names a folder of `tmp`, so a name that is a path (`../x`, `a/b`) is none.
fn project_name(home: &Path, root: &Path) -> Option<String> {
    let projects = document(&home.join("projects.json"), MOST_DOCUMENT)?;
    let projects = projects.get("projects")?.as_object()?;
    let real = crate::os_fs::canonical(root).ok();
    let name = [Some(root), real.as_deref()]
        .into_iter()
        .flatten()
        .find_map(|folder| projects.iter().find(|(key, _)| Path::new(key.as_str()) == folder).and_then(|(_, name)| name.as_str()))?;
    let is_a_name = !name.is_empty() && name.len() <= 255 && name != "." && name != ".." && !name.chars().any(|ch| ch.is_control() || matches!(ch, '/' | '\\'));
    is_a_name.then(|| name.to_string())
}

/// Whether the folder of chats `project` is the folder `root`'s: where the program wrote `.project_root` into it (the folder's path), that path is `root` or its real place; where it wrote none, the row of
/// `projects.json` is all there is to go by.
fn is_the_folder_of(project: &Path, root: &Path) -> bool {
    let file = project.join(".project_root");
    touch(&file);
    let Some(opened) = crate::session_index::open_regular(&file) else { return true };
    let mut said = String::new();
    if opened.take(MOST_ROOT).read_to_string(&mut said).is_err() {
        return false;
    }
    let said = Path::new(said.trim());
    if said == root {
        return true;
    }
    match (crate::os_fs::canonical(said), crate::os_fs::canonical(root)) {
        (Ok(said), Ok(root)) => said == root,
        _ => false,
    }
}

/// The chat files of a folder of chats, the newest first (by the time each was written), as many as `MOST_CHATS`. Only plain files whose name is the program's (`session-` and `.jsonl`).
fn newest_chats(chats: &Path) -> Vec<PathBuf> {
    touch(chats);
    let Ok(entries) = std::fs::read_dir(chats) else { return Vec::new() };
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = entries
        .take(MOST_FILES)
        .flatten()
        .filter(|entry| entry.file_name().to_str().is_some_and(|name| name.starts_with("session-") && name.ends_with(".jsonl")))
        .filter_map(|entry| {
            let meta = entry.metadata().ok().filter(|meta| meta.is_file())?;
            Some((meta.modified().unwrap_or(UNIX_EPOCH), entry.path()))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().take(MOST_CHATS).map(|(_, path)| path).collect()
}

/// What one chat file says of its session.
struct Chat {
    id: String,
    /// What the person asked first, as a line.
    title: String,
    /// Seconds since 1970 of the last time written in it.
    at: Option<u64>,
}

/// The records of what was read of a file, each line that is a JSON object: a line that was torn, or cut by the end of a window, is none.
fn records(bytes: &[u8]) -> impl Iterator<Item = Value> + '_ {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    bytes.split(|byte| *byte == b'\n').filter(|line| !line.is_empty()).filter_map(|line| serde_json::from_slice::<Value>(line).ok()).filter(Value::is_object)
}

/// What the person typed in a record of the user's: the parts of its `content` that are theirs (not the program's own context, nor the placeholder of an answer of a tool), as one text, and none where
/// nothing of them is. `content` is a list of `{text}` parts, or a string.
fn words_of(record: &Value) -> Option<String> {
    let quirks = &super::gemini::ACP_QUIRKS;
    let theirs = |text: &str| !quirks.is_replay_preamble(text) && !quirks.is_replay_tool_answer(text);
    let text = match record.get("content")? {
        Value::String(text) => theirs(text).then(|| text.clone())?,
        Value::Array(parts) => parts.iter().filter_map(|part| part.get("text").and_then(Value::as_str)).filter(|text| theirs(text)).collect::<Vec<_>>().join("\n"),
        _ => return None,
    };
    (!text.trim().is_empty()).then_some(text)
}

/// What the person typed in a record of the user's, as the field of the program took it: the first of the parts of its `content` that has words of theirs in it (`words_of` joins them all, and a message that named a
/// file with an `@` has the text of the file in the parts after the words), or the whole of a `content` that is a string. The note that Cursio puts before the words of a Thread's first message, as a part of its
/// own or in the same one (`acp::after_the_note`), is not theirs. None where nothing of it is.
fn typed_words_of(record: &Value) -> Option<String> {
    let quirks = &super::gemini::ACP_QUIRKS;
    let theirs = |text: &str| {
        if quirks.is_replay_preamble(text) || quirks.is_replay_tool_answer(text) {
            return None;
        }
        let mut rest = text;
        while crate::acp::begins_with_the_note(rest) {
            rest = crate::acp::after_the_note(rest)?;
        }
        (!rest.trim().is_empty()).then(|| rest.to_string())
    };
    match record.get("content")? {
        Value::String(text) => theirs(text),
        Value::Array(parts) => parts.iter().filter_map(|part| part.get("text").and_then(Value::as_str)).find_map(theirs),
        _ => None,
    }
}

/// A time that the program wrote, in seconds since 1970.
fn seconds_of(word: &str) -> Option<u64> {
    crate::limits::rfc3339(word).and_then(|seconds| u64::try_from(seconds).ok())
}

/// The session that a chat file holds: none for a file that is not the program's own record of a main session, and none for one in which the person said nothing (a start that was left at once).
fn read_chat(file: &Path) -> Option<Chat> {
    touch(file);
    let mut opened = crate::session_index::open_regular(file)?;
    let len = opened.metadata().ok()?.len();
    let mut head = Vec::new();
    (&mut opened).take(HEAD).read_to_end(&mut head).ok()?;
    let mut tail = Vec::new();
    if len > HEAD {
        opened.seek(SeekFrom::Start(len.saturating_sub(TAIL).max(HEAD))).ok()?;
        opened.take(TAIL).read_to_end(&mut tail).ok()?;
    }
    let (mut id, mut title) = (None, None);
    let (mut updated, mut stamped): (Option<u64>, Option<u64>) = (None, None);
    for record in records(&head).chain(records(&tail)) {
        if let Some(said) = record.get("sessionId").and_then(Value::as_str) {
            // The header: a session that is not a main one (a helper's) is no row of the panel.
            if record.get("kind").and_then(Value::as_str).is_some_and(|kind| kind != "main") {
                return None;
            }
            if id.is_none() && super::session_picks_read::is_safe_id(said) {
                id = Some(said.to_string());
            }
        }
        let set = record.get("$set").unwrap_or(&record);
        if let Some(when) = set.get("lastUpdated").and_then(Value::as_str).and_then(seconds_of) {
            updated = updated.max(Some(when));
        }
        if let Some(when) = record.get("timestamp").and_then(Value::as_str).and_then(seconds_of) {
            stamped = stamped.max(Some(when));
        }
        if title.is_none() && record.get("type").and_then(Value::as_str) == Some("user") {
            title = words_of(&record).and_then(|words| crate::sessions::title_of(&words));
        }
    }
    let at = updated.or(stamped).or_else(|| std::fs::metadata(file).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|since| since.as_secs()));
    Some(Chat { id: id?, title: title?, at })
}

/// Whether this computer has the folder in which Gemini CLI keeps its chats: a Thread that goes back to one of them may show its last words before the program is up (`GeminiAsked::reads_tail`). One look at
/// the disk, for a window that asks it when it starts a Thread; whether the folder of the Thread has the session is for `tail_in`.
pub fn can_read() -> bool {
    home().is_some_and(|home| home.join("tmp").is_dir())
}

/// The last `exchanges` exchanges of the session `id` of the folder `root` (`tail_in`), in the program's folder on this computer: none where it has none.
pub fn tail_rows(root: &Path, id: &str, exchanges: usize) -> Vec<PreviewRow> {
    home().map(|home| tail_in(&home, root, id, exchanges)).unwrap_or_default()
}

/// The chat files of the session `id` of the folder `root` in `home`, the newest first: the files of the folder's `chats` whose name ends with the first eight letters of the id (the whole id where it is
/// shorter: the program's are ids of 36, and a recording's are renamed `S1`), a history that was gone back to on the program's own screen being a second file with the same ending. Nothing for an id that is
/// no safe name, a folder that `projects.json` has no row for and a folder of chats that is another folder's: no file is opened but the ones that `sessions_in` opens, and none is opened here (they are only named).
pub(super) fn chat_files_in(home: &Path, root: &Path, id: &str) -> Vec<PathBuf> {
    if !super::session_picks_read::is_safe_id(id) {
        return Vec::new();
    }
    let first = id.get(..8).unwrap_or(id);
    let Some(name) = project_name(home, root) else { return Vec::new() };
    let project = home.join("tmp").join(name);
    if !is_the_folder_of(&project, root) {
        return Vec::new();
    }
    let ending = format!("-{first}.jsonl");
    newest_chats(&project.join("chats")).into_iter().filter(|file| file.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.ends_with(&ending))).collect()
}

/// The chat files of the folder `root` in `home`, the newest first, each with the time it was written: the files that `sessions_in` lists, named and not opened, for what the arrow up of a new Thread brings
/// back (`sessions::earlier_prompts`, which reads each with `typed_in`). Nothing for a folder that `projects.json` has no row for and for a folder of chats that is another folder's.
pub fn chats_of(home: &Path, root: &Path) -> Vec<(SystemTime, PathBuf)> {
    let Some(name) = project_name(home, root) else { return Vec::new() };
    let project = home.join("tmp").join(name);
    if !is_the_folder_of(&project, root) {
        return Vec::new();
    }
    newest_chats(&project.join("chats")).into_iter().map(|file| (std::fs::metadata(&file).and_then(|meta| meta.modified()).unwrap_or(UNIX_EPOCH), file)).collect()
}

/// What the person typed in the chat file `file`, in the order of the file, each with the time its record says (none where it says none). A message of the user's is its first words that are the person's: what
/// follows them in the record is what the program added (the files that an `@` named, as text), and the context that opens every file is no one's. A file that is not a main session's (a helper's), a line that was
/// torn and a line too long to be words give nothing. The file is read as far as `MOST_TYPED_BYTES`, by lines, and only a line that names a user or a session is read as a record.
pub fn typed_in(file: &Path) -> Vec<(String, Option<SystemTime>)> {
    touch(file);
    let Some(opened) = crate::session_index::open_regular(file) else { return Vec::new() };
    let mut reader = BufReader::new(opened.take(MOST_TYPED_BYTES));
    let mut typed = Vec::new();
    let mut line: Vec<u8> = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if line.len() > MOST_TYPED_LINE || !(mentions(&line, b"\"user\"") || mentions(&line, b"\"sessionId\"")) {
            continue;
        }
        let bytes = line.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(line.as_slice());
        let Ok(record) = serde_json::from_slice::<Value>(bytes) else { continue };
        if record.get("sessionId").is_some() && record.get("kind").and_then(Value::as_str).is_some_and(|kind| kind != "main") {
            return Vec::new();
        }
        if record.get("type").and_then(Value::as_str) != Some("user") {
            continue;
        }
        let Some(words) = typed_words_of(&record) else { continue };
        let at = record.get("timestamp").and_then(Value::as_str).and_then(seconds_of).and_then(|secs| crate::asked::time_of_millis(secs.checked_mul(1000)?));
        typed.push((words, at));
    }
    typed
}

/// Whether `line` holds `word`.
fn mentions(line: &[u8], word: &[u8]) -> bool {
    line.windows(word.len()).any(|at| at == word)
}

/// The last `exchanges` exchanges of the session `id` of the folder `root`, the oldest first, read from the END of its chat file in `home` (`sessions::tail::tail_of`: a long file is not read from its top): what the
/// person typed and what the program answered (`type` `gemini`, `content` a string), and not what it thought, what its tools did, nor its own context that opens a file (`words_of`). The file is the one in the
/// folder's `chats` whose name ends with the first eight letters of the id; a history that was gone back to on the program's own screen is a second file with the same ending, and the later one is read.
/// Nothing for an id that is no safe name, a folder that `projects.json` has no row for, a folder of chats that is another folder's, a file that is not there or cannot be read, and a file with no words of the person's in it. Only
/// what `sessions_in` opens is opened.
pub fn tail_in(home: &Path, root: &Path, id: &str, exchanges: usize) -> Vec<PreviewRow> {
    if exchanges == 0 {
        return Vec::new();
    }
    let Some(file) = chat_files_in(home, root, id).into_iter().next() else { return Vec::new() };
    touch(&file);
    let Some((bytes, _whole)) = crate::sessions::tail::tail_of(&file) else { return Vec::new() };
    rows_of(&bytes, exchanges)
}

/// The exchanges that the records of `bytes` say, the last `exchanges` of them (`sessions::tail::last_of`, which cuts a long row and drops the oldest exchanges while all of them weigh too much), with the time that
/// each record says it was written. A record that is no message of the person's or of the program's, a message with only blanks and the program's own context are none.
fn rows_of(bytes: &[u8], exchanges: usize) -> Vec<PreviewRow> {
    let mut rows = Vec::new();
    for record in records(bytes) {
        let at = record.get("timestamp").and_then(Value::as_str).and_then(seconds_of).filter(|seconds| *seconds > 0).map(|seconds| seconds.saturating_mul(1000));
        match record.get("type").and_then(Value::as_str) {
            Some("user") => {
                if let Some(text) = words_of(&record) {
                    rows.push(PreviewRow { user: true, text: text.trim().to_string(), at });
                }
            }
            Some("gemini") => {
                if let Some(text) = record.get("content").and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty()) {
                    rows.push(PreviewRow { user: false, text: text.to_string(), at });
                }
            }
            _ => {}
        }
    }
    crate::sessions::tail::last_of(rows, exchanges)
}
