//! The words that were said in the Threads, kept as an index of their own so that the one search can find a message by what it says
//! (find anything). There is no window here: the index is data, built from the files that the agents keep, saved whole into Cursio's own
//! folder, and asked with words; what the window does with a hit is `workspace/goto.rs`.
//!
//! What goes in: the TEXT that the person and the agent said, and nothing else: no tool output, no file contents, no thoughts, no
//! images, no line of a sub-agent. The index lives on this computer in the data folder (`config::data_dir`, `CURSIO_HOME`) with the mode
//! 0600 in a folder of 0700, it is written only through `atomic_file` (a reader sees the old file or the new one, never half of one),
//! and it is never sent anywhere.
//!
//! How it is kept up to date: `refresh` is called from a background thread, never the window's. Each session file is looked at by its
//! size and time: a file that is as it was is not read again, a new or changed one is read once, a file that is gone is dropped. A
//! second Cursio on the same data folder may refresh at the same moment: the one that gets the lock (`flock` on a file beside the
//! index) does it, the other is told `Busy` and keeps what it has, and as the file is replaced whole, even two writers that race leave
//! one whole index and never a torn one.
//!
//! How big it can be: the caller gives a size in bytes (the config key `search_threads_mb`); the newest sessions are taken first and the
//! oldest fall out when it is full. A message is kept to its first `MOST_TEXT` letters, a Thread to `MOST_PER_THREAD` bytes of words.
//!
//! How it is asked: `Words::parse` makes a query into folded words; a message holds them when each word is a word of it or begins one
//! (from three letters), in any order, in the same message; case and accents do not matter. Each message keeps the sorted list of the
//! words it holds, as numbers into one sorted vocabulary, so a word that begins with `cach` is one range of numbers and a message is
//! tested by one binary search for each word (a Thread that holds none of a word is passed over by one search before its messages are
//! looked at): a query reads no text and is far under the 50 ms that a keystroke may take.

use crate::graphemes;
use crate::sessions::{Past, Product};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead as _, Read as _};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, mpsc};
use std::time::{SystemTime, UNIX_EPOCH};

mod rank;
use rank::{Span, best_message, holds, passes, standing};

// What a person narrows the words to, what this window may look through, and the messages that stand next to a hit.
mod narrow;
pub use narrow::{Archive, Facets, Narrowing, Scope};
// What the palette draws and turns, and nothing else names: the session server has no window to show a neighbouring message or a chip in.
#[cfg(any(test, feature = "gui"))]
mod around;
#[cfg(any(test, feature = "gui"))]
pub use around::{Around, Near};
#[cfg(any(test, feature = "gui"))]
pub use narrow::Period;

// What one Thread says of some words, for the tasks of assistants (`assistant_find`), which name the Thread they mean.
pub(crate) mod within;

#[cfg(test)]
mod tests;

/// The index, in the data folder, and the file that says a refresh is going on.
pub const FILE: &str = "thread-words.index";
const LOCK: &str = "thread-words.lock";

/// The size that is given when the config does not say: 64 MiB of index. `0` in the config turns the search of words off.
pub const DEFAULT_MB: u32 = 64;

/// A line of a session file that is longer than this is let go of whole: it is a tool's output, or a message nobody can read.
const MOST_LINE: usize = 4 << 20;
/// How much of one session file is read. A Thread longer than this has its first part searched.
const MOST_READ: u64 = 512 << 20;
/// A line this long that holds a tool's result is not even parsed.
const BIG_LINE: usize = 64 << 10;
/// How many letters of a message are kept (and searched): a whole file pasted into a message is not a thing to find.
const MOST_TEXT: usize = 12_000;
/// How many bytes of words one Thread may keep.
const MOST_PER_THREAD: usize = 4 << 20;
/// What a message costs in the index besides its text, and what a Thread costs besides its messages: counted against the size.
const PER_MESSAGE: u64 = 24;
const PER_THREAD: u64 = 320;
/// A word that is longer than this is a hash or a blob, not a word.
const MOST_TOKEN: usize = 64;
/// How many words of a query count.
const MOST_WORDS: usize = 6;
/// The shortest word that is looked for as the beginning of other words (`cach` finds `cache`); a shorter one must be a whole word.
const PREFIX_FROM: usize = 3;
/// The letters before and after the first word that was found, in the line that is shown. The room that a row of the one search has for the line is
/// a third of a narrow window, so the word stands near its start (a few words of what came before it) and is in sight at any width.
const LEAD: usize = 16;
const REACH: usize = 96;
/// The most Threads that one refresh reads the heads of.
pub const MOST_THREADS: usize = 20_000;

// ---- letters and words ---------------------------------------------------------------------------------------------

/// A letter as a search sees it: lower case, with the accents of the Latin letters taken off (`é` is `e`, `Ñ` is `n`), `ё` as `е` and the
/// sigma that ends a word as the other one (`ς` is `σ`, as it is for the rest of the one-character folds: `fold::letter`).
/// One letter for one letter, so a place in the folded text is a place in the text as it was written. `й` stays `й`: it is a letter of
/// its own, not an `и` with a mark.
pub fn fold(letter: char) -> char {
    let lower = crate::fold::letter(letter);
    match lower {
        '\u{e0}'..='\u{e5}' | '\u{101}' | '\u{103}' | '\u{105}' => 'a',
        '\u{e7}' | '\u{107}' | '\u{109}' | '\u{10b}' | '\u{10d}' => 'c',
        '\u{10f}' | '\u{111}' => 'd',
        '\u{e8}'..='\u{eb}' | '\u{113}' | '\u{115}' | '\u{117}' | '\u{119}' | '\u{11b}' => 'e',
        '\u{11d}' | '\u{11f}' | '\u{121}' | '\u{123}' => 'g',
        '\u{125}' | '\u{127}' => 'h',
        '\u{ec}'..='\u{ef}' | '\u{129}' | '\u{12b}' | '\u{12d}' | '\u{12f}' | '\u{131}' => 'i',
        '\u{135}' => 'j',
        '\u{137}' => 'k',
        '\u{13a}' | '\u{13c}' | '\u{13e}' | '\u{140}' | '\u{142}' => 'l',
        '\u{f1}' | '\u{144}' | '\u{146}' | '\u{148}' => 'n',
        '\u{f2}'..='\u{f6}' | '\u{f8}' | '\u{14d}' | '\u{14f}' | '\u{151}' => 'o',
        '\u{155}' | '\u{157}' | '\u{159}' => 'r',
        '\u{15b}' | '\u{15d}' | '\u{15f}' | '\u{161}' => 's',
        '\u{163}' | '\u{165}' | '\u{167}' => 't',
        '\u{f9}'..='\u{fc}' | '\u{169}' | '\u{16b}' | '\u{16d}' | '\u{16f}' | '\u{171}' | '\u{173}' => 'u',
        '\u{175}' => 'w',
        '\u{fd}' | '\u{ff}' | '\u{177}' => 'y',
        '\u{17a}' | '\u{17c}' | '\u{17e}' => 'z',
        '\u{451}' => '\u{435}',
        other => other,
    }
}

/// A combining mark (the accent of a letter that is written as two): it is part of the word it follows and is not looked at.
fn is_mark(letter: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&letter)
}

/// Whether a letter is a part of the word it stands in: a letter or a digit, or an accent that is written apart from its letter (`tokens` takes both so).
fn in_word(letter: char) -> bool {
    letter.is_alphanumeric() || is_mark(letter)
}

/// Kana and Han are written with no spaces between words: each is a word of its own, so that two letters of a name are found in it.
fn is_run_free(letter: char) -> bool {
    matches!(letter, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}')
}

