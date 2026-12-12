//! The end of a Grok session, read for the preview that a Thread shows while the program is still starting (`sessions::tail`, `GrokAsked::tail`).
//!
//! The program keeps each session in a folder of its own, `<its folder>/sessions/<the project's folder, percent-encoded>/<session id>/` (SEEN on the real program on 2026-12-11, the names and the kinds of
//! the lines only), and `chat_history.jsonl` there is the conversation as the model has it, a line for each message: `system` (the program's prompt), `user`, `reasoning` and `assistant` (its `content` a
//! string). The person's words are the `user` lines that carry the number of their prompt (`prompt_index`) and stand between `<user_query>` tags; the other `user` lines were written by the program
//! (`synthetic_reason`: its reminders, and the line that tells the model about the person's computer, which has neither) and nobody typed them. A line has no time, so a row of the preview has none. The
//! folder is found by the session's id alone (a session's id is the name of its folder, whichever project's folder it is under), and only the END of the file is read, as for the agents whose files Cursio reads.
//!
//! A session that the unified program (Grok's 2.x line) wrote is kept under `agent-host/` instead and has no such folder: its words are in a transcript of the program's own (`unified_tail`), which `GrokAsked::tail`
//! reads where this one finds nothing.

use crate::chat::PreviewRow;
use crate::sessions::Product;
use serde_json::Value;
use std::path::Path;

/// The tags that the program puts round the person's words in the model's record.
const QUERY_OPEN: &str = "<user_query>";
const QUERY_CLOSE: &str = "</user_query>";

/// Whether this computer has the folder in which Grok keeps its sessions: a Thread that goes back to one of them may show its last words before the program is up (`GrokAsked::reads_tail`). One look at
/// the disk, for a window that asks it when it starts a Thread; whether the folder has the session is for `rows_in`.
pub(crate) fn can_read() -> bool {
    super::session_picks_newer::folder_of(Product::Grok).is_some_and(|folder| folder.join("sessions").is_dir())
}

/// The last `exchanges` exchanges of the session `id`, in the program's folder on this computer: none where it has none.
pub(crate) fn tail_rows(id: &str, exchanges: usize) -> Vec<PreviewRow> {
    super::session_picks_newer::folder_of(Product::Grok).map(|folder| rows_in(&folder, id, exchanges)).unwrap_or_default()
}

/// The last `exchanges` exchanges of the session `id`, the oldest first, read from the END of its `chat_history.jsonl` in the program's folder `folder`: what the person typed and what the program answered,
/// and not what it thought, what its tools did, nor what it wrote for itself (`said`). Nothing for an id that is no safe name (it is a folder's name), a session that has no folder, a file that is not there
/// or cannot be read, and a file in which the person said nothing.
pub(crate) fn rows_in(folder: &Path, id: &str, exchanges: usize) -> Vec<PreviewRow> {
    if exchanges == 0 || !super::session_picks_read::is_safe_id(id) {
        return Vec::new();
    }
    let Some(session) = super::session_picks_newer::in_a_folder_below(&folder.join("sessions"), id, true) else { return Vec::new() };
    crate::sessions::tail::last_exchanges_by(&session.join("chat_history.jsonl"), exchanges, &said)
}

/// What one line of `chat_history.jsonl` says: the person's words, or the program's answer, and nothing else.
fn said(line: &Value, into: &mut Vec<PreviewRow>) {
    match line.get("type").and_then(Value::as_str) {
        Some("user") => {
            // What the program wrote itself says why it did, and the person's own line does not.
            if line.get("synthetic_reason").is_some() {
                return;
            }
            if let Some(text) = words_of_the_person(line) {
                into.push(PreviewRow { user: true, text, at: None });
            }
        }
        Some("assistant") => {
            if let Some(text) = line.get("content").and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty()) {
                into.push(PreviewRow { user: false, text: text.to_string(), at: None });
            }
        }
        _ => {}
    }
}

/// The words of a line of the person's: each text block of its content without the tags round it, one under the other. None for a line that has the number of no prompt and no tags (what the program told
/// the model about the computer) and for one that has no words.
fn words_of_the_person(line: &Value) -> Option<String> {
    let blocks: Vec<&str> = match line.get("content")? {
        Value::String(text) => vec![text.as_str()],
        Value::Array(parts) => parts.iter().filter(|part| part.get("type").and_then(Value::as_str) == Some("text")).filter_map(|part| part.get("text").and_then(Value::as_str)).collect(),
        _ => return None,
    };
    let mut the_person_wrote_it = line.get("prompt_index").is_some();
    let words: Vec<&str> = blocks
        .into_iter()
        .map(|block| {
            let block = block.trim();
            match block.strip_prefix(QUERY_OPEN) {
                Some(inside) => {
                    the_person_wrote_it = true;
                    inside.strip_suffix(QUERY_CLOSE).unwrap_or(inside).trim()
                }
                None => block,
            }
        })
        .filter(|block| !block.is_empty())
        .collect();
    (the_person_wrote_it && !words.is_empty()).then(|| words.join("\n\n"))
}

#[cfg(test)]
#[path = "grok_tail_tests.rs"]
mod tests;
