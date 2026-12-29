//! The words of a helper in its card: what it said, what it thought and the IRC cards that came to it (b1542), and the same read back from the file that
//! omp keeps of its conversation, for a card that has none of them (b1543).
//!
//! omp runs a helper as a session of its own and tells the host what happens in it (`subagent_event`); the Thread drew its CALLS in its card, as rows, and
//! had none of its words. They are rows of the card too, of the kinds `HELPER_TEXT`, `HELPER_THOUGHT` and `HELPER_NOTE`, told as calls that began and
//! ended with their words as what they printed, so that every layer above this one keeps them as it keeps a call: in the order that they came, in the
//! card that they belong to, one after the other. A transcript keeps what a call printed by lines, cuts a line at 160 letters and the middle of more than
//! 17 lines, so a message is told in lines of at most 150 letters (a line that goes on ends with a mark that strings it to the next, `wrap`) and in rows of
//! at most 16 lines.

use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

use crate::chat::{CONTINUES, CONTINUES_IN_WORD, HELPER_NOTE, HELPER_READ, HELPER_TEXT, HELPER_THOUGHT};

/// The most letters of a line of a row, before the mark that says that it goes on.
const LINE: usize = 150;
/// The most lines of a row: a transcript keeps what a call printed whole up to 17 lines.
const ROW_LINES: usize = 16;
/// The most rows of words that one helper is given. A transcript keeps 2,000 calls of a turn, and a helper that talks for ever must not use them up.
pub(super) const MOST_ROWS: usize = 200;
/// The most rows of calls that the file of one helper makes in its card (`Held::file_update`): a helper that made a thousand calls of a tool is not a thousand rows of its card, and the
/// calls past the bound are said to be left out, as the words are. The calls that the live frames tell are the bridge's own, and are not counted here.
pub(super) const MOST_CALLS: usize = 200;
/// The most bytes of one message that are kept while it is said: a runaway message stops growing here.
const MOST_MESSAGE: usize = 128 << 10;
/// The most characters of one Codex helper's words that its card keeps from the start (`Words::child`): the words past it are counted and left out, and its row of the roster says how many.
/// With the closing words (`MOST_CLOSING_CHARS`) it is a quarter of the bytes that the window holds under a card (`ChatLog::bound_helper_words`, 64 KiB, and a character takes at most four
/// of them), so that the window never has to cut a helper's words by itself, where it could not say what it cut.
pub(super) const MOST_CHILD_CHARS: usize = 12_000;
/// The most characters of the last words of a Codex helper that its card keeps besides when more was said than it holds (`Child::closing`): what a helper says at its end is what a person came
/// for, so the end of a flood is told when the helper is done.
pub(super) const MOST_CLOSING_CHARS: usize = 4_000;
/// The most rows that those closing words make: a message of a thousand short lines is not a hundred rows.
pub(super) const CLOSING_ROWS: usize = 8;
/// What the open words of a Codex helper hold, in bytes, before a blank line sends what stands before it as rows: a message shows while it is said, and a helper that says one
/// short paragraph at a time is not a row for each of them.
const PARAGRAPH: usize = 400;
/// What they may hold, in bytes, before they go out whether or not a line ends in them.
const MOST_OPEN: usize = 4_000;
/// What the row that says that more words are left out says.
const LEFT_OUT: &str = "More words of this subagent are left out.";
/// What a row is called where its words are empty: the title is what a search of the Thread finds, and it is the row's own first words.
const TITLE: &str = "Subagent words";
/// The most letters of that title.
const TITLE_MOST: usize = 60;
/// What the row that says that the file of a helper is being read is called, and what the card says when the file has no words in it.
const READING: &str = "Reading this subagent";
const NOTHING: &str = "No words of this subagent to show.";