/// The words of a text, folded, each with where it begins and ends in letters of the text (not bytes). A word is a run of letters and
/// digits; a word of one letter, or of more than `MOST_TOKEN`, is let go of (one letter of Kana or Han is a word).
fn tokens(text: &str, mut each: impl FnMut(&str, usize, usize)) {
    fn finish(word: &mut String, from: usize, to: usize, each: &mut impl FnMut(&str, usize, usize)) {
        if (2..=MOST_TOKEN).contains(&word.chars().count()) {
            each(word, from, to);
        }
        word.clear();
    }
    let mut word = String::new();
    let mut from = 0;
    let mut at = 0;
    for letter in text.chars() {
        if is_mark(letter) {
            at += 1;
            continue;
        }
        let folded = fold(letter);
        if folded.is_alphanumeric() {
            if is_run_free(folded) {
                finish(&mut word, from, at, &mut each);
                let mut one = [0u8; 4];
                each(folded.encode_utf8(&mut one), at, at + 1);
            } else {
                if word.is_empty() {
                    from = at;
                }
                word.push(folded);
            }
        } else {
            finish(&mut word, from, at, &mut each);
        }
        at += 1;
    }
    finish(&mut word, from, at, &mut each);
}

/// One word of a query: folded, and whether it may stand for the beginning of other words.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Word {
    text: String,
    prefix: bool,
}

impl Word {
    fn is_in(&self, token: &str) -> bool {
        token == self.text || (self.prefix && token.starts_with(&self.text))
    }
}

/// What was typed, made ready to be looked for: its words, folded, each once. A query that has no word of at least three letters (or of
/// Kana or Han) asks for nothing: a message that holds `it` is no hit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    words: Vec<Word>,
}

impl Words {
    /// The words of `query`; none when it has none that is worth looking for.
    pub fn parse(query: &str) -> Option<Words> {
        let mut words: Vec<Word> = Vec::new();
        tokens(query, |token, _, _| {
            if words.len() < MOST_WORDS && !words.iter().any(|word| word.text == token) {
                words.push(Word { text: token.to_string(), prefix: token.chars().count() >= PREFIX_FROM });
            }
        });
        let worth = words.iter().any(|word| word.prefix || word.text.chars().next().is_some_and(is_run_free));
        worth.then_some(Words { words })
    }

    /// The folded words, as they were typed, in their order.
    pub fn list(&self) -> Vec<&str> {
        self.words.iter().map(|word| word.text.as_str()).collect()
    }

    /// Whether the text says all of them, in any order: what a Thread uses to find the message that a hit is.
    pub fn say(&self, text: &str) -> bool {
        let mut seen = vec![false; self.words.len()];
        tokens(text, |token, _, _| {
            for (at, word) in self.words.iter().enumerate() {
                if word.is_in(token) {
                    seen[at] = true;
                }
            }
        });
        seen.iter().all(|seen| *seen)
    }
}

// ---- what is kept --------------------------------------------------------------------------------------------------

/// Who said it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    You,
    Agent,
}

/// A message: who said it, when its line says that it was said, and what, in the words that were written (cut at `MOST_TEXT` letters).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub who: Who,
    /// Seconds after 1970 where the line of the message has a time that reads (`sessions::tail::said_at`); none where it has not. A time is never made up for a message
    /// that has none, and never the moment that the file was read: a row says the time it is not sure of as unknown.
    pub at: Option<NonZeroU32>,
    pub text: Box<str>,
}

/// The time of a message in the seconds that the index keeps: none for a time that is not after 1970 or that a second count of 32 bits does not hold (the year 2106).
fn seconds_of(millis: Option<u64>) -> Option<NonZeroU32> {
    millis.and_then(|millis| u32::try_from(millis / 1000).ok()).and_then(NonZeroU32::new)
}

/// What is kept of one session: where it was, what it is called, the file it came from as that file was (its size and time, so that a
/// file that is the same is not read again), and what was said in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub product: Product,
    pub id: String,
    pub cwd: String,
    pub title: String,
    /// When the session was last written to, in seconds.
    pub at: u64,
    pub file: PathBuf,
    pub len: u64,
    pub stamp: u64,
    pub messages: Vec<Said>,
}

impl Record {
    /// What it costs against the size the index may have: about its share of the file.
    fn cost(&self) -> u64 {
        PER_THREAD
            + (self.id.len() + self.cwd.len() + self.title.len() + self.file.as_os_str().len()) as u64
            + self.messages.iter().map(|said| said.text.len() as u64 + PER_MESSAGE).sum::<u64>()
    }
}

/// A session that may be read, as a window lists it: the agents that keep a file of their own (Cursor Agent and OpenCode do not, so
/// they are looked for by their titles only, as they always were, and have no message in the index).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub product: Product,
    pub id: String,
    pub cwd: String,
    pub title: String,
    pub at: SystemTime,
    pub file: PathBuf,
}

