//! The words of a helper in its card: what it said, what it thought and the IRC cards that came to it (b1542).
//!
//! omp runs a helper as a session of its own and tells the host what happens in it (`subagent_event`); the Thread drew its CALLS in its card, as rows, and
//! had none of its words. They are rows of the card too, of the kinds `HELPER_TEXT`, `HELPER_THOUGHT` and `HELPER_NOTE`, told as calls that began and
//! ended with their words as what they printed, so that every layer above this one keeps them as it keeps a call: in the order that they came, in the
//! card that they belong to, one after the other. A transcript keeps what a call printed by lines, cuts a line at 160 letters and the middle of more than
//! 17 lines, so a message is told in lines of at most 150 letters (a line that goes on ends with a mark that strings it to the next, `wrap`) and in rows of
//! at most 16 lines.

use serde_json::{Value, json};
use std::collections::HashMap;

use crate::chat_tools::{CONTINUES, CONTINUES_IN_WORD, HELPER_NOTE, HELPER_TEXT, HELPER_THOUGHT};

/// The most letters of a line of a row, before the mark that says that it goes on.
const LINE: usize = 150;
/// The most lines of a row: a transcript keeps what a call printed whole up to 17 lines.
const ROW_LINES: usize = 16;
/// The most rows of words that one helper is given. A transcript keeps 2,000 calls of a turn, and a helper that talks for ever must not use them up.
const MOST_ROWS: usize = 200;
/// The most bytes of one message that are kept while it is said: a runaway message stops growing here.
const MOST_MESSAGE: usize = 128 << 10;
/// What the row that says that more words are left out says.
const LEFT_OUT: &str = "More words of this helper are left out.";
/// What a row is called where its words are empty: the title is what a search of the Thread finds, and it is the row's own first words.
const TITLE: &str = "Helper words";
/// The most letters of that title.
const TITLE_MOST: usize = 60;

/// The lines that a text is told in. Each line of the text is a paragraph and a blank one is none; a paragraph of more than `LINE` letters is wrapped at its
/// spaces, each line but the last ending with `CONTINUES`, and a word longer than a line is cut inside it with `CONTINUES_IN_WORD`. What turns a line round,
/// the control characters of text that a model wrote and the two marks themselves are not kept: a mark in the text is no mark of ours.
fn wrap(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let raw = crate::wire::without_turning(raw);
        let line: String = raw.chars().map(|c| if c.is_control() || c == CONTINUES || c == CONTINUES_IN_WORD { ' ' } else { c }).collect();
        let line = line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if line.chars().count() <= LINE {
            lines.push(line.to_string());
            continue;
        }
        let mut current = String::new();
        for word in line.split_whitespace() {
            let mut rest = word;
            while rest.chars().count() > LINE {
                if !current.is_empty() {
                    lines.push(format!("{current}{CONTINUES}"));
                    current.clear();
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
            let needed = if current.is_empty() { rest.chars().count() } else { current.chars().count() + 1 + rest.chars().count() };
            if needed > LINE {
                lines.push(format!("{current}{CONTINUES}"));
                current = rest.to_string();
            } else {
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(rest);
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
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
            Some("tool_execution_start") => held.said(card),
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
        let open = self.open.get_or_insert_with(|| Open { index, kind, text: String::new() });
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
}
