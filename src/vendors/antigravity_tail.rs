//! The end of an Antigravity conversation, read for the preview that a Thread shows while the program is still starting (`sessions::tail`, `AntigravityAsked::tail`).
//!
//! The program writes a log of each conversation as lines of JSON for whatever reads it, in its own folder: `<its folder>/brain/<conversation id>/.system_generated/logs/transcript_full.jsonl`, and
//! `transcript.jsonl` beside it, which holds the same messages with the long output of the tools cut short (SEEN on the real program on 2026-12-11, and on a person's own folder of conversations, the names and
//! the kinds of the lines only; the conversations are also kept in a `.db` for each that is the program's own and is never opened). A line has a `type`, a `source`, a `status`, the time it was written
//! at (`created_at`, in UTC) and its `step_index`. The person's words are the `USER_INPUT` lines whose `source` is `USER_EXPLICIT`: their `content` is the words between `<USER_REQUEST>` tags, with a block
//! of notes of the program's own (`<ADDITIONAL_METADATA>`) after them. The program's answer is the `content` of a `PLANNER_RESPONSE` line; the ones that call a tool have no `content` but `tool_calls`, and
//! `GENERIC` (the output of a tool), `ERROR_MESSAGE`, `SYSTEM_MESSAGE` and `CHECKPOINT` lines are not words of either. Only the END of the file is read (`sessions::tail::last_exchanges_by`).

use crate::chat::PreviewRow;
use crate::sessions::Product;
use serde_json::Value;
use std::path::Path;

/// The tags that the program puts round the person's words.
const REQUEST_OPEN: &str = "<USER_REQUEST>";
const REQUEST_CLOSE: &str = "</USER_REQUEST>";

/// The logs of a conversation, the one that holds the whole of every message first.
const LOGS: [&str; 2] = ["transcript_full.jsonl", "transcript.jsonl"];

/// Whether this computer has the folder in which Antigravity keeps its conversations: a Thread that goes back to one of them may show its last words before the program is up
/// (`AntigravityAsked::reads_tail`). One look at the disk, for a window that asks it when it starts a Thread; whether the folder has the conversation is for `rows_in`.
pub(crate) fn can_read() -> bool {
    super::session_picks_newer::folder_of(Product::Antigravity).is_some_and(|folder| folder.join("brain").is_dir())
}

/// The last `exchanges` exchanges of the conversation `id`, in the program's folder on this computer: none where it has none.
pub(crate) fn tail_rows(id: &str, exchanges: usize) -> Vec<PreviewRow> {
    super::session_picks_newer::folder_of(Product::Antigravity).map(|folder| rows_in(&folder, id, exchanges)).unwrap_or_default()
}

/// The last `exchanges` exchanges of the conversation `id`, the oldest first, read from the END of its log in the program's folder `folder`: what the person typed and what the program answered, with the time
/// of each, and not what its tools did or what it wrote for itself (`said`). Nothing for an id that is no safe name (it is a folder's name), a conversation that has no log, a log that cannot be read, and a log
/// in which the person said nothing.
pub(crate) fn rows_in(folder: &Path, id: &str, exchanges: usize) -> Vec<PreviewRow> {
    if exchanges == 0 || !super::session_picks_read::is_safe_id(id) {
        return Vec::new();
    }
    let logs = folder.join("brain").join(id).join(".system_generated").join("logs");
    let Some(file) = LOGS.iter().map(|name| logs.join(name)).find(|file| file.is_file()) else { return Vec::new() };
    crate::sessions::tail::last_exchanges_by(&file, exchanges, &said)
}

/// What one line of the log says: the person's words, or the program's answer, and nothing else.
fn said(line: &Value, into: &mut Vec<PreviewRow>) {
    let user = match (word(line, "type"), word(line, "source")) {
        (Some("USER_INPUT"), Some("USER_EXPLICIT")) => true,
        (Some("PLANNER_RESPONSE"), Some("MODEL")) => false,
        _ => return,
    };
    let Some(content) = word(line, "content") else { return };
    let words = if user { words_of_the_request(content) } else { Some(content.trim().to_string()).filter(|words| !words.is_empty()) };
    if let Some(text) = words {
        into.push(PreviewRow { user, text, at: word(line, "created_at").and_then(crate::sessions::tail::millis_of) });
    }
}

/// The text that the line has under `key`.
fn word<'a>(line: &'a Value, key: &str) -> Option<&'a str> {
    line.get(key).and_then(Value::as_str)
}

/// The words between the tags of a request: all that stands between the first opening tag and the LAST closing one, so that a message that quotes the tag is whole; what follows the tags is the program's.
/// None for a content that does not begin with the opening tag (what was not seen is not guessed) and for a request with no words in it.
fn words_of_the_request(content: &str) -> Option<String> {
    let inside = content.trim_start().strip_prefix(REQUEST_OPEN)?;
    let words = inside[..inside.rfind(REQUEST_CLOSE)?].trim();
    (!words.is_empty()).then(|| words.to_string())
}

#[cfg(test)]
#[path = "antigravity_tail_tests.rs"]
mod tests;