impl Source {
    pub fn of(past: &Past) -> Option<Source> {
        if !matches!(past.product, Product::Claude | Product::Codex | Product::Omp | Product::Pi) {
            return None;
        }
        Some(Source {
            product: past.product,
            id: past.id.clone(),
            cwd: past.cwd.to_string_lossy().into_owned(),
            title: past.title.clone(),
            at: past.at,
            file: past.file.clone()?,
        })
    }
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

pub(crate) fn stamp_of(meta: &std::fs::Metadata) -> u64 {
    meta.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(0, |since| since.as_nanos() as u64)
}

// ---- reading a session file ----------------------------------------------------------------------------------------

/// A file to be read, if it is a regular one: a pipe that is named like a session file is none, and is not waited for.
pub(crate) fn open_regular(path: &Path) -> Option<File> {
    use crate::os_fs::OpenOptionsExt;
    let file = std::fs::OpenOptions::new().read(true).custom_flags(crate::os_fs::O_NONBLOCK).open(path).ok()?;
    file.metadata().ok()?.is_file().then_some(file)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

/// The words of a message, kept: cut at whole letters, and none at all for a message that is blank. `at` is the time its line says.
fn keep(who: Who, at: Option<NonZeroU32>, text: &str, into: &mut Vec<Said>, bytes: &mut usize) {
    let text = text.trim();
    if text.is_empty() || *bytes >= MOST_PER_THREAD {
        return;
    }
    let text = graphemes::head(text, MOST_TEXT);
    *bytes += text.len();
    into.push(Said { who, at, text: text.into() });
}

fn words_of(content: Option<&Value>) -> String {
    crate::handoff::words_of(content.unwrap_or(&Value::Null))
}

fn parts_that_are_text(content: Option<&Value>, kind: &str) -> Vec<String> {
    match content {
        Some(Value::String(text)) => vec![text.clone()],
        Some(Value::Array(parts)) => parts
            .iter()
            .filter(|part| part.get("type").and_then(Value::as_str) == Some(kind))
            .filter_map(|part| part.get("text").and_then(Value::as_str).map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

/// What one line of the file of a session says that a person or an agent said. These are the shapes `handoff` reads (`claude_handoff_line`,
/// `codex_handoff_line`, `omp_handoff_line`): what an agent put in front of the first message, a tool's result, what was thought, and the
/// lines of a sub-agent are not words that were said.
fn said_in(product: Product, line: &Value, into: &mut Vec<Said>, bytes: &mut usize) {
    // The time that the line says, the same one that the preview of a Thread shows under a row (`sessions::tail::said_at`): the parts of one answer share it.
    let at = seconds_of(crate::sessions::tail::said_at(product, line));
    match product {
        Product::Claude => {
            if crate::handoff::is_unsaid(line) {
                return;
            }
            let message = line.get("message");
            let content = message.and_then(|message| message.get("content"));
            match line.get("type").and_then(Value::as_str) {
                Some("user") => {
                    let said = words_of(content);
                    if !said.trim().is_empty() && !crate::handoff::is_added(&said) {
                        keep(Who::You, at, &said, into, bytes);
                    }
                }
                Some("assistant") => {
                    for text in parts_that_are_text(content, "text") {
                        keep(Who::Agent, at, &text, into, bytes);
                    }
                }
                _ => {}
            }
        }
        Product::Codex => {
            if line.get("type").and_then(Value::as_str) != Some("response_item") {
                return;
            }
            let payload = line.get("payload").unwrap_or(&Value::Null);
            if payload.get("type").and_then(Value::as_str) != Some("message") {
                return;
            }
            let said = words_of(payload.get("content"));
            match payload.get("role").and_then(Value::as_str) {
                Some("user") if !said.trim().is_empty() && !crate::handoff::is_added(&said) => keep(Who::You, at, &said, into, bytes),
                Some("assistant") => keep(Who::Agent, at, &said, into, bytes),
                _ => {}
            }
        }
        Product::Omp | Product::Pi => {
            if line.get("type").and_then(Value::as_str) != Some("message") {
                return;
            }
            let message = line.get("message").unwrap_or(&Value::Null);
            let content = message.get("content");
            match message.get("role").and_then(Value::as_str) {
                Some("user") => {
                    let said = words_of(content);
                    if !said.trim().is_empty() && !crate::handoff::is_added(&said) {
                        keep(Who::You, at, &said, into, bytes);
                    }
                }
                Some("assistant") => {
                    for text in parts_that_are_text(content, "text") {
                        keep(Who::Agent, at, &text, into, bytes);
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
}

/// What was said in the file of a session, in order: read a line at a time. A line that is not JSON (the one that is being written as
/// it is read, for one), or is more than `MOST_LINE`, is let go of; so are bytes that are not UTF-8. None where the file cannot be
/// opened or read.
pub fn read_messages(product: Product, path: &Path) -> Option<Vec<Said>> {
    let (mut said, mut bytes) = (Vec::new(), 0usize);
    if product != Product::Codex {
        read_part(product, path, None, &mut said, &mut bytes)?;
        return Some(said);
    }
    // A thread of Codex that went on in a second file after a rewind is the first file up to where the rewind was and then the second. The
    // newest file is the last, and the one that has to open: an earlier one was found to be there.
    let mut read = None;
    for piece in crate::sessions::codex::pieces(path) {
        read = read_part(product, &piece.path, piece.limit, &mut said, &mut bytes);
    }
    read.map(|()| said)
}

/// What was said in the first `limit` bytes of the file (all of it, where there is none), added to what is in `said`. A file that Codex packed is read as what
/// it unpacks to.
fn read_part(product: Product, path: &Path, limit: Option<u64>, said: &mut Vec<Said>, bytes: &mut usize) -> Option<()> {
    read_segment(product, path, limit, said, bytes, 0).map(|_| ())
}

/// Count the shared prefix during the same decode, retaining replay coordinates.
pub(crate) fn read_segment(product: Product, path: &Path, limit: Option<u64>, said: &mut Vec<Said>, bytes: &mut usize, prefix: u64) -> Option<usize> {
    let mut offset = 0u64;
    let mut inherited = 0;
    let most = limit.map_or(MOST_READ, |limit| limit.min(MOST_READ));
    let mut reader = std::io::BufReader::new(crate::sessions::codex::open_rollout_within(path, most)?.take(most));
    let mut line: Vec<u8> = Vec::new();
    let mut first = true;
    loop {
        line.clear();
        // One byte over the bound: a line that is longer than it is let go of to its end.
        let read = (&mut reader).take(MOST_LINE as u64 + 1).read_until(b'\n', &mut line).ok()?;
        offset += read as u64;
        if read == 0 {
            break;
        }
        // A file that a Windows program saved begins with the mark of a UTF-8 file, and a line that begins with it is not JSON.
        if std::mem::take(&mut first) {
            crate::os_fs::drop_mark(&mut line);
        }
        if line.len() > MOST_LINE && line.last() != Some(&b'\n') {
            loop {
                let mut skipped = Vec::new();
                let more = (&mut reader).take(1 << 20).read_until(b'\n', &mut skipped).ok()?;
                offset += more as u64;
                if more == 0 || skipped.last() == Some(&b'\n') {
                    break;
                }
            }
            continue;
        }
        if *bytes >= MOST_PER_THREAD {
            break;
        }
        // A big line that carries what a tool printed is not words, and is not worth parsing.
        if line.len() > BIG_LINE && ["tool_result", "function_call_output", "toolResult"].iter().any(|needle| contains(&line, needle.as_bytes())) {
            continue;
        }
        let Ok(value) = serde_json::from_slice::<Value>(&line) else { continue };
        said_in(product, &value, said, bytes);
        if offset <= prefix {
            inherited = said.len();
        }
    }
    Some(inherited)
}

// ---- the index -----------------------------------------------------------------------------------------------------

/// The index in memory: the sessions, newest first, and for each message the sorted numbers of the words it holds.
#[derive(Debug)]
pub struct Index {
    records: Vec<Arc<Record>>,
    /// Every word of every message, folded, sorted: the number of a word is its place here.
    vocab: Vec<Box<str>>,
    /// For each message of each record in turn, the numbers of the words it holds, sorted, each once.
    tokens: Vec<Box<[u32]>>,
    /// Where the messages of each record begin in `tokens`.
    starts: Vec<u32>,
    /// For each record, the numbers of the words that any of its messages holds, sorted, each once: a Thread that holds none of a word of the
    /// query has no message that holds them all, and is passed over without a look at its messages.
    held: Vec<Box<[u32]>>,
    cost: u64,
}

/// A hit: a message that says the words, in a Thread: where it is, what it is called, the line to show with the letters of the words that
/// are to be lit, and how many messages before it in the same Thread say the words too (the Thread finds the message by this).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub product: Product,
    pub id: String,
    pub cwd: String,
    pub title: String,
    /// When the Thread was last written to, in seconds.
    pub at: u64,
    pub file: PathBuf,
    pub who: Who,
    /// When the message was said, in seconds, where its line says (`Said::at`). None is not the time of the Thread: a row that has none says it is not known.
    pub said_at: Option<u64>,
    /// Which of the messages that the index keeps of the Thread this one is (from 0, the oldest first): what the preview of its neighbours and the way back to it are found by.
    pub place: usize,
    /// The size and the time of the Thread's file as the index read it (`Record::len`, `Record::stamp`): a hit of a file that is not as it was is not the same hit.
    pub seen: (u64, u64),
    /// The sentence that says the words, on one line.
    pub sentence: String,
    /// The places (in letters of `sentence`) that are the words.
    pub marks: Vec<usize>,
    pub nth: usize,
    /// What the message begins with, folded and short (`anchor_of`): the Thread tells the very message from another that says the same words by it, where the count `nth` has gone out
    /// of step with the messages that the Thread draws.
    pub anchor: u64,
    pub words: Words,
}

impl Hit {
    /// The hit that is the message `place` of `record`, with the line to show for it. The one way a hit is made (the search of the palette and the tasks of assistants both make theirs
    /// here), so that a hit is the same hit whoever found it.
    pub fn new(record: &Record, place: usize, nth: usize, sentence: String, marks: Vec<usize>, words: Words) -> Hit {
        let said = record.messages.get(place);
        Hit {
            product: record.product,
            id: record.id.clone(),
            cwd: record.cwd.clone(),
            title: record.title.clone(),
            at: record.at,
            file: record.file.clone(),
            who: said.map_or(Who::You, |said| said.who),
            said_at: said.and_then(|said| said.at).map(|at| u64::from(at.get())),
            place,
            seen: (record.len, record.stamp),
            sentence,
            marks,
            nth,
            anchor: said.map_or(0, |said| anchor_of(&said.text)),
            words,
        }
    }
}

/// A short number that tells a message from the others of its Thread by how it begins: the folded words of its first letters, hashed. The Thread draws the message as it was
/// said, so the same letters make the same number there (`chat_ui::view_hit`).
pub fn anchor_of(text: &str) -> u64 {
    let mut folded = String::new();
    for letter in text.trim().chars().take(ANCHOR_LETTERS) {
        let letter = fold(letter);
        if letter.is_alphanumeric() {
            folded.push(letter);
        }
    }
    checksum(folded.as_bytes())
}

/// How many letters of a message begin the number that stands for it.
const ANCHOR_LETTERS: usize = 160;

/// What a query found: one hit for each Thread that says the words, the best Threads first, and how many Threads more say them.
#[derive(Debug, Default)]
pub struct Found {
    pub hits: Vec<Hit>,
    pub more: usize,
    /// The projects and the agents that the Threads which say the words are filed under, for the chips that offer them.
    pub facets: Facets,
}

fn span(vocab: &[Box<str>], word: &Word) -> Span {
    let lo = vocab.partition_point(|token| token.as_ref() < word.text.as_str());
    let exact = vocab.get(lo).is_some_and(|token| **token == *word.text);
    let hi = if word.prefix { lo + vocab[lo..].partition_point(|token| token.starts_with(word.text.as_str())) } else { lo + usize::from(exact) };
    Span { lo: lo as u32, hi: hi as u32, exact }
}

impl Index {
    /// The index of these sessions: the newest first, their words made into the vocabulary and the lists of numbers.
    pub fn build(mut records: Vec<Arc<Record>>) -> Index {
        records.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
        let mut ids: HashMap<Box<str>, u32> = HashMap::new();
        let mut temporary: Vec<Vec<u32>> = Vec::with_capacity(records.iter().map(|record| record.messages.len()).sum());
        let mut starts = Vec::with_capacity(records.len());
        for record in &records {
            starts.push(temporary.len() as u32);
            for said in &record.messages {
                let mut mine: Vec<u32> = Vec::new();
                tokens(&said.text, |token, _, _| {
                    let id = match ids.get(token) {
                        Some(id) => *id,
                        None => {
                            let id = ids.len() as u32;
                            ids.insert(token.into(), id);
                            id
                        }
                    };
                    mine.push(id);
                });
                temporary.push(mine);
            }
        }
        let mut words: Vec<(Box<str>, u32)> = ids.into_iter().collect();
        words.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let mut remap = vec![0u32; words.len()];
        for (place, (_, temporary_id)) in words.iter().enumerate() {
            remap[*temporary_id as usize] = place as u32;
        }
        let vocab: Vec<Box<str>> = words.into_iter().map(|(word, _)| word).collect();
        let tokens: Vec<Box<[u32]>> = temporary
            .into_iter()
            .map(|mut message| {
                for id in &mut message {
                    *id = remap[*id as usize];
                }
                message.sort_unstable();
                message.dedup();
                message.into_boxed_slice()
            })
            .collect();
        let held: Vec<Box<[u32]>> = records
            .iter()
            .zip(&starts)
            .map(|(record, &start)| {
                let start = start as usize;
                let mut all: Vec<u32> = tokens[start..start + record.messages.len()].iter().flat_map(|message| message.iter().copied()).collect();
                all.sort_unstable();
                all.dedup();
                all.into_boxed_slice()
            })
            .collect();
        let cost = records.iter().map(|record| record.cost()).sum();
        Index { records, vocab, tokens, starts, held, cost }
    }

    /// How many Threads it holds: the empty state of the words' search says how many it looks through.
    pub fn threads(&self) -> usize {
        self.records.len()
    }

    /// How many messages it holds, and what it costs against the size it may have (the tests say what a size is worth).
    #[cfg(test)]
    pub fn messages(&self) -> usize {
        self.tokens.len()
    }

    #[cfg(test)]
    pub fn cost(&self) -> u64 {
        self.cost
    }

    /// How many Threads this index and `other` both hold as the very same Thread (the same `Arc`): those that a refresh did not read again. A test counts what a turnover read by it.
    #[cfg(test)]
    pub fn shared_with(&self, other: &Index) -> usize {
        let mine: HashSet<*const Record> = self.records.iter().map(Arc::as_ptr).collect();
        other.records.iter().filter(|record| mine.contains(&Arc::as_ptr(record))).count()
    }

    /// The Threads that say the words, when no Thread is in the list by its title (see `search_beyond`).
    #[cfg(test)]
    pub fn search(&self, words: &Words, most: usize) -> Found {
        self.search_beyond(words, most, &[], &[])
    }

    /// The Threads that say the words in one message, best first (a Thread whose message has the words themselves, and not only words
    /// that begin with them, comes before one that has not; then the newer), at most `most` of them, and how many more there are. A
    /// Thread whose file is gone is not shown and not counted: the file is looked for as a hit is made.
    ///
    /// `titled` are the Threads that the list has already by their titles (the Sessions rows above the hits): such a Thread is found by what
    /// else was said in it, and not by the first thing its person said, which is what its title was made of and which that row says
    /// already. A Thread that only that first ask says is left out of the hits, and is not counted in what is more.
    ///
    /// `carried` are the ids of the Threads whose whole talk a tab of the window has, because it was continued there with another agent: they are not hits and not counted, as the
    /// tab says what they said (`Workspace::sessions_carried`).
    pub fn search_beyond(&self, words: &Words, most: usize, titled: &[(Product, String)], carried: &[String]) -> Found {
        self.search_counted(words, most, titled, carried, &mut 0)
    }

    /// `search_beyond`, narrowed to what a person asked (`ask.narrowing`) among what this window may look through (`ask.scope`): the Threads that say the words in a message that the author and
    /// the period let through, of the project and the agent that were chosen, put away or not as the archive says. The facets of what was found say which projects and agents there are to
    /// choose from.
    pub fn search_asked(&self, ask: &Ask<'_>) -> Found {
        self.search_asked_counted(ask, &mut 0)
    }

    /// `search_beyond`, with the count of the messages that it looked at added to `looked`: the work of a query, which a test bounds. A query of one word looks at the messages of the Threads that
    /// are shown (and of those that the list has by their titles) and at no other, however many Threads say the word (`rank::standing`), so a beginning that most Threads have costs a pass
    /// over the words that each Thread holds and not over all the messages.
    fn search_counted(&self, words: &Words, most: usize, titled: &[(Product, String)], carried: &[String], looked: &mut usize) -> Found {
        self.search_asked_counted(&Ask { words, most, titled, carried, narrowing: &Narrowing::default(), scope: None }, looked)
    }

    fn search_asked_counted(&self, ask: &Ask<'_>, looked: &mut usize) -> Found {
        let Ask { words, most, titled, carried, narrowing, scope } = *ask;
        let mut spans: Vec<Span> = words.words.iter().map(|word| span(&self.vocab, word)).collect();
        if spans.iter().any(|span| span.lo >= span.hi) {
            return Found::default();
        }
        // The rarest word first: most messages are done with at the first test.
        spans.sort_by_key(|span| span.hi - span.lo);
        let now = match scope {
            Some(scope) if scope.now > 0 => scope.now,
            _ => seconds(SystemTime::now()),
        };
        let by_message = narrowing.by_message();
        // What the places of the window say of a folder is asked of a table that is made once for this search (`Scope::reading`): no place is asked in turn for each Thread, and a folder that many Threads
        // were in is asked once.
        let reading = scope.map(Scope::reading);
        // The projects that the Threads found are filed under, each once; and where each folder is filed, so that it is asked once.
        let mut keys: Vec<PathBuf> = Vec::new();
        let mut filed: HashMap<&str, usize> = HashMap::new();
        // Windows: where each project is in `keys`, by its place (`os_fs::place_text`).
        let mut by_place: HashMap<String, usize> = HashMap::new();
        // For each Thread that says the words and passes what the window asked: how many of them it says themselves, where it is, the place of its message where the messages were looked at,
        // and the project it is filed under.
        let mut found: Vec<(usize, usize, Option<usize>, usize)> = Vec::new();
        for (at, record) in self.records.iter().enumerate() {
            if carried.contains(&record.id) {
                continue;
            }
            // A Thread that holds none of one of the words has no message that holds them all: its messages are not looked at.
            if !passes(&self.held[at], &spans) {
                continue;
            }
            // What this window may look through, and the Threads that the person put away, are asked of the Threads that say the words and of no other.
            if reading.as_ref().is_some_and(|reading| !reading.allows(record)) {
                continue;
            }
            // The mark of a Thread that was put away is asked only where the question is about them: it is a name made and a lookup for each Thread that says the words.
            let archived = narrowing.archive != Archive::Included && scope.is_some_and(|scope| scope.is_archived(record));
            match narrowing.archive {
                Archive::Hidden if archived => continue,
                Archive::Only if !archived => continue,
                _ => {}
            }
            let base = self.starts[at] as usize;
            let by_title = titled.iter().any(|(product, id)| *product == record.product && *id == record.id);
            let first = usize::from(by_title && record.messages.first().is_some_and(|said| said.who == Who::You));
            let messages = &self.tokens[base..base + record.messages.len()];
            let settled = if by_message {
                // The author and the period are asked of each message, so no Thread is settled by the words that it holds.
                let allowed = |place: usize| {
                    let said = &record.messages[place];
                    narrowing.lets_through(said.who, said.at.map(|at| u64::from(at.get())), record.at, now)
                };
                best_message(messages, first, &spans, looked, &allowed).map(|(exact, place)| (exact, Some(place)))
            } else {
                standing(&self.held[at], messages, first, &spans, looked)
            };
            let Some((exact, place)) = settled else { continue };
            let project = match filed.get(record.cwd.as_str()) {
                Some(project) => *project,
                None => {
                    let key = match &reading {
                        Some(reading) => reading.project_of(&record.cwd),
                        None => PathBuf::from(&record.cwd),
                    };
                    // One project for one place: the folder that a Thread says it was in is spelled as its agent wrote it, and on Windows two spellings are one place (`os_fs::same_place`). A project is found by
                    // its place in a table, where each key was asked of every key before it. The keys are all of different places, so the first that is equal is the one that is the same place. A Unix has
                    // one spelling, and `==` is a few comparisons.
                    let project = if cfg!(windows) {
                        *by_place.entry(crate::os_fs::place_text(&key)).or_insert_with(|| {
                            keys.push(key);
                            keys.len() - 1
                        })
                    } else {
                        keys.iter().position(|known| *known == key).unwrap_or_else(|| {
                            keys.push(key);
                            keys.len() - 1
                        })
                    };
                    filed.insert(record.cwd.as_str(), project);
                    project
                }
            };
            found.push((exact, at, place, project));
        }
        // What can be chosen from is counted before the project and the agent that were chosen are asked: the chip of each offers the others as well.
        let candidates: Vec<(usize, Product)> = found.iter().map(|(_, at, _, project)| (*project, self.records[*at].product)).collect();
        let facets = narrow::facets_of(&candidates, &keys, narrowing);
        let chosen = narrow::chosen_at(&keys, narrowing);
        found.retain(|(_, at, _, project)| chosen.is_none_or(|chosen| chosen == Some(*project)) && narrowing.agent.is_none_or(|chosen| chosen == self.records[*at].product));
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut hits = Vec::new();
        let mut more = 0;
        // The folders that were found not to be there. A file in one of them is gone, and the system is asked about the folder once and not about every
        // file in it: when a whole folder of Threads has been taken away, that was a question for each Thread that says the words, and on Windows a
        // question about a path that is not there costs a few times what it does on a Mac.
        let mut folders_gone: HashSet<&Path> = HashSet::new();
        for (_, at, place, _) in found {
            if hits.len() >= most {
                more += 1;
                continue;
            }
            let record = &self.records[at];
            let folder = record.file.parent().filter(|folder| !folder.as_os_str().is_empty());
            if folder.is_some_and(|folder| folders_gone.contains(folder)) {
                continue;
            }
            if !std::fs::metadata(&record.file).is_ok_and(|meta| meta.is_file()) {
                if let Some(folder) = folder.filter(|folder| !folder.exists()) {
                    folders_gone.insert(folder);
                }
                continue;
            }
            let base = self.starts[at] as usize;
            // A Thread that was settled by the words it holds is read for its message now that it is shown.
            let place = match place {
                Some(place) => place,
                None => match best_message(&self.tokens[base..base + record.messages.len()], 0, &spans, looked, &|_| true) {
                    Some((_, place)) => place,
                    None => continue,
                },
            };
            *looked += place;
            let nth = (0..place).filter(|&earlier| spans.iter().all(|span| holds(&self.tokens[base + earlier], span).is_some())).count();
            let (sentence, marks) = excerpt(&record.messages[place].text, words);
            hits.push(Hit::new(record, place, nth, sentence, marks, words.clone()));
        }
        Found { hits, more, facets }
    }
}

/// What a query asks of the index: the words, how many Threads to show, the Threads that the list has by their titles already (`search_beyond`), the Threads that a tab carries, and what
/// the person narrowed it to and what this window may look through at all (none: everything the index has, as the tests and a server have it).
#[derive(Clone, Copy)]
pub struct Ask<'a> {
    pub words: &'a Words,
    pub most: usize,
    pub titled: &'a [(Product, String)],
    pub carried: &'a [String],
    pub narrowing: &'a Narrowing,
    pub scope: Option<&'a Scope>,
}

/// Where the sentence that ends `text` begins: after the last full stop in it (a `.`, `!`, `?` or ellipsis followed by a space, or a new line).
fn sentence_start(text: &str) -> usize {
    let mut start = 0;
    for (at, letter) in text.char_indices() {
        let after = at + letter.len_utf8();
        match letter {
            '\n' => start = after,
            '.' | '!' | '?' | '\u{2026}' if text[after..].chars().next().is_some_and(char::is_whitespace) => start = after,
            _ => {}
        }
    }
    start
}

/// Where the sentence that begins `text` ends: after its first full stop, or before its first new line; none when it goes on.
fn sentence_end(text: &str) -> Option<usize> {
    for (at, letter) in text.char_indices() {
        let after = at + letter.len_utf8();
        match letter {
            '\n' => return Some(at),
            '.' | '!' | '?' | '\u{2026}' if text[after..].chars().next().is_none_or(char::is_whitespace) => return Some(after),
            _ => {}
        }
    }
    None
}

/// The sentence of a message that says the words, as one line: from the start of the sentence the first word is in (or the last whole
/// words that fit before it), to its end (or the last whole words that fit after it), whole letters all through, with an ellipsis where
/// the message goes on. And the places in it that are the words, in letters.
fn excerpt(text: &str, words: &Words) -> (String, Vec<usize>) {
    let mut first = None;
    tokens(text, |token, from, _| {
        if first.is_none() && words.words.iter().any(|word| word.is_in(token)) {
            first = Some(from);
        }
    });
    let first_byte = text.char_indices().nth(first.unwrap_or(0)).map_or(text.len(), |(at, _)| at);
    let (before, behind) = text.split_at(first_byte);
    // What comes before the word.
    let mut left = graphemes::tail(before, LEAD);
    let mut ellipsis_before = left.len() < before.len();
    let sentence = sentence_start(left);
    if sentence > 0 {
        left = &left[sentence..];
        ellipsis_before = false;
    } else if ellipsis_before {
        // The cut fell inside a word: that word is let go of.
        let torn = before[..before.len() - left.len()].chars().next_back().is_some_and(in_word) && left.chars().next().is_some_and(in_word);
        if torn {
            left = &left[left.find(|letter: char| !in_word(letter)).unwrap_or(left.len())..];
        }
    }
    // What comes after it.
    let mut right = graphemes::head(behind, REACH);
    let mut ellipsis_after = right.len() < behind.len();
    if let Some(end) = sentence_end(right) {
        right = &right[..end];
        ellipsis_after = false;
    } else if ellipsis_after {
        let torn = behind[right.len()..].chars().next().is_some_and(in_word) && right.chars().next_back().is_some_and(in_word);
        if torn {
            right = &right[..right.rfind(|letter: char| !in_word(letter)).unwrap_or(0)];
        }
    }
    let mut line = String::new();
    if ellipsis_before {
        line.push('\u{2026}');
    }
    let mut spaced = false;
    for letter in left.chars().chain(right.chars()) {
        if letter.is_whitespace() {
            spaced = !line.is_empty() && !line.ends_with('\u{2026}');
            continue;
        }
        if spaced {
            line.push(' ');
            spaced = false;
        }
        line.push(letter);
    }
    if ellipsis_after {
        line.push('\u{2026}');
    }
    let mut marks = Vec::new();
    tokens(&line, |token, from, to| {
        if words.words.iter().any(|word| word.is_in(token)) {
            marks.extend(from..to);
        }
    });
    (line, marks)
}

// ---- keeping it on the disk ----------------------------------------------------------------------------------------

/// The mark of the file. A file of an older version (`CTWIDX01`, which kept no time for a message) is not read: the index is made again, as it has been at every change of what is kept.
const MAGIC: &[u8; 8] = b"CTWIDX02";

fn put_text(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
}

fn checksum(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// A reader of the bytes of an index that never reads past their end: what it cannot give is `None`, and the file is taken for none.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let slice = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    fn text(&mut self) -> Option<&'a str> {
        let length = self.u32()? as usize;
        std::str::from_utf8(self.take(length)?).ok()
    }
}

impl Index {
    /// The index as the bytes of its file: a mark and a version, the sessions with their messages, and a sum of all that.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.cost as usize + 64);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(self.records.len() as u32).to_le_bytes());
        for record in &self.records {
            put_text(&mut out, record.product.key());
            put_text(&mut out, &record.id);
            put_text(&mut out, &record.cwd);
            put_text(&mut out, &record.title);
            out.extend_from_slice(&record.at.to_le_bytes());
            put_text(&mut out, &record.file.to_string_lossy());
            out.extend_from_slice(&record.len.to_le_bytes());
            out.extend_from_slice(&record.stamp.to_le_bytes());
            out.extend_from_slice(&(record.messages.len() as u32).to_le_bytes());
            for said in &record.messages {
                out.push(match said.who {
                    Who::You => 0,
                    Who::Agent => 1,
                });
                // Zero is no time: a message with none is told so, and is not given the moment the Thread was last written to.
                out.extend_from_slice(&said.at.map_or(0, NonZeroU32::get).to_le_bytes());
                put_text(&mut out, &said.text);
            }
        }
        let sum = checksum(&out);
        out.extend_from_slice(&sum.to_le_bytes());
        out
    }

    /// The index in the bytes of a file; none when they are not one (another version, cut short, a letter changed: the sum says so).
    pub fn from_bytes(bytes: &[u8]) -> Option<Index> {
        let body = bytes.len().checked_sub(8)?;
        if checksum(&bytes[..body]) != u64::from_le_bytes(bytes[body..].try_into().ok()?) {
            return None;
        }
        let mut cursor = Cursor { bytes: &bytes[..body], at: 0 };
        if cursor.take(MAGIC.len())? != MAGIC {
            return None;
        }
        let count = cursor.u32()? as usize;
        // A session takes more than a few bytes: a count that the rest cannot hold is a file that is not one.
        let mut records = Vec::with_capacity(count.min(body / 32));
        for _ in 0..count {
            let product = Product::named(cursor.text()?)?;
            let id = cursor.text()?.to_string();
            let cwd = cursor.text()?.to_string();
            let title = cursor.text()?.to_string();
            let at = cursor.u64()?;
            let file = PathBuf::from(cursor.text()?);
            let (len, stamp) = (cursor.u64()?, cursor.u64()?);
            let messages = cursor.u32()? as usize;
            let mut said = Vec::with_capacity(messages.min(body / 5));
            for _ in 0..messages {
                let who = match cursor.u8()? {
                    0 => Who::You,
                    1 => Who::Agent,
                    _ => return None,
                };
                let at = NonZeroU32::new(cursor.u32()?);
                said.push(Said { who, at, text: cursor.text()?.into() });
            }
            records.push(Arc::new(Record { product, id, cwd, title, at, file, len, stamp, messages: said }));
        }
        (cursor.at == body).then(|| Index::build(records))
    }

    /// The file as it stands, when it is one and not bigger than twice the size that is allowed (a file written when more was allowed is
    /// not taken in whole to be cut: it is made again).
    pub fn load(path: &Path, limit: u64) -> Option<Index> {
        let file = open_regular(path)?;
        if file.metadata().ok()?.len() > limit.saturating_mul(2) {
            return None;
        }
        let mut bytes = Vec::new();
        std::io::BufReader::new(file).read_to_end(&mut bytes).ok()?;
        Index::from_bytes(&bytes)
    }

    /// The index is the file, whole or not at all and for the person alone, written through `atomic_file`.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::atomic_file::write(path, &self.to_bytes(), crate::atomic_file::PRIVATE)
    }
}

// ---- keeping it up to date -----------------------------------------------------------------------------------------

/// The lock of a refresh: held until it is dropped, and let go of when the process ends.
struct Lock {
    file: File,
}

#[cfg(unix)]
impl Lock {
    fn take(dir: &Path) -> Option<Lock> {
        use std::os::fd::AsRawFd as _;
        use crate::os_fs::{DirBuilderExt as _, OpenOptionsExt as _};
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir).ok()?;
        let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(dir.join(LOCK)).ok()?;
        // SAFETY: `flock` is given a descriptor that is open, which `file` keeps so; a place that does not know locks says so and the
        // refresh does not go on.
        let taken = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
        taken.then_some(Lock { file })
    }
}

/// The same lock where there is no `flock`: the turn of `os_socket::try_lock` (`File::try_lock`) on a file that holds nothing else. The folders
/// are not given a mode, for the folder of the index is under the person's own profile, which the other accounts are shut out of.
#[cfg(windows)]
impl Lock {
    fn take(dir: &Path) -> Option<Lock> {
        std::fs::create_dir_all(dir).ok()?;
        let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(LOCK)).ok()?;
        matches!(crate::os_socket::try_lock(&file), crate::os_socket::Lock::Taken).then_some(Lock { file })
    }
}

#[cfg(unix)]
impl Drop for Lock {
    /// A `flock` belongs to the open file description, not to the descriptor, and a child that was forked while the lock was held has a copy of
    /// the descriptor until its own `exec` (a thread of the window that starts a program, a test that does, forks in that moment). Closing
    /// the file does not end the lock then, and the next refresh, a moment after, is told `Busy` by a lock that nobody holds any more. The
    /// close-on-exec flag does not help: it works at the `exec`, which is just what is waited for. So the lock is let go of by name.
    fn drop(&mut self) {
        use std::os::fd::AsRawFd as _;
        // SAFETY: as in `take`; unlocking a descriptor that is open and locked (or not) harms nothing.
        unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_UN) };
    }
}

/// Windows too lets go of a lock when the file is closed, but later than the next refresh may ask (the system says that it depends on what
/// it has to spare), so the lock is let go of by name here as well.
#[cfg(windows)]
impl Drop for Lock {
    fn drop(&mut self) {
        crate::os_socket::unlock(&self.file);
    }
}

/// What a refresh came to.
#[derive(Debug)]
pub enum Refreshed {
    /// Another Cursio is at it: what this one has stays.
    Busy,
    /// Every file is as it was: nothing was read and nothing written.
    Same,
    /// The index that the files make now. It is in its file when the refresh is back, but for the one that the window asks for (`refresh_for_window`), which is back the moment the index is built and puts the file after (`Keep`).
    New(Arc<Index>),
}

/// When a refresh puts its index in the file: before it says what it came to (`refresh`: the command that searches ends with the call, and a test reads the file when the call is back), or after (`refresh_for_window`: the window has the
/// index the moment it is built, and what the disk takes, or holds up, is no wait of its).
enum Saved {
    Before,
    After,
}

/// What a refresh keeps to put its index in the file: where it goes, the index, how many times the file was forgotten when the refresh began (`forgets_of`), and the lock of the refresh. The lock is let go of with this, which is
/// after the file is put and not before, so that a refresh that comes meanwhile, this window's or another Cursio's, is told `Busy` as it is while the files are read, and the put of an older index cannot come after the put of a newer.
struct Keep {
    path: PathBuf,
    index: Arc<Index>,
    forgets: u64,
    _lock: Lock,
}

impl Keep {
    /// Puts the index in its file, or takes the file away where the index holds nothing.
    fn put(self) {
        self.put_by(|path, index| index.save(path));
    }

