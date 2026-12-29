//! Reads a `dsh` (`@deepseek-ai/dsh`) session's conversation log from disk when `dsh --profile acp` opens a
//! session via `session/resume` without replaying `session/update` notifications.
//!
//! `dsh` stores each session under `<DSH_HOME or ~/.dsh>/sessions/<project_key>/<session_segment>/session.v3.jsonl.zstd`
//! as a sequence of concatenated Zstandard frames (frame 0 holds the `"session"` header line; each subsequent append batch
//! is its own frame of JSONL event records).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ruzstd::decoding::errors::{FrameDecoderError, ReadFrameHeaderError};
use ruzstd::decoding::{BlockDecodingStrategy, FrameDecoder};
use serde_json::{Value, json};

/// Maximum number of conversational `session/update` items replayed from a local `dsh` session log.
pub const MAX_REPLAY_MESSAGES: usize = 500;

/// A log that decodes to more text than this is let go of, whole, by every reader that decodes one (`decode_bytes_within`): a few kilobytes of Zstandard can stand for hundreds of
/// megabytes of one letter, and the thread that reads a log (a switch, a list of sessions, the replay of a session that is opened) is not to hold them. A session's own log is far
/// under it (a log of 64 MiB of text is a session of days); past it nothing is read, and each reader says what it says of a log that cannot be read.
pub const MOST_TEXT: usize = 64 << 20;

/// Little-endian magic bytes of a standard Zstandard frame (`0xFD2FB528`).
const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

/// The `source.kind` that dsh's superagent puts on what it delivers into a worker's session: the mandate that starts the worker, and what it relays to it after (`form: relay`).
const SUPERAGENT: &str = "dsh-superagent";

/// The most of the mandate that the Thread of a worker shows, in characters: a ticket's brief is a page, and the Thread opens with it, not with a book.
const MOST_MANDATE: usize = 4000;

/// The mandate as the Thread shows it: its text, cut at a whole letter where it is over `MOST_MANDATE`, with an ellipsis at the cut.
fn cut_mandate(text: &str) -> String {
    let head = crate::graphemes::head(text, MOST_MANDATE);
    if head.len() < text.len() { format!("{head}\u{2026}") } else { head.to_string() }
}

/// What was read from a `dsh` session log on disk.
#[derive(Debug, Clone, PartialEq)]
pub struct History {
    /// The ACP `session/update` objects in chronological order, ready for `Engine::updated`.
    pub updates: Vec<Value>,
    /// How many earlier conversational updates were omitted when the log exceeded `MAX_REPLAY_MESSAGES`.
    pub omitted: usize,
}

/// Loads a `dsh` session's history from `$DSH_HOME/sessions`, `~/.dsh/sessions`, or an ancestor `.dsh/sessions` of `cwd`.
///
/// Returns `Some(History)` when a valid session file was found on disk (even if `updates` is empty for a brand-new
/// 0-turn session), or `None` when no session file exists or its bytes cannot be decoded as a session log.
pub fn load(session_id: &str, cwd: &Path) -> Option<History> {
    if let Some(history) = load_from(&crate::asked::dsh_sessions(), session_id, cwd) {
        return Some(history);
    }
    for ancestor in cwd.ancestors() {
        let local_sessions = ancestor.join(".dsh").join("sessions");
        if local_sessions.is_dir()
            && let Some(history) = load_from(&local_sessions, session_id, cwd)
        {
            return Some(history);
        }
    }
    None
}

/// Loads a `dsh` session's history from an explicit `sessions` root directory.
pub fn load_from(sessions_dir: &Path, session_id: &str, cwd: &Path) -> Option<History> {
    let path = find_session_file(sessions_dir, session_id, cwd)?;
    load_file(&path, MAX_REPLAY_MESSAGES)
}

/// Reads and parses a single `dsh` session log file (`.jsonl.zstd`, `.jsonl.zst`, or `.jsonl`). A log whose file is over `vendors::dsh::MOST_LOG` bytes, the size that every other reader of
/// a dsh log takes, is let go of unread, and one whose text is over `MOST_TEXT` is let go of whole: as one that cannot be decoded is, the session opens with no replay, and not with the
/// newest of five hundred messages out of a file that was held entire to find them.
pub fn load_file(path: &Path, max_messages: usize) -> Option<History> {
    let bytes = crate::import::read_limited(path, crate::vendors::dsh::MOST_LOG).ok()?;
    let text = decode_bytes_within(&bytes, MOST_TEXT)?;
    parse_jsonl(&text, max_messages)
}

/// The last `exchanges` exchanges of the session `session_id` of dsh in `cwd`, for the preview that a Thread that goes back to it shows while dsh starts (`sessions::tail`): what the person said and
/// what the agent said, read from the log as the replay reads it (`load`: the same bounds, `MOST_TEXT` of text and the newest of `MAX_REPLAY_MESSAGES`), so that the replay that takes their place
/// tells the same words. Empty where there is no log, it cannot be decoded or it has nothing said in it.
pub fn tail_rows(cwd: &Path, session_id: &str, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
    match load(session_id, cwd) {
        Some(history) => rows_of(&history, exchanges),
        None => Vec::new(),
    }
}

/// The words of the replay `history`, as rows of a preview: the person's messages and the agent's, and no tool call, thought or note. The mandate that a superagent gave a worker's session is a quiet note
/// in the Thread (`Event::Mandate`) and not a message of the person's, so it is no row. A message of several blocks is one row, as it is one message in the Thread, and the oldest exchanges go as
/// `sessions::tail::last_of` cuts them.
pub fn rows_of(history: &History, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
    let mut rows: Vec<crate::chat::PreviewRow> = Vec::new();
    let mut last_id: Option<&str> = None;
    for update in &history.updates {
        let user = match update.get("sessionUpdate").and_then(Value::as_str) {
            Some("user_message_chunk") if update.get("mandate").and_then(Value::as_bool) != Some(true) => true,
            Some("agent_message_chunk") => false,
            _ => continue,
        };
        let Some(text) = update.pointer("/content/text").and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty()) else { continue };
        let id = update.get("messageId").and_then(Value::as_str);
        let goes_on = id.is_some() && id == last_id && rows.last().is_some_and(|row| row.user == user);
        if goes_on && let Some(row) = rows.last_mut() {
            row.text.push_str("\n\n");
            row.text.push_str(text);
        } else {
            // The time of the record that the message was made from (`parse_jsonl`), and none for a record that has none: a window never puts the moment it loaded the session in its place
            // (`PreviewRow::at`). A message that goes on keeps the time of the record that began it.
            rows.push(crate::chat::PreviewRow { user, text: text.to_string(), at: update.get("time").and_then(Value::as_u64) });
        }
        last_id = id;
    }
    crate::sessions::tail::last_of(rows, exchanges)
}

