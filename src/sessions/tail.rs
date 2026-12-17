//! The last things that were said in a session, read from the agent's own file the moment a Thread is asked to go back to it
//! (build89, `s2`), so that the Thread can show them at once while the agent is still starting and has not yet told the rest.
//!
//! Thirteen agents have one. Four have a session file that Cursio reads (`Product::keeps_files`: Claude Code, Codex, omp and pi), OpenCode, which
//! keeps no file, has its database read through `sqlite3` by its card (`opencode_tail`, where that program is) and Hermes Agent the same (`vendors::hermes_tail`),
//! Gemini CLI has its chat file of the folder read by its card (`gemini_sessions::tail_in`), and dsh has its log read by its card as the replay of the
//! session reads it (`acp::dsh_history::tail_rows`). Four more are read by their cards from a record that each program keeps for its own session: Grok its
//! `chat_history.jsonl` (`vendors::grok_tail`), Droid its `<id>.jsonl` (`vendors::droid_tail`), Antigravity the transcript of its conversation, which its own documents name for tools to
//! read (`vendors::antigravity_tail`), and Devin its `sessions.db` through `sqlite3` (`vendors::devin_tail`). The unified program, which `cursor-agent` and Grok's 2.x line both are, keeps the words of a session as a
//! transcript of its own, and the card of either reads it where the program has made the folder (`vendors::unified_tail`). Cursor's older program has nothing to read (it says what it has when asked), and
//! the Thread shows what it showed before.
//! What is read from a file is the END of it, whatever its length (`TAIL_BYTES`), and only the words of the person and of the agent: no tool call
//! and no output of one, no picture, no thought. The last line of a file that an agent is still writing, or that it was killed in the middle of
//! writing, may be half a line: a line that is not whole JSON is let go of.
//!
//! The rows are the text of the lines and nothing else, set down as the replay of the same session sets them down (the agent's own text, the
//! person's own words, as `handoff::is_added` tells them from what a program added), so that when the replay comes and takes the place of
//! the preview the last rows are the same words.

use super::*;
use crate::chat::PreviewRow;
use crate::handoff::{is_added, is_unsaid, words_of};

/// How many exchanges the preview holds: what the person asked, with what the agent said to it, the last of them.
pub const EXCHANGES: usize = 8;

/// How much of the end of the file is read at the most. A session of a thousand turns is not read from its top; eight exchanges of long
/// answers fit in a fraction of this.
const TAIL_BYTES: u64 = 8 << 20;

/// A line that is longer than this is let go of (a tool's output, a picture): it is no one's words.
const MOST_LINE: usize = 4 << 20;

/// How many windows of `TAIL_BYTES` are read from the end at the most, where the end of a file has no words in it (a last line longer than a window,
/// a tool that printed tens of megabytes and was the last to write, an end that is only the lines of tools): the first is what `tail_of` reads,
/// and each of the others goes back over what the one before it had nothing in. A file that says nothing in all of them says none.
const WINDOWS: u32 = 8;

/// One row is cut here, in characters (a whole answer is rarely more); the cut keeps whole letters (`graphemes::head`).
const MOST_ROW: usize = 6_000;

/// All the rows together weigh at most this, in bytes of text: the window drops an event of more than `osc::REPORT_LIMIT` (64 KiB) whole,
/// and tells nobody, so the preview is told as one event that is far under it. The oldest rows go first.
const MOST_TEXT: usize = 24 * 1024;

/// Whether this agent's record is read for a preview here: its session file (Claude Code, Codex, omp and pi), or what its card reads (the databases of OpenCode, Hermes Agent and Devin, on a computer that has
/// one and a `sqlite3`, Gemini CLI's chat files, Grok's and Droid's session files, Antigravity's transcripts and the unified program's (Cursor Agent's and Grok's), on a computer that has the folder they are kept in, and dsh's log).
pub fn has_preview(product: Product) -> bool {
    matches!(product, Product::Claude | Product::Codex | Product::Omp | Product::Pi) || card_reads(product)
}

