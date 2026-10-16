//! What a person can do with one message of a conversation (copy it, quote it in the field, pin it, put it back in the field to
//! change it, say it again, begin another session from it), and how much of a very long conversation is built at a time.
//!
//! The window's side (the small buttons under a message, the chip of the pins, the row that shows earlier messages) is in `chat_ui`.
//! What is decided here is plain data and plain functions, so that it is tested without a window: which of the actions a message
//! has in the state the conversation is in, what it says as plain text and as Markdown, the quote, the key that a pin keeps its
//! message by, the pins kept on disk for a session, and how the window of rows moves when earlier ones are asked for.

use crate::chat::{ChatLog, Item, grouped};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read as _;
use std::ops::Range;
use std::path::{Path, PathBuf};

// ---- what can be done with a message ------------------------------------------------------------

/// One thing that a person can do with a message. The order is the order of the buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// Put its words on the clipboard.
    Copy,
    /// Put its words in the field as a Markdown quote, to answer it.
    Quote,
    /// Keep it, to come back to it from the chip at the top of the conversation.
    Pin,
    /// Put what the user said, and the files that went with it, back in the field, to change it and say it as a new turn.
    Edit,
    /// Say it to the agent again as it was, as a new turn.
    Again,
    /// Roll the conversation transcript and files back to this turn.
    Revert,
    /// Begin another session from this turn, in a tab of its own.
    Fork,
    /// Say a message that waits for its turn now: the agent is asked to stop, and this goes first.
    SendNow,
}

impl Action {
    /// The name by which a script finds the button: `msg-{name}-{row}`.
    pub fn name(self) -> &'static str {
        match self {
            Action::Copy => "copy",
            Action::Quote => "quote",
            Action::Pin => "pin",
            Action::Edit => "edit",
            Action::Again => "again",
            Action::Revert => "revert",
            Action::Fork => "fork",
            Action::SendNow => "send-now",
        }
    }

    /// What the button is, in a word or two, for its tip.
    pub fn label(self, pinned: bool) -> &'static str {
        match self {
            Action::Copy => "Copy",
            Action::Quote => "Quote",
            Action::Pin if pinned => "Unpin",
            Action::Pin => "Pin",
            Action::Edit => "Edit and send again",
            Action::Again => "Send again",
            Action::Revert => "Revert to here",
            Action::Fork => "Fork from here",
            Action::SendNow => "Send now",
        }
    }

    /// A line more for the tip: what it does, and where that is not what it seems to be.
    pub fn about(self, pinned: bool) -> &'static str {
        match self {
            Action::Copy => "As plain text. The arrow beside it copies Markdown",
            Action::Quote => "Put it in the field as a quote",
            Action::Pin if pinned => "Take it out of the Pinned list of this session",
            Action::Pin => "Keep it in the Pinned list of this session",
            Action::Edit => "Put the words and files back in the field. Sending is a new turn: the agent's history is not rewritten",
            Action::Again => "The same words and files, as a new turn",
            Action::Revert => "Roll the conversation and working tree back to this turn",
            Action::Fork => "Branch a new chat pane seeded up to this turn",
            Action::SendNow => "Ask the agent to stop, and say this first. The others stay queued",
        }
    }
}

/// The state of the conversation, as far as what is offered goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Now {
    /// The agent is up and what is said to it is heard.
    pub open: bool,
    /// The agent is at work, or a question waits: what is said now waits for its turn, behind it.
    pub busy: bool,
    /// The agent says that it can fork a session.
    pub can_fork: bool,
}

impl Now {
    pub fn of(log: &ChatLog) -> Now {
        // A fork is of a session that is known by its id: the agent says which once it has one.
        Now { open: log.ready && !log.over, busy: log.working.is_some() || log.asked().is_some(), can_fork: log.can_fork && log.session.is_some() }
    }
}

/// Whether the item at `at` is of the turn that goes on: it came after what the user said last, and the agent is at work. What is
/// said in such a turn is still changing, so it is not pinned (a pin knows its message by its words).
pub fn in_flight(log: &ChatLog, at: usize) -> bool {
    log.working.is_some() && at >= log.turn_start()
}

/// What can be done with this item in this state, in the order of the buttons. A message that waits for its turn can be said now, copied
/// and quoted, and has its own way to be taken back; a message that has no words (files alone) can only be said again; what is no message
/// (a tool, a plan, the end of a turn) has nothing.
pub fn actions(item: &Item, in_flight: bool, now: Now) -> Vec<Action> {
    let mut out = Vec::new();
    match item {
        Item::User { text, queued, files } => {
            let words = !text.trim().is_empty();
            // A message that waits can be said now, once the agent is up to hear it: that is its first button.
            if *queued && now.open {
                out.push(Action::SendNow);
            }
            if words {
                out.extend([Action::Copy, Action::Quote]);
            }
            if *queued {
                return out;
            }
            if words {
                out.push(Action::Pin);
            }
            // Said now, a message would only wait behind the turn that goes on: it is not offered then.
            if now.open && !now.busy && (words || !files.is_empty()) {
                out.extend([Action::Edit, Action::Again, Action::Revert]);
                if now.can_fork {
                    out.push(Action::Fork);
                }
            } else if now.open && now.can_fork && words {
                out.push(Action::Fork);
            }
        }
        Item::Said(text) if !text.trim().is_empty() => {
            out.extend([Action::Copy, Action::Quote]);
            if !in_flight {
                out.push(Action::Pin);
                if now.open && now.can_fork {
                    out.push(Action::Fork);
                }
            }
        }
        _ => {}
    }
    out
}

// ---- what a message says ------------------------------------------------------------------------

/// What a message says as it was said: the user's words as typed, the agent's Markdown as it wrote it. Nothing for an item that is no
/// message, or says nothing.
pub fn markdown(item: &Item) -> Option<&str> {
    match item {
        Item::User { text, .. } | Item::Said(text) if !text.trim().is_empty() => Some(text.as_str()),
        _ => None,
    }
}

/// What a message says as plain words: what a person types is plain already; the agent's Markdown has its marks taken off.
pub fn plain(item: &Item) -> Option<String> {
    match item {
        Item::User { text, .. } if !text.trim().is_empty() => Some(text.clone()),
        Item::Said(text) if !text.trim().is_empty() => Some(plain_of(text)),
        _ => None,
    }
}