/// How many records from the head of a log `title_of` looks into for the title: a rename comes right after the session is made (a superagent names a worker's session for its ticket
/// at once), and dsh's own title of a session is written after its first turn; a log is not read to its end for one.
const TITLE_RECORDS: usize = 400;

/// The most of a title that is taken: a title is a line of a list, and one that a log makes a page of is cut.
const MOST_TITLE: usize = 200;

/// The title that dsh's log of a session says it was given (`session/title`: dsh's own, and the one a superagent gives a worker's session, which is its ticket's title), none where the log has
/// none, is not there, is over `vendors::dsh::MOST_LOG` bytes or cannot be decoded. Of the records at the head of the log the last title is the one: a rename that came later wins.
/// `dsh`'s own list of sessions (`session/list`) says no title, so the Sessions panel asks the log (b2571).
pub fn title_of(sessions_dir: &Path, session_id: &str, cwd: &Path) -> Option<String> {
    let file = find_session_file(sessions_dir, session_id, cwd)?;
    let bytes = std::fs::metadata(&file).ok().filter(|meta| meta.len() <= crate::vendors::dsh::MOST_LOG).and_then(|_| std::fs::read(&file).ok())?;
    let text = decode_bytes_within(&bytes, MOST_TEXT)?;
    let title = text
        .lines()
        .take(TITLE_RECORDS)
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|record| record.get("event").or_else(|| record.get("type")).and_then(Value::as_str) == Some("session/title"))
        .filter_map(|record| record.get("data").unwrap_or(&record).get("title").and_then(Value::as_str).map(str::trim).filter(|title| !title.is_empty()).map(str::to_string))
        .last()?;
    Some(crate::graphemes::head(&title, MOST_TITLE).to_string())
}

/// Finds the highest-generation log file (`session.v<N>.jsonl.zstd` / `.jsonl`) for `(session_id, cwd)` under `sessions_dir`.
pub fn find_session_file(sessions_dir: &Path, session_id: &str, cwd: &Path) -> Option<PathBuf> {
    let id = session_id.trim();
    if id.is_empty() {
        return None;
    }

    let mut segments = Vec::with_capacity(3);
    let seg_primary = crate::asked::dsh_segment(id);
    segments.push(seg_primary.clone());
    let alt_id = match id.strip_prefix("session-") {
        Some(rest) if !rest.is_empty() => rest.to_string(),
        _ => format!("session-{id}"),
    };
    let seg_alt = crate::asked::dsh_segment(&alt_id);
    if seg_alt != seg_primary {
        segments.push(seg_alt);
    }
    if !segments.iter().any(|s| s == id) && !id.contains('/') && !id.contains('\\') && id != "." && id != ".." {
        segments.push(id.to_string());
    }

    let mut project_dirs = Vec::with_capacity(2);
    let cwd_str = cwd.to_string_lossy();
    let primary_key = if cwd_str.is_empty() {
        "_no-cwd".to_string()
    } else {
        crate::asked::dsh_project_key(&cwd_str)
    };
    project_dirs.push(sessions_dir.join(&primary_key));

    if !cwd_str.is_empty()
        && let Ok(canon) = crate::os_fs::canonical(cwd)
    {
        let canon_str = canon.to_string_lossy();
        if canon_str != cwd_str {
            let canon_key = crate::asked::dsh_project_key(&canon_str);
            if canon_key != primary_key {
                project_dirs.push(sessions_dir.join(canon_key));
            }
        }
    }

    for project_dir in &project_dirs {
        if let Some(found) = find_in_project_dir(project_dir, &segments) {
            return Some(found);
        }
    }

    // Fallback: scan other project directories under `sessions_dir` (matching `dsh`'s `JsonlSessionPersistence.findLog`),
    // picking the most recently modified match if the session was created from another working directory.
    let mut best: Option<(u64, PathBuf)> = None;
    if let Ok(entries) = std::fs::read_dir(sessions_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if project_dirs.contains(&path) || !path.is_dir() {
                continue;
            }
            if let Some(found) = find_in_project_dir(&path, &segments) {
                let mtime = std::fs::metadata(&found)
                    .and_then(|m| m.modified())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).map_err(std::io::Error::other))
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                if best.as_ref().is_none_or(|(best_time, _)| mtime >= *best_time) {
                    best = Some((mtime, found));
                }
            }
        }
    }
    best.map(|(_, path)| path)
}

fn find_in_project_dir(project_dir: &Path, segments: &[String]) -> Option<PathBuf> {
    for seg in segments {
        let candidate = project_dir.join(seg);
        if let Some(file) = resolve_generation_in_entry(&candidate) {
            return Some(file);
        }
        for ext in ["jsonl.zstd", "jsonl.zst", "jsonl"] {
            let direct = project_dir.join(format!("{seg}.{ext}"));
            if direct.is_file() {
                return Some(direct);
            }
        }
    }
    None
}