/// Whether the card of `product` reads the last exchanges itself, from a record that is not a file of the agents' folders (`VendorAskedStore::reads_tail`).
pub(crate) fn card_reads(product: Product) -> bool {
    product.spec().asked_sessions.is_some_and(|store| store.reads_tail())
}

/// What the card of `product` reads from its own record, where it reads one (`card_reads`): none at all, not an empty list, for an agent whose file is read the way the other four are. `cwd` is the
/// folder of the Thread, for a card that keeps its records by folder (Gemini CLI, dsh).
fn card_rows(product: Product, cwd: &Path, id: &str) -> Option<Vec<PreviewRow>> {
    product.spec().asked_sessions.filter(|store| store.reads_tail()).map(|store| store.tail_in(cwd, id, EXCHANGES))
}

/// The preview of the session `id` of `product` that was in `cwd`, as the files of this computer say it: none (an empty list, and no error) where
/// the agent has no reader, the file is not there, is empty, cannot be read, or has nothing said in it.
pub fn preview_here(product: Product, cwd: &Path, id: &str) -> Vec<PreviewRow> {
    if !has_preview(product) || !valid_session_id(id) {
        return Vec::new();
    }
    if let Some(rows) = card_rows(product, cwd, id) {
        return rows;
    }
    let Some(homes) = Homes::here() else { return Vec::new() };
    preview_in(&homes, product, cwd, id)
}

/// The same with the homes of the agents given (a card that reads its own record has no use for them: it finds its record where the agent keeps it).
pub fn preview_in(homes: &Homes, product: Product, cwd: &Path, id: &str) -> Vec<PreviewRow> {
    if !has_preview(product) {
        return Vec::new();
    }
    if let Some(rows) = card_rows(product, cwd, id) {
        return rows;
    }
    let Some(file) = live::past_of(product, homes, cwd, id).and_then(|past| past.file) else { return Vec::new() };
    last_exchanges(product, &file, EXCHANGES)
}

/// The last `TAIL_BYTES` of the file, and whether that is the whole of it (the first line is then whole too).
pub(crate) fn tail_of(path: &Path) -> Option<(Vec<u8>, bool)> {
    // A rollout that Codex packed has its end where it unpacks to, which is read through all of it.
    if super::codex::is_packed(path) {
        return super::codex::packed_tail(path, TAIL_BYTES);
    }
    let mut file = open_regular(path)?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::with_capacity((len - start).min(TAIL_BYTES) as usize);
    // One byte more than was counted would be a file that grew while it was read: it is not waited for.
    file.take(TAIL_BYTES).read_to_end(&mut bytes).ok()?;
    Some((bytes, start == 0))
}