    /// `put`, with the save that is made of the index given (a test gives one that is forgotten in the middle of). Nothing is put when the file was forgotten since the refresh began: the search of words was turned off then, and no word of any
    /// Thread is to be put on the disk. The rename that puts the file is one call with no place to look in the middle of it, so a forget that came while it went through is looked for after, and the file that it put is taken away again.
    fn put_by(self, save: impl FnOnce(&Path, &Index) -> std::io::Result<()>) {
        if forgets_of(&self.path) != self.forgets {
            return;
        }
        // It is only an index: a disk that cannot take it costs the work again at the next start, and nothing else.
        if self.index.records.is_empty() {
            std::fs::remove_file(&self.path).ok();
            return;
        }
        save(&self.path, &self.index).ok();
        if forgets_of(&self.path) != self.forgets {
            std::fs::remove_file(&self.path).ok();
        }
    }
}

/// How many times the file of each index was forgotten (`forget`) since the program began, by its path: a refresh notes the count when it takes its lock, and what it has to put is put only while the count is the same.
fn forgets() -> &'static Mutex<HashMap<PathBuf, u64>> {
    static FORGETS: OnceLock<Mutex<HashMap<PathBuf, u64>>> = OnceLock::new();
    FORGETS.get_or_init(Mutex::default)
}