/// The lines that a text is told in. Each line of the text is a paragraph and a blank one is none; a paragraph of more than `LINE` letters is wrapped at its
/// spaces, each line but the last ending with `CONTINUES`, and a word longer than a line is cut inside it with `CONTINUES_IN_WORD`. What turns a line round,
/// the control characters of text that a model wrote and the two marks themselves are not kept: a mark in the text is no mark of ours.
///
/// Its cost grows with the length of the text and no faster: no cut counts what is left of the word that it is made in (`longer_than`), and the letters of the line that is
/// being made are kept as they are put to it. It counted both for each cut and for each word, so that a word of 2 MiB took 1.2 s to cut and a word of 100 KB 10 to 30 ms (b2834).
fn wrap(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let raw = crate::wire::without_turning(raw);
        let line: String = raw.chars().map(|c| if c.is_control() || c == CONTINUES || c == CONTINUES_IN_WORD { ' ' } else { c }).collect();
        let line = line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if !longer_than(line, LINE) {
            lines.push(line.to_string());
            continue;
        }
        let mut current = String::new();
        // The letters of `current`.
        let mut held = 0;
        for word in line.split_whitespace() {
            let mut rest = word;
            while longer_than(rest, LINE) {
                if !current.is_empty() {
                    lines.push(format!("{current}{CONTINUES}"));
                    current.clear();
                    held = 0;
                }
                let mut head = crate::graphemes::head(rest, LINE);
                if head.is_empty() {
                    head = &rest[..rest.chars().next().map_or(0, char::len_utf8)];
                }
                lines.push(format!("{head}{CONTINUES_IN_WORD}"));
                rest = &rest[head.len()..];
            }
            if rest.is_empty() {
                continue;
            }
            // What is left of the word is no more than a line, and is counted once.
            let size = rest.chars().count();
            let needed = if current.is_empty() { size } else { held + 1 + size };
            if needed > LINE {
                lines.push(format!("{current}{CONTINUES}"));
                current = rest.to_string();
                held = size;
            } else {
                if !current.is_empty() {
                    current.push(' ');
                    held += 1;
                }
                current.push_str(rest);
                held += size;
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
}

/// Whether `text` has more than `most` letters. It looks no further than the letter after the last that is let, so it costs `most` and not the length of the text.
fn longer_than(text: &str, most: usize) -> bool {
    text.chars().nth(most).is_some()
}

/// The two updates that make a row: the call that began and the end of it, holding `lines` (a failed end says that it did not go well).
fn row(id: &str, card: &str, kind: &str, lines: &[String], ok: bool) -> [Value; 2] {
    let title = lines
        .first()
        .and_then(|line| crate::wire::tidy(line.trim_end_matches([CONTINUES, CONTINUES_IN_WORD]), TITLE_MOST))
        .unwrap_or_else(|| TITLE.to_string());
    [
        json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": title, "kind": kind, "status": "in_progress", "parentToolCallId": card}),
        json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": id,
            "status": if ok { "completed" } else { "failed" },
            "content": [{"type": "content", "content": {"type": "text", "text": lines.join("\n")}}],
            "parentToolCallId": card,
        }),
    ]
}

/// The block of an answer or of its thinking that a helper is saying now.
#[derive(Debug)]
struct Open {
    index: u64,
    kind: &'static str,
    text: String,
    /// The message that the chunks of the block said they were of, for an agent that tells its helper's words in chunks (`Held::chunk`).
    message: Option<String>,
}

/// What is kept of one helper's words between its frames.
#[derive(Debug, Default)]
struct Held {
    /// The block that is being said: it becomes rows when it ends, or when something else begins.
    open: Option<Open>,
    /// Whether a delta of the message that goes on told its words, so that its end does not tell them again.
    told: bool,
    /// How many rows the helper was given, and whether the card was told that more are left out.
    made: usize,
    left_out: bool,
    /// The calls of the helper that its card has, by the id that omp gave them: a read of its file does not make them again.
    calls: HashSet<String>,
    /// How many rows of calls its file made (`MOST_CALLS`), and whether the card was told that more are left out.
    file_calls: usize,
    calls_left_out: bool,
    /// How many times its file was asked for, which numbers the rows that say so.
    reads: usize,
    /// What is kept of a Codex helper's own words, where the helper is one (`Words::child`).
    child: Option<Child>,
    /// How many turns' words of a Codex helper were let go of (`Words::children_over`): the rows of a later turn have ids of their own, since the helper's card of that turn is a card of its own
    /// that the rows of the turn before would else be taken for the rows of.
    rounds: u32,
}

