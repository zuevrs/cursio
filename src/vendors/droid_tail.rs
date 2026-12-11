//! The end of a Droid session, read for the preview that a Thread shows while the program is still starting (`sessions::tail`, `DroidAsked::tail`).
//!
//! The program keeps each session as one file of lines, `<its folder>/sessions/<the project's path, every / turned into ->/<session id>.jsonl` (SEEN on the real program on 2026-12-11, the names and the kinds of
//! the lines only). A line is a `session_start`, a `message` or a note of the program's about its own work (`agent_turn_outcome`, `compaction_state`), and a `message` has the `timestamp` it was written at and a
//! `message` of its own: `role`, and `content`, a list of blocks. The person's words are the `text` blocks of a `user` message that has none of the marks of a message that the program wrote itself
//! (`visibility`, `systemNotice`, `hookEventName`: its reminders, the answers of its hooks and the summary of a compaction), and the program's answer is the `text` blocks of an `assistant` message, never its
//! `thinking`. The file is found by the session's id alone, and only the END of it is read (`sessions::tail::last_exchanges_by`).

use crate::chat::PreviewRow;
use crate::sessions::Product;
use serde_json::Value;
use std::path::Path;

/// What a message that the program wrote itself carries and a message that the person typed does not.
const OF_THE_PROGRAM: [&str; 3] = ["visibility", "systemNotice", "hookEventName"];

/// Whether this computer has the folder in which Droid keeps its sessions: a Thread that goes back to one of them may show its last words before the program is up (`DroidAsked::reads_tail`). One look at
/// the disk, for a window that asks it when it starts a Thread; whether the folder has the session is for `rows_in`.
pub(crate) fn can_read() -> bool {
    super::session_picks_newer::folder_of(Product::Droid).is_some_and(|folder| folder.join("sessions").is_dir())
}

/// The last `exchanges` exchanges of the session `id`, in the program's folder on this computer: none where it has none.
pub(crate) fn tail_rows(id: &str, exchanges: usize) -> Vec<PreviewRow> {
    super::session_picks_newer::folder_of(Product::Droid).map(|folder| rows_in(&folder, id, exchanges)).unwrap_or_default()
}

/// The last `exchanges` exchanges of the session `id`, the oldest first, read from the END of its file in the program's folder `folder`: what the person typed and what the program answered, with the time of
/// each, and not what it thought, what its tools did, nor what it wrote for itself (`said`). Nothing for an id that is no safe name (it is a file's name), a session that has no file, a file that cannot be
/// read, and a file in which the person said nothing.
pub(crate) fn rows_in(folder: &Path, id: &str, exchanges: usize) -> Vec<PreviewRow> {
    if exchanges == 0 || !super::session_picks_read::is_safe_id(id) {
        return Vec::new();
    }
    let Some(file) = super::session_picks_newer::in_a_folder_below(&folder.join("sessions"), &format!("{id}.jsonl"), false) else { return Vec::new() };
    crate::sessions::tail::last_exchanges_by(&file, exchanges, &said)
}

/// What one line of the file says: the person's words, or the program's answer, and nothing else.
fn said(line: &Value, into: &mut Vec<PreviewRow>) {
    if line.get("type").and_then(Value::as_str) != Some("message") {
        return;
    }
    let message = line.get("message").unwrap_or(&Value::Null);
    let user = match message.get("role").and_then(Value::as_str) {
        Some("user") if OF_THE_PROGRAM.iter().all(|mark| message.get(*mark).is_none()) => true,
        Some("assistant") => false,
        _ => return,
    };
    let words: Vec<&str> = message
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .collect();
    if words.is_empty() {
        return;
    }
    let at = line.get("timestamp").and_then(Value::as_str).and_then(crate::sessions::tail::millis_of);
    into.push(PreviewRow { user, text: words.join("\n\n"), at });
}

#[cfg(test)]
#[path = "droid_tail_tests.rs"]
mod tests;