/// Markdown as the words that it shows: the marks of headings, emphasis, inline code, links and quotes are taken off, the lines of a
/// block of code stay as they are (its fences go), the cells of a table are set apart by a tab and the rule under its head goes. A mark
/// that has no partner is a character like another (`snake_case`, `2 * 3`), and a list keeps its markers.
pub fn plain_of(markdown: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    for line in markdown.lines() {
        let body = line.trim_start();
        if let Some((mark, size)) = fence {
            // A fence is shut by a line of the same mark, as long as the one that opened it, and nothing else.
            let run = body.chars().take_while(|c| *c == mark).count();
            if run >= size && body[run * mark.len_utf8()..].trim().is_empty() {
                fence = None;
            } else {
                lines.push(line.trim_end().to_string());
            }
            continue;
        }
        let run = |mark: char| body.chars().take_while(|c| *c == mark).count();
        if run('`') >= 3 {
            fence = Some(('`', run('`')));
            continue;
        }
        if run('~') >= 3 {
            fence = Some(('~', run('~')));
            continue;
        }
        let indent = &line[..line.len() - body.len()];
        let body = body.trim_end();
        if is_rule(body) || is_table_rule(body) {
            continue;
        }
        let body = heading_text(body).unwrap_or(body);
        let body = unquote(body);
        match table_cells(body) {
            Some(cells) => lines.push(cells.iter().map(|cell| inline(cell)).collect::<Vec<_>>().join("\t")),
            None => lines.push(format!("{indent}{}", inline(body))),
        }
    }
    lines.join("\n").trim().to_string()
}

/// `---`, `***` or `___` alone on a line, spaces allowed between.
fn is_rule(line: &str) -> bool {
    let marks: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3 && matches!(marks[0], '-' | '*' | '_') && marks.iter().all(|c| *c == marks[0])
}

/// The line under the head of a table: `|---|:---:|`.
fn is_table_rule(line: &str) -> bool {
    line.contains('|') && line.contains('-') && line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
}

/// The words of a heading (`## Title`), without its marks.
fn heading_text(line: &str) -> Option<&str> {
    let marks = line.chars().take_while(|c| *c == '#').count();
    (1..=6).contains(&marks).then(|| line[marks..].strip_prefix(' ')).flatten().map(str::trim)
}

/// A line of a quote (`> words`, `> > words`) without its marks.
fn unquote(mut line: &str) -> &str {
    while let Some(rest) = line.strip_prefix('>') {
        line = rest.strip_prefix(' ').unwrap_or(rest);
    }
    line
}

/// The cells of a row of a table, when the line is one: it begins and ends with a bar.
fn table_cells(line: &str) -> Option<Vec<&str>> {
    let inner = line.strip_prefix('|')?.strip_suffix('|')?;
    Some(inner.split('|').map(str::trim).collect())
}

/// One line of Markdown as its words: see `plain_of`.
fn inline(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    // The emphasis marks that were taken off and are waited for: the mark and how long its run is.
    let mut open: Vec<(char, usize)> = Vec::new();
    // What is looked for ahead is found once for as many marks as come before it, so that a long line is read in a time that grows
    // with it: the next `]` and `)` (`Ahead`), and where the last run that could shut an emphasis is (`last_closing`).
    let (mut brackets, mut parens) = (Ahead::new(']'), Ahead::new(')'));
    let mut closings: HashMap<(char, usize), Option<usize>> = HashMap::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        match c {
            '\\' if chars.get(at + 1).is_some_and(|next| next.is_ascii_punctuation()) => {
                out.push(chars[at + 1]);
                at += 2;
            }
            '`' => {
                let run = run_of(&chars, at);
                // Code is its own words, up to the next run of as many ticks.
                match (at + run..chars.len()).find(|&from| chars[from] == '`' && chars[from..].iter().take_while(|next| **next == '`').count() == run) {
                    Some(close) => {
                        out.extend(&chars[at + run..close]);
                        at = close + run;
                    }
                    None => {
                        out.extend(&chars[at..at + run]);
                        at += run;
                    }
                }
            }
            '!' | '[' => {
                let label_from = if c == '!' && chars.get(at + 1) == Some(&'[') { at + 2 } else if c == '[' { at + 1 } else { 0 };
                let link = (label_from > 0)
                    .then(|| {
                        let close = brackets.find(&chars, label_from)?;
                        (chars.get(close + 1) == Some(&'(')).then_some(())?;
                        let end = parens.find(&chars, close + 2)?;
                        Some((label_from..close, close + 2..end, end))
                    })
                    .flatten();
                match link {
                    Some((label, url, end)) => {
                        let label: String = chars[label].iter().collect();
                        let url: String = chars[url].iter().collect();
                        let label = inline(&label);
                        if url.is_empty() || url == label {
                            out.push_str(&label);
                        } else {
                            out.push_str(&format!("{label} ({url})"));
                        }
                        at = end + 1;
                    }
                    None => {
                        out.push(c);
                        at += 1;
                    }
                }
            }
            '*' | '_' | '~' => {
                let run = run_of(&chars, at);
                let wanted = if c == '~' { run == 2 } else { run <= 3 };
                let before = at.checked_sub(1).map(|i| chars[i]);
                let after = chars.get(at + run).copied();
                if wanted && open.last() == Some(&(c, run)) && before.is_some_and(|b| !b.is_whitespace()) {
                    // It shuts what was opened.
                    open.pop();
                    at += run;
                } else if wanted
                    && after.is_some_and(|a| !a.is_whitespace())
                    // An underscore inside a word is part of the word.
                    && !(c == '_' && before.is_some_and(|b| b.is_alphanumeric()))
                    && closings.entry((c, run)).or_insert_with(|| last_closing(&chars, c, run)).is_some_and(|last| last > at + run)
                {
                    open.push((c, run));
                    at += run;
                } else {
                    out.extend(&chars[at..at + run]);
                    at += run;
                }
            }
            _ => {
                out.push(c);
                at += 1;
            }
        }
    }
    out
}

/// How long the run of `chars[at]` is that begins at `at`.
fn run_of(chars: &[char], at: usize) -> usize {
    chars[at..].iter().take_while(|next| **next == chars[at]).count()
}

/// Where the last run of exactly `size` of `mark` begins that has something other than a space before it: what shuts an emphasis. An
/// emphasis that is opened before it has a closing run after it, and one that is opened after it has none, whatever else is in the line.
fn last_closing(chars: &[char], mark: char, size: usize) -> Option<usize> {
    let mut last = None;
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == mark {
            let run = run_of(chars, at);
            if run == size && at > 0 && !chars[at - 1].is_whitespace() {
                last = Some(at);
            }
            at += run;
        } else {
            at += 1;
        }
    }
    last
}

/// Where the next `mark` is, at or after a place, asked for places that only grow: it is looked for once, and not again until the place is
/// past what was found (or at all, when there was none), so that a bracket that nothing answers costs one look in a line and not one for each
/// bracket before it.
struct Ahead {
    mark: char,
    /// The place the last look began at, and what it found.
    seen: Option<(usize, Option<usize>)>,
}

impl Ahead {
    fn new(mark: char) -> Ahead {
        Ahead { mark, seen: None }
    }

    fn find(&mut self, chars: &[char], from: usize) -> Option<usize> {
        if let Some((began, found)) = self.seen
            && from >= began
            && found.is_none_or(|at| from <= at)
        {
            return found;
        }
        let found = (from..chars.len()).find(|&at| chars[at] == self.mark);
        self.seen = Some((from, found));
        found
    }
}