/// What is kept of a Codex helper's own words apart from its rows: how many characters its card holds, how many it left out, the message that is open and the last words that had no room.
#[derive(Debug, Default)]
struct Child {
    /// The characters of the words that its card holds.
    kept: usize,
    /// The characters that its card left out, past `MOST_CHILD_CHARS` or past `MOST_ROWS` rows, among them the closing words until they are told. Once there are any, the card holds no more words
    /// until the helper is done.
    left_out: u64,
    /// The count that the roster was last told, so that a flood is not told to it one piece at a time (`Words::child_left_out_news`).
    told: u64,
    /// The id that the agent gave the message that is open, where it gave one: another id is another message.
    message: Option<String>,
    /// The last words that the card had no room for, kept to be told when the helper is done (`Held::closing_rows`).
    closing: Option<Closing>,
    /// How many characters of closing words were told: the card is given no more than `MOST_CLOSING_CHARS` of them.
    closed: usize,
}

/// The end of the latest message that a card left out: its kind, the id of its message where the agent gave one, and its last `MOST_CLOSING_CHARS` characters.
#[derive(Debug)]
struct Closing {
    kind: &'static str,
    message: Option<String>,
    text: String,
}

impl Child {
    /// Words that the card has no room for: they are counted, and the end of the latest message is kept besides, to be told when the helper is done. A thought that comes after words does not
    /// take their place, since what a person looks for is what the helper said; a message of another id, and words that come after thoughts, begin the closing words again.
    fn leave_out(&mut self, kind: &'static str, message: Option<&str>, text: &str) {
        self.left_out += text.chars().count() as u64;
        if text.is_empty() || (kind == HELPER_THOUGHT && self.closing.as_ref().is_some_and(|closing| closing.kind == HELPER_TEXT)) {
            return;
        }
        let goes_on = self.closing.as_ref().is_some_and(|closing| closing.kind == kind && message.zip(closing.message.as_deref()).is_none_or(|(said, held)| said == held));
        if !goes_on {
            self.closing = Some(Closing { kind, message: None, text: String::new() });
        }
        if let Some(closing) = self.closing.as_mut() {
            if closing.message.is_none() {
                closing.message = message.map(str::to_string);
            }
            // The end of the text is what is kept, and the cut is looked for from the end, so that a flood of megabytes costs what its last piece does.
            closing.text.push_str(crate::graphemes::tail(text, MOST_CLOSING_CHARS));
            let cut = closing.text.len() - crate::graphemes::tail(&closing.text, MOST_CLOSING_CHARS).len();
            closing.text.drain(..cut);
        }
    }
}

/// A read of a helper's file that omp was asked for and has not answered: whose it is, the card it is for, and the row that says that it goes on.
#[derive(Clone, Debug)]
pub(super) struct Reading {
    pub(super) helper: String,
    card: String,
    row: String,
}

/// The words of the helpers that omp runs, as the bridge keeps them.
#[derive(Debug, Default)]
pub(super) struct Words {
    helpers: HashMap<String, Held>,
}

impl Words {
    /// What one event of helper `helper`'s own session says that the card of it (`card`, the call that holds it) did not have: its words, as the updates of
    /// rows. The calls of the helper are told by the bridge as before; the words that stood before a call are told before it, which is why this is asked first.
    pub(super) fn event(&mut self, helper: &str, card: &str, event: &Value) -> Vec<Value> {
        let held = self.helpers.entry(helper.to_string()).or_default();
        match event.get("type").and_then(Value::as_str) {
            Some("message_update") => held.grew(card, event),
            Some("message_end") => held.ended(card, event.get("message")),
            Some("tool_execution_start") => {
                if let Some(call) = event.get("toolCallId").and_then(Value::as_str) {
                    held.calls.insert(call.to_string());
                }
                held.said(card)
            }
            Some("irc_message") => {
                let mut out = held.said(card);
                if let Some(words) = event.get("message").and_then(super::omp_rpc::irc_words) {
                    out.extend(held.rows(card, HELPER_NOTE, &words));
                }
                out
            }
            _ => Vec::new(),
        }
    }

    /// The helper is over: what it was saying is said.
    pub(super) fn end(&mut self, helper: &str, card: &str) -> Vec<Value> {
        self.helpers.get_mut(helper).map(|held| held.said(card)).unwrap_or_default()
    }

    /// A piece of what helper `helper` says (`thought` false) or thinks, for an agent that tells its helper's own session as chunks (`agent_message_chunk`, `agent_thought_chunk`: Cursor Agent's
    /// helper session, OpenCode 2's marked updates) and not as the blocks that omp tells. `message` is the id that the chunk gives its message, if it gives one. The block that the pieces make is
    /// said when another message or another kind begins, or when something else ends it (`end`, and `said` through `event`): what that block made is the rows that this returns.
    pub(super) fn chunk(&mut self, helper: &str, card: &str, thought: bool, message: Option<&str>, delta: &str) -> Vec<Value> {
        let held = self.helpers.entry(helper.to_string()).or_default();
        held.chunk(card, if thought { HELPER_THOUGHT } else { HELPER_TEXT }, message, delta)
    }

