//! The passages of an earlier Thread: what a person may choose from it to quote in a message, and where each of them stands in it.
//!
//! A passage is a paragraph of something the person or the agent said, or all the paragraphs of one message. It is read from the Thread's own file by
//! `handoff::read_spoken` (the same lines, the same judgement of what was said, and no tool output, no reasoning, no picture, no file that went along),
//! whole, so that a quote is never a cut of what was chosen. Nothing of the Thread that was not chosen goes anywhere: not the words before or after a
//! passage, not the name, the id or the files it changed.
//!
//! The Threads of the agents have no id for a message that every agent keeps (Claude Code and omp number the lines of their files, Codex does not, and an
//! agent that was loaded again says its rows anew), so a passage is known by what it says and by where that stands among the paragraphs of the Thread: its
//! `Anchor`. An anchor finds the passage again in a Thread that is shown (`find`), and finds NOTHING where the words are no longer there or where the Thread
//! was changed before them; it never settles for a near match.

use super::Thread;
use crate::chat::Item;
use crate::handoff::{self, Told};
use crate::project::threads::in_project;
use std::collections::HashMap;
use std::path::Path;

/// The most bytes of a Thread's words that are read for the list. A Thread that says more is listed from its beginning to where the bound was reached, and says so.
pub const MOST_WORDS: usize = 16 << 20;
/// The most bytes that one passage may be to be quoted. A longer one is listed and cannot be taken, and says why: it is never cut to fit.
pub const MOST_PASSAGE: usize = 100_000;

/// Whose words a passage is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Person,
    Agent,
}

impl Voice {
    /// The word of it that a record keeps.
    pub fn key(self) -> &'static str {
        match self {
            Voice::Person => "person",
            Voice::Agent => "agent",
        }
    }

    pub fn from_key(key: &str) -> Option<Voice> {
        match key {
            "person" => Some(Voice::Person),
            "agent" => Some(Voice::Agent),
            _ => None,
        }
    }
}

/// Where a passage stands in its Thread, by what is there and not by a number that a later reading may count another way.
///
/// `marks` are the fingerprints of its paragraphs (one for a paragraph, all of a message's for the message), `nth` is how many places that begin with the same
/// first paragraph come before it, `of` how many there were in all when it was quoted, and `before` is the fingerprint of the paragraph that stood right before it
/// (none at the very start of the Thread). A Thread that has grown since the quote has the same `nth` for it, for what is added comes at its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub marks: Vec<u64>,
    pub nth: usize,
    pub of: usize,
    pub before: u64,
}

/// What looking for an anchor in a Thread found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// The passage begins at this paragraph of the Thread (counted over all its paragraphs, the person's and the agent's, oldest first).
    At(usize),
    /// What the passage said is not in the Thread.
    Gone,
    /// The words are there, but not where they were: the Thread was changed before them, or a place that said the same was taken away. Nothing is shown in place of it.
    Moved,
}

/// One passage of a Thread: what it says, whose it is, and where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    pub voice: Voice,
    /// The number of its message among the messages that are listed, from 0.
    pub message: usize,
    /// Its place among the paragraphs of that message, from 0; none where it is the whole message (a message of one paragraph is that paragraph).
    pub part: Option<usize>,
    /// How many paragraphs the message has.
    pub parts: usize,
    /// What goes along when it is quoted: the words as they were written, but for a secret that was taken out of them (`hidden`).
    pub text: String,
    /// A key, a token or a password was found in it and is not in `text`.
    pub hidden: bool,
    /// It is longer than `MOST_PASSAGE` and is not offered to be taken.
    pub too_long: bool,
    pub anchor: Anchor,
}

impl Passage {
    /// The first line of it, for a row: at most `most` letters.
    pub fn line(&self, most: usize) -> String {
        line_of(&self.text, most)
    }
}