/// A Markdown quote of some words, to be put in the field: every line has its `> `, and a blank line follows, for the answer to be
/// written in.
pub fn quote(words: &str) -> String {
    let words = words.trim_end();
    let mut lines: Vec<String> =
        words.lines().take(MOST_QUOTED).map(|line| if line.trim().is_empty() { ">".to_string() } else { format!("> {line}") }).collect();
    // The field is not made for a megabyte: what is left out is said in a line of the quote.
    let left = words.lines().skip(MOST_QUOTED).count();
    if left > 0 {
        lines.push(format!("> (and {left} more lines, not quoted)"));
    }
    format!("{}\n\n", lines.join("\n"))
}

/// How many lines of a message a quote holds.
const MOST_QUOTED: usize = 3000;

/// The first line of some words that has something in it, as plain words and no longer than `most` characters: what the list of the
/// pins says of a message.
pub fn first_line(words: &str, most: usize) -> String {
    let plain = plain_of(words);
    let line = plain.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    if line.chars().count() <= most {
        return line.to_string();
    }
    let mut cut: String = line.chars().take(most.saturating_sub(1)).collect();
    cut.push('\u{2026}');
    cut
}

// ---- what a pin knows its message by ---------------------------------------------------------------

/// A 64-bit FNV-1a hash of some words. It is the same on every computer and in every build, which `DefaultHasher` does not promise, so
/// that a pin that was kept on disk finds its message again after an update.
fn fnv(words: &str) -> u64 {
    words.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// Which side said an item, and its words, when it is a message that can be pinned: the words are what a pin tells messages apart by.
fn said_by(item: &Item) -> Option<(char, &str)> {
    match item {
        Item::User { text, .. } if !text.trim().is_empty() => Some(('u', text)),
        Item::Said(text) if !text.trim().is_empty() => Some(('a', text)),
        _ => None,
    }
}

fn key_of(side: char, words: &str, ordinal: usize) -> String {
    format!("{side}{:016x}.{ordinal}", fnv(words))
}

/// What a message is pinned as: who said it, a hash of what it says, and which of the messages that said just that it is (the first
/// time the same words were said is 0). It does not depend on where the message is among the rows, so a pin finds its message again
/// when only the last rows are built, and after the session is loaded again.
pub fn pin_key(items: &[Item], at: usize) -> Option<String> {
    let (side, words) = said_by(items.get(at)?)?;
    let ordinal = items[..at].iter().filter(|item| said_by(item) == Some((side, words))).count();
    Some(key_of(side, words, ordinal))
}

/// The key of every item that has one, in one pass.
pub fn pin_keys(items: &[Item]) -> Vec<Option<String>> {
    let mut seen: HashMap<(char, &str), usize> = HashMap::new();
    items
        .iter()
        .map(|item| {
            let (side, words) = said_by(item)?;
            let count = seen.entry((side, words)).or_insert(0);
            let key = key_of(side, words, *count);
            *count += 1;
            Some(key)
        })
        .collect()
}

/// Where the message pinned as `key` is among the items, when it is there.
pub fn pinned_at(items: &[Item], key: &str) -> Option<usize> {
    pin_keys(items).iter().position(|found| found.as_deref() == Some(key))
}

// ---- the pins of a session ---------------------------------------------------------------------------

/// The most pins that a session keeps: the next one lets go of the oldest.
pub const MOST_PINS: usize = 200;
/// The most that is read of the file that keeps them.
const MOST_KEPT: u64 = 256 * 1024;
/// How long the first line that a pin says of its message is.
pub const FIRST_LINE: usize = 140;

/// One message that was pinned.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub key: String,
    /// What the list of pins says of it: the first line of what it says.
    pub first: String,
    /// When it was pinned, in seconds since 1970.
    #[serde(default)]
    pub at: u64,
}

/// The messages of one session that are pinned, oldest first. It is kept in a small file of its own in Cursio's folder, for the agent
/// and the session (see `file`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pins {
    #[serde(default)]
    pub agent: String,
    #[serde(default)]
    pub session: String,
    #[serde(default)]
    pub pins: Vec<Pin>,
}

impl Pins {
    pub fn new(agent: &str, session: &str) -> Pins {
        Pins { agent: agent.to_string(), session: session.to_string(), pins: Vec::new() }
    }

    pub fn has(&self, key: &str) -> bool {
        self.pins.iter().any(|pin| pin.key == key)
    }

    /// Pins a message, or lets go of it when it is pinned: whether it is pinned now. `words` is what it says; `now` is the time, in
    /// seconds since 1970. The pin that would be one too many lets go of the oldest instead.
    pub fn toggle(&mut self, key: &str, words: &str, now: u64) -> bool {
        if self.remove(key) {
            return false;
        }
        self.pins.push(Pin { key: key.to_string(), first: first_line(words, FIRST_LINE), at: now });
        if self.pins.len() > MOST_PINS {
            let extra = self.pins.len() - MOST_PINS;
            self.pins.drain(..extra);
        }
        true
    }

    /// Lets go of a pin: whether there was one.
    pub fn remove(&mut self, key: &str) -> bool {
        match self.pins.iter().position(|pin| pin.key == key) {
            Some(at) => {
                self.pins.remove(at);
                true
            }
            None => false,
        }
    }
}

/// Where the pins of a session are kept: a file for each agent and session, in the `pins` folder of what Cursio remembers.
pub fn file(dir: &Path, agent: &str, session: &str) -> PathBuf {
    let letters: String = agent.chars().filter(char::is_ascii_alphanumeric).take(16).collect::<String>().to_ascii_lowercase();
    let hash = crate::sha256::hex(format!("{agent}\n{session}").as_bytes());
    dir.join("pins").join(format!("{}-{}.json", if letters.is_empty() { "chat" } else { &letters }, &hash[..16]))
}

/// What was kept for a session, if it was and can be read; no pins otherwise.
pub fn load(dir: &Path, agent: &str, session: &str) -> Pins {
    let mut bytes = Vec::new();
    let read = std::fs::File::open(file(dir, agent, session)).and_then(|file| file.take(MOST_KEPT).read_to_end(&mut bytes));
    match read.ok().and_then(|_| serde_json::from_slice::<Pins>(&bytes).ok()) {
        Some(mut pins) if pins.agent == agent && pins.session == session => {
            pins.pins.truncate(MOST_PINS);
            pins
        }
        _ => Pins::new(agent, session),
    }
}