/// What one line of a session file says, in the words of the agent that wrote it: what the person asked and what the agent said, in the order
/// they stand in the line. The rules are those of the agent's card for a brief (`VendorSessionStore::handoff_line`), without the cut and the
/// hiding of secrets that a brief makes: the Thread shows the person their own conversation.
fn said_in(product: Product, line: &Value, into: &mut Vec<PreviewRow>) {
    let at = said_at(product, line);
    let mut say = |user: bool, text: &str| {
        // What Claude Code writes where the person stopped it is a line of the session that nobody typed (b778): the replay leaves it out
        // (`acp::transcript`), so the preview that the replay takes the place of leaves it out too, for every agent, as it would be a message of the
        // person and would count as an exchange of its own.
        let nobody_typed_it = user && crate::sessions::is_stop_marker(text);
        if !text.trim().is_empty() && !nobody_typed_it {
            into.push(PreviewRow { user, text: text.trim().to_string(), at });
        }
    };
    match product.spec().session.format {
        Some(crate::sessions::SessionFormat::Claude) => {
            // A helper's line, a note for the agent and the summary of a compaction were said by nobody of this session, whatever their words are.
            if is_unsaid(line) {
                return;
            }
            let message = line.get("message").unwrap_or(&Value::Null);
            match line.get("type").and_then(Value::as_str) {
                Some("user") => {
                    let words = words_of(message.get("content").unwrap_or(&Value::Null));
                    if !words.trim().is_empty() && !is_added(&words) {
                        say(true, &words);
                    }
                }
                Some("assistant") => {
                    for part in message.get("content").and_then(Value::as_array).into_iter().flatten() {
                        if part.get("type").and_then(Value::as_str) == Some("text") {
                            say(false, part.get("text").and_then(Value::as_str).unwrap_or_default());
                        }
                    }
                }
                _ => {}
            }
        }
        Some(crate::sessions::SessionFormat::Codex) => {
            if line.get("type").and_then(Value::as_str) != Some("response_item") {
                return;
            }
            let payload = line.get("payload").unwrap_or(&Value::Null);
            if payload.get("type").and_then(Value::as_str) != Some("message") {
                return;
            }
            let words = words_of(payload.get("content").unwrap_or(&Value::Null));
            match payload.get("role").and_then(Value::as_str) {
                Some("user") if !is_added(&words) => say(true, &words),
                Some("assistant") => say(false, &words),
                _ => {}
            }
        }
        // omp and pi write the same lines (pi is where omp comes from).
        Some(crate::sessions::SessionFormat::Omp) => {
            if line.get("type").and_then(Value::as_str) != Some("message") {
                return;
            }
            let message = line.get("message").unwrap_or(&Value::Null);
            match message.get("role").and_then(Value::as_str) {
                Some("user") => {
                    let words = words_of(message.get("content").unwrap_or(&Value::Null));
                    if !is_added(&words) {
                        say(true, &words);
                    }
                }
                Some("assistant") => {
                    for part in message.get("content").and_then(Value::as_array).into_iter().flatten() {
                        if part.get("type").and_then(Value::as_str) == Some("text") {
                            say(false, part.get("text").and_then(Value::as_str).unwrap_or_default());
                        }
                    }
                }
                _ => {}
            }
        }
        Some(crate::sessions::SessionFormat::Dsh) | None => {}
    }
}

/// When the line says that it was written, in milliseconds since 1970, in the place where the agent that wrote it puts the time: the line's own
/// `timestamp` (an ISO 8601 text) for Claude Code, Codex, omp and pi, and for omp and pi the message's own, which is in milliseconds, where the
/// line has none that reads. None where there is no time that reads or it is not after 1970: a preview with no time shows none, and never the
/// time that it was read. The index of the words that were said (`session_index`) stamps each message with it.
pub(crate) fn said_at(product: Product, line: &Value) -> Option<u64> {
    let own = line.get("timestamp").and_then(Value::as_str).and_then(millis_of);
    match product {
        Product::Claude | Product::Codex => own,
        Product::Omp | Product::Pi => {
            let message = line.get("message").and_then(|message| message.get("timestamp")).and_then(Value::as_u64).filter(|millis| *millis > 0);
            message.or(own)
        }
        // Cursor Agent and dsh write no time that reads here (the rows of OpenCode and of Gemini CLI come from their cards, `opencode_tail` and `gemini_sessions`, with the time of each part); `Product` is a view of
        // the cards, so a card that is added later has none until someone writes down where its time is.
        _ => None,
    }
}

/// The rows of the whole lines of `bytes`, the oldest first. The first line is let go of unless `whole_start` says the bytes begin where the
/// file does (it may be the end of a longer line), and so is a last line that is not whole JSON (an agent that is writing, or was ended while it
/// did): a line that is JSON is the same line whether or not it has its end. The tests of the times read the four files' lines through it.
#[cfg(test)]
fn rows_in(product: Product, bytes: &[u8], whole_start: bool) -> Vec<PreviewRow> {
    rows_by(bytes, whole_start, &|line, rows| said_in(product, line, rows))
}