/// The first line of some words, for a row or a chip: at most `most` letters, and a mark where there is more.
pub fn line_of(text: &str, most: usize) -> String {
    let first = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    let cut = crate::graphemes::head(first, most);
    if cut.len() < first.len() || text.trim().lines().count() > 1 {
        format!("{}\u{2026}", cut.trim_end())
    } else {
        cut.to_string()
    }
}

/// What the list of a Thread's passages is made of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    /// The passages, in the order they were said: for a message of more than one paragraph its whole first, then each paragraph.
    pub passages: Vec<Passage>,
    /// How many messages are listed.
    pub messages: usize,
    /// The Thread says more than is listed: what is here is its beginning.
    pub cut: bool,
}

// ---- what a paragraph is ---------------------------------------------------------------------------------------------------------------------------

/// The words as they are kept of what was said: line ends are `\n`, and what is not a letter of a text (an escape that moves a terminal, a stray byte) is gone, but
/// the tab and the line end. Nothing else is touched: not the indentation, not the lines that stand empty inside the words, not the marks of Markdown.
pub fn clean(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let kept: String = text.chars().filter(|letter| !letter.is_control() || *letter == '\n' || *letter == '\t').collect();
    kept.trim_matches('\n').trim_end().to_string()
}

/// The fence that a line opens, when it opens one: the letter and how many of it, three or more (``` or ~~~).
fn fence_of(line: &str) -> Option<(char, usize)> {
    let line = line.trim_start();
    let letter = line.chars().next().filter(|letter| matches!(letter, '`' | '~'))?;
    let count = line.chars().take_while(|same| *same == letter).count();
    (count >= 3).then_some((letter, count))
}

/// Whether the line closes the fence of `letter` that was opened with `count` of it: as many or more, and nothing else on the line.
fn closes(line: &str, letter: char, count: usize) -> bool {
    let line = line.trim();
    line.chars().count() >= count && line.chars().all(|same| same == letter)
}

/// The paragraphs of a text: what stands between empty lines. A fenced block of code is ONE paragraph, with the empty lines that are in it. The words of a paragraph are
/// exactly the lines that were written, so that a list, an indent and a code block keep their shape.
pub fn paragraphs(text: &str) -> Vec<String> {
    let text = clean(text);
    let mut out: Vec<String> = Vec::new();
    let mut lines: Vec<&str> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut flush = |lines: &mut Vec<&str>| {
        if !lines.is_empty() {
            out.push(lines.join("\n"));
            lines.clear();
        }
    };
    for line in text.split('\n') {
        if let Some((letter, count)) = fence {
            lines.push(line);
            if closes(line, letter, count) {
                fence = None;
            }
            continue;
        }
        if line.trim().is_empty() {
            flush(&mut lines);
            continue;
        }
        fence = fence_of(line);
        lines.push(line);
    }
    flush(&mut lines);
    out
}