/// Keeps the pins of a session: written whole and put in its place, so that one that is read meanwhile is never half, and for the person
/// alone (the folder 0700, the file 0600: what a person pinned is what they said). A session with no pins has no file.
pub fn save(dir: &Path, pins: &Pins) -> std::io::Result<()> {
    use std::io::Write as _;
    use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
    let file = file(dir, &pins.agent, &pins.session);
    if pins.pins.is_empty() {
        return match std::fs::remove_file(&file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    if let Some(folder) = file.parent() {
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    }
    // A part of its own for each save (the process and the save in it, as `asked::save` does): two windows on one session pin at the same
    // moment, and a part that they shared would be written by both and put in its place by one, the other one failing, or a torn file in
    // its place (which is read as no pins at all).
    static SAVES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let part = file.with_extension(format!("json.{}.{}.part", std::process::id(), SAVES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let kept = (|| {
        let mut out = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&part)?;
        out.write_all(&serde_json::to_vec(pins).map_err(std::io::Error::other)?)?;
        drop(out);
        std::fs::rename(&part, &file)
    })();
    if kept.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    kept
}

// ---- how much of a long conversation is built --------------------------------------------------------

/// How many of the last items a long conversation is built from, how many more each press of "Show earlier" adds, and the most that
/// is left out for "Show all" to be offered besides (more than that is a conversation to go through a step at a time).
pub const FIRST: usize = 300;
pub const STEP: usize = 300;
pub const ALL_BELOW: usize = 3000;

/// The items that are built once the person has asked for `step` more than those from `from` on: the same end, and a beginning `step`
/// earlier, as far as there are items.
pub fn window(len: usize, from: usize, step: usize) -> Range<usize> {
    from.saturating_sub(step).min(len)..len
}

/// Where the built items begin when a conversation is shown for the first time (or begins again): `FIRST` from the end, taken back to
/// the start of the turn that this cuts into (a message of the user), so that no turn is shown from the middle, unless that is more than
/// `STEP` back (a turn of thousands of rows is cut where it is). 0 is all of them.
pub fn first_from(items: &[Item]) -> usize {
    let cut = items.len().saturating_sub(FIRST);
    if cut == 0 {
        return 0;
    }
    match items[..=cut].iter().rposition(|item| matches!(item, Item::User { queued: false, .. })) {
        Some(at) if cut - at <= STEP => at,
        _ => cut,
    }
}

/// What stands above the built rows while some of the earlier ones are left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Earlier {
    /// How many rows "Show earlier" adds.
    pub step: usize,
    /// How many are left out.
    pub hidden: usize,
    /// "Show all" is offered too: what is left is more than a step, and not so much that all of it at once is a cost.
    pub all: bool,
}

/// What is above the rows when the first built item is `from`; nothing when all are built.
pub fn earlier(from: usize) -> Option<Earlier> {
    (from > 0).then(|| Earlier { step: from.min(STEP), hidden: from, all: from > STEP && from < ALL_BELOW })
}

impl Earlier {
    /// `Show 300 earlier (1,240 more)`; the last step has no more to say.
    pub fn words(&self) -> String {
        if self.hidden > self.step {
            format!("Show {} earlier ({} more)", grouped(self.step as u64), grouped(self.hidden as u64))
        } else {
            format!("Show {} earlier", grouped(self.step as u64))
        }
    }
}

/// The item that a row of the list shows, when the first built item is `from`: the row above the built ones, while some are left out, is
/// no item.
pub fn item_at(row: usize, from: usize) -> Option<usize> {
    if from == 0 { Some(row) } else { row.checked_sub(1).map(|row| row + from) }
}

/// The row of the list that shows an item, when the first built item is `from`: none for an item that is left out.
pub fn row_of(item: usize, from: usize) -> Option<usize> {
    item.checked_sub(from).map(|built| built + usize::from(from > 0))
}

/// Where a row of the list goes when the first built item moves earlier, from `old_from` to `new_from`: the row that shows the first
/// content row (the one under the row of "Show earlier", which is row 1) is the anchor, and it is what stays where it is looked at, with
/// the new rows above it. A row that is the control itself counts as the first content row.
pub fn row_after(row: usize, old_from: usize, new_from: usize) -> usize {
    let (before, after) = (usize::from(old_from > 0), usize::from(new_from > 0));
    row.saturating_sub(before) + old_from.saturating_sub(new_from) + after
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(text: &str) -> Item {
        Item::User { text: text.to_string(), queued: false, files: Vec::new() }
    }

    fn queued(text: &str) -> Item {
        Item::User { text: text.to_string(), queued: true, files: Vec::new() }
    }

    fn files(text: &str, paths: &[&str]) -> Item {
        Item::User { text: text.to_string(), queued: false, files: paths.iter().map(|path| path.to_string()).collect() }
    }

    fn said(text: &str) -> Item {
        Item::Said(text.to_string())
    }

    const IDLE: Now = Now { open: true, busy: false, can_fork: false };
    const BUSY: Now = Now { open: true, busy: true, can_fork: false };

    #[test]
    fn an_answer_has_no_revert() {
        use Action::*;
        let forking = Now { can_fork: true, ..IDLE };
        assert!(!actions(&said("hello"), false, IDLE).contains(&Revert));
        assert!(!actions(&said("hello"), false, forking).contains(&Revert));
        assert_eq!(actions(&said("hello"), false, IDLE), [Copy, Quote, Pin]);
        assert_eq!(actions(&said("hello"), false, forking), [Copy, Quote, Pin, Fork]);
    }

    #[test]
    fn what_can_be_done_with_a_message_depends_on_who_said_it_and_on_what_the_agent_is_at() {
        use Action::*;
        // The user's message: all of it, when the agent has nothing to do; no new turn can be begun from it while the agent is busy.
        assert_eq!(actions(&user("hi"), false, IDLE), [Copy, Quote, Pin, Edit, Again, Revert]);
        assert_eq!(actions(&user("hi"), false, BUSY), [Copy, Quote, Pin]);
        // The agent's: Fork is offered when the agent can fork, and Revert is only on the user's message.
        assert_eq!(actions(&said("hello"), false, IDLE), [Copy, Quote, Pin]);
        let forking = Now { can_fork: true, ..IDLE };
        assert_eq!(actions(&user("hi"), false, forking), [Copy, Quote, Pin, Edit, Again, Revert, Fork]);
        assert_eq!(actions(&said("hello"), false, forking), [Copy, Quote, Pin, Fork]);
        assert_eq!(actions(&said("hello"), false, Now { open: false, ..forking }), [Copy, Quote, Pin]);
    }

    #[test]
    fn a_message_that_waits_for_its_turn_is_said_now_copied_and_quoted_and_nothing_more() {
        use Action::*;
        assert_eq!(actions(&queued("later"), false, BUSY), [SendNow, Copy, Quote]);
        assert_eq!(actions(&queued("later"), false, IDLE), [SendNow, Copy, Quote]);
        // Not even Fork, where the agent can.
        assert_eq!(actions(&queued("later"), false, Now { can_fork: true, ..BUSY }), [SendNow, Copy, Quote]);
        // The agent is not up to hear it: it waits, and can be copied.
        assert_eq!(actions(&queued("later"), false, Now { open: false, ..BUSY }), [Copy, Quote]);
    }

    #[test]
    fn what_the_agent_is_still_saying_is_copied_and_quoted_and_not_pinned_for_its_words_are_changing() {
        use Action::*;
        let forking = Now { can_fork: true, ..BUSY };
        assert_eq!(actions(&said("Looking at it so far"), true, forking), [Copy, Quote]);
        assert_eq!(actions(&said("Said before this turn"), false, forking), [Copy, Quote, Pin, Fork]);
    }

    #[test]
    fn a_message_of_files_alone_can_be_said_again_and_edited_and_has_no_words_to_copy() {
        use Action::*;
        let alone = files("", &["/a/b.png"]);
        assert_eq!(actions(&alone, false, IDLE), [Edit, Again, Revert]);
        assert_eq!(actions(&alone, false, BUSY), Vec::<Action>::new());
        // Nothing at all to say, and nothing to send.
        assert_eq!(actions(&user("  \n"), false, IDLE), Vec::<Action>::new());
        assert_eq!(actions(&said(""), false, IDLE), Vec::<Action>::new());
    }

    #[test]
    fn what_is_no_message_has_no_actions() {
        use crate::chat::{How, Tool, ToolState};
        let tool = Item::Tool(Tool { id: "1".into(), title: "Run it".into(), kind: "execute".into(), state: ToolState::Done, details: vec![], whole: vec![], parent: None, agent: None, args: None });
        for item in [
            Item::Thought("hm".into()),
            tool,
            Item::Plan(vec![]),
            Item::Footer { how: How::Fine, words: "done".into(), secs: 1 },
            Item::Note { text: "note".into(), bad: false },
        ] {
            assert!(actions(&item, false, Now { can_fork: true, ..IDLE }).is_empty(), "{item:?}");
        }
        assert_eq!(markdown(&Item::Thought("hm".into())), None);
        assert_eq!(plain(&Item::Note { text: "n".into(), bad: true }), None);
    }

    #[test]
    fn a_session_that_is_over_or_not_up_offers_nothing_that_is_said_to_the_agent() {
        use Action::*;
        let log = |events: Vec<crate::chat::Event>| {
            let mut log = ChatLog::default();
            for event in events {
                log.apply(event);
            }
            log
        };
        let hello = crate::chat::Event::Hello { who: "A".into(), cwd: "/".into(), ready: true, session: None };
        let said_user = crate::chat::Event::User { text: "go".into(), queued: false, files: vec![] };
        let mut open = log(vec![hello.clone(), said_user.clone()]);
        assert_eq!(Now::of(&open), IDLE);
        assert_eq!(actions(&open.items[0], false, Now::of(&open)), [Copy, Quote, Pin, Edit, Again, Revert]);
        open.apply(crate::chat::Event::Started);
        assert_eq!(Now::of(&open), BUSY);
        // The agent is at work on what the user said: its rows are in flight, and the user's own words are not.
        assert!(!in_flight(&open, 0));
        open.apply(crate::chat::Event::Said { text: "so far".into(), fresh: true });
        assert!(in_flight(&open, 1));
        open.apply(crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 });
        assert!(!in_flight(&open, 1), "a turn that is over is not in flight");
        open.apply(crate::chat::Event::Over);
        assert_eq!(Now::of(&open), Now { open: false, ..IDLE });
        assert_eq!(actions(&open.items[0], false, Now::of(&open)), [Copy, Quote, Pin]);
        let mut not_up = log(vec![crate::chat::Event::Hello { who: "A".into(), cwd: "/".into(), ready: false, session: None }, said_user]);
        assert_eq!(actions(&not_up.items[0], false, Now::of(&not_up)), [Copy, Quote, Pin]);
        // A question that waits is the agent being busy, too.
        not_up.apply(hello);
        not_up.apply(crate::chat::Event::Ask {
            id: 1,
            what: crate::chat::AskKind::Permission,
            title: "Run it".into(),
            details: vec![],
            offers: vec!["Yes".into()],
            shape: Default::default(),
        });
        assert!(Now::of(&not_up).busy);
    }

    #[test]
    fn what_the_agent_says_it_can_do_is_kept_through_a_conversation_that_begins_again() {
        let mut log = ChatLog::default();
        assert!(!log.can_fork);
        log.apply(crate::chat::Event::Forkable { can: true });
        assert!(log.can_fork);
        log.apply(crate::chat::Event::Reset);
        assert!(log.can_fork, "it is a thing about the agent, which is not said again with the conversation");
        log.apply(crate::chat::Event::Forkable { can: false });
        assert!(!log.can_fork);
        assert_eq!(serde_json::to_string(&crate::chat::Event::Forkable { can: true }).unwrap(), r#"{"t":"forkable","can":true}"#);
    }

    #[test]
    fn a_message_is_said_again_with_what_went_along_with_it_and_only_when_it_was_said() {
        let mut log = ChatLog::default();
        log.apply(crate::chat::Event::User { text: "look at these".into(), queued: false, files: vec!["/a.png".into()] });
        log.apply(crate::chat::Event::Said { text: "ok".into(), fresh: true });
        log.apply(crate::chat::Event::User { text: "and then".into(), queued: true, files: vec![] });
        assert_eq!(log.said_at(0), Some(("look at these".to_string(), vec!["/a.png".to_string()])));
        assert_eq!(log.said_at(1), None, "that is the agent's");
        assert_eq!(log.said_at(2), None, "that waits, and has its own way to be taken back");
        assert_eq!(log.said_at(9), None);
    }

    #[test]
    fn markdown_is_a_messages_words_as_they_were_said_and_plain_text_has_the_marks_off() {
        let words = "# Title\n\nSome **bold**, *italic* and ~~gone~~ words with `code`, see [the docs](https://x.y/z).\n\n- one\n- two\n";
        assert_eq!(markdown(&said(words)), Some(words));
        assert_eq!(markdown(&user("a *star*")), Some("a *star*"));
        assert_eq!(plain(&user("a *star* is as typed")).as_deref(), Some("a *star* is as typed"));
        assert_eq!(
            plain(&said(words)).as_deref(),
            Some("Title\n\nSome bold, italic and gone words with code, see the docs (https://x.y/z).\n\n- one\n- two")
        );
    }

    #[test]
    fn plain_text_keeps_the_lines_of_code_and_takes_the_fences_away() {
        let words = "Run:\n\n```rust\nfn main() {\n    println!(\"**not bold**\");\n}\n```\n\nand:\n\n~~~~\nlet a = 1;\n```\n~~~~\nDone.";
        assert_eq!(plain_of(words), "Run:\n\nfn main() {\n    println!(\"**not bold**\");\n}\n\nand:\n\nlet a = 1;\n```\nDone.");
        // A fence that is never shut takes the rest of the text for code.
        assert_eq!(plain_of("a\n```\nx *y*\nz"), "a\nx *y*\nz");
    }

    #[test]
    fn plain_text_says_tables_by_tabs_and_quotes_without_their_marks_and_drops_rules() {
        assert_eq!(plain_of("| name | n |\n|---|:-:|\n| one | 1 |\n| **two** | 2 |"), "name\tn\none\t1\ntwo\t2");
        assert_eq!(plain_of("> quoted *text*\n> > and deeper\n\n---\nafter"), "quoted text\nand deeper\n\nafter");
        assert_eq!(plain_of("### Third level\n#not a heading\n####### seven"), "Third level\n#not a heading\n####### seven");
    }

    #[test]
    fn a_mark_with_no_partner_is_a_character_like_another() {
        assert_eq!(plain_of("snake_case_name and a_b"), "snake_case_name and a_b");
        assert_eq!(plain_of("2 * 3 = 6 and 4 * 5"), "2 * 3 = 6 and 4 * 5");
        assert_eq!(plain_of("* a bullet with *emphasis*"), "* a bullet with emphasis");
        assert_eq!(plain_of("a lone ** and a lone `tick"), "a lone ** and a lone `tick");
        assert_eq!(plain_of("_emphasis_ and __strong__ and ***both***"), "emphasis and strong and both");
        assert_eq!(plain_of(r"an escaped \*star\* stays"), "an escaped *star* stays");
        assert_eq!(plain_of("[just text]"), "[just text]");
        assert_eq!(plain_of("![the alt](https://i/x.png) and [same](same)"), "the alt (https://i/x.png) and same");
        // Words in other scripts are words.
        assert_eq!(plain_of("**\u{4e2d}\u{6587}** \u{3068} `\u{30b3}\u{30fc}\u{30c9}`"), "\u{4e2d}\u{6587} \u{3068} \u{30b3}\u{30fc}\u{30c9}");
    }

    #[test]
    fn a_quote_has_its_mark_on_every_line_and_a_blank_line_after_it_for_the_answer() {
        assert_eq!(quote("one\ntwo"), "> one\n> two\n\n");
        assert_eq!(quote("one\n\ntwo\n"), "> one\n>\n> two\n\n");
        assert_eq!(quote("```rs\nlet a = 1;\n```"), "> ```rs\n> let a = 1;\n> ```\n\n");
        assert_eq!(quote("  indented\n"), ">   indented\n\n");
        // An answer of a megabyte is cut to some thousand lines, and a line says how many were left out.
        let answer = "a line of the answer, which is not a short one\n".repeat(25_000);
        assert!(answer.len() > 1 << 20);
        let quoted = quote(&answer);
        assert!(quoted.len() < 200_000, "{}", quoted.len());
        assert_eq!(quoted.lines().filter(|line| line.starts_with("> a line")).count(), MOST_QUOTED);
        assert!(quoted.ends_with(&format!("> (and {} more lines, not quoted)\n\n", 25_000 - MOST_QUOTED)), "{:?}", &quoted[quoted.len() - 60..]);
        // One that fits is quoted whole, without that line.
        assert_eq!(quote(&"x\n".repeat(MOST_QUOTED)).lines().count(), MOST_QUOTED + 1);
    }

    #[test]
    fn the_first_line_of_a_message_is_what_the_list_of_pins_says_of_it() {
        assert_eq!(first_line("\n\n## The plan\nmore", 40), "The plan");
        assert_eq!(first_line("```rust\nfn main() {}\n```", 40), "fn main() {}");
        assert_eq!(first_line("a **very** long first line that goes on and on", 20), "a very long first l\u{2026}");
        assert_eq!(first_line("", 20), "");
    }

    #[test]
    fn a_pin_knows_its_message_by_its_words_and_by_which_of_the_equal_ones_it_is() {
        let items = vec![user("run it"), said("ok"), user("run it"), said("ok"), user("run it"), Item::Thought("hm".into())];
        let keys = pin_keys(&items);
        assert_eq!(keys.len(), items.len());
        assert!(keys[5].is_none(), "a thought is no message");
        // Equal words said by one side are told apart by their order; the same words by the other side are not the same message.
        let (first, second, third) = (keys[0].clone().unwrap(), keys[2].clone().unwrap(), keys[4].clone().unwrap());
        assert!(first.ends_with(".0") && second.ends_with(".1") && third.ends_with(".2"), "{first} {second} {third}");
        assert_ne!(keys[0], keys[1]);
        assert_eq!(keys[1].as_deref().map(|key| key.ends_with(".0")), Some(true));
        assert_eq!(keys[3].as_deref().map(|key| key.ends_with(".1")), Some(true));
        // One at a time gives what all at once does.
        for (at, key) in keys.iter().enumerate() {
            assert_eq!(&pin_key(&items, at), key, "item {at}");
        }
        // The key is a fixed thing: it is kept on disk, and a build that made another would lose the pins of every session.
        assert_eq!(fnv(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv("a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv("foobar"), 0x8594_4171_f739_67e8);
        assert_eq!(key_of('a', "foobar", 3), "a85944171f73967e8.3");
        assert_eq!(pin_key(&[said("foobar")], 0).as_deref(), Some("a85944171f73967e8.0"));
        assert_eq!(pin_key(&[user("foobar")], 0).as_deref(), Some("u85944171f73967e8.0"));
    }

    #[test]
    fn a_pin_finds_its_message_again_wherever_it_is_among_the_rows() {
        let before = vec![user("one"), said("two"), user("three"), said("two")];
        let key = pin_key(&before, 3).unwrap();
        assert_eq!(pinned_at(&before, &key), Some(3));
        // The conversation is read again from only its last rows, or with rows more before it: the message is where it is.
        assert_eq!(pinned_at(&before[2..], &key), None, "it is the second 'two', and the first one is left out");
        let more = [vec![user("zero")], before.clone()].concat();
        assert_eq!(pinned_at(&more, &key), Some(4));
        // What is left of the conversation when its front is cut off is counted from there: the only 'two' that is left is the first one
        // of its kind now, and takes the place of the pin of the first. A session is read whole, so this is a cut file, and no more.
        let first = pin_key(&before, 1).unwrap();
        assert_eq!(pinned_at(&before[2..], &first), Some(1));
        assert_eq!(pinned_at(&before, "nothing"), None);
        // A message that is not there any more is not found.
        assert_eq!(pinned_at(&[], &key), None);
    }

    #[test]
    fn pins_are_pinned_and_let_go_of_by_the_same_press_and_the_201st_lets_go_of_the_oldest() {
        let mut pins = Pins::new("Claude Code", "s1");
        assert!(pins.toggle("k1", "## First\nmore", 10));
        assert!(pins.has("k1") && !pins.has("k2"));
        assert_eq!(pins.pins[0], Pin { key: "k1".into(), first: "First".into(), at: 10 });
        assert!(!pins.toggle("k1", "## First\nmore", 11), "pinned again means let go");
        assert!(pins.pins.is_empty());
        for n in 0..MOST_PINS + 5 {
            assert!(pins.toggle(&format!("k{n}"), &format!("message {n}"), n as u64));
        }
        assert_eq!(pins.pins.len(), MOST_PINS);
        assert_eq!(pins.pins[0].key, "k5", "the oldest five let go");
        assert_eq!(pins.pins.last().unwrap().first, format!("message {}", MOST_PINS + 4));
        assert!(!pins.remove("k0") && pins.remove("k5") && pins.pins.len() == MOST_PINS - 1);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-pins-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn pins_are_kept_for_the_person_alone_and_found_again_for_the_same_agent_and_session_only() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = scratch("kept");
        let mut pins = Pins::new("Claude Code", "sess-1");
        pins.toggle("ka", "alpha", 1);
        pins.toggle("kb", "beta", 2);
        save(&dir, &pins).unwrap();
        let path = file(&dir, "Claude Code", "sess-1");
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(path.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(load(&dir, "Claude Code", "sess-1"), pins);
        // Another session, or another agent with the same session's name, has none of them.
        assert!(load(&dir, "Claude Code", "sess-2").pins.is_empty());
        assert!(load(&dir, "Codex", "sess-1").pins.is_empty());
        // What is there but is not ours to read is no pins and no failure.
        std::fs::write(&path, b"not json").unwrap();
        assert!(load(&dir, "Claude Code", "sess-1").pins.is_empty());
        std::fs::write(&path, serde_json::to_vec(&Pins::new("Codex", "sess-1")).unwrap()).unwrap();
        assert!(load(&dir, "Claude Code", "sess-1").pins.is_empty());
        // Letting go of the last pin takes the file away, and does so again without complaint.
        let empty = Pins::new("Claude Code", "sess-1");
        save(&dir, &empty).unwrap();
        assert!(!path.exists());
        save(&dir, &empty).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_of_pins_that_is_too_big_or_too_many_is_cut_to_what_is_kept() {
        let dir = scratch("big");
        let mut pins = Pins::new("A", "s");
        pins.pins = (0..MOST_PINS + 50).map(|n| Pin { key: format!("k{n}"), first: String::new(), at: 0 }).collect();
        save(&dir, &pins).unwrap();
        assert_eq!(load(&dir, "A", "s").pins.len(), MOST_PINS);
        let path = file(&dir, "A", "s");
        std::fs::write(&path, vec![b' '; (MOST_KEPT as usize) + 10]).unwrap();
        assert!(load(&dir, "A", "s").pins.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn turns(count: usize) -> Vec<Item> {
        (0..count).flat_map(|n| [user(&format!("q{n}")), said(&format!("a{n}")), Item::Footer { how: crate::chat::How::Fine, words: String::new(), secs: 1 }]).collect()
    }

    #[test]
    fn a_window_widens_by_a_step_and_stops_at_the_first_item() {
        assert_eq!(window(5000, 5000, 300), 4700..5000);
        assert_eq!(window(5000, 4700, 300), 4400..5000);
        assert_eq!(window(5000, 100, 300), 0..5000);
        assert_eq!(window(5000, 0, 300), 0..5000);
        assert_eq!(window(0, 0, 300), 0..0);
        // A start that is past the end (the conversation was cut) is the end.
        assert_eq!(window(10, 50, 5), 10..10);
    }

    #[test]
    fn a_long_conversation_is_built_from_the_start_of_the_turn_that_the_last_rows_cut_into() {
        // Short ones are built whole.
        assert_eq!(first_from(&turns(0)), 0);
        assert_eq!(first_from(&turns(50)), 0);
        assert_eq!(first_from(&turns(100)), 0, "300 items");
        // 1,000 turns are 3,000 items; the cut is 2,700, which is the start of turn 900.
        let long = turns(1000);
        let from = first_from(&long);
        assert_eq!(from, 2700);
        assert!(matches!(long[from], Item::User { .. }), "a turn begins with what the user said");
        // A cut that falls inside a turn goes back to the start of it (a turn is a user's message, an answer and an end: three items).
        let mut odd = turns(1000);
        odd.push(said("one more"));
        assert_eq!(first_from(&odd), 2700, "the cut is 2,701, the answer of the turn that began at 2,700");
        odd.push(said("and another"));
        assert_eq!(first_from(&odd), 2700, "the cut is 2,702, the end of that turn");
        odd.push(said("and a third"));
        assert_eq!(first_from(&odd), 2703, "the cut is 2,703, which is a user's message again");
        // A turn of thousands of rows is cut where it is, and not taken back to its start.
        let mut huge = vec![user("go")];
        huge.extend((0..5000).map(|n| said(&format!("step {n}"))));
        assert_eq!(first_from(&huge), 5001 - FIRST);
        // What waits to be said is not the start of a turn.
        let mut waiting = vec![user("go")];
        waiting.extend((0..400).map(|n| said(&format!("step {n}"))));
        waiting.insert(150, queued("later"));
        assert_eq!(first_from(&waiting), 0, "the turn is 401 items: the cut is back to 0 only when that is no more than a step");
    }

    #[test]
    fn the_controls_above_the_rows_say_how_much_is_left_out_and_offer_all_only_when_it_is_not_much() {
        assert_eq!(earlier(0), None);
        assert_eq!(earlier(120), Some(Earlier { step: 120, hidden: 120, all: false }));
        assert_eq!(earlier(1240), Some(Earlier { step: 300, hidden: 1240, all: true }));
        assert_eq!(earlier(2999).map(|e| e.all), Some(true));
        assert_eq!(earlier(3000).map(|e| e.all), Some(false));
        assert_eq!(earlier(300).map(|e| e.all), Some(false), "one step is all of it");
        assert_eq!(earlier(1240).unwrap().words(), "Show 300 earlier (1,240 more)");
        assert_eq!(earlier(300).unwrap().words(), "Show 300 earlier");
        assert_eq!(earlier(7).unwrap().words(), "Show 7 earlier");
        assert_eq!(earlier(12_345).unwrap().words(), "Show 300 earlier (12,345 more)");
    }

    #[test]
    fn rows_and_items_are_told_from_each_other_with_the_control_row_above_when_some_are_left_out() {
        // All built: a row is an item.
        assert_eq!((item_at(0, 0), item_at(7, 0), row_of(7, 0)), (Some(0), Some(7), Some(7)));
        // 1,000 left out: row 0 is the control, row 1 is item 1,000.
        assert_eq!((item_at(0, 1000), item_at(1, 1000), item_at(5, 1000)), (None, Some(1000), Some(1004)));
        assert_eq!((row_of(1000, 1000), row_of(1004, 1000), row_of(999, 1000)), (Some(1), Some(5), None));
        for item in [1000, 1001, 2345] {
            assert_eq!(row_of(item, 1000).and_then(|row| item_at(row, 1000)), Some(item));
        }
    }

    #[test]
    fn what_is_looked_at_stays_where_it_is_when_earlier_rows_are_shown_above_it() {
        // 1,000 left out; 300 are shown above: the first content row, which was row 1, is row 301 (the control is still row 0).
        assert_eq!(row_after(1, 1000, 700), 301);
        // The control itself, pressed, counts as the first content row.
        assert_eq!(row_after(0, 1000, 700), 301);
        // And one row down from it is one row down.
        assert_eq!(row_after(2, 1000, 700), 302);
        // The last step shows all of it, and then there is no control row.
        assert_eq!(row_after(1, 250, 0), 250);
        // The same item, counted both ways.
        for (old, new, row) in [(1000, 700, 4), (1000, 0, 9), (250, 0, 1), (600, 300, 77)] {
            let item = item_at(row, old).unwrap();
            assert_eq!(row_of(item, new), Some(row_after(row, old, new)), "from {old} to {new}, row {row}");
        }
    }

    use std::time::{Duration, Instant};

    // ---- a long line is read in time that grows with it, and what comes back is what it was ---------------------------------

    /// `inline` as it was when every position took the length of its run and every opener looked to the end of the line: the reference that
    /// the one that does not must agree with, on every input.
    fn inline_the_old_way(text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::with_capacity(text.len());
        let mut open: Vec<(char, usize)> = Vec::new();
        let mut at = 0;
        while at < chars.len() {
            let c = chars[at];
            let run = chars[at..].iter().take_while(|next| **next == c).count();
            match c {
                '\\' if chars.get(at + 1).is_some_and(|next| next.is_ascii_punctuation()) => {
                    out.push(chars[at + 1]);
                    at += 2;
                }
                '`' => match (at + run..chars.len()).find(|&from| chars[from] == '`' && chars[from..].iter().take_while(|next| **next == '`').count() == run) {
                    Some(close) => {
                        out.extend(&chars[at + run..close]);
                        at = close + run;
                    }
                    None => {
                        out.extend(&chars[at..at + run]);
                        at += run;
                    }
                },
                '!' | '[' => {
                    let label_from = if c == '!' && chars.get(at + 1) == Some(&'[') { at + 2 } else if c == '[' { at + 1 } else { 0 };
                    let link = (label_from > 0)
                        .then(|| {
                            let close = (label_from..chars.len()).find(|&i| chars[i] == ']')?;
                            (chars.get(close + 1) == Some(&'(')).then_some(())?;
                            let end = (close + 2..chars.len()).find(|&i| chars[i] == ')')?;
                            Some((label_from..close, close + 2..end, end))
                        })
                        .flatten();
                    match link {
                        Some((label, url, end)) => {
                            let label: String = chars[label].iter().collect();
                            let url: String = chars[url].iter().collect();
                            let label = inline_the_old_way(&label);
                            if url.is_empty() || url == label {
                                out.push_str(&label);
                            } else {
                                out.push_str(&format!("{label} ({url})"));
                            }
                            at = end + 1;
                        }
                        None => {
                            out.push(c);
                            at += 1;
                        }
                    }
                }
                '*' | '_' | '~' => {
                    let wanted = if c == '~' { run == 2 } else { run <= 3 };
                    let before = at.checked_sub(1).map(|i| chars[i]);
                    let after = chars.get(at + run).copied();
                    if wanted && open.last() == Some(&(c, run)) && before.is_some_and(|b| !b.is_whitespace()) {
                        open.pop();
                        at += run;
                    } else if wanted
                        && after.is_some_and(|a| !a.is_whitespace())
                        && !(c == '_' && before.is_some_and(|b| b.is_alphanumeric()))
                        && shuts_later_the_old_way(&chars, at + run, c, run)
                    {
                        open.push((c, run));
                        at += run;
                    } else {
                        out.extend(&chars[at..at + run]);
                        at += run;
                    }
                }
                _ => {
                    out.push(c);
                    at += 1;
                }
            }
        }
        out
    }

    fn shuts_later_the_old_way(chars: &[char], from: usize, mark: char, size: usize) -> bool {
        let mut at = from;
        while at < chars.len() {
            if chars[at] == mark {
                let run = chars[at..].iter().take_while(|c| **c == mark).count();
                if run == size && at > from && !chars[at - 1].is_whitespace() {
                    return true;
                }
                at += run;
            } else {
                at += 1;
            }
        }
        false
    }

    /// The answer of `work` if it comes within `limit`: a version of it that is quadratic is found out then, and not after the minute that
    /// it takes (the thread that is left is let go of when the test ends).
    fn within<T: Send + 'static>(limit: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(work());
        });
        rx.recv_timeout(limit).ok()
    }

    #[test]
    fn one_long_line_of_one_character_or_of_marks_that_nothing_answers_is_made_plain_in_a_blink() {
        // 200,000 characters each: a plain one, an opening bracket, a mark with a word after it that nothing shuts (with and without the space).
        for (what, line) in [("a", "a".repeat(200_000)), ("[", "[".repeat(200_000)), ("*a ", "*a ".repeat(66_000)), ("* a ", "* a ".repeat(50_000)), ("[a](", "[a](".repeat(50_000)), ("_a ", "_a ".repeat(66_000))] {
            let began = Instant::now();
            let text = line.clone();
            let plain = within(Duration::from_secs(5), move || plain_of(&text));
            let took = began.elapsed();
            assert!(plain.is_some() && took < Duration::from_secs(1), "{what}: {took:?}");
            // There is no mark in it that has a partner, so what comes back is the line as it is.
            assert_eq!(plain.unwrap(), line.trim(), "{what}");
        }
    }

    #[test]
    fn what_a_line_is_made_into_has_not_changed_for_any_short_line_of_marks_and_words() {
        // Every line of up to five of the characters that mean something to it, and then some thousands of longer ones made up by a
        // generator that is the same every time.
        let alphabet = ['a', ' ', '*', '_', '~', '`', '[', ']', '(', ')', '!', '\\'];
        fn each_line(alphabet: &[char], most: usize, line: &mut String, each: &mut impl FnMut(&str)) {
            each(line);
            if line.len() < most {
                for &c in alphabet {
                    line.push(c);
                    each_line(alphabet, most, line, each);
                    line.pop();
                }
            }
        }
        let mut checked = 0;
        each_line(&alphabet, 5, &mut String::new(), &mut |line| {
            assert_eq!(inline(line), inline_the_old_way(line), "{line:?}");
            checked += 1;
        });
        assert!(checked > 200_000, "{checked}");
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        for _ in 0..20_000 {
            let mut line = String::new();
            for _ in 0..(seed % 40) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                line.push(alphabet[(seed >> 33) as usize % alphabet.len()]);
            }
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            assert_eq!(inline(&line), inline_the_old_way(&line), "{line:?}");
        }
        for line in [
            "**bold** and *em* and ~~gone~~ and `code` and [a link](https://example.com/x_y) and ![pic](p.png)",
            "snake_case_name and 2 * 3 * 4 and a_b_c and **a**b",
            "see [one [two]](x) or [a](b) [c](d) trailing [",
            "`` a ` b `` and ``` c ``",
            "_a_ __b__ ___c___ *a* **b** ***c*** ~~d~~ ~e~",
        ] {
            assert_eq!(inline(line), inline_the_old_way(line), "{line:?}");
        }
    }

    #[test]
    fn two_windows_that_pin_at_the_same_moment_leave_a_whole_file_and_none_of_them_fails() {
        let dir = std::env::temp_dir().join(format!("cursio-pins-race-{}", std::process::id()));
        let mut pins = Pins::new("Claude", "s1");
        for at in 0..MOST_PINS as u64 {
            pins.toggle(&format!("key {at}"), &format!("A message that has a first line of some length to write {at}"), at);
        }
        let want = pins.pins.len();
        // Two windows on one session pin at once; here, six of them, many times.
        std::thread::scope(|scope| {
            for _ in 0..6 {
                scope.spawn(|| {
                    for _ in 0..60 {
                        save(&dir, &pins).expect("a save that races others");
                        assert_eq!(load(&dir, "Claude", "s1").pins.len(), want, "what is read meanwhile is whole");
                    }
                });
            }
        });
        assert_eq!(std::fs::read_dir(dir.join("pins")).unwrap().count(), 1, "no part is left beside the file");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