    /// The helpers that have a block open, which a turn's end (and the end of a helper) has to say before it is gone: a block that nothing ended would never be rows.
    pub(super) fn saying(&self) -> Vec<String> {
        self.helpers.iter().filter(|(_, held)| held.open.is_some()).map(|(helper, _)| helper.clone()).collect()
    }

    /// A piece of the words of a Codex helper, from the session of its own (`agent_message_chunk` and `agent_thought_chunk` there; `kind` is `HELPER_TEXT` or `HELPER_THOUGHT`). `helper` is the child's
    /// session, which is also the id of its card. The words are held as one block, and go out as rows of the card where a paragraph that is long enough ends, where the block is too long to hold, and
    /// where something else ends it (`child_said`, `children_over`). A card holds at most `MOST_CHILD_CHARS` characters of them and `MOST_ROWS` rows from the start, and the end of the last message
    /// besides (`child_closed`); the rest is counted (`child_left_out_news`).
    /// The rows, and whether this is the first word of the helper since its words were last let go of: a helper that is at work in a later turn has a card of that turn, with a count of its own.
    pub(super) fn child(&mut self, helper: &str, kind: &'static str, message: Option<&str>, text: &str) -> (Vec<Value>, bool) {
        let held = self.helpers.entry(helper.to_string()).or_default();
        let fresh = held.child.is_none();
        (held.child_chunk(helper, kind, message, text), fresh)
    }

    /// What a Codex helper had open is said: a call of its own begins, or it has nothing more to say for now.
    pub(super) fn child_said(&mut self, helper: &str) -> Vec<Value> {
        self.helpers.get_mut(helper).filter(|held| held.child.is_some()).map(|held| held.said_child(helper)).unwrap_or_default()
    }

    /// A Codex helper is done (idle): what it had open is said, and so are the last words that its card had no room for, after the rows that it has, the end of a flood being what a person came
    /// for. The rows, and the count of what the card left out when the closing words changed it, for the roster to be told.
    pub(super) fn child_closed(&mut self, helper: &str) -> (Vec<Value>, Option<u64>) {
        let Some(held) = self.helpers.get_mut(helper).filter(|held| held.child.is_some()) else { return (Vec::new(), None) };
        let mut rows = held.said_child(helper);
        let closing = held.closing_rows(helper);
        let changed = !closing.is_empty();
        rows.extend(closing);
        let count = held.child.as_mut().filter(|_| changed).map(|child| {
            child.told = child.left_out;
            child.left_out
        });
        (rows, count)
    }

    /// The count of characters of a Codex helper's words that its card left out, to tell the roster, when it is time to: the first time that anything was left out and each time that the count has doubled since. A flood is not told to the window one piece at a
    /// time, and the end of the turn tells the whole of it (`children_over`).
    pub(super) fn child_left_out_news(&mut self, helper: &str) -> Option<u64> {
        let child = self.helpers.get_mut(helper)?.child.as_mut()?;
        if child.left_out == 0 || (child.told > 0 && child.left_out < child.told.saturating_mul(2)) {
            return None;
        }
        child.told = child.left_out;
        Some(child.left_out)
    }

    /// The turn is over: what every Codex helper had open is said and what was kept of their words is let go of, with the count that each left out, for the roster to be told whole. The cards of
    /// a later turn begin again.
    pub(super) fn children_over(&mut self) -> (Vec<Value>, Vec<(String, u64)>) {
        let mut ids: Vec<String> = self.helpers.iter().filter(|(_, held)| held.child.is_some()).map(|(id, _)| id.clone()).collect();
        ids.sort();
        let (mut rows, mut counts) = (Vec::new(), Vec::new());
        for id in ids {
            if let Some(held) = self.helpers.get_mut(&id) {
                rows.extend(held.said_child(&id));
                rows.extend(held.closing_rows(&id));
                counts.push((id, held.child.as_ref().map_or(0, |child| child.left_out)));
                // What it says in a later turn begins again, in rows under ids that this turn's are not under.
                held.child = None;
                held.made = 0;
                held.rounds += 1;
            }
        }
        (rows, counts)
    }

