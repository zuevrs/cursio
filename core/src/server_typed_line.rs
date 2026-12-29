//! The line that an agent types into a plain shell in pieces (b2811). The cap on a helper's power reads what an agent types into a plain shell as a start line
//! (`server_power.rs`), but a start can be spelled over several writes: `cla` in one send and `ude --dangerously-skip-permissions` in the next, one key at a time
//! with `cursio keys`, or out of order with the cursor moved between the pieces (`ude --dangerously-skip-permissions`, Home, `cla`). Each piece alone names nothing, and the
//! shell runs the line that they make. So the pane keeps the line as far as it can be told (`Line`, a field of the pane), every piece is read as the line it makes with the ones
//! before it, and only what is let through is kept.
//!
//! The keys of a line editor that are followed exactly are the characters (they go in at the cursor), Backspace and Delete, the arrows, Home and End and their Control forms
//! (`ctrl-a`, `ctrl-e`, `ctrl-b`, `ctrl-f`, `ctrl-h`, `ctrl-d`); Return ends the line (unless a backslash or an open quote goes on with it, which the next piece does) and Control-C
//! drops it. A key that makes text this reader cannot follow (completion, history, the kill ring, transposing, a key with Alt) does not guess: the line is then read twice, as what
//! the followed keys made of it and as everything that was typed into it in the order it came, and the higher reading is the line's, which is never less of what was typed. A key that takes
//! text OUT is not covered by that: the shell then holds less than is read, and what it holds can be a start that a `#`, a quote or a word that the key took out hid from every reading
//! (`echo # `, Control-U, `claude --dangerously-skip-permissions` reads as a note after `echo` and runs as the start). The deletions are not followed (`ctrl-u`, `ctrl-w`, `ctrl-k`, `alt-d`,
//! `alt-backspace`: the shells differ on where each cuts, and no name is in the text that is left to find what it reveals), so a line that one of them may have cut, which had text for the
//! key to take (`Line::killed`), asks for full access whatever it names, as a line that was cut at its front and names an agent does. A key with nothing to take takes nothing.
//! A line of more than `MOST` characters is not kept whole: what is cut off at its front is looked at for the name of an agent (`Line::named`) before it goes, and a line that was cut and
//! names an agent asks for full access, as a line that a bound of the reader cut does (`power::names_an_agent`).
//!
//! What stays as it was, by design: a name that the shell makes of what is typed (a `Tab` that completes `cla` to `claude`, `!!` and an arrow that bring back an earlier line, an alias,
//! `$prog`, `eval`, a script that was written to a file and run) is not in any text that is typed, so no reading of the text can find it.
//!
//! A piece is written into the shell a moment after it is read: a Return comes `SAY_DELAY` after its text, and the keys of one call come one after the other, a key gap apart. Two calls that
//! overlap would then reach the shell in another order than the one they were read in (`right` and `s` in one call and, in between, `codex -s danger-full-acces` in another: read as `s` and
//! then the rest, written as the rest and then `s`, which is a start that no reading saw). So a piece takes the right to write into the pane before its line is read (`Writing`) and
//! gives it back when all of it is written or when it is refused: one piece of an agent at a time for each pane, in the order that it is read and written. What the right does not cover is a
//! piece that is held until the pane is idle (`--when-idle`): it is read when it is asked for and written when the pane is idle, so a piece that comes in between is written before it and the
//! line that was kept is not the one that the shell holds for that pair.
//!
//! The pieces are kept whoever sent them. What a person sends from a command line (a request with no sender) is typed into the same line, so it is in what the next piece of an agent is read
//! with, held or not; it is the agent's piece that is judged (a person asks for what they like, and the piece of a person is never refused), and it is judged as the line that it makes with
//! the person's.

use super::*;
use crate::vendors::power;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The most characters of one line that are kept, and of what was typed into it. A start that is typed in pieces is a hundred characters long; one of this many is no line that
/// anyone types.
pub(super) const MOST: usize = 16 * 1024;

/// The most that one typing is followed key by key. A paste of more is read whole as text, as it was before the line was kept (the reader has its own bounds), and keys of more than
/// this are taken for a line that names an agent.
const WORK: usize = 4 * MOST;