/// Resolves the highest generation file inside a session directory (`session.v3.jsonl.zstd`, `session.jsonl.zstd`, etc.).
fn resolve_generation_in_entry(entry: &Path) -> Option<PathBuf> {
    if entry.is_file() {
        return Some(entry.to_path_buf());
    }
    let dir = std::fs::read_dir(entry).ok()?;
    let mut best: Option<((u32, u8, bool), PathBuf)> = None;
    for item in dir.flatten() {
        let path = item.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some((version, format_rank)) = parse_generation_filename(name) else {
            continue;
        };
        let Ok(meta) = item.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let non_empty = meta.len() > 0;
        let key = (version, format_rank, non_empty);
        if best.as_ref().is_none_or(|(best_key, _)| key > *best_key) {
            best = Some((key, path));
        }
    }
    best.map(|(_, path)| path)
}

/// Parses `session.v<N>.jsonl.zstd` / `session.jsonl.zstd` / `.jsonl.zst` / `.jsonl` into `(version, format_rank)`.
fn parse_generation_filename(name: &str) -> Option<(u32, u8)> {
    let rest = name.strip_prefix("session")?;
    let (version_part, ext_rank) = if let Some(v) = rest.strip_suffix(".jsonl.zstd") {
        (v, 3u8)
    } else if let Some(v) = rest.strip_suffix(".jsonl.zst") {
        (v, 2u8)
    } else {
        let v = rest.strip_suffix(".jsonl")?;
        (v, 1u8)
    };
    if version_part.is_empty() {
        return Some((0, ext_rank));
    }
    let digits = version_part.strip_prefix(".v")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let version = digits.parse::<u32>().ok()?;
    Some((version, ext_rank))
}

/// `decode_bytes_within` with no limit, for a test that wants the whole text of a log. Nothing in the app decodes without a limit: a reader that did would hold a whole bomb.
#[cfg(any(test, test_support))]
pub fn decode_bytes(bytes: &[u8]) -> Option<String> {
    decode_bytes_within(bytes, usize::MAX)
}

/// Decompresses concatenated Zstandard frames (or plain UTF-8 JSONL) into a string, giving up whole (nothing, not the part that fitted) once the text would be longer than `most` bytes.
///
/// If a trailing or intermediate frame is truncated or corrupt (for example after an unclean shutdown), all valid frames before and after it are still recovered. A frame can be a few
/// bytes on disk and hundreds of megabytes decoded, so a reader that only looks into a log for what it said last (`vendors::session_picks_dsh`) is given room for a session and no more
/// (`MOST_TEXT`), and is not made to hold the rest.
pub fn decode_bytes_within(bytes: &[u8], most: usize) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    if !starts_with_zstd_or_skippable(bytes) {
        let trimmed = bytes.iter().copied().find(|b| !b.is_ascii_whitespace());
        if trimmed == Some(b'{') {
            return (bytes.len() <= most).then(|| String::from_utf8_lossy(bytes).into_owned());
        }
        let first_magic = find_next_zstd_magic(bytes)?;
        return decode_zstd_frames(&bytes[first_magic..], most);
    }
    decode_zstd_frames(bytes, most)
}

fn starts_with_zstd_or_skippable(bytes: &[u8]) -> bool {
    if bytes.len() < 4 {
        return false;
    }
    if bytes[..4] == ZSTD_MAGIC {
        return true;
    }
    let magic = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    (magic & 0xFFFF_FFF0) == 0x184D_2A50
}

fn find_next_zstd_magic(bytes: &[u8]) -> Option<usize> {
    bytes.windows(4).position(|w| w == ZSTD_MAGIC)
}

fn decode_zstd_frames(bytes: &[u8], most: usize) -> Option<String> {
    let mut out = Vec::new();
    let mut decoder = FrameDecoder::new();
    let mut rest = bytes;
    let mut decoded_any_frame = false;

    while !rest.is_empty() {
        let before = rest.len();
        match decoder.reset(&mut rest) {
            Ok(()) => {
                let mut frame_failed = false;
                while !decoder.is_finished() {
                    match decoder.decode_blocks(&mut rest, BlockDecodingStrategy::UptoBytes(64 * 1024)) {
                        Ok(_) => {
                            let _ = decoder.collect_to_writer(&mut out);
                        }
                        Err(_) => {
                            let _ = decoder.collect_to_writer(&mut out);
                            frame_failed = true;
                            break;
                        }
                    }
                    // Looked at after every piece of 64 KiB that was decoded, so that a frame that is run-length blocks of nothing is let go of before it is held.
                    if out.len() > most {
                        return None;
                    }
                }
                if !frame_failed {
                    decoded_any_frame = true;
                    let _ = decoder.collect_to_writer(&mut out);
                    if out.len() > most {
                        return None;
                    }
                } else {
                    let search_in = if rest.len() == before && !rest.is_empty() { &rest[1..] } else { rest };
                    if let Some(next) = find_next_zstd_magic(search_in) {
                        rest = &search_in[next..];
                        continue;
                    } else {
                        break;
                    }
                }
            }
            Err(FrameDecoderError::ReadFrameHeaderError(ReadFrameHeaderError::SkipFrame { length, .. })) => {
                let skip = (length as usize).min(rest.len());
                rest = &rest[skip..];
                decoded_any_frame = true;
            }
            Err(_) => {
                let search_in = if rest.len() == before && !rest.is_empty() { &rest[1..] } else { rest };
                if let Some(next) = find_next_zstd_magic(search_in) {
                    rest = &search_in[next..];
                    continue;
                } else {
                    break;
                }
            }
        }
        if rest.len() == before {
            break;
        }
    }

    if (!decoded_any_frame && out.is_empty()) || out.len() > most {
        return None;
    }
    Some(String::from_utf8_lossy(&out).into_owned())
}