/// The fingerprint of a paragraph said by `voice`: what it says with each run of white space as one space, so that a line that was broken another way, or a file that
/// ends its lines with `\r\n`, is the same paragraph. FNV-1a over the bytes, which is the same in every build and every version of the program (a record that was kept by
/// an older one is read by a newer), and never 0 (0 stands for no paragraph).
pub fn mark(voice: Voice, text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |byte: u8| {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    eat(if voice == Voice::Person { b'p' } else { b'a' });
    let (mut started, mut gap) = (false, false);
    for letter in text.chars() {
        if letter.is_whitespace() {
            gap = true;
            continue;
        }
        if gap && started {
            eat(b' ');
        }
        (started, gap) = (true, false);
        let mut buffer = [0u8; 4];
        letter.encode_utf8(&mut buffer).bytes().for_each(&mut eat);
    }
    hash.max(1)
}

// ---- the places of the paragraphs ------------------------------------------------------------------------------------------------------------------

/// For each fingerprint, where the paragraphs that have it stand in the sequence of all the paragraphs, the first first.
fn places_of(seq: &[u64]) -> HashMap<u64, Vec<usize>> {
    let mut places: HashMap<u64, Vec<usize>> = HashMap::new();
    for (at, mark) in seq.iter().enumerate() {
        places.entry(*mark).or_default().push(at);
    }
    places
}

/// The anchor of the `len` paragraphs from `start` of the sequence `seq`, whose places are `places`.
fn anchor_in(seq: &[u64], places: &HashMap<u64, Vec<usize>>, start: usize, len: usize) -> Anchor {
    let same = places.get(&seq[start]).map(Vec::as_slice).unwrap_or_default();
    Anchor { marks: seq[start..start + len].to_vec(), nth: same.binary_search(&start).unwrap_or(0), of: same.len(), before: start.checked_sub(1).map_or(0, |before| seq[before]) }
}

/// Where `anchor` stands in the Thread whose paragraphs have the fingerprints `seq`, oldest first.
///
/// Its place is the `nth` of the places that begin with the same first paragraph, and the paragraphs that follow must be its own. Where the words stood alone in the Thread
/// and still do, that is all; where they were said more than once (then or now), the paragraph before must be the one that was before it too, or the place is not taken for the one
/// that was quoted. A Thread that has grown since keeps the places it had; one that was changed before the words, or lost the first of two that said the same, is `Moved`.
pub fn find(seq: &[u64], anchor: &Anchor) -> Found {
    let Some(first) = anchor.marks.first().copied().filter(|_| !anchor.marks.is_empty()) else { return Found::Gone };
    let places: Vec<usize> = seq.iter().enumerate().filter(|(_, mark)| **mark == first).map(|(at, _)| at).collect();
    if places.is_empty() {
        return Found::Gone;
    }
    let Some(&start) = places.get(anchor.nth) else {
        // Fewer places than the quote counted before it: the words are in the Thread but the one that was meant is not.
        return if seq.windows(anchor.marks.len()).any(|window| window == anchor.marks.as_slice()) { Found::Moved } else { Found::Gone };
    };
    if seq.get(start..start + anchor.marks.len()) != Some(anchor.marks.as_slice()) {
        return if seq.windows(anchor.marks.len()).any(|window| window == anchor.marks.as_slice()) { Found::Moved } else { Found::Gone };
    }
    let before = start.checked_sub(1).map_or(0, |before| seq[before]);
    if (anchor.of > 1 || places.len() > 1) && before != anchor.before {
        return Found::Moved;
    }
    Found::At(start)
}

// ---- the list of a Thread's passages ---------------------------------------------------------------------------------------------------------------

/// The passages of what was said in a Thread, from `told`: every paragraph, and every message of more than one paragraph as a whole, in the order they were said.
pub fn source_of(told: &Told) -> Source {
    struct Message {
        voice: Voice,
        text: String,
        parts: Vec<String>,
    }
    let messages: Vec<Message> = told
        .spoken
        .iter()
        .filter_map(|spoken| {
            let voice = if spoken.by_person { Voice::Person } else { Voice::Agent };
            let parts = paragraphs(&spoken.text);
            (!parts.is_empty()).then(|| Message { voice, text: clean(&spoken.text), parts })
        })
        .collect();
    let seq: Vec<u64> = messages.iter().flat_map(|message| message.parts.iter().map(|part| mark(message.voice, part))).collect();
    let places = places_of(&seq);
    let mut passages = Vec::new();
    let mut at = 0;
    for (number, message) in messages.iter().enumerate() {
        let parts = message.parts.len();
        let make = |part: Option<usize>, text: &str, anchor: Anchor| {
            let hidden_text = crate::report::redact(text);
            Passage {
                voice: message.voice,
                message: number,
                part,
                parts,
                hidden: hidden_text != text,
                too_long: text.len() > MOST_PASSAGE,
                text: hidden_text,
                anchor,
            }
        };
        if parts > 1 {
            passages.push(make(None, &message.text, anchor_in(&seq, &places, at, parts)));
        }
        for (part, words) in message.parts.iter().enumerate() {
            passages.push(make(Some(part), words, anchor_in(&seq, &places, at + part, 1)));
        }
        at += parts;
    }
    Source { passages, messages: messages.len(), cut: told.cut }
}

/// The file that the passages of `thread` are read from, or why they are not offered, in words for the person: a Thread of another project, and one that only its name is known of.
fn readable<'a>(thread: &'a Thread, root: &Path) -> Result<&'a Path, String> {
    if !in_project(&thread.cwd, root) {
        return Err(tr_f!("{} is a Thread of another project: only this project's Threads go along", thread.name));
    }
    thread.file.as_deref().ok_or_else(|| tr_f!("{agent} keeps this Thread where Cursio cannot read it, so no passage of it can be quoted", agent = thread.product.name()))
}