/// What the shell of a pane holds in its line, as far as what an agent typed says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Line {
    /// The characters of the line, as the keys that are followed made it.
    chars: Vec<char>,
    /// Where the cursor is: a place from 0 to the length of `chars`.
    cursor: usize,
    /// Everything that was typed into the line, in the order that it came.
    stream: Vec<char>,
    /// Whether a key came that makes text this reader cannot follow: the line is then read as `chars` and as `stream`.
    lost: bool,
    /// Whether the front of the line was cut off because it grew past `MOST`.
    cut: bool,
    /// Whether what was cut off names an agent (or may: the end of it and the beginning of what is kept are looked at together, so that a name that the cut falls in is found).
    named: bool,
    /// Whether a key that takes text out of a line (Control-U, Control-W, Control-K, Alt with D or Backspace) came while there was text for it to take: the shell may hold less than is
    /// read, and the line asks for full access (`Typing::floor`). A key where there is nothing to take does not set it.
    killed: bool,
}

/// What typing something makes of a pane's line: the lines that the shell is given to run and the one that it is left holding, as texts to read, and the line that the pane holds
/// afterwards.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Typing {
    /// The pane that is typed into.
    pub(super) pane: u32,
    /// Each line that a Return ended, as it was when it was ended, and then the line that is left, where there is one.
    pub(super) reads: Vec<String>,
    /// Whether the front of any of them was cut off.
    cut: bool,
    /// Whether what was cut off names an agent.
    named: bool,
    /// Whether a key may have taken text out of any of them (`Line::killed`).
    killed: bool,
    /// The line that the pane holds once all of it is typed.
    pub(super) after: Line,
    /// The right to write into the pane that this typing took when it read the line, held until the piece is written (`Server::keep_typing` gives it back for the call to hold) or until the
    /// typing is let go of, which is what a refused piece does.
    pub(super) writing: Option<Arc<Writing>>,
}

/// How long a piece waits for the one before it to be written into the same pane: a Return follows its text after `SAY_DELAY`, and a list of keys takes a key gap for each key after the
/// first. A piece that waits longer is refused, and the agent sends it again.
const WAIT: Duration = Duration::from_secs(30);

/// What a piece is told when it waited out `WAIT`: the way that is the agent's is to send it again once the other call has its answer. A builder of its own, so that the table of the
/// refusals' words (`server_refusal_words_tests.rs`) has a row for it.
pub(super) fn still_being_written(pane: u32) -> String {
    format!("refused: a piece is still being written into pane {pane} by another call; send this one again when that call has its answer")
}

/// The panes that a piece of an agent is being written into, each by the address of its `Pane` (a pane's number is its server's own, and a program can hold more than one server).
static WRITING: Mutex<Vec<usize>> = Mutex::new(Vec::new());
/// Told whenever one of them is all written.
static WRITTEN: Condvar = Condvar::new();

/// The right to write a piece into the shell of a pane, one piece of an agent at a time for each pane. It is taken before the line is read and held until the piece is all written (the
/// call that writes it holds it until its answer is due), refused, or let go of, so that what is read is what the shell holds when the piece reaches it, and not what it held when an
/// earlier piece that is still on its way was read.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Writing(usize);

impl Writing {
    /// The right to write into `pane`, waiting for the piece that has it: refused when that takes more than `WAIT`.
    pub(super) fn begin(pane: &Arc<Pane>) -> Result<Writing, String> {
        Writing::begin_within(pane, WAIT)
    }