/// Parses decoded JSONL text from a `dsh` session log into ACP `session/update` payloads.
pub fn parse_jsonl(text: &str, max_messages: usize) -> Option<History> {
    let mut valid_objects = 0usize;
    let mut title: Option<String> = None;
    let mut updates: Vec<Value> = Vec::new();
    let mut emitted_tools: HashSet<String> = HashSet::new();
    // The place among the updates of the mandate that a superagent gave the session, once it is told (b2571).
    let mut mandate: Option<usize> = None;

    for (line_idx, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(record) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let Some(obj) = record.as_object() else {
            continue;
        };
        valid_objects += 1;

        // Replacement events (`surfaceOp: {"op": "replace", ...}`) are model-only compaction/pruning stubs in `dsh`.
        if obj
            .get("surfaceOp")
            .and_then(Value::as_object)
            .and_then(|op| op.get("op"))
            .and_then(Value::as_str)
            == Some("replace")
        {
            continue;
        }

        let kind = obj.get("type").and_then(Value::as_str).unwrap_or_default();
        let seq = obj.get("seq").and_then(Value::as_u64).unwrap_or((line_idx + 1) as u64);
        let data = obj.get("data").unwrap_or(&record);
        // When dsh wrote the record, in milliseconds since 1970: the messages made from it carry it, for the preview (`rows_of`). A record with no time that reads leaves it out.
        let time = obj.get("time").and_then(Value::as_u64).filter(|millis| *millis > 0);

        match kind {
            "session" => {}
            "session/title" => {
                if let Some(t) = data.get("title").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                    title = Some(t.to_string());
                }
            }
            "user/message" => {
                let source_kind = data
                    .get("source")
                    .or_else(|| data.pointer("/message/source"))
                    .and_then(|s| s.get("kind"))
                    .and_then(Value::as_str);
                let content = data
                    .get("content")
                    .or_else(|| data.pointer("/message/content"))
                    .or_else(|| data.get("text"));
                // What dsh's superagent delivers into a worker's session carries its own source, so that it is never taken for a message of a person's. The first of it is the mandate, what the
                // worker was asked to do, and it is the first message of the worker's Thread (b2571: the Thread opened with the worker's reply and said nothing of what it answered); what the
                // superagent delivers after it is left out, as it was.
                let from_superagent = source_kind == Some(SUPERAGENT);
                // `dsh` plugins inject system/context blocks as `user/message` with `data.source.kind != "user"`.
                if source_kind.is_some_and(|k| k != "user") && !(from_superagent && mandate.is_none()) {
                    continue;
                }
                let mut user_text = extract_content_text(content);
                if from_superagent {
                    user_text = cut_mandate(user_text.trim());
                }
                if !user_text.is_empty() {
                    let msg_id = data
                        .get("id")
                        .or_else(|| data.pointer("/message/id"))
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("user-{seq}"));
                    let mut update = json!({
                        "sessionUpdate": "user_message_chunk",
                        "messageId": msg_id,
                        "content": { "type": "text", "text": user_text }
                    });
                    // The mandate carries a mark, so that the engine says it as a quiet note and not as a message of the person's (`Event::Mandate`, b3851).
                    if from_superagent {
                        mandate = Some(updates.len());
                        update["mandate"] = json!(true);
                    }
                    updates.push(stamped(update, time));
                }
            }
            "assistant/message" => {
                let msg = data.get("message").unwrap_or(data);
                let msg_id = msg
                    .get("id")
                    .or_else(|| data.get("id"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("assistant-{seq}"));
                let content = msg.get("content").or_else(|| data.get("content")).or_else(|| data.get("text"));
                match content {
                    Some(Value::String(s)) if !s.is_empty() => {
                        updates.push(stamped(
                            json!({
                                "sessionUpdate": "agent_message_chunk",
                                "messageId": msg_id,
                                "content": { "type": "text", "text": s }
                            }),
                            time,
                        ));
                    }
                    Some(Value::Array(blocks)) => {
                        for block in blocks {
                            match block.get("type").and_then(Value::as_str) {
                                Some("reasoning" | "thinking") => {
                                    if let Some(thought) = block
                                        .get("text")
                                        .or_else(|| block.get("thinking"))
                                        .and_then(Value::as_str)
                                        .filter(|s| !s.is_empty())
                                    {
                                        updates.push(json!({
                                            "sessionUpdate": "agent_thought_chunk",
                                            "content": { "type": "text", "text": thought }
                                        }));
                                    }
                                }
                                Some("text") | None => {
                                    if let Some(text) = block.get("text").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                                        updates.push(stamped(
                                            json!({
                                                "sessionUpdate": "agent_message_chunk",
                                                "messageId": msg_id,
                                                "content": { "type": "text", "text": text }
                                            }),
                                            time,
                                        ));
                                    }
                                }
                                Some("tool-call" | "tool_call" | "tool_use" | "toolCall") => {
                                    if let Some(tc) = build_tool_call_update(block, &mut emitted_tools) {
                                        updates.push(tc);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            "tool/call" => {
                if let Some(tc) = build_tool_call_update(data, &mut emitted_tools) {
                    updates.push(tc);
                }
            }
            "tool/result" => {
                append_tool_result_updates(data, &mut emitted_tools, &mut updates);
            }
            "todo/write" => {
                if let Some(todos) = data.get("todos").and_then(Value::as_array) {
                    let entries: Vec<Value> = todos
                        .iter()
                        .filter_map(|item| {
                            let content = item.get("content").and_then(Value::as_str)?.trim();
                            if content.is_empty() {
                                return None;
                            }
                            let status = item.get("status").and_then(Value::as_str).unwrap_or("pending");
                            Some(json!({
                                "content": content,
                                "status": status,
                                "priority": "medium"
                            }))
                        })
                        .collect();
                    updates.push(json!({
                        "sessionUpdate": "plan",
                        "entries": entries
                    }));
                }
            }
            _ => {}
        }
    }

    if valid_objects == 0 {
        return None;
    }

    // A log that holds the mandate and nothing the worker said is a session that nothing was said in, as it was when the mandate was left out: there is nothing in it to go back to.
    if mandate.is_some() && updates.len() == 1 {
        updates.clear();
        mandate = None;
    }

    let mut omitted = 0usize;
    if max_messages > 0 && updates.len() > max_messages {
        let mut start = updates.len() - max_messages;
        // Avoid starting on a `tool_call_update` whose `tool_call` was in the omitted prefix.
        while start < updates.len()
            && updates[start].get("sessionUpdate").and_then(Value::as_str) == Some("tool_call_update")
        {
            start += 1;
        }
        if start >= updates.len() {
            start = updates.len() - max_messages;
        }
        // The mandate is the one thing of the beginning that stays: a worker that has been at work for hours has a long log, and what it was asked is what its Thread opens with.
        let kept = mandate.filter(|at| *at < start).map(|at| updates[at].clone());
        omitted = start - usize::from(kept.is_some());
        updates.drain(..start);
        if omitted > 0 {
            updates.insert(
                0,
                json!({
                    "sessionUpdate": "agent_thought_chunk",
                    "content": {
                        "type": "text",
                        "text": format!("({omitted} earlier items omitted)")
                    }
                }),
            );
        }
        if let Some(first) = kept {
            updates.insert(0, first);
        }
    }

    if let Some(title) = title {
        updates.insert(
            0,
            json!({
                "sessionUpdate": "session_info_update",
                "title": title
            }),
        );
    }

    Some(History { updates, omitted })
}

/// `update` with the time of the record that it was made from (`time`, milliseconds since 1970), where the record has one: the preview reads it as when the message was said (`rows_of`).
fn stamped(mut update: Value, time: Option<u64>) -> Value {
    if let Some(millis) = time {
        update["time"] = json!(millis);
    }
    update
}

fn extract_content_text(content: Option<&Value>) -> String {
    let Some(content) = content else {
        return String::new();
    };
    match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => {
            let mut parts = Vec::new();
            for block in blocks {
                match block.get("type").and_then(Value::as_str) {
                    Some("text") | None => {
                        if let Some(t) = block.get("text").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                            parts.push(t.to_string());
                        }
                    }
                    Some("image") => parts.push("[image]".to_string()),
                    _ => {}
                }
            }
            parts.join("\n\n")
        }
        Value::Object(_) => content
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        _ => String::new(),
    }
}

fn build_tool_call_update(raw: &Value, emitted_tools: &mut HashSet<String>) -> Option<Value> {
    let call_id = raw
        .get("callId")
        .or_else(|| raw.get("toolCallId"))
        .or_else(|| raw.get("id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    if !emitted_tools.insert(call_id.to_string()) {
        return None;
    }
    let name = raw
        .get("name")
        .or_else(|| raw.get("title"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("tool");
    let raw_args = raw
        .get("arguments")
        .or_else(|| raw.get("input"))
        .or_else(|| raw.get("rawInput"));
    let parsed_input = match raw_args {
        Some(Value::String(s)) => serde_json::from_str::<Value>(s).unwrap_or_else(|_| Value::String(s.clone())),
        Some(v) if !v.is_null() => v.clone(),
        _ => json!({}),
    };
    Some(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": call_id,
        "name": name,
        "title": name,
        "kind": "other",
        "status": "in_progress",
        "rawInput": parsed_input
    }))
}

fn append_tool_result_updates(data: &Value, emitted_tools: &mut HashSet<String>, updates: &mut Vec<Value>) {
    let fallback_call_id = data
        .pointer("/message/source/callId")
        .or_else(|| data.get("callId"))
        .or_else(|| data.get("toolCallId"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(items) = data.pointer("/message/content").and_then(Value::as_array) {
        let mut matched_tool_result = false;
        for item in items {
            if item.get("type").and_then(Value::as_str) == Some("tool-result") {
                matched_tool_result = true;
                let Some(call_id) = item
                    .get("toolCallId")
                    .or_else(|| item.get("callId"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .or(fallback_call_id)
                else {
                    continue;
                };
                ensure_tool_started(call_id, data, emitted_tools, updates);
                let is_error = item
                    .get("isError")
                    .or_else(|| data.get("isError"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let content = to_acp_tool_content(item.get("content"));
                updates.push(json!({
                    "sessionUpdate": "tool_call_update",
                    "toolCallId": call_id,
                    "status": if is_error { "failed" } else { "completed" },
                    "content": content
                }));
            }
        }
        if matched_tool_result {
            return;
        }
    }

    let Some(call_id) = fallback_call_id else {
        return;
    };
    ensure_tool_started(call_id, data, emitted_tools, updates);
    let is_error = data
        .get("isError")
        .or_else(|| data.pointer("/message/isError"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let raw_content = data
        .get("content")
        .or_else(|| data.get("output"))
        .or_else(|| data.pointer("/message/content"));
    let content = to_acp_tool_content(raw_content);
    updates.push(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": call_id,
        "status": if is_error { "failed" } else { "completed" },
        "content": content
    }));
}

fn ensure_tool_started(call_id: &str, data: &Value, emitted_tools: &mut HashSet<String>, updates: &mut Vec<Value>) {
    if emitted_tools.insert(call_id.to_string()) {
        let name = data
            .get("name")
            .or_else(|| data.get("toolName"))
            .or_else(|| data.pointer("/message/source/toolName"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("tool");
        updates.push(json!({
            "sessionUpdate": "tool_call",
            "toolCallId": call_id,
            "name": name,
            "title": name,
            "kind": "other",
            "status": "in_progress",
            "rawInput": {}
        }));
    }
}

fn to_acp_tool_content(raw: Option<&Value>) -> Vec<Value> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    match raw {
        Value::String(s) if !s.is_empty() => {
            vec![json!({ "type": "content", "content": { "type": "text", "text": s } })]
        }
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| match block {
                Value::String(s) if !s.is_empty() => {
                    Some(json!({ "type": "content", "content": { "type": "text", "text": s } }))
                }
                Value::Object(_) => {
                    if block.get("type").and_then(Value::as_str) == Some("content") && block.get("content").is_some() {
                        return Some(block.clone());
                    }
                    let text = block.get("text").and_then(Value::as_str).filter(|s| !s.is_empty())?;
                    Some(json!({ "type": "content", "content": { "type": "text", "text": text } }))
                }
                _ => None,
            })
            .collect(),
        Value::Object(_) => {
            if let Some(text) = raw.get("text").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                vec![json!({ "type": "content", "content": { "type": "text", "text": text } })]
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruzstd::encoding::{CompressionLevel, compress_to_vec};

    fn zstd_frame(text: &str) -> Vec<u8> {
        compress_to_vec(text.as_bytes(), CompressionLevel::Uncompressed)
    }

    fn write_session_frames(sessions_dir: &Path, cwd: &str, session_id: &str, filename: &str, frames: &[&str]) -> PathBuf {
        let project = sessions_dir.join(crate::asked::dsh_project_key(cwd));
        let dir = project.join(crate::asked::dsh_segment(session_id));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(filename);
        let mut bytes = Vec::new();
        for frame in frames {
            bytes.extend_from_slice(&zstd_frame(frame));
        }
        std::fs::write(&file, bytes).unwrap();
        file
    }

    #[test]
    fn a_session_with_no_generation_in_its_filename_replays_until_a_numbered_log_exists() {
        let home = crate::testkit::scratch::Scratch::new("dsh-unnumbered");
        let cwd = "/project";
        let turn = "{\"type\":\"user/message\",\"seq\":1,\"data\":{\"source\":{\"kind\":\"user\"},\"content\":[{\"type\":\"text\",\"text\":\"first question\"}]}}\n";
        for (index, filename) in ["session.jsonl", "session.jsonl.zst", "session.jsonl.zstd"].into_iter().enumerate() {
            let root = home.create().join(index.to_string());
            if filename == "session.jsonl" {
                let folder = root.join(crate::asked::dsh_project_key(cwd)).join(crate::asked::dsh_segment("example"));
                std::fs::create_dir_all(&folder).unwrap();
                std::fs::write(folder.join(filename), turn).unwrap();
            } else {
                write_session_frames(&root, cwd, "example", filename, &[turn]);
            }
            let history = load_from(&root, "example", Path::new(cwd)).expect("the log of the resumed session");
            assert_eq!(history.updates[0]["content"]["text"], "first question");
            let newest = write_session_frames(&root, cwd, "example", "session.v3.jsonl", &[turn]);
            assert_eq!(find_session_file(&root, "example", Path::new(cwd)), Some(newest));
        }
        for other in ["sessionv3.jsonl", "session..jsonl", "session.v.jsonl"] {
            assert!(parse_generation_filename(other).is_none());
        }
    }

    #[test]
    fn locates_and_decodes_concatenated_zstd_frames_across_session_id_forms() {
        let tmp = std::env::temp_dir().join(format!("cursio-dsh-hist-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let cwd = "/Users/alice/Projects/demo";

        let header = "{\"type\":\"session\",\"version\":3,\"id\":\"session-abc-123\",\"createdAt\":1700000000000,\"cwd\":\"/Users/alice/Projects/demo\"}\n";
        let turn1 = concat!(
            "{\"type\":\"user/message\",\"seq\":1,\"time\":1700000000100,\"data\":{\"id\":\"u1\",\"source\":{\"kind\":\"user\"},\"content\":[{\"type\":\"text\",\"text\":\"Hello from dsh\"}]},\"surfaceOp\":\"append\"}\n",
            "{\"type\":\"user/message\",\"seq\":2,\"time\":1700000000101,\"data\":{\"id\":\"u-plugin\",\"source\":{\"kind\":\"plugin\",\"plugin\":\"@deepseek-ai/dsh-system-prompt\"},\"content\":[{\"type\":\"text\",\"text\":\"INTERNAL SYSTEM PROMPT\"}]},\"surfaceOp\":\"append\"}\n",
            "{\"type\":\"session/title\",\"seq\":3,\"time\":1700000000102,\"data\":{\"title\":\"Greeting session\"}}\n"
        );
        let turn2 = concat!(
            "{\"type\":\"assistant/message\",\"seq\":4,\"time\":1700000000200,\"data\":{\"turn\":1,\"step\":1,\"message\":{\"id\":\"a1\",\"role\":\"assistant\",\"content\":[{\"type\":\"reasoning\",\"text\":\"Thinking about greeting\"},{\"type\":\"text\",\"text\":\"Let me run a check.\"},{\"type\":\"tool-call\",\"id\":\"call_1\",\"name\":\"bash\",\"arguments\":\"{\\\"command\\\":\\\"echo hi\\\"}\"}]}}}\n",
            "{\"type\":\"tool/call\",\"seq\":5,\"time\":1700000000201,\"data\":{\"turn\":1,\"step\":1,\"callId\":\"call_1\",\"name\":\"bash\",\"arguments\":\"{\\\"command\\\":\\\"echo hi\\\"}\"}}\n",
            "{\"type\":\"tool/result\",\"seq\":6,\"time\":1700000000250,\"data\":{\"turn\":1,\"step\":1,\"message\":{\"source\":{\"kind\":\"tool\",\"callId\":\"call_1\"},\"content\":[{\"type\":\"tool-result\",\"toolCallId\":\"call_1\",\"isError\":false,\"content\":[{\"type\":\"text\",\"text\":\"hi\\n\"}]}]}},\"surfaceOp\":\"append\"}\n",
            "{\"type\":\"assistant/message\",\"seq\":7,\"time\":1700000000300,\"data\":{\"turn\":1,\"step\":2,\"message\":{\"id\":\"a2\",\"role\":\"assistant\",\"content\":[{\"type\":\"text\",\"text\":\"All done!\"}]}}}\n"
        );

        write_session_frames(&tmp, cwd, "session-abc-123", "session.v3.jsonl.zstd", &[header, turn1, turn2]);

        // Both `"session-abc-123"` and bare `"abc-123"` resolve the same session folder.
        let h1 = load_from(&tmp, "session-abc-123", Path::new(cwd)).expect("history by full id");
        let h2 = load_from(&tmp, "abc-123", Path::new(cwd)).expect("history by bare id");
        assert_eq!(h1, h2);
        assert_eq!(h1.omitted, 0);

        let kinds: Vec<&str> = h1
            .updates
            .iter()
            .filter_map(|u| u.get("sessionUpdate").and_then(Value::as_str))
            .collect();
        assert_eq!(
            kinds,
            vec![
                "session_info_update",
                "user_message_chunk",
                "agent_thought_chunk",
                "agent_message_chunk",
                "tool_call",
                "tool_call_update",
                "agent_message_chunk",
            ]
        );
        assert_eq!(h1.updates[0]["title"], "Greeting session");
        assert_eq!(h1.updates[1]["content"]["text"], "Hello from dsh");
        assert_eq!(h1.updates[2]["content"]["text"], "Thinking about greeting");
        assert_eq!(h1.updates[3]["content"]["text"], "Let me run a check.");
        assert_eq!(h1.updates[4]["toolCallId"], "call_1");
        assert_eq!(h1.updates[4]["rawInput"]["command"], "echo hi");
        assert_eq!(h1.updates[5]["toolCallId"], "call_1");
        assert_eq!(h1.updates[5]["status"], "completed");
        assert_eq!(h1.updates[5]["content"][0]["content"]["text"], "hi\n");
        assert_eq!(h1.updates[6]["content"]["text"], "All done!");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn recovers_earlier_frames_when_trailing_zstd_frame_or_json_line_is_truncated() {
        let header = "{\"type\":\"session\",\"version\":3,\"id\":\"s-trunc\",\"createdAt\":1,\"cwd\":\"/tmp\"}\n";
        let frame1 = "{\"type\":\"user/message\",\"seq\":1,\"data\":{\"source\":{\"kind\":\"user\"},\"content\":[{\"type\":\"text\",\"text\":\"First question\"}]}}\n";
        let frame2 = concat!(
            "{\"type\":\"assistant/message\",\"seq\":2,\"data\":{\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"First answer\"}]}}}\n",
            "{\"type\":\"assistant/message\",\"seq\":3,\"data\":{\"message\":{\"content\":[{\"type\":\"text\",\"truncated"
        );

        let mut bytes = Vec::new();
        bytes.extend_from_slice(&zstd_frame(header));
        bytes.extend_from_slice(&zstd_frame(frame1));
        bytes.extend_from_slice(&zstd_frame(frame2));
        // Append a truncated zstd frame at the end (magic + 3 bytes).
        bytes.extend_from_slice(&[0x28, 0xB5, 0x2F, 0xFD, 0x20, 0x10]);

        let decoded = decode_bytes(&bytes).expect("decode valid prefix frames");
        let hist = parse_jsonl(&decoded, MAX_REPLAY_MESSAGES).expect("parse valid lines");
        assert_eq!(hist.updates.len(), 2);
        assert_eq!(hist.updates[0]["content"]["text"], "First question");
        assert_eq!(hist.updates[1]["content"]["text"], "First answer");
    }

    #[test]
    fn empty_session_returns_empty_updates_while_missing_or_corrupt_returns_none() {
        let tmp = std::env::temp_dir().join(format!("cursio-dsh-empty-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let cwd = "/Users/alice/Projects/empty";

        // 1. Missing session on disk -> None.
        assert!(load_from(&tmp, "missing-id", Path::new(cwd)).is_none());

        // 2. Valid session file with only the session header -> Some(History { updates: [], omitted: 0 }).
        let header = "{\"type\":\"session\",\"version\":3,\"id\":\"empty-id\",\"createdAt\":1,\"cwd\":\"/Users/alice/Projects/empty\"}\n";
        write_session_frames(&tmp, cwd, "empty-id", "session.v3.jsonl.zstd", &[header]);
        let empty_hist = load_from(&tmp, "empty-id", Path::new(cwd)).expect("valid 0-turn session");
        assert!(empty_hist.updates.is_empty());
        assert_eq!(empty_hist.omitted, 0);

        // 3. Completely corrupt file -> None.
        let bad_dir = tmp
            .join(crate::asked::dsh_project_key(cwd))
            .join(crate::asked::dsh_segment("corrupt-id"));
        std::fs::create_dir_all(&bad_dir).unwrap();
        std::fs::write(bad_dir.join("session.v3.jsonl.zstd"), b"not zstd and not json").unwrap();
        assert!(load_from(&tmp, "corrupt-id", Path::new(cwd)).is_none());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn bounds_very_long_session_and_prepends_omitted_note() {
        let mut lines = String::from("{\"type\":\"session\",\"version\":3,\"id\":\"long\",\"createdAt\":1,\"cwd\":\"/tmp\"}\n");
        for i in 0..20 {
            lines.push_str(&format!(
                "{{\"type\":\"user/message\",\"seq\":{},\"data\":{{\"id\":\"u{i}\",\"source\":{{\"kind\":\"user\"}},\"content\":[{{\"type\":\"text\",\"text\":\"Q{i}\"}}]}}}}\n",
                i * 2 + 1
            ));
            lines.push_str(&format!(
                "{{\"type\":\"assistant/message\",\"seq\":{},\"data\":{{\"message\":{{\"id\":\"a{i}\",\"content\":[{{\"type\":\"text\",\"text\":\"A{i}\"}}]}}}}}}\n",
                i * 2 + 2
            ));
        }
        let hist = parse_jsonl(&lines, 6).expect("parse bounded history");
        assert_eq!(hist.omitted, 34);
        assert_eq!(hist.updates.len(), 7);
        assert_eq!(hist.updates[0]["sessionUpdate"], "agent_thought_chunk");
        assert_eq!(hist.updates[0]["content"]["text"], "(34 earlier items omitted)");
        assert_eq!(hist.updates[1]["content"]["text"], "Q17");
        assert_eq!(hist.updates[6]["content"]["text"], "A19");
    }

    #[test]
    fn engine_replays_local_dsh_history_when_session_resume_sends_no_wire_updates() {
        use crate::acp::{Approve, Engine, Ev, Message, Options, Out};
        use crate::chat;
        use std::time::Duration;

        let tmp = std::env::temp_dir().join(format!("cursio-dsh-engine-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let project = tmp.join("workspace");
        std::fs::create_dir_all(&project).unwrap();
        let sessions_dir = tmp.join(".dsh").join("sessions");
        let cwd_str = project.to_string_lossy().into_owned();

        let header = format!(
            "{{\"type\":\"session\",\"version\":3,\"id\":\"session-dsh-42\",\"createdAt\":1,\"cwd\":{}}}\n",
            serde_json::to_string(&cwd_str).unwrap()
        );
        let events = concat!(
            "{\"type\":\"user/message\",\"seq\":1,\"data\":{\"id\":\"u1\",\"source\":{\"kind\":\"user\"},\"content\":[{\"type\":\"text\",\"text\":\"Fix the bug\"}]}}\n",
            "{\"type\":\"assistant/message\",\"seq\":2,\"data\":{\"message\":{\"id\":\"a1\",\"content\":[{\"type\":\"reasoning\",\"text\":\"Inspecting files\"},{\"type\":\"text\",\"text\":\"Running cargo check\"},{\"type\":\"tool-call\",\"id\":\"tc1\",\"name\":\"bash\",\"arguments\":\"{\\\"command\\\":\\\"cargo check\\\"}\"}]}}}\n",
            "{\"type\":\"tool/call\",\"seq\":3,\"data\":{\"callId\":\"tc1\",\"name\":\"bash\",\"arguments\":\"{\\\"command\\\":\\\"cargo check\\\"}\"}}\n",
            "{\"type\":\"tool/result\",\"seq\":4,\"data\":{\"message\":{\"source\":{\"kind\":\"tool\",\"callId\":\"tc1\"},\"content\":[{\"type\":\"tool-result\",\"toolCallId\":\"tc1\",\"isError\":false,\"content\":[{\"type\":\"text\",\"text\":\"Finished release\"}]}]}}}\n",
            "{\"type\":\"assistant/message\",\"seq\":5,\"data\":{\"message\":{\"id\":\"a2\",\"content\":[{\"type\":\"text\",\"text\":\"The bug is fixed.\"}]}}}\n"
        );
        write_session_frames(&sessions_dir, &cwd_str, "session-dsh-42", "session.v3.jsonl.zstd", &[&header, events]);

        let empty_header = format!(
            "{{\"type\":\"session\",\"version\":3,\"id\":\"session-dsh-empty\",\"createdAt\":1,\"cwd\":{}}}\n",
            serde_json::to_string(&cwd_str).unwrap()
        );
        write_session_frames(&sessions_dir, &cwd_str, "session-dsh-empty", "session.v3.jsonl.zstd", &[&empty_header]);

        let run_resume = |session_id: &str| -> Vec<chat::Event> {
            let mut engine = Engine::new(Options {
                command: vec!["dsh".into(), "--profile".into(), "acp".into()],
                cwd: project.clone(),
                approve: Approve::Ask,
                prompt: None,
                once: false,
                auth: None,
                name: None,
                thoughts: true,
                interactive: true,
                color: false,
                width: 80,
                chat: true,
                resume: Some(session_id.to_string()),
                fork: None,
                fork_at: None,
                side: None,
                client_terminal: false,
                start_factor: 1,
                unspoken: false,
                list: false,
                tools: crate::config::ChatTools::None,
                mcp_servers: Vec::new(),
                checkpoints: None,
                omp_rpc: false,
            });
            let mut chat_events = Vec::new();
            for out in engine.on(Ev::Start, Duration::from_millis(10)) {
                if let Out::Chat(ev) = out {
                    chat_events.push(ev);
                }
            }
            for out in engine.on(
                Ev::Agent(Message::Response {
                    id: json!(1),
                    result: Ok(json!({
                        "protocolVersion": 1,
                        "agentInfo": { "name": "@deepseek-ai/dsh-acp", "title": "DSH ACP Agent", "version": "0.0.1" },
                        "agentCapabilities": {
                            "sessionCapabilities": { "close": {}, "list": {}, "resume": {} }
                        }
                    })),
                }),
                Duration::from_millis(20),
            ) {
                if let Out::Chat(ev) = out {
                    chat_events.push(ev);
                }
            }
            for out in engine.on(
                Ev::Agent(Message::Response {
                    id: json!(2),
                    result: Ok(json!({ "configOptions": [] })),
                }),
                Duration::from_millis(30),
            ) {
                if let Out::Chat(ev) = out {
                    chat_events.push(ev);
                }
            }
            chat_events
        };

        // 1. Session with history on disk -> replayed items + Resumed { loaded: true, told: 6 }.
        let events = run_resume("session-dsh-42");
        assert!(events.contains(&chat::Event::User {
            text: "Fix the bug".into(),
            queued: false,
            files: Vec::new(),
        }));
        assert!(events.contains(&chat::Event::Thought { text: "Inspecting files".into() }));
        assert!(events.contains(&chat::Event::Said { text: "Running cargo check".into(), fresh: true }));
        assert!(events.iter().any(|ev| matches!(ev, chat::Event::ToolBegan { id, .. } if id == "tc1")));
        assert!(events.iter().any(|ev| matches!(ev, chat::Event::ToolEnded { id, ok: true, .. } if id == "tc1")));
        assert!(events.contains(&chat::Event::Said { text: "The bug is fixed.".into(), fresh: true }));
        assert!(events.contains(&chat::Event::Resumed { loaded: true, told: 6 }));

        // 2. Valid 0-turn session on disk -> Resumed { loaded: true, told: 0 }.
        let empty_events = run_resume("session-dsh-empty");
        assert!(empty_events.contains(&chat::Event::Resumed { loaded: true, told: 0 }));

        // 3. Missing session on disk -> Resumed { loaded: false, told: 0 } (silent fallback).
        let missing_events = run_resume("session-does-not-exist");
        assert!(missing_events.contains(&chat::Event::Resumed { loaded: false, told: 0 }));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}

/// The Thread of a worker that a superagent started: what it was asked, a quiet note of it first, and what the Sessions panel calls it (b2571).
#[cfg(test)]
mod mandate_tests;

/// When each message of the preview was said: the time of its record in dsh's log, in the row, and none where the log has none that reads.
#[cfg(test)]
mod preview_time_tests;
