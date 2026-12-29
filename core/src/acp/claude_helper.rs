//! The words of a helper of Claude Code, read back from the file that Claude Code keeps of it: what the chip `Transcript` of its card puts in the card
//! (`engine::helper_record`).
//!
//! Claude Code's `Task` tool runs a helper as a conversation of its own and writes it to `subagents/agent-<id>.jsonl`, in the folder that is named for the session
//! beside the session's own file, with the call that began the helper named in `agent-<id>.meta.json` (the agent's card says where, and finds it:
//! `VendorSessionStore::helper_record`). A line of that file is a record as the session's own are: what the helper was sent is a `user` line, what it said and
//! thought are the `text` and `thinking` blocks of its `assistant` lines (Claude Code may write one message more than once, as the snapshots that grow while it
//! streams), and what it did are the tool blocks, which the card has from the calls as they were told and which are not read again here. The one call that is
//! read is the helper's report: it goes back to the model by a call of the tool `SubagentHandback`, whose `message` is what the helper said last.
//!
//! Only the words are read, and they are given the shape of the entries of omp's own file, so that `omp_helper::Words::read` makes the rows of them and a card
//! of Claude Code is cut into rows as a card of omp's is.

use serde_json::{Value, json};
use std::io::{Error, ErrorKind};
use std::path::Path;

/// What the message that begins a helper which was forked from its parent opens with. A forked helper's file starts with a copy of the parent's own
/// conversation, up to that message, and none of the copy is the helper's.
const FORK_OPEN: &str = "<fork-boilerplate>";

/// The most bytes of words that are kept of one helper: the rows that a card is given are far fewer (`omp_helper`), and a helper that talks for ever must not
/// fill the memory of the program.
const MOST_WORDS: usize = 4 << 20;

/// The most bytes of a helper's file that are read: the file also holds everything that the helper's tools printed, and the words are read where the engine
/// is, which must not stand still for a file of hundreds of megabytes.
const MOST_FILE: u64 = 64 << 20;

/// A block of words of the file, with the message that it was in.
struct Block {
    message: Option<String>,
    thought: bool,
    text: String,
}

/// What is read of a file so far.
#[derive(Default)]
struct Record {
    blocks: Vec<Block>,
    /// The bytes of words in `blocks`.
    kept: usize,
    /// Whether the message that begins a fork was met: the first of them is the only one that counts.
    forked: bool,
}

impl Record {
    fn line(&mut self, line: &Value) {
        match line.get("type").and_then(Value::as_str) {
            Some("assistant") => self.said(line.get("message").unwrap_or(&Value::Null)),
            Some("user") if !self.forked && begins_fork(line) => {
                self.forked = true;
                self.blocks.clear();
                self.kept = 0;
            }
            _ => {}
        }
    }

    /// The text and the thinking of one message of the helper, in the order that the message has them.
    fn said(&mut self, message: &Value) {
        let id = message.get("id").and_then(Value::as_str).filter(|id| !id.is_empty());
        let Some(parts) = message.get("content").and_then(Value::as_array) else { return };
        for part in parts {
            let (thought, text) = match part.get("type").and_then(Value::as_str) {
                Some("text") => (false, part.get("text")),
                Some("thinking") => (true, part.get("thinking")),
                // A helper that was asked for a report gives it back by a call of the tool `SubagentHandback`, and writes no text of its own after it: the message of the call is what it said last.
                Some("tool_use") if part.get("name").and_then(Value::as_str) == Some("SubagentHandback") => (false, part.get("input").and_then(|input| input.get("message"))),
                _ => continue,
            };
            if let Some(text) = text.and_then(Value::as_str).filter(|text| !text.trim().is_empty()) {
                self.add(id, thought, text);
            }
        }
    }

    /// A block that goes after the others, unless it is one of its message that was written before (the whole of it again, or less of it than a later snapshot
    /// has): the longer of the two stands, where the first was.
    fn add(&mut self, message: Option<&str>, thought: bool, text: &str) {
        if let Some(id) = message {
            let same = self
                .blocks
                .iter_mut()
                .rev()
                .take_while(|held| held.message.as_deref() == Some(id))
                .find(|held| held.thought == thought && (text.starts_with(&held.text) || held.text.starts_with(text)));
            if let Some(held) = same {
                if text.len() > held.text.len() && self.kept + text.len() - held.text.len() <= MOST_WORDS {
                    self.kept += text.len() - held.text.len();
                    held.text = text.to_string();
                }
                return;
            }
        }
        if self.kept + text.len() > MOST_WORDS {
            return;
        }
        self.kept += text.len();
        self.blocks.push(Block { message: message.map(str::to_string), thought, text: text.to_string() });
    }
}

/// Whether a `user` line is the message that tells a forked helper what to do: a text block that opens with `FORK_OPEN`.
fn begins_fork(line: &Value) -> bool {
    let parts = line.get("message").and_then(|message| message.get("content")).and_then(Value::as_array);
    parts.is_some_and(|parts| {
        parts.iter().any(|part| part.get("type").and_then(Value::as_str) == Some("text") && part.get("text").and_then(Value::as_str).is_some_and(|text| text.starts_with(FORK_OPEN)))
    })
}

/// What the helper whose file is `path` said and thought, as the entries of omp's own file (`{"type": "message", "message": ..}`), in the order that it did and
/// with nothing of what it was sent or did. A file with no words in it gives none; a file that cannot be read gives the reason.
pub(super) fn words_in(path: &Path) -> Result<Vec<Value>, Error> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() {
        return Err(Error::from(if meta.is_dir() { ErrorKind::IsADirectory } else { ErrorKind::InvalidInput }));
    }
    // Opened here once, so that a failure says why: the reader of the lines only says that it could not.
    std::fs::File::open(path)?;
    let mut record = Record::default();
    crate::handoff::for_each_line(path, Some(MOST_FILE), |line| record.line(line)).ok_or_else(|| Error::other("it could not be read to its end"))?;
    Ok(record
        .blocks
        .into_iter()
        .map(|block| {
            let part = if block.thought { json!({"type": "thinking", "thinking": block.text}) } else { json!({"type": "text", "text": block.text}) };
            json!({"type": "message", "message": {"role": "assistant", "content": [part]}})
        })
        .collect())
}

/// What the card says when there is no file of the helper to read, or it is gone: that there are no words to show, why, and the way on. It ends the read
/// as one that found nothing, so the chip goes (`omp_helper::Words::read_nothing`): a second press would meet the same.
pub(super) fn not_found_words(error: &Error) -> String {
    crate::io_words::with_next(&format!("No words of this subagent to show: {}", crate::io_words::why(error)), "Ask the agent what the subagent found")
}

/// What the card says when the file of the helper is there and cannot be read: that, why, and the chip, which stays to ask again.
pub(super) fn read_failed_words(error: &Error) -> String {
    crate::io_words::with_next(&format!("Could not read this subagent here: {}", crate::io_words::why(error)), "Press Transcript to try again")
}