fn forgets_of(path: &Path) -> u64 {
    let counts = forgets().lock().unwrap_or_else(PoisonError::into_inner);
    counts.get(path).copied().unwrap_or(0)
}

/// Puts the index in its file on a thread of its own, with the lock of the refresh in its hands, and the thread is gone when the file is put (`Saved::After`). Where no thread can be made the file is put here, as `Saved::Before` puts it: the thread is
/// what lets the window go on, and no reason to leave the index out of the file.
fn put_later(keep: Keep) {
    #[cfg(test)]
    saves::begin(&keep.path);
    let slot = Arc::new(Mutex::new(Some(keep)));
    let for_the_thread = Arc::clone(&slot);
    let made = std::thread::Builder::new().name("put-index-of-words".to_string()).spawn(move || put_from(&for_the_thread));
    if made.is_err() {
        put_from(&slot);
    }
}

/// Puts what the slot holds, if it holds anything: the thread that was made for it takes it, and so does the refresh where no thread could be made (the work of a thread that could not be made is dropped unrun, and the slot still has the index).
fn put_from(slot: &Mutex<Option<Keep>>) {
    let kept = slot.lock().unwrap_or_else(PoisonError::into_inner).take();
    let Some(keep) = kept else { return };
    #[cfg(test)]
    let path = keep.path.clone();
    #[cfg(test)]
    saves::wait_if_held(&path);
    keep.put();
    #[cfg(test)]
    saves::end(&path);
}

