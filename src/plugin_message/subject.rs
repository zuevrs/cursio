//! What a plugin is told of a message: that one message and nothing else.
//!
//! The subject is built by the window from the message it is about to draw, and holds what a person sees in it: its words (cut where they are long), the blocks that Cursio sets them in (the
//! number that the tree's `block` node names), the names of the files that went with it, and the agent's name. It does not hold what the person does not see in the message (the files'
//! contents, the other messages of the Thread, the calls and thoughts of the turn, the session, the folder, the settings, a path or anything of the machine), and it is told only after the
//! message is complete, never while it is written.
//!
//! The message keeps its identity through whatever a plugin does: the `id` is the same for the same message each time it is asked for (the Thread's session and the message's place in it), and
//! `rev` is a number made of the words, so that a tree that was made for other words is known and never drawn (`book`). The words that are copied, quoted and searched are the original ones,
//! kept by the Thread; what the subject carries is a copy that is cut where it is long, and a plugin cannot change what it was a copy of.

use serde_json::{Value as Json, json};

use super::{API, Role};

/// The most bytes of the message's words that the subject carries (`cut` says when it holds less than all), and of each block's.
pub const MAX_TEXT: usize = 24 * 1024;
pub const MAX_BLOCK_TEXT: usize = 1024;

/// The most blocks the subject lists, and the most files it names.
pub const MAX_BLOCKS: usize = super::tree::MAX_BLOCKS;
pub const MAX_FILES: usize = 8;

/// The longest message that is offered to a plugin at all, in bytes: a longer one is drawn as Cursio draws it. A message that a plugin draws is one row of the Thread, whole, so the room
/// that a message may take is held to what a person reads at a time (a long answer is otherwise cut into a row for each block, which a layout cannot do).
pub const MAX_MESSAGE: usize = 16 * 1024;

/// What kind of block of a message a block of the subject is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Prose,
    Heading,
    Code,
    Quote,
    List,
    Call,
    Rule,
    Fold,
}

impl BlockKind {
    pub fn word(self) -> &'static str {
        match self {
            BlockKind::Prose => "prose",
            BlockKind::Heading => "heading",
            BlockKind::Code => "code",
            BlockKind::Quote => "quote",
            BlockKind::List => "list",
            BlockKind::Call => "call",
            BlockKind::Rule => "rule",
            BlockKind::Fold => "fold",
        }
    }
}

/// One block of a message as the window sets it: what it is, and its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockFact {
    pub kind: BlockKind,
    /// The level of a heading, from 1; 0 for a block that is none.
    pub level: u8,
    /// The language that a block of code names, empty when it names none.
    pub lang: String,
    pub text: String,
}

/// What the window knows of the message that a plugin is asked about.
pub struct Facts<'a> {
    pub role: Role,
    /// The session the Thread is of (empty before the agent says), and the message's place in the Thread.
    pub session: &'a str,
    pub ix: usize,
    pub text: &'a str,
    pub blocks: Vec<BlockFact>,
    /// The names (not the paths) of the files that went with the message.
    pub files: Vec<String>,
    /// The name of the agent that said it; empty for the person's own.
    pub agent: &'a str,
}

/// The subject, ready to cross to a plugin as JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct Subject {
    pub id: String,
    pub rev: u64,
    pub json: Json,
    /// How many blocks it lists: the most that a tree may place.
    pub blocks: usize,
}

/// FNV-1a over a list of byte strings, each followed by a zero byte so that where one ends and the next begins is part of the number. It is the same on every run and every machine, so a test
/// can pin it, and it is no secret: it only tells whether the words are the ones that a tree was made for.
fn fnv(parts: &[&[u8]]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in parts {
        for byte in part.iter().chain(std::iter::once(&0u8)) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// The number of a Thread's session, which names it in the key of a message and in its `id` without carrying the session's own words.
pub fn session_number(session: &str) -> u64 {
    fnv(&[b"session", session.as_bytes()])
}

/// The identity of the message `ix` of the Thread of `session`: the same each time it is asked for, and another for another message or Thread.
pub fn id_of(session: u64, ix: usize) -> String {
    format!("{:08x}-{ix}", session & 0xffff_ffff)
}

/// The number that stands for the words of a message as a plugin is told them: another words, role or files give another number.
pub fn rev_of(role: Role, text: &str, files: &[String]) -> u64 {
    let mut parts: Vec<&[u8]> = vec![b"rev", role.word().as_bytes(), text.as_bytes()];
    parts.extend(files.iter().map(|file| file.as_bytes()));
    fnv(&parts)
}

/// Whether a message may be offered to a plugin at all: it has words, and not more than `MAX_MESSAGE` bytes of them.
pub fn offered(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= MAX_MESSAGE
}

fn cut(text: &str, most: usize) -> (String, bool) {
    if text.len() <= most {
        return (text.to_string(), false);
    }
    (crate::graphemes::head_bytes(text, most).to_string(), true)
}

/// The subject for a message. The blocks and the files are cut to what the subject holds, and what was cut is said (`cut`, `blocks_cut`, `files_cut`).
pub fn of(facts: &Facts) -> Subject {
    let session = session_number(facts.session);
    let id = id_of(session, facts.ix);
    let rev = rev_of(facts.role, facts.text, &facts.files);
    let (text, text_cut) = cut(facts.text, MAX_TEXT);
    let listed = facts.blocks.len().min(MAX_BLOCKS);
    let blocks: Vec<Json> = facts
        .blocks
        .iter()
        .take(listed)
        .enumerate()
        .map(|(at, block)| {
            let (words, words_cut) = cut(&block.text, MAX_BLOCK_TEXT);
            let mut one = json!({ "index": at + 1, "kind": block.kind.word(), "text": words, "cut": words_cut });
            if block.kind == BlockKind::Heading {
                one["level"] = json!(block.level.clamp(1, 6));
            }
            if block.kind == BlockKind::Code && !block.lang.is_empty() {
                one["lang"] = json!(crate::graphemes::head(&block.lang, 40));
            }
            one
        })
        .collect();
    let files: Vec<&str> = facts.files.iter().take(MAX_FILES).map(|file| crate::graphemes::head(file, 120)).collect();
    let mut json = json!({
        "api": API,
        "id": id,
        "role": facts.role.word(),
        "text": text,
        "cut": text_cut,
        "bytes": facts.text.len(),
        "words": facts.text.split_whitespace().count(),
        "blocks": blocks,
        "blocks_cut": facts.blocks.len() > listed,
        "files": files,
        "files_cut": facts.files.len() > MAX_FILES,
    });
    if !facts.agent.is_empty() {
        json["agent"] = json!(crate::graphemes::head(facts.agent, 64));
    }
    Subject { id, rev, json, blocks: listed }
}