/// Why the passages of a Thread are not offered, when they are not and it is known without reading: the words for the person.
pub fn unreadable(thread: &Thread, root: &Path) -> Option<String> {
    readable(thread, root).err()
}

/// The passages of `thread`, read from its file: away from the keys, for a Thread may be long. Nothing is read of a Thread of another project, of one that only its name is known of, or
/// that cannot be opened, and the answer says why; a Thread that has nothing said in it has no passages and says that.
pub fn read(thread: &Thread, root: &Path) -> Result<Source, String> {
    let file = readable(thread, root)?;
    let Some(told) = handoff::read_spoken(thread.product, file, MOST_WORDS) else {
        return Err(tr_f!("{} could not be opened: its agent does not keep it there any more", thread.name));
    };
    let source = source_of(&told);
    if source.passages.is_empty() {
        return Err(tr_f!("{} has nothing in it that could be read", thread.name));
    }
    Ok(source)
}

// ---- the same, from the Thread as it is shown -----------------------------------------------------------------------------------------------------

/// The paragraphs of a Thread that is on the screen, as the list read them from its file: the fingerprints of all of them, oldest first, and for each the item of the
/// Thread and the number of the paragraph in it. The person's messages and the agent's words are what a Thread says; a message that waits in the queue is not yet part of it.
pub fn sequence_of(items: &[Item]) -> (Vec<u64>, Vec<(usize, usize)>) {
    let (mut seq, mut owners) = (Vec::new(), Vec::new());
    for (ix, item) in items.iter().enumerate() {
        let (voice, text) = match item {
            Item::User { text, queued: false, .. } => (Voice::Person, text),
            Item::Said(text) => (Voice::Agent, text),
            _ => continue,
        };
        for (part, words) in paragraphs(text).iter().enumerate() {
            seq.push(mark(voice, words));
            owners.push((ix, part));
        }
    }
    (seq, owners)
}

/// The anchor of the paragraph `part` of the item `item` of a Thread that is shown, by what is there and where it stands among the paragraphs that say the same: what a passage that is picked
/// in the Thread that is open is found again by. None where the item has no such paragraph (it is not a message, or it is shorter).
pub fn anchor_of(items: &[Item], item: usize, part: usize) -> Option<Anchor> {
    let (seq, owners) = sequence_of(items);
    let start = owners.iter().position(|owner| *owner == (item, part))?;
    Some(anchor_in(&seq, &places_of(&seq), start, 1))
}

/// What a quoted passage turned out to be in a Thread that is shown: where it is, or why it is not shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// The item of the Thread that holds it, the number of its first paragraph in that item, and how many paragraphs of that item it takes.
    At { item: usize, part: usize, parts: usize },
    Gone,
    Moved,
}

/// Where `anchor` is in the Thread that shows `items`.
pub fn place_in(items: &[Item], anchor: &Anchor) -> Place {
    let (seq, owners) = sequence_of(items);
    match find(&seq, anchor) {
        Found::At(start) => {
            let (item, part) = owners[start];
            let parts = owners[start..start + anchor.marks.len()].iter().take_while(|(same, _)| *same == item).count();
            Place::At { item, part, parts }
        }
        Found::Gone => Place::Gone,
        Found::Moved => Place::Moved,
    }
}

#[cfg(test)]
mod tests;