    /// `begin`, with the time that it may wait given.
    pub(super) fn begin_within(pane: &Arc<Pane>, wait: Duration) -> Result<Writing, String> {
        let key = Arc::as_ptr(pane) as usize;
        let until = Instant::now() + wait;
        let mut busy = lock(&WRITING);
        while busy.contains(&key) {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(still_being_written(pane.id));
            }
            busy = WRITTEN.wait_timeout(busy, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        busy.push(key);
        Ok(Writing(key))
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        lock(&WRITING).retain(|key| *key != self.0);
        WRITTEN.notify_all();
    }
}

/// What is typed: the text of a paste, which a Return may follow (`cursio send`; the text is what `said_text` made of the one that was said, for a control character in it is no key that is typed),
/// or the keys by their names (`cursio keys`).
pub(super) enum Typed<'a> {
    Text { text: &'a str, enter: bool },
    Keys(&'a [String]),
}

impl Typing {
    /// The least that a reading of these lines asks for: full access where the front of a line was cut off and the line names an agent anywhere (what was cut off, or what is left), for
    /// what stood in the part that is not here is not known and a helper never starts with more power than its Manager; and full access where a key may have taken text out of a line,
    /// whatever the line names, for what the shell runs is then what is left of it, which no reading of what was typed has; nothing that is known otherwise.
    pub(super) fn floor(&self) -> power::Level {
        if self.killed || (self.cut && (self.named || power::names_an_agent(&self.text()))) { power::Level::Full } else { power::Level::Unknown }
    }

    /// The lines as one text for the reader of a start, whose commands are the reader's own to find (`power::asked_by`).
    pub(super) fn text(&self) -> String {
        self.reads.join("\n")
    }

    /// What was cut off and what it names, and whether a key may have cut the line, kept for the end of the typing.
    fn cut_off(&mut self, line: &Line) {
        self.cut |= line.cut;
        self.named |= line.named;
        self.killed |= line.killed;
    }
}

impl Line {
    /// What typing `input` into `pane` makes of this line. The line itself is not changed: only what is let through is kept (`Server::keep_typing`).
    pub(super) fn typing(&self, pane: u32, input: &Typed) -> Typing {
        let mut line = self.clone();
        let mut typing = Typing { pane, ..Typing::default() };
        match input {
            Typed::Text { text, enter } if text.chars().nth(WORK).is_some() => {
                // Too much to follow key by key: the line that it goes on with and the paste are read whole, as before the line was kept, and what is left is the last line of it.
                let mut whole: String = line.chars.iter().collect();
                whole.push_str(text);
                let last = whole.rsplit(['\n', '\r']).next().unwrap_or_default();
                let tail: Vec<char> = last.chars().rev().take(MOST).collect::<Vec<char>>().into_iter().rev().collect();
                let cut = last.chars().nth(MOST).is_some();
                typing.reads.push(whole.clone());
                typing.cut |= cut;
                typing.named |= cut && power::names_an_agent(last);
                // Whether a key that takes text out is in a paste that is not followed is not worked out: where one is in it, it is taken to have had text to take.
                typing.killed |= line.killed || holds_kill(text);
                let killed = (line.killed && !text.contains(['\n', '\r'])) || holds_kill(last);
                line = if *enter || last.is_empty() { Line::default() } else { Line { cursor: tail.len(), chars: tail.clone(), stream: tail, lost: true, cut, named: cut && typing.named, killed } };
                typing.after = line;
                return typing;
            }
            Typed::Text { text, enter } => {
                line.type_in(text, &mut typing);
                if *enter {
                    line.type_in("\r", &mut typing);
                }
            }
            Typed::Keys(keys) if keys.len() > WORK => {
                typing.cut = true;
                typing.named = true;
                line.lost = true;
            }
            Typed::Keys(keys) => {
                for key in keys.iter() {
                    // A name that is no key is told by the typing itself.
                    if let Some(bytes) = crate::control::key_bytes(key, false) {
                        line.type_in(&String::from_utf8_lossy(&bytes), &mut typing);
                    }
                }
            }
        }
        typing.cut_off(&line);
        typing.reads.extend(line.reads());
        typing.after = line;
        typing
    }

    /// The texts that the line is read as now: what the followed keys made of it and, where a key was not followed, what was typed into it.
    fn reads(&self) -> Vec<String> {
        let text: String = self.chars.iter().collect();
        let mut reads = Vec::new();
        if !text.trim().is_empty() {
            reads.push(text.clone());
        }
        if self.lost {
            let typed: String = self.stream.iter().collect();
            if !typed.trim().is_empty() && typed != text {
                reads.push(typed);
            }
        }
        reads
    }

    /// Types `input` (a paste, or the bytes of one key as text) into the line, each Return handing the line it ends to `typing`.
    fn type_in(&mut self, input: &str, typing: &mut Typing) {
        let mut chars = input.chars().peekable();
        while let Some(ch) = chars.next() {
            match ch {
                '\x1b' => self.escape(&mut chars),
                '\r' | '\n' => self.end(typing),
                // Control-C: the shell drops what it holds and begins a line of its own.
                '\x03' => {
                    typing.cut_off(self);
                    *self = Line::default();
                }
                '\x01' => self.cursor = 0,
                '\x05' => self.cursor = self.chars.len(),
                '\x02' => self.cursor = self.cursor.saturating_sub(1),
                '\x06' => self.cursor = (self.cursor + 1).min(self.chars.len()),
                '\x7f' | '\x08' => self.backspace(),
                '\x04' => self.delete(),
                // The keys that take text out of the line are not followed either, and a line that one of them may have cut is marked (`kill`).
                '\x15' | '\x17' | '\x0b' => self.kill(ch),
                // A tab completes, and every other control character is a key of the line editor that this reader does not follow.
                ch if ch.is_control() => self.lost = true,
                ch => self.insert(ch),
            }
        }
    }

    /// The keys that begin with Escape: an arrow, Home, End or Delete with no modifier are followed; any other (the word jumps of Alt, a function key, a key with a modifier) is not.
    fn escape(&mut self, chars: &mut std::iter::Peekable<std::str::Chars>) {
        match chars.peek().copied() {
            Some('[') => {
                chars.next();
                let mut params = String::new();
                while let Some(&next) = chars.peek() {
                    if next.is_ascii_digit() || next == ';' {
                        params.push(next);
                        chars.next();
                    } else {
                        break;
                    }
                }
                match (chars.next(), params.as_str()) {
                    (Some('C'), "") => self.cursor = (self.cursor + 1).min(self.chars.len()),
                    (Some('D'), "") => self.cursor = self.cursor.saturating_sub(1),
                    (Some('H'), "") | (Some('~'), "1" | "7") => self.cursor = 0,
                    (Some('F'), "") | (Some('~'), "4" | "8") => self.cursor = self.chars.len(),
                    (Some('~'), "3") => self.delete(),
                    // Alt with Delete: the word after the cursor.
                    (Some('~'), "3;3") => self.kill('d'),
                    _ => self.lost = true,
                }
            }
            Some('O') => {
                chars.next();
                match chars.next() {
                    Some('C') => self.cursor = (self.cursor + 1).min(self.chars.len()),
                    Some('D') => self.cursor = self.cursor.saturating_sub(1),
                    Some('H') => self.cursor = 0,
                    Some('F') => self.cursor = self.chars.len(),
                    _ => self.lost = true,
                }
            }
            // Alt with D takes the word after the cursor, and Alt with Backspace the word before it.
            Some(key @ ('d' | 'D' | '\x7f' | '\x08')) => {
                chars.next();
                self.kill(key);
            }
            Some(_) => {
                chars.next();
                self.lost = true;
            }
            // An Escape by itself changes nothing in a line.
            None => {}
        }
    }

    /// A key that takes text out of the line, which is not followed: the line is read as it is and as everything that was typed into it (`lost`), and it is marked (`killed`) where the key had
    /// text to take. Control-U takes what is before the cursor in one shell and the whole line in another, so any text in the line is text for it; Control-W and Alt with Backspace take a
    /// word before the cursor, so there has to be text before it; Control-K and Alt with D take what is after the cursor.
    fn kill(&mut self, key: char) {
        self.lost = true;
        self.killed |= match key {
            '\x15' => !self.chars.is_empty(),
            '\x17' | '\x7f' | '\x08' => self.cursor > 0,
            _ => self.cursor < self.chars.len(),
        };
    }

    /// A character goes in at the cursor. What is past twice `MOST` is cut off at the front (down to `MOST`, so that a long line costs no more for each character than a short one),
    /// looked at for the name of an agent on its way out, and the line says so.
    fn insert(&mut self, ch: char) {
        self.chars.insert(self.cursor, ch);
        self.cursor += 1;
        self.stream.push(ch);
        if self.chars.len() > 2 * MOST {
            let past = self.chars.len() - MOST;
            self.named |= names_in_front(&self.chars, past);
            self.chars.drain(..past);
            self.cursor = self.cursor.saturating_sub(past);
            self.cut = true;
        }
        if self.stream.len() > 2 * MOST {
            let past = self.stream.len() - MOST;
            self.named |= names_in_front(&self.stream, past);
            self.stream.drain(..past);
            self.cut = true;
        }
    }

    fn backspace(&mut self) {
        if self.cursor > 0 {
            self.chars.remove(self.cursor - 1);
            self.cursor -= 1;
        }
    }

    fn delete(&mut self) {
        if self.cursor < self.chars.len() {
            self.chars.remove(self.cursor);
        }
    }

    /// A Return: the line is handed to the shell to run, and a new one begins, unless the line goes on (a backslash at its end, a quote that is open), where the Return is a
    /// new line in the same one.
    fn end(&mut self, typing: &mut Typing) {
        typing.reads.extend(self.reads());
        typing.cut_off(self);
        if goes_on(&self.chars) {
            self.chars.push('\n');
            self.stream.push('\n');
            self.cursor = self.chars.len();
        } else {
            *self = Line::default();
        }
    }
}

/// Whether `text` has a key that takes text out of a line in it: Control-U, Control-W or Control-K, or an Escape and then D or Backspace (Alt with them), or Alt with Delete.
fn holds_kill(text: &str) -> bool {
    text.contains(['\x15', '\x17', '\x0b']) || ["\x1bd", "\x1bD", "\x1b\x7f", "\x1b\x08", "\x1b[3;3~"].iter().any(|key| text.contains(key))
}

/// Whether the first `past` characters of `chars` name an agent, with the few that follow them, so that a name that the cut falls in is found.
fn names_in_front(chars: &[char], past: usize) -> bool {
    let window: String = chars[..(past + 64).min(chars.len())].iter().collect();
    power::names_an_agent(&window)
}

/// Whether a shell goes on reading a line that is `chars` when it gets a Return: a backslash that nothing else escapes at its end, or a quote that is not closed (the shell's
/// own quoting: nothing is special in single quotes, a backslash escapes in double quotes and outside).
fn goes_on(chars: &[char]) -> bool {
    let (mut single, mut double, mut escaped) = (false, false, false);
    for &ch in chars {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if !single => escaped = true,
            '\'' if !double => single = !single,
            '"' if !single => double = !double,
            _ => {}
        }
    }
    single || double || escaped
}

impl Server {
    /// What a typing makes of the pane's line, for a start that may be spelled over several writes (`Line`): `Say` and `Keys` into a plain shell, and none for any other. The sender is not
    /// what is read here: a piece that a person sends from a command line (a request with no sender) is in the line that the shell holds as much as an agent's piece is, so it is kept and
    /// the next piece of an agent is read with it. Whom the line is judged for is the business of `check_power_floor`, which lets a person's piece through whatever it makes. A pane that is
    /// no plain shell, or is not there, has no line to keep (text for an agent's pane is a prompt and starts nothing).
    pub(super) fn typing_of(&self, request: &Request) -> Result<Option<Typing>, String> {
        // What a say types is its text made safe as a paste is (`said_text`), and that is the text that is read: a key of the line editor in it is not typed, so it cuts and moves nothing.
        let said;
        let (pane, input) = match request {
            Request::Say { pane, text, enter, .. } => {
                said = said_text(text);
                (*pane, Typed::Text { text: &said, enter: *enter })
            }
            Request::Keys { pane, keys, .. } => (*pane, Typed::Keys(keys)),
            _ => return Ok(None),
        };
        self.typing_into(pane, &input)
    }

    /// What typing `input` into `pane` makes of its line, where the pane is a plain shell. The right to write into the pane is taken first (`Writing`), waiting for a piece that is still
    /// being written, so that the line is read as it is when this piece comes after that one; an error where that takes too long.
    pub(super) fn typing_into(&self, pane: u32, input: &Typed) -> Result<Option<Typing>, String> {
        if !self.is_plain_shell(pane) {
            return Ok(None);
        }
        let Some(target) = self.pane(pane) else {
            return Ok(None);
        };
        let writing = Writing::begin(&target)?;
        let before = lock(&target.inner).typed_line.clone();
        let mut typing = before.typing(pane, input);
        typing.writing = Some(Arc::new(writing));
        Ok(Some(typing))
    }

    /// Keeps the line that a typing that was let through leaves in its pane, for the next piece to be read with. What is given back is the right to write into the pane, for the call
    /// that writes the piece to hold until it is all written (`Writing`).
    pub(super) fn keep_typing(&self, typing: Typing) -> Option<Arc<Writing>> {
        if let Some(target) = self.pane(typing.pane) {
            lock(&target.inner).typed_line = typing.after;
        }
        typing.writing
    }
}
