//! The line that an agent types into a plain shell in pieces (b2811). The cap on a helper's power reads what an agent types into a plain shell as a start line
//! (`server_power.rs`), but a start can be spelled over several writes: `cla` in one send and `ude --dangerously-skip-permissions` in the next, one key at a time
//! with `cursio keys`, or out of order with the cursor moved between the pieces (`ude --dangerously-skip-permissions`, Home, `cla`). Each piece alone names nothing, and the
//! shell runs the line that they make. So the pane keeps the line as far as it can be told (`Line`, a field of the pane), every piece is read as the line it makes with the ones
//! before it, and only what is let through is kept.
//!
//! The keys of a line editor that are followed exactly are the characters (they go in at the cursor), Backspace and Delete, the arrows, Home and End and their Control forms
//! (`ctrl-a`, `ctrl-e`, `ctrl-b`, `ctrl-f`, `ctrl-h`, `ctrl-d`); Return ends the line (unless a backslash or an open quote goes on with it, which the next piece does) and Control-C
//! drops it. A key that makes text this reader cannot follow (completion, history, the kill ring, transposing, a key with Alt) does not guess: the line is then read twice, as what
//! the followed keys made of it and as everything that was typed into it in the order it came, and the higher reading is the line's, which is never less of what was typed. The
//! deletions that are not followed (`ctrl-u`, `ctrl-k`, `ctrl-w`) delete nothing here, so a line that is read has at least the characters that the shell has.
//! A line of more than `MOST` characters is not kept whole: what is cut off at its front is looked at for the name of an agent (`Line::named`) before it goes, and a line that was cut and
//! names an agent asks for full access, as a line that a bound of the reader cut does (`power::names_an_agent`).
//!
//! What stays as it was, by design: a name that the shell makes of what is typed (a `Tab` that completes `cla` to `claude`, `!!` and an arrow that bring back an earlier line, an alias,
//! `$prog`, `eval`, a script that was written to a file and run) is not in any text that is typed, so no reading of the text can find it.

use super::*;
use crate::vendors::power;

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
    /// The line that the pane holds once all of it is typed.
    pub(super) after: Line,
}

/// What is typed: the text of a paste, which a Return may follow (`cursio send`), or the keys by their names (`cursio keys`).
pub(super) enum Typed<'a> {
    Text { text: &'a str, enter: bool },
    Keys(&'a [String]),
}

impl Typing {
    /// The least that a reading of these lines asks for: full access where the front of a line was cut off and the line names an agent anywhere (what was cut off, or what is left), for
    /// what stood in the part that is not here is not known and a helper never starts with more power than its Manager; nothing that is known otherwise.
    pub(super) fn floor(&self) -> power::Level {
        if self.cut && (self.named || power::names_an_agent(&self.text())) { power::Level::Full } else { power::Level::Unknown }
    }

    /// The lines as one text for the reader of a start, whose commands are the reader's own to find (`power::asked_by`).
    pub(super) fn text(&self) -> String {
        self.reads.join("\n")
    }

    /// What was cut off and what it names, kept for the end of the typing.
    fn cut_off(&mut self, line: &Line) {
        self.cut |= line.cut;
        self.named |= line.named;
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
                line = if *enter || last.is_empty() { Line::default() } else { Line { cursor: tail.len(), chars: tail.clone(), stream: tail, lost: true, cut, named: cut && typing.named } };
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
            Some(_) => {
                chars.next();
                self.lost = true;
            }
            // An Escape by itself changes nothing in a line.
            None => {}
        }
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
    /// What an agent's typing makes of the pane's line, for a start that it may spell over several writes (`Line`): `Say` and `Keys` from an agent into a plain shell, and none for
    /// any other. A person typing (a request with no sender) takes the line over, so what an agent typed before is forgotten; a pane that is no plain shell, or is not there, has no line to
    /// keep (text for an agent's pane is a prompt and starts nothing).
    pub(super) fn typing_of(&self, request: &Request) -> Option<Typing> {
        let (pane, from, input) = match request {
            Request::Say { pane, text, enter, from, .. } => (*pane, *from, Typed::Text { text, enter: *enter }),
            Request::Keys { pane, keys, from, .. } => (*pane, *from, Typed::Keys(keys)),
            _ => return None,
        };
        if from.is_none() {
            self.forget_typing(pane);
            return None;
        }
        self.typing_into(pane, &input)
    }

    /// What typing `input` into `pane` makes of its line, where the pane is a plain shell.
    pub(super) fn typing_into(&self, pane: u32, input: &Typed) -> Option<Typing> {
        if !self.is_plain_shell(pane) {
            return None;
        }
        let target = self.pane(pane)?;
        let before = lock(&target.inner).typed_line.clone();
        Some(before.typing(pane, input))
    }

    /// Keeps the line that a typing that was let through leaves in its pane, for the next piece to be read with.
    pub(super) fn keep_typing(&self, typing: Typing) {
        if let Some(target) = self.pane(typing.pane) {
            lock(&target.inner).typed_line = typing.after;
        }
    }

    /// A person has the pane's line now: what an agent typed into it is no part of what it holds.
    pub(super) fn forget_typing(&self, pane: u32) {
        if let Some(target) = self.pane(pane) {
            lock(&target.inner).typed_line = Line::default();
        }
    }
}
