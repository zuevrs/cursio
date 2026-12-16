//! A passage that was chosen to go along with a message: the file that the agent is given, the record that Cursio keeps beside it, and what the chip says.
//!
//! The file has the words of the passage and nothing else of the Thread (`Chosen::payload`): a line that says whose words they are, and the words, each line behind
//! `> `, so that they are plainly a record and not a line of the message. Where they came from stays on this computer, in a record beside the file (`Record`): the
//! agent, the session, the Thread's name as it was then, and the passage's anchor. The record is what a press on a sent chip goes back to the place by; it is never
//! sent, and a chip whose record is gone says its words still and does not take anyone anywhere.

use super::passages::{Anchor, Passage, Voice};
use super::Thread;
use crate::project::threads::day_of;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// What the file says first (`handoff::QUOTE_HEAD`: the words are the agent's, not the window's). A script looks for it.
pub const HEAD: &str = crate::handoff::QUOTE_HEAD;
/// How much of the words the tip of a chip says: the rest goes along all the same, and the tip says that there is more.
const TIP_LINES: usize = 16;
const TIP_LETTERS: usize = 1_200;
/// How long the name of a chip is, in letters.
const LABEL_MOST: usize = 48;
/// How much of a kept file is read for the words of its chip.
const READ_MOST: usize = 4_096;

/// A passage and the Thread it is of: what goes along with a message when it is chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub thread: Box<Thread>,
    pub passage: Passage,
}

impl Chosen {
    pub fn new(thread: &Thread, passage: &Passage) -> Chosen {
        Chosen { thread: Box::new(thread.clone()), passage: passage.clone() }
    }

    /// The words of the file, which are the passage's and no others (`HEAD` says whose they are).
    pub fn payload(&self) -> String {
        let who = crate::handoff::quote_voice(self.passage.voice == Voice::Person);
        format!("{HEAD}{who}:\n\n{}\n", quoted(&self.passage.text))
    }

    /// What the chip is called: the first line of the passage.
    pub fn label(&self) -> String {
        self.passage.line(LABEL_MOST)
    }

    /// The name that the file of this passage begins with, which tells it from another passage that says the same words in another Thread or another place: the record beside the
    /// file is the file's by that name, and the file of the same words from somewhere else is another file.
    pub fn stem(&self) -> String {
        format!("quote-{:08x}", self.record().identity())
    }

    /// What the record says of it.
    pub fn record(&self) -> Record {
        Record {
            agent: self.thread.product.key().to_string(),
            session: self.thread.id.clone(),
            name: self.thread.name.clone(),
            by: self.thread.product.name().to_string(),
            day: day_of(self.thread.at),
            voice: self.passage.voice,
            label: self.label(),
            anchor: self.passage.anchor.clone(),
        }
    }
}

/// The words, each line behind `> `: a line with nothing on it is `>`, and nothing else of a line is changed.
pub fn quoted(text: &str) -> String {
    text.lines().map(|line| if line.is_empty() { ">".to_string() } else { format!("> {line}") }).collect::<Vec<_>>().join("\n")
}

/// Where a passage came from, as this computer keeps it beside the file that was sent: the agent and its session, the Thread's name as it was when the passage was quoted, and the
/// anchor that finds the passage again in the Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The agent's key (`Product::key`), as a link of a Thread names it.
    pub agent: String,
    pub session: String,
    pub name: String,
    /// The agent as it is called (`Claude Code`), and the day the Thread was last written to when the passage was quoted.
    pub by: String,
    pub day: String,
    pub voice: Voice,
    /// What the chip was called.
    pub label: String,
    pub anchor: Anchor,
}

