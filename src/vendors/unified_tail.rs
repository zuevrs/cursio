//! The end of a session of the unified program (`cursor-agent` and `grok`, one program under two names on a computer that has been updated), read for the preview that a Thread shows while the program is
//! still starting (`sessions::tail`, `CursorSessions::tail`, `GrokAsked::tail`).
//!
//! The program keeps the WORDS of each session as a plain file of lines, `<its folder>/agent-host/projects/<the project's folder, made into a name>/agent-transcripts/<session id>/<session id>.jsonl` (SEEN on the
//! real program on 2026-12-12, the names and the kinds of the lines only): a folder for each session and the file in it named by the id, and some sessions leave the file empty. How a dot or an underscore of the
//! project's folder is written in the name was not seen, so the name is never worked out: the file is found by the session's id alone, in the folders of `projects/` (a few dozen). A line is
//! `{"role": "user" | "assistant", "message": {"content": [parts]}}`. The first text part of a `user` line begins with a `<timestamp>` line, and the person's words, where it has any, stand after it between
//! `<user_query>` tags; an `assistant` line holds text parts and `tool_use` parts, and the text is the agent's words. A line has no time that reads, so a row of the preview has none. Only the END of
//! that one file is read (`sessions::tail::last_exchanges_by`); the program's other files (`agent-host/sessions/`, which `session_picks_unified` reads two small files of, and its store) are not.

use crate::chat::PreviewRow;
use crate::sessions::Product;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The line that the program puts before the person's words, with the time that they were said at: its own markup, and never the person's.
const STAMP_OPEN: &str = "<timestamp>";
const STAMP_CLOSE: &str = "</timestamp>";

/// The tags that the program puts round the person's words.
const QUERY_OPEN: &str = "<user_query>";
const QUERY_CLOSE: &str = "</user_query>";

/// How many folders of `projects/` are looked into for a session's own: a person has a few dozen, and a folder with more is not walked to its end.
const MOST_PROJECTS: usize = 4096;

/// Where the program keeps the folders of its projects, below its own folder.
fn projects_in(folder: &Path) -> PathBuf {
    folder.join("agent-host").join("projects")
}

/// Whether this computer has the folder in which the unified program keeps its transcripts: a Thread that goes back to one of its sessions may show its last words before the program is up
/// (`CursorSessions::reads_tail`, `GrokAsked::reads_tail`). One look at the disk, for a window that asks it when it starts a Thread; whether the folder has the session is for `rows_in`.
pub(crate) fn can_read() -> bool {
    super::session_picks_newer::folder_of(Product::Grok).is_some_and(|folder| projects_in(&folder).is_dir())
}

/// The last `exchanges` exchanges of the session `id`, in the program's folder on this computer: none where it has none.
pub(crate) fn tail_rows(id: &str, exchanges: usize) -> Vec<PreviewRow> {
    super::session_picks_newer::folder_of(Product::Grok).map(|folder| rows_in(&folder, id, exchanges)).unwrap_or_default()
}

/// The last `exchanges` exchanges of the session `id`, the oldest first, read from the END of its transcript in the program's folder `folder`: what the person typed and what the program answered, and not what
/// its tools did (`said`). Nothing for an id that is no safe name (it is a folder's and a file's name), a session that has no transcript, a file that is empty, cannot be read or is cut in the middle of
/// its last line (that line is let go of), and a file in which the person said nothing.
pub(crate) fn rows_in(folder: &Path, id: &str, exchanges: usize) -> Vec<PreviewRow> {
    if exchanges == 0 || !super::session_picks_read::is_safe_id(id) {
        return Vec::new();
    }
    let Some(file) = transcript_of(&projects_in(folder), id) else { return Vec::new() };
    crate::sessions::tail::last_exchanges_by(&file, exchanges, &said)
}

/// The transcript of the session `id` below `projects`, found by the id and not by the name of the project's folder. One session can stand under two names of its folder (a folder that is reached by two ways, as `/var`
/// and `/private/var` are on a Mac, is made into two names): the one that has words wins over one that was left empty, and the newer of two that have. `id` is a safe name, so the path never leaves the folder.
fn transcript_of(projects: &Path, id: &str) -> Option<PathBuf> {
    let below = format!("agent-transcripts/{id}/{id}.jsonl");
    std::fs::read_dir(projects)
        .ok()?
        .take(MOST_PROJECTS)
        .flatten()
        .filter_map(|entry| {
            let file = entry.path().join(&below);
            let meta = std::fs::metadata(&file).ok().filter(|meta| meta.is_file())?;
            Some(((meta.len() > 0, meta.modified().unwrap_or(SystemTime::UNIX_EPOCH)), file))
        })
        // A tie goes to the name that sorts first, so that the same two folders always give the same answer.
        .max_by(|(one, one_file), (other, other_file)| one.cmp(other).then_with(|| other_file.cmp(one_file)))
        .map(|(_, file)| file)
}

/// What one line of the file says: the person's words, or the agent's, and nothing else.
fn said(line: &Value, into: &mut Vec<PreviewRow>) {
    let user = match line.get("role").and_then(Value::as_str) {
        Some("user") => true,
        Some("assistant") => false,
        _ => return,
    };
    let texts: Vec<&str> = match line.get("message").and_then(|message| message.get("content")) {
        Some(Value::String(text)) => vec![text.as_str()],
        Some(Value::Array(parts)) => parts.iter().filter(|part| part.get("type").and_then(Value::as_str) == Some("text")).filter_map(|part| part.get("text").and_then(Value::as_str)).collect(),
        _ => return,
    };
    let words: Vec<&str> = if user {
        texts.into_iter().filter_map(words_in).collect()
    } else {
        texts.into_iter().map(str::trim).filter(|text| !text.is_empty()).collect()
    };
    if !words.is_empty() {
        into.push(PreviewRow { user, text: words.join("\n\n"), at: None });
    }
}

/// The words that a text part of the person's line holds, with the markup that the program puts round them cut away: the line of the time, and the tags (the words are what stands between the first
/// opening tag and the last closing one, so a message that quotes the tags is whole). A part that has no tags is the person's words only where it does not begin with an angle bracket, as `handoff::is_added`
/// reads it: what the program wrote itself is a block of markup. None for a part with nothing left (the time alone, or empty tags).
fn words_in(part: &str) -> Option<&str> {
    let mut text = part.trim();
    if let Some(after) = text.strip_prefix(STAMP_OPEN) {
        // A time that is never closed is a part that was cut short: nothing after it can be told from the program's own.
        text = after.split_once(STAMP_CLOSE)?.1.trim();
    }
    let words = match text.find(QUERY_OPEN) {
        Some(open) => {
            let inside = &text[open + QUERY_OPEN.len()..];
            inside.rfind(QUERY_CLOSE).map_or(inside, |close| &inside[..close]).trim()
        }
        None if text.starts_with('<') => "",
        None => text,
    };
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
#[path = "unified_tail_tests.rs"]
mod tests;