    /// The chip of a card was pressed: the row that says that the file of helper `helper` is being read. It is a call that has begun and does not end until omp
    /// answers (`read`, `read_failed`).
    pub(super) fn reading(&mut self, helper: &str, card: &str) -> (Reading, Vec<Value>) {
        let held = self.helpers.entry(helper.to_string()).or_default();
        held.reads += 1;
        let row = format!("{card}:read-{}", held.reads);
        let began = json!({"sessionUpdate": "tool_call", "toolCallId": row, "title": READING, "kind": HELPER_READ, "status": "in_progress", "parentToolCallId": card});
        (Reading { helper: helper.to_string(), card: card.to_string(), row }, vec![began])
    }

    /// omp sent the file of the helper (`entries`, the lines of it, as omp writes them): what is in it that the card does not have, as rows in the order of the
    /// file. What was said TO the helper is not told (its brief is what the card was begun with), a call that the card has already is not made again, and
    /// the cards of IRC that came to it are notes. The row that was reading ends first, with nothing in it, so that it is no more drawn when the words come;
    /// a file with no words says that, in the same row.
    pub(super) fn read(&mut self, reading: &Reading, entries: &[Value]) -> Vec<Value> {
        let held = self.helpers.entry(reading.helper.clone()).or_default();
        let (helper, card) = (reading.helper.as_str(), reading.card.as_str());
        let (mut said, mut made_now) = (Vec::new(), HashSet::new());
        for entry in entries {
            match entry.get("type").and_then(Value::as_str) {
                Some("message") => {
                    let Some(message) = entry.get("message") else { continue };
                    for update in super::omp_rpc::message_updates(message) {
                        held.file_update(helper, card, update, &mut made_now, &mut said);
                    }
                }
                Some("custom_message") => {
                    if let Some(words) = super::omp_rpc::irc_words(entry) {
                        said.extend(held.rows(card, HELPER_NOTE, &words));
                    }
                }
                _ => {}
            }
        }
        if said.is_empty() {
            return vec![ended(reading, true, &[NOTHING.to_string()])];
        }
        let mut out = vec![ended(reading, true, &[])];
        out.extend(said);
        out
    }

    /// omp could not send the file: the row that was reading ends as a call that failed, with `words` of why. The chip is still there to ask again.
    pub(super) fn read_failed(&mut self, reading: &Reading, words: &str) -> Vec<Value> {
        vec![ended(reading, false, &[words.to_string()])]
    }

    /// There is no file of the helper to read (an agent that keeps one, and none for this helper): the row that was reading ends as a call that went well and
    /// found nothing, with `words` of why, so that the chip goes with it, for a second press would find the same.
    pub(super) fn read_nothing(&mut self, reading: &Reading, words: &str) -> Vec<Value> {
        vec![ended(reading, true, &[words.to_string()])]
    }
}

/// The end of the row that was reading: it did not go well, or it did, holding `lines`.
fn ended(reading: &Reading, ok: bool, lines: &[String]) -> Value {
    // A row with nothing in it has no content at all: an empty text would be a line of its own.
    let content: Vec<Value> = if lines.is_empty() { Vec::new() } else { vec![json!({"type": "content", "content": {"type": "text", "text": lines.join("\n")}})] };
    json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": reading.row,
        "status": if ok { "completed" } else { "failed" },
        "content": content,
        "parentToolCallId": reading.card,
    })
}

impl Held {
    /// A `message_update`: the block of the message that it grew is what it holds now, whole, so a frame that was lost costs nothing and a block that
    /// is told again is not told twice. Another block, or another kind, ends the one that was open.
    fn grew(&mut self, card: &str, event: &Value) -> Vec<Value> {
        let said = event.get("assistantMessageEvent").unwrap_or(&Value::Null);
        let kind = match said.get("type").and_then(Value::as_str) {
            Some(kind) if kind.starts_with("text_") => HELPER_TEXT,
            Some(kind) if kind.starts_with("thinking_") => HELPER_THOUGHT,
            _ => return Vec::new(),
        };
        let index = said.get("contentIndex").and_then(Value::as_u64).unwrap_or(0);
        let mut out = Vec::new();
        if self.open.as_ref().is_some_and(|open| open.index != index || open.kind != kind) {
            out.extend(self.said(card));
        }
        let whole = event
            .get("message")
            .or_else(|| said.get("partial"))
            .and_then(|message| message.get("content"))
            .and_then(Value::as_array)
            .and_then(|blocks| blocks.get(index as usize))
            .and_then(|block| block.get("text").or_else(|| block.get("thinking")))
            .and_then(Value::as_str);
        let open = self.open.get_or_insert_with(|| Open { index, kind, text: String::new(), message: None });
        match whole {
            Some(text) => open.text = text.to_string(),
            None => open.text.push_str(said.get("delta").and_then(Value::as_str).unwrap_or_default()),
        }
        if open.text.len() > MOST_MESSAGE {
            let kept = crate::graphemes::head(&open.text, MOST_MESSAGE).len();
            open.text.truncate(kept);
        }
        self.told = true;
        out
    }