/// How many messages an index holds from which letting go of it is left to the thread that is kept for it (`let_go`): a smaller one is freed sooner than a message is sent.
pub const LET_GO_FROM: usize = 20_000;

/// What the thread that frees is sent: the indexes, and where to say that they are gone (a test waits for that, and nothing else does).
type Replaced = (Vec<Arc<Index>>, mpsc::Sender<()>);

/// The thread that frees the indexes that a refresh replaced. It is made once, by whoever asks first (`let_go_ready`: the read of the Threads does, in a thread of its own, before it begins), so that handing an index to it is a
/// message and the window never makes a thread: on a computer that was paging, making one took from a millisecond to most of a second, and freeing the index twenty milliseconds. None where no thread could be made.
fn reaper() -> Option<&'static mpsc::Sender<Replaced>> {
    static REAPER: OnceLock<Option<mpsc::Sender<Replaced>>> = OnceLock::new();
    REAPER
        .get_or_init(|| {
            let (sender, replaced) = mpsc::channel::<Replaced>();
            let work = move || {
                for (indexes, gone) in replaced {
                    drop(indexes);
                    gone.send(()).ok();
                }
            };
            std::thread::Builder::new().name("let-go-of-index".to_string()).spawn(work).ok().map(|_| sender)
        })
        .as_ref()
}