/// What one record (one JSON line) of a session file says: the rows that it holds, the person's words and the agent's, pushed in the order that they stand in it. The card of an agent whose file is
/// read by the card (Grok, Droid, Antigravity) gives `last_exchanges_by` this, and the file is then read as the four files are, from its end, with the same cuts and the same windows.
pub(crate) type RecordReader<'a> = &'a dyn Fn(&Value, &mut Vec<PreviewRow>);

/// The rows of the whole lines of `bytes` that `reads` reads, by the rule of `rows_in`.
fn rows_by(bytes: &[u8], whole_start: bool, reads: RecordReader<'_>) -> Vec<PreviewRow> {
    let mut rows = Vec::new();
    for (at, line) in bytes.split(|byte| *byte == b'\n').enumerate() {
        if (at == 0 && !whole_start) || line.is_empty() || line.len() > MOST_LINE {
            continue;
        }
        // A file that a Windows program saved begins with a mark, and a line that begins with it is not JSON (`os_fs::drop_mark`).
        let line = if at == 0 { crate::os_fs::without_mark(line) } else { line };
        let Ok(value) = serde_json::from_slice::<Value>(line) else { continue };
        reads(&value, &mut rows);
    }
    rows
}

/// A time that a record writes as an ISO 8601 text (`2026-12-11T10:00:00Z`, with fractions or an offset or not) in milliseconds since 1970: none where it does not read or is not after 1970. A preview with no
/// time shows none, and never the time that it was read.
pub(crate) fn millis_of(text: &str) -> Option<u64> {
    crate::limits::rfc3339(text).and_then(|seconds| u64::try_from(seconds).ok()).filter(|seconds| *seconds > 0).map(|seconds| seconds.saturating_mul(1000))
}

/// A message of the person as the replay of the session tells it: the note that Cursio puts before the person's first words (`acp::begins_with_the_note`: the briefing of the Thread and the standing
/// instructions) is the app's and not theirs, so a message that begins with it is the words after the note's last line, and a message that is nothing but the note, or a note that cannot be cut, is no message
/// (`acp::transcript`, which draws the same). An agent that keeps its prompt whole in its own record (Hermes Agent, Devin, Grok, Droid) keeps the note with it.
fn without_the_note(row: PreviewRow) -> Option<PreviewRow> {
    if !row.user || !crate::acp::begins_with_the_note(&row.text) {
        return Some(row);
    }
    let words = crate::acp::after_the_note(&row.text).map(str::trim).filter(|words| !words.is_empty())?.to_string();
    Some(PreviewRow { text: words, ..row })
}

/// The last `exchanges` exchanges of what the rows say: from the person's message that is that far from the end, and not from an answer whose
/// question is not in the bytes that were read. Each row is cut at `MOST_ROW`, and the oldest exchanges go until all the rows weigh no more than
/// `MOST_TEXT`; what is left begins with the person's words, or is nothing. The rows of a Thread that was left (`Workspace::thread_at_once`) are
/// cut by the same rule as the rows of a file, so that the one preview is no heavier than the other. Cursio's own note, which an agent keeps in its first message of the person (`without_the_note`), is not said.
pub fn last_of(rows: Vec<PreviewRow>, exchanges: usize) -> Vec<PreviewRow> {
    let rows: Vec<PreviewRow> = rows.into_iter().filter_map(without_the_note).collect();
    let mut seen = 0;
    let mut from = 0;
    for (at, row) in rows.iter().enumerate().rev() {
        if row.user {
            seen += 1;
            from = at;
            if seen == exchanges {
                break;
            }
        }
    }
    if seen == 0 {
        return Vec::new();
    }
    let mut rows: Vec<PreviewRow> = rows
        .into_iter()
        .skip(from)
        .map(|row| {
            if row.text.chars().count() > MOST_ROW {
                PreviewRow { text: format!("{}\u{2026}", crate::graphemes::head(&row.text, MOST_ROW - 1).trim_end()), ..row }
            } else {
                row
            }
        })
        .collect();
    // The oldest exchange goes whole while the rest is too heavy.
    loop {
        let weight: usize = rows.iter().map(|row| row.text.len()).sum();
        if weight <= MOST_TEXT {
            return rows;
        }
        let next = rows.iter().skip(1).position(|row| row.user).map(|at| at + 1);
        match next {
            Some(next) => {
                rows.drain(..next);
            }
            // One exchange alone is more than the event may carry: its question is what is left, cut to what fits.
            None => {
                rows.truncate(1);
                if let Some(only) = rows.first_mut() {
                    only.text = format!("{}\u{2026}", crate::graphemes::head(&only.text, MOST_TEXT / 8).trim_end());
                }
                return rows;
            }
        }
    }
}