impl Record {
    /// A number that is the same for the same agent, session and place, and another for any other: the name of the file is made from it.
    fn identity(&self) -> u32 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |bytes: &[u8]| {
            for byte in bytes {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        eat(self.agent.as_bytes());
        eat(b"\0");
        eat(self.session.as_bytes());
        eat(b"\0");
        eat(&self.anchor.nth.to_le_bytes());
        self.anchor.marks.iter().for_each(|mark| eat(&mark.to_le_bytes()));
        (hash ^ (hash >> 32)) as u32
    }

    pub fn to_json(&self) -> String {
        let hex = |value: u64| format!("{value:016x}");
        serde_json::json!({
            "v": 1,
            "agent": self.agent,
            "session": self.session,
            "name": self.name,
            "by": self.by,
            "day": self.day,
            "voice": self.voice.key(),
            "label": self.label,
            "marks": self.anchor.marks.iter().map(|mark| hex(*mark)).collect::<Vec<_>>(),
            "nth": self.anchor.nth,
            "of": self.anchor.of,
            "before": hex(self.anchor.before),
        })
        .to_string()
    }

    /// The record that `to_json` wrote; none for words that are not one, or that are of a version this one does not know.
    pub fn from_json(words: &str) -> Option<Record> {
        let value: serde_json::Value = serde_json::from_str(words).ok()?;
        if value.get("v")?.as_u64()? != 1 {
            return None;
        }
        let text = |key: &str| value.get(key).and_then(serde_json::Value::as_str).map(str::to_string);
        let number = |key: &str| value.get(key).and_then(serde_json::Value::as_u64).map(|number| number as usize);
        let hex = |word: &str| u64::from_str_radix(word, 16).ok();
        let marks: Vec<u64> = value.get("marks")?.as_array()?.iter().map(|mark| mark.as_str().and_then(hex)).collect::<Option<_>>()?;
        if marks.is_empty() {
            return None;
        }
        Some(Record {
            agent: text("agent")?,
            session: text("session")?,
            name: text("name")?,
            by: text("by")?,
            day: text("day")?,
            voice: Voice::from_key(&text("voice")?)?,
            label: text("label")?,
            anchor: Anchor { marks, nth: number("nth")?, of: number("of")?, before: hex(&text("before")?)? },
        })
    }
}

/// Where the record of the file at `path` is kept: beside it, by the same name.
pub fn record_path(path: &Path) -> PathBuf {
    path.with_extension("json")
}

/// The record is kept beside the file, whole or not at all (`atomic_file`), and private to the person as the file is.
pub fn keep_record(path: &Path, record: &Record) -> std::io::Result<()> {
    crate::atomic_file::write_quick(&record_path(path), record.to_json().as_bytes(), crate::atomic_file::PRIVATE)
}

thread_local! {
    /// What the card of a quote that was SENT says, by the file, so that a frame never reads a file twice.
    static SENT: std::cell::RefCell<HashMap<String, Option<Record>>> = Default::default();
    static HEARD: std::cell::RefCell<HashMap<String, Option<Words>>> = Default::default();
}

/// The record of a quote that was kept for a message, read once. None where there is no record (it was never written, or the temporary folder was cleared of it) or it is not one of this
/// program's: the chip is then called by its kind, and a press on it says that there is nowhere to go.
pub fn record_of(path: &str) -> Option<Record> {
    if let Some(known) = SENT.with(|seen| seen.borrow().get(path).cloned()) {
        return known;
    }
    let read = std::fs::read_to_string(record_path(Path::new(path))).ok().and_then(|words| Record::from_json(&words));
    SENT.with(|seen| {
        let mut seen = seen.borrow_mut();
        if seen.len() >= 256 {
            seen.clear();
        }
        seen.insert(path.to_string(), read.clone());
    });
    read
}

/// What was said of a quote in its own file, for the tip of its chip: the first of its words, without the line that says whose they are and without the `> `.
fn words_of_file(path: &str) -> Option<String> {
    use std::io::Read as _;
    let mut head = Vec::new();
    std::fs::File::open(path).ok()?.take(READ_MOST as u64).read_to_end(&mut head).ok()?;
    let text = String::from_utf8_lossy(&head);
    let body = text.strip_prefix(HEAD)?.split_once("\n\n")?.1;
    Some(body.lines().map(|line| line.strip_prefix("> ").or_else(|| line.strip_prefix('>')).unwrap_or(line)).collect::<Vec<_>>().join("\n"))
}

/// The tip of a quote's chip: whose words they are and of which Thread, and the words as the file has them, to a bound that the tip says it kept (the rest goes along all the same).
pub fn tip_of(record: &Record, words: &str) -> String {
    let whose = if record.voice == Voice::Person { tr!("You") } else { tr!("Agent") };
    let head = tr_f!("{whose} \u{b7} {name} \u{b7} {by}, {day}", whose = whose, name = record.name, by = record.by, day = record.day);
    let total = words.lines().count();
    let letters = crate::graphemes::head(words, TIP_LETTERS);
    let shown: Vec<&str> = letters.lines().take(TIP_LINES).collect();
    let cut = shown.len() < total || letters.len() < words.len();
    let more = if cut { format!("\n{}", tr!("\u{2026} the rest goes along as well")) } else { String::new() };
    format!("{head}\n\n{}{more}", shown.join("\n"))
}

/// What a quote's chip says once it is kept: its name, its tip and what stands under its name. None where the file has no record of this window's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub label: String,
    pub tip: String,
    pub under: String,
}

/// The chip of a quote that was kept, from its record and its file, for the chip over the field (`Pill`) and for the card of a message that was sent.
pub fn sent_words(path: &str) -> Option<Words> {
    if let Some(known) = HEARD.with(|heard| heard.borrow().get(path).cloned()) {
        return known;
    }
    let made = record_of(path).map(|record| {
        let words = words_of_file(path).unwrap_or_default();
        Words { label: record.label.clone(), tip: tip_of(&record, &words), under: record.name.clone() }
    });
    HEARD.with(|heard| {
        let mut heard = heard.borrow_mut();
        if heard.len() >= 256 {
            heard.clear();
        }
        heard.insert(path.to_string(), made.clone());
    });
    made
}

#[cfg(test)]
mod tests;