/// Makes the thread that `let_go` hands indexes to, ahead of the first one: for a thread that is not the window's to call.
pub fn let_go_ready() {
    let _ = reaper();
}

/// Lets go of the indexes that a refresh replaced, out of the way of the window. Each message and each word of an index is a block of memory of its own, and a heavy user's history is hundreds of thousands of them:
/// freeing them is work for a thread that is drawing (about twenty milliseconds for twelve thousand Threads on Windows), and nothing waits for it. An index of `LET_GO_FROM` messages or more is sent to the thread that frees,
/// and so are all that are given with it (the holder that lets go last is the one that frees what it holds, and the window and the read that compared with it hold the same one); a small index, or one that no thread could be
/// made for, is freed here. What comes back says when they are gone, for a test to wait for.
pub fn let_go(indexes: impl IntoIterator<Item = Option<Arc<Index>>>) -> Option<mpsc::Receiver<()>> {
    let indexes: Vec<Arc<Index>> = indexes.into_iter().flatten().collect();
    if indexes.iter().all(|index| index.tokens.len() < LET_GO_FROM) {
        return None;
    }
    let (gone, wait) = mpsc::channel();
    reaper()?.send((indexes, gone)).ok().map(|()| wait)
}

/// The index brought up to date with `sources`, and saved at `path`. The newest Threads are taken first and the oldest fall out when
/// the index would be more than `limit` bytes. A file is read when it is new or its size or time are not what the index has (`previous`,
/// or the file at `path` when there is none); one that is gone is dropped. This reads files: it is for a thread of its own.
pub fn refresh(path: &Path, sources: &[Source], limit: u64, previous: Option<&Index>) -> Refreshed {
    refresh_with(path, sources, limit, previous, false, Saved::Before)
}

/// `refresh` for sources that are only some of the Threads there are (the default scope of the lists, `sessions::scope`): a Thread that the index had and that `sources` does not
/// name stays in it as it was, and is not read again, for as long as its file is there and the size allows. The words of the rest of what the agents keep are not read until
/// they are in `sources`. The file is put before the call is back: this is for the tests of what is kept, and the window asks `refresh_for_window`.
#[cfg(test)]
pub fn refresh_keeping(path: &Path, sources: &[Source], limit: u64, previous: Option<&Index>) -> Refreshed {
    refresh_with(path, sources, limit, previous, true, Saved::Before)
}

/// What the window asks: `refresh_keeping`, with the index handed back the moment it is built and its file put after, by a thread of its own that has the lock of the refresh (`Keep`). A disk that is slow to take the file, or a program that holds the
/// saved one for the second that a rename waits for it (`os_fs::rename_over`), then holds up nothing that the window finds: the old index answers while the files are read, and this one the moment it is back. A refresh that comes while the file is
/// put is told `Busy`, as it is while the files are read, and a `forget` that comes while it is put stops it (`Keep::put_by`). The command line asks `refresh`, which ends with its call and puts the file before it is back.
pub fn refresh_for_window(path: &Path, sources: &[Source], limit: u64, previous: Option<&Index>) -> Refreshed {
    refresh_with(path, sources, limit, previous, true, Saved::After)
}