/// The last exchanges of the session in `path`, the oldest first; none where the file cannot be read or has nothing said in it.
pub fn last_exchanges(product: Product, path: &Path, exchanges: usize) -> Vec<PreviewRow> {
    last_exchanges_by(path, exchanges, &|line, rows| said_in(product, line, rows))
}

/// The last exchanges of a session file whose records are read by `reads` (the card's own, for an agent whose file is none of the four): read from the end of the file, cut and weighed as `last_exchanges` does
/// it, and gone back through the windows before the end where the end has none.
pub(crate) fn last_exchanges_by(path: &Path, exchanges: usize, reads: RecordReader<'_>) -> Vec<PreviewRow> {
    let Some((bytes, whole_start)) = tail_of(path) else { return Vec::new() };
    let shown = last_of(rows_by(&bytes, whole_start, reads), exchanges);
    if !shown.is_empty() || whole_start {
        return shown;
    }
    before_the_end(reads, path, bytes.len() as u64, exchanges)
}

/// The last exchanges of a file whose end, as `tail_of` read it (`read` bytes), has none in it: the windows before it, each as long as the first and
/// reaching `MOST_LINE` past where the one after it began, so that a line of that length that lies across the join is whole in one of the two.
/// The first window that has exchanges in it is the answer, and none is read past `WINDOWS`. A rollout that Codex packed is read through all of it by
/// `tail_of` and has no end to go back from.
fn before_the_end(reads: RecordReader<'_>, path: &Path, read: u64, exchanges: usize) -> Vec<PreviewRow> {
    if super::codex::is_packed(path) {
        return Vec::new();
    }
    let Some(mut file) = open_regular(path) else { return Vec::new() };
    let Some(len) = file.metadata().ok().map(|meta| meta.len()) else { return Vec::new() };
    // Where the first window began: a file that has grown since is a little later, and then the windows overlap and none is skipped.
    let mut end = len.saturating_sub(read);
    for _ in 1..WINDOWS {
        if end == 0 {
            break;
        }
        let start = end.saturating_sub(TAIL_BYTES);
        let stop = end.saturating_add(MOST_LINE as u64).min(len);
        let mut window = Vec::with_capacity((stop - start).min(TAIL_BYTES + MOST_LINE as u64) as usize);
        if file.seek(SeekFrom::Start(start)).is_err() || (&mut file).take(stop - start).read_to_end(&mut window).is_err() {
            break;
        }
        // A last line that is cut where the window ends is no JSON and is let go of, as one that an agent is still writing is.
        let shown = last_of(rows_by(&window, start == 0, reads), exchanges);
        if !shown.is_empty() {
            return shown;
        }
        end = start;
    }
    Vec::new()
}

#[cfg(test)]
#[path = "tail_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tail_times_tests.rs"]
mod times_tests;

#[cfg(test)]
#[path = "tail_stop_tests.rs"]
mod stop_tests;

#[cfg(test)]
#[path = "tail_compact_tests.rs"]
mod compact_tests;

#[cfg(test)]
#[path = "dsh_tail_tests.rs"]
mod dsh_tests;