    /// A chunk of what the helper says: it joins the block that is open when it is of the same kind and of the same message, and ends that block when it is not. A chunk that gives no message
    /// is of the one that is open, and a block that began with none takes the first one that a chunk names. What a block holds is bounded as a message of omp's is (`MOST_MESSAGE`).
    fn chunk(&mut self, card: &str, kind: &'static str, message: Option<&str>, delta: &str) -> Vec<Value> {
        let mut out = Vec::new();
        let another = self.open.as_ref().is_some_and(|open| open.kind != kind || matches!((open.message.as_deref(), message), (Some(had), Some(now)) if had != now));
        if another {
            out.extend(self.said(card));
        }
        let open = self.open.get_or_insert_with(|| Open { index: 0, kind, text: String::new(), message: None });
        if open.message.is_none() {
            open.message = message.map(str::to_string);
        }
        if open.text.len() < MOST_MESSAGE {
            open.text.push_str(delta);
            if open.text.len() > MOST_MESSAGE {
                let kept = crate::graphemes::head(&open.text, MOST_MESSAGE).len();
                open.text.truncate(kept);
            }
        }
        out
    }

    /// The end of a message of the helper's: what was open is said, and a message that no delta told is read from the message itself.
    fn ended(&mut self, card: &str, message: Option<&Value>) -> Vec<Value> {
        let Some(message) = message.filter(|message| message.get("role").and_then(Value::as_str) == Some("assistant")) else {
            return Vec::new();
        };
        let mut out = self.said(card);
        if std::mem::take(&mut self.told) {
            return out;
        }
        match message.get("content") {
            Some(Value::String(text)) => out.extend(self.rows(card, HELPER_TEXT, text)),
            Some(Value::Array(blocks)) => {
                for block in blocks {
                    let (kind, text) = match block.get("type").and_then(Value::as_str) {
                        Some("thinking" | "reasoning") => (HELPER_THOUGHT, block.get("thinking").or_else(|| block.get("text"))),
                        Some("text") | None => (HELPER_TEXT, block.get("text")),
                        _ => continue,
                    };
                    if let Some(text) = text.and_then(Value::as_str) {
                        out.extend(self.rows(card, kind, text));
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// One update of what the file says (`omp_rpc::message_updates`) as it stands in the card: the words of the helper as rows, its calls as rows of the card
    /// under the ids that the live frames give them, and nothing of what was said to it.
    fn file_update(&mut self, helper: &str, card: &str, mut update: Value, made_now: &mut HashSet<String>, out: &mut Vec<Value>) {
        let text = update.get("content").and_then(|content| content.get("text")).and_then(Value::as_str).map(str::to_string);
        match (update.get("sessionUpdate").and_then(Value::as_str), text) {
            (Some("agent_message_chunk"), Some(text)) => out.extend(self.rows(card, HELPER_TEXT, &text)),
            (Some("agent_thought_chunk"), Some(text)) => out.extend(self.rows(card, HELPER_THOUGHT, &text)),
            (Some(kind @ ("tool_call" | "tool_call_update")), _) => {
                let Some(id) = update.get("toolCallId").and_then(Value::as_str).map(str::to_string) else { return };
                if kind == "tool_call" {
                    // A call that the card has from the live frames is the same call: it is not made twice, and neither is its end.
                    if self.calls.contains(&id) {
                        return;
                    }
                    // Past the bound no more rows are made, and one line says so, once: what is left out is not remembered either, so the ends of its calls make no rows.
                    if self.file_calls >= MOST_CALLS {
                        if !std::mem::replace(&mut self.calls_left_out, true) {
                            out.extend(row(&format!("{card}:calls-left"), card, HELPER_NOTE, &[tr!("More calls of this subagent are left out.").to_string()], true));
                        }
                        return;
                    }
                    self.file_calls += 1;
                    self.calls.insert(id.clone());
                    made_now.insert(id.clone());
                } else if !made_now.contains(&id) {
                    return;
                }
                update["toolCallId"] = json!(format!("{helper}:{id}"));
                update["parentToolCallId"] = json!(card);
                out.push(update);
            }
            _ => {}
        }
    }

    /// What is open is said: it is rows now.
    fn said(&mut self, card: &str) -> Vec<Value> {
        match self.open.take() {
            Some(open) => self.rows(card, open.kind, &open.text),
            None => Vec::new(),
        }
    }

    /// The rows that `text` is: its lines as a row holds them, sixteen to a row, and none for a text that says nothing. Past `MOST_ROWS` a helper is
    /// given no more, and its card says so once.
    fn rows(&mut self, card: &str, kind: &str, text: &str) -> Vec<Value> {
        let mut out = Vec::new();
        for chunk in wrap(text).chunks(ROW_LINES) {
            if self.made >= MOST_ROWS {
                if !std::mem::replace(&mut self.left_out, true) {
                    out.extend(row(&format!("{card}:words-left"), card, HELPER_NOTE, &[LEFT_OUT.to_string()], true));
                }
                break;
            }
            self.made += 1;
            out.extend(row(&format!("{card}:words-{}", self.made), card, kind, chunk, true));
        }
        out
    }

    /// A piece of a Codex helper's words (`Words::child`): it joins the block that is open, and what the block holds goes out as rows where a paragraph that is long enough ends or where it is too long to
    /// hold. A block of the other kind, or of another message, ends the one that was open. Once the card holds no more, the words are counted as they come and not kept, but for the end of the latest
    /// message (`Child::leave_out`).
    fn child_chunk(&mut self, card: &str, kind: &'static str, message: Option<&str>, text: &str) -> Vec<Value> {
        let child = self.child.get_or_insert_with(Child::default);
        if child.left_out > 0 {
            child.leave_out(kind, message, text);
            return Vec::new();
        }
        let other_message = matches!((message, child.message.as_deref()), (Some(said), Some(open)) if said != open);
        let mut out = Vec::new();
        // What stands open is said before the piece that ends it is taken in, so that it is left out as the words of its own message if the bound is reached by it.
        if self.open.as_ref().is_some_and(|open| open.kind != kind || other_message) {
            out.extend(self.said_child(card));
        }
        if let (Some(child), Some(message)) = (self.child.as_mut(), message) {
            child.message = Some(message.to_string());
        }
        if self.child.as_ref().is_some_and(|child| child.left_out > 0) {
            if let Some(child) = self.child.as_mut() {
                child.leave_out(kind, message, text);
            }
            return out;
        }
        let open = self.open.get_or_insert_with(|| Open { index: 0, kind, text: String::new(), message: None });
        open.text.push_str(text);
        if let Some(at) = sendable(&open.text) {
            let rest = open.text.split_off(at);
            let head = std::mem::replace(&mut open.text, rest);
            out.extend(self.child_rows(card, kind, &head));
            self.leave_open_out();
        }
        out
    }

    /// What stands open behind rows that reached the bound is left out at once, so that it comes before the words that come after it.
    fn leave_open_out(&mut self) {
        let Some(child) = self.child.as_mut().filter(|child| child.left_out > 0) else { return };
        if let Some(open) = self.open.take() {
            let message = child.message.clone();
            child.leave_out(open.kind, message.as_deref(), &open.text);
        }
    }

    /// What is open is said, as rows within the bound of a Codex helper's words.
    fn said_child(&mut self, card: &str) -> Vec<Value> {
        match self.open.take() {
            Some(open) => self.child_rows(card, open.kind, &open.text),
            None => Vec::new(),
        }
    }

    /// The rows that `text` is, as far as the bound of a Codex helper's words lets them be: what would go past `MOST_CHILD_CHARS` characters, and every word after the card has `MOST_ROWS` rows, is
    /// counted and not kept (but for the end of the latest message, `Child::leave_out`).
    fn child_rows(&mut self, card: &str, kind: &'static str, text: &str) -> Vec<Value> {
        let child = self.child.get_or_insert_with(Child::default);
        let message = child.message.clone();
        if child.left_out > 0 || self.made >= MOST_ROWS {
            child.leave_out(kind, message.as_deref(), text);
            return Vec::new();
        }
        let room = MOST_CHILD_CHARS.saturating_sub(child.kept);
        let kept = start_that_fits(text, room);
        child.kept += kept.chars().count();
        let lines = wrap(kept);
        let mut out = Vec::new();
        let mut shown = 0;
        for chunk in lines.chunks(ROW_LINES) {
            if self.made >= MOST_ROWS {
                break;
            }
            self.made += 1;
            shown += chunk.len();
            out.extend(row(&self.child_row_id(card), card, kind, chunk, true));
        }
        // What is past the rows that the card is given (a text of very many short lines is more of them than it has), and then what is past the characters, is left out, in the order that it was said.
        if let Some(child) = self.child.as_mut() {
            if shown < lines.len() {
                child.leave_out(kind, message.as_deref(), &lines[shown..].join("\n"));
            }
            if kept.len() < text.len() {
                child.leave_out(kind, message.as_deref(), &text[kept.len()..]);
            }
        }
        out
    }

    /// The last words that the card had no room for are rows now that the helper is done, after the rows that it has: as much as `MOST_CLOSING_CHARS` leaves of the end of the latest message, in at most
    /// `CLOSING_ROWS` rows. What is told is no longer counted as left out.
    fn closing_rows(&mut self, card: &str) -> Vec<Value> {
        let Some(closing) = self.child.as_mut().and_then(|child| child.closing.take()) else { return Vec::new() };
        let room = MOST_CLOSING_CHARS.saturating_sub(self.child.as_ref().map_or(0, |child| child.closed));
        let text = crate::graphemes::tail(&closing.text, room);
        let lines = wrap(text);
        let shown = lines.len().min(CLOSING_ROWS * ROW_LINES);
        let told = if shown == lines.len() { text.chars().count() } else { lines[..shown].iter().map(|line| line.chars().filter(|c| *c != CONTINUES && *c != CONTINUES_IN_WORD).count()).sum() };
        if told == 0 {
            return Vec::new();
        }
        if let Some(child) = self.child.as_mut() {
            child.left_out = child.left_out.saturating_sub(told as u64);
            child.closed += told;
        }
        let mut out = Vec::new();
        for chunk in lines[..shown].chunks(ROW_LINES) {
            self.made += 1;
            out.extend(row(&self.child_row_id(card), card, closing.kind, chunk, true));
        }
        out
    }

    /// The id of the row that is made next in the card of a Codex helper: a helper that says something in a later turn has rows under ids that those of the turn before are not under.
    fn child_row_id(&self, card: &str) -> String {
        if self.rounds == 0 { format!("{card}:words-{}", self.made) } else { format!("{card}:words-r{}-{}", self.rounds, self.made) }
    }
}

/// The start of `text` that fits in `room` characters, cut where a person would cut it: the whole text when it fits, else at the end of a line or, with no line to end at, at a space, as long as that
/// keeps more than half of what fits, and else wherever the characters run out. What fits when less than a line of it does is no more than a stub of the next piece (three letters of a word are no
/// word), and is not kept. What is cut off is left out and counted by the caller.
fn start_that_fits(text: &str, room: usize) -> &str {
    let fits = crate::graphemes::head(text, room);
    if fits.len() == text.len() {
        return fits;
    }
    if fits.chars().nth(LINE).is_none() {
        return "";
    }
    match fits.rfind('\n').or_else(|| fits.rfind(char::is_whitespace)) {
        Some(at) if at > fits.len() / 2 => &fits[..at],
        _ => fits,
    }
}

/// Where the open words of a Codex helper go out, if they do: at the end of the last blank line once what stands before it is `PARAGRAPH` bytes, and else, when they have grown to `MOST_OPEN`, at the end
/// of the last line they have, or whole where no line ends in them.
fn sendable(text: &str) -> Option<usize> {
    match text.rfind("\n\n").map(|at| at + 2).filter(|end| *end >= PARAGRAPH) {
        Some(end) => Some(end),
        None if text.len() >= MOST_OPEN => Some(text.rfind('\n').map_or(text.len(), |at| at + 1)),
        None => None,
    }
}

#[cfg(test)]
mod wrap_tests;

#[cfg(test)]
mod chunk_tests;