fn refresh_with(path: &Path, sources: &[Source], limit: u64, previous: Option<&Index>, keep_others: bool, saved: Saved) -> Refreshed {
    let dir = path.parent().unwrap_or(Path::new("."));
    let Some(lock) = Lock::take(dir) else { return Refreshed::Busy };
    // How many times the file was forgotten up to now: a forget that comes after this stops what this refresh puts in it (`Keep::put_by`).
    let forgets = forgets_of(path);
    let loaded;
    let before = match previous {
        Some(previous) => Some(previous),
        None => {
            loaded = Index::load(path, limit);
            loaded.as_ref()
        }
    };
    let old: HashMap<(&str, &str), &Arc<Record>> =
        before.map(|index| index.records.iter().map(|record| ((record.product.key(), record.id.as_str()), record)).collect()).unwrap_or_default();
    let mut ordered: Vec<&Source> = sources.iter().collect();
    ordered.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    let mut kept: Vec<Arc<Record>> = Vec::new();
    // The sessions that have a Thread in `kept` already, by agent and id: a session that two files tell of (a copy of a file beside it) is one Thread, the one that is newest.
    let mut taken: HashSet<(&str, &str)> = HashSet::new();
    let mut spent = 0u64;
    // The Threads that were read and did not fit in what was left of the size: counted, and said once when the loop is done.
    let mut skipped = 0usize;
    for source in ordered {
        if spent >= limit {
            break;
        }
        let session = (source.product.key(), source.id.as_str());
        if taken.contains(&session) {
            continue;
        }
        // A file that is gone is dropped, quietly.
        let Ok(meta) = std::fs::metadata(&source.file) else { continue };
        if !meta.is_file() || source.file.to_str().is_none() {
            continue;
        }
        let (len, stamp) = (meta.len(), stamp_of(&meta));
        let cwd = source.cwd.as_str();
        let record = match old.get(&(source.product.key(), source.id.as_str())) {
            Some(record) if record.file == source.file && record.len == len && record.stamp == stamp && record.title == source.title && record.cwd == cwd => {
                Arc::clone(record)
            }
            _ => {
                let Some(messages) = read_messages(source.product, &source.file) else { continue };
                Arc::new(Record {
                    product: source.product,
                    id: source.id.clone(),
                    cwd: source.cwd.clone(),
                    title: source.title.clone(),
                    at: seconds(source.at),
                    file: source.file.clone(),
                    len,
                    stamp,
                    messages,
                })
            }
        };
        let cost = record.cost();
        if spent + cost > limit {
            // This one does not fit in what is left, and an older and smaller one may: the next are looked at. Only a size that is reached ends the taking (above).
            skipped += 1;
            continue;
        }
        spent += cost;
        taken.insert(session);
        kept.push(record);
    }
    if keep_others && let Some(before) = before {
        for record in &before.records {
            if spent >= limit {
                break;
            }
            let session = (record.product.key(), record.id.as_str());
            if taken.contains(&session) || !std::fs::metadata(&record.file).is_ok_and(|meta| meta.is_file()) {
                continue;
            }
            let cost = record.cost();
            if spent + cost > limit {
                skipped += 1;
                continue;
            }
            spent += cost;
            taken.insert(session);
            kept.push(Arc::clone(record));
        }
    }
    left_out(skipped);
    let same = before.is_some_and(|before| {
        before.records.len() == kept.len() && {
            let mut now: Vec<&Arc<Record>> = kept.iter().collect();
            now.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
            before.records.iter().zip(now).all(|(was, now)| Arc::ptr_eq(was, now))
        }
    });
    if same {
        return Refreshed::Same;
    }
    let index = Arc::new(Index::build(kept));
    let keep = Keep { path: path.to_path_buf(), index: Arc::clone(&index), forgets, _lock: lock };
    match saved {
        Saved::Before => keep.put(),
        Saved::After => put_later(keep),
    }
    Refreshed::New(index)
}

/// What a refresh left out, said once when it is done: how many Threads did not fit in what was left of the size. The log is the window's (the server of another computer has none, and keeps the count to itself).
fn left_out(skipped: usize) {
    if skipped > 0 {
        crate::host::info(module_path!(), format_args!("search of Thread words: {skipped} skipped, each too big for what was left of its size"));
    }
}

/// The index is taken away: the search of words is off, and no word of any Thread stays on the disk. A refresh that is putting the file, or has it to put, is told by the count that this adds to (`forgets_of`): it puts nothing, or takes away what it put.
pub fn forget(path: &Path) {
    *forgets().lock().unwrap_or_else(PoisonError::into_inner).entry(path.to_path_buf()).or_insert(0) += 1;
    std::fs::remove_file(path).ok();
    if let Some(dir) = path.parent() {
        std::fs::remove_file(dir.join(LOCK)).ok();
    }
}

/// Where the index is kept: in the data folder.
pub fn path() -> PathBuf {
    crate::config::data_dir().join(FILE)
}

/// The size that the config says, in bytes: none when it says `0` (the search of words is off).
pub fn limit_of(megabytes: u32) -> Option<u64> {
    (megabytes > 0).then(|| u64::from(megabytes) << 20)
}

/// What the tests of the file that the window does not wait for use to know what the thread that puts it is doing: the saves that are under way, by file (`settled` waits until a file has none), and a hold on the save of a file (`Hold`), which makes the
/// thread that saves wait, with the lock of the refresh in its hands, until the test lets it go. What a refresh, a forget or a program that holds the file does meanwhile is then asked without a clock, and is the same in every run, whatever else the computer does.
#[cfg(test)]
pub(crate) mod saves {
    use std::path::{Path, PathBuf};
    use std::sync::{Condvar, Mutex, PoisonError};

    struct Book {
        under_way: Vec<PathBuf>,
        held: Vec<PathBuf>,
    }

    static BOOK: Mutex<Book> = Mutex::new(Book { under_way: Vec::new(), held: Vec::new() });
    static CHANGED: Condvar = Condvar::new();

    /// A save of the file at `path` is under way: its thread is about to be made.
    pub(super) fn begin(path: &Path) {
        BOOK.lock().unwrap_or_else(PoisonError::into_inner).under_way.push(path.to_path_buf());
    }

    /// The save of the file at `path` is over: the file is put, or given up, and the lock is let go of with the end of the call that follows.
    pub(super) fn end(path: &Path) {
        let mut book = BOOK.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = book.under_way.iter().position(|under_way| under_way == path) {
            book.under_way.remove(at);
        }
        CHANGED.notify_all();
    }

    /// Where the thread that saves waits while a test holds the file.
    pub(super) fn wait_if_held(path: &Path) {
        let mut book = BOOK.lock().unwrap_or_else(PoisonError::into_inner);
        while book.held.iter().any(|held| held == path) {
            book = CHANGED.wait(book).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Waits until no save of the file at `path` is under way: the thread that saved has put the file or given it up, and has let go of the lock.
    pub(crate) fn settled(path: &Path) {
        let mut book = BOOK.lock().unwrap_or_else(PoisonError::into_inner);
        while book.under_way.iter().any(|under_way| under_way == path) {
            book = CHANGED.wait(book).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// The save of the file at `path` waits from the making of this until it is let go of (`release`, or the end of the test, however it ends).
    pub(crate) struct Hold {
        path: PathBuf,
    }

    impl Hold {
        pub(crate) fn new(path: &Path) -> Hold {
            BOOK.lock().unwrap_or_else(PoisonError::into_inner).held.push(path.to_path_buf());
            Hold { path: path.to_path_buf() }
        }

        /// Lets the save go on.
        pub(crate) fn release(self) {}
    }

    impl Drop for Hold {
        fn drop(&mut self) {
            let mut book = BOOK.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(at) = book.held.iter().position(|held| *held == self.path) {
                book.held.remove(at);
            }
            CHANGED.notify_all();
        }
    }
}

#[cfg(test)]
mod text_folding_tests;

#[cfg(test)]
mod lock_tests;

#[cfg(test)]
mod mark_tests;

#[cfg(test)]
mod cut_tests;

#[cfg(test)]
mod limit_tests;

#[cfg(test)]
mod hostile_fourth_tests;
#[cfg(test)]
mod same_session_twice_tests;
#[cfg(test)]
mod carried_tests;
#[cfg(test)]
mod keeping_tests;
#[cfg(test)]
mod held_tests;
#[cfg(test)]
mod rank_tests;
#[cfg(test)]
mod bounded_tests;
#[cfg(test)]
mod times_tests;
#[cfg(test)]
mod narrow_tests;
#[cfg(test)]
mod windows_places_tests;
#[cfg(test)]
mod around_tests;
#[cfg(test)]
mod large_tests;
#[cfg(test)]
mod reading_tests;
#[cfg(test)]
mod turnover_tests;
