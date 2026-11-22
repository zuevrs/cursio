//! The colours of a command's output (`build227`, L5): the one kind of escape sequence that the Thread keeps, where it draws what a command printed. Every other
//! sequence is left out whole, as `without_escapes` leaves it.

use super::sequences;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

// ---- the colours of a command's output -----------------------------------------------------------------------------------

/// How many colour sequences a text keeps, those that it had and those that are put at the start of its lines (`colours_kept`): a text that paints every letter of a megabyte is
/// plain from the bound on, so what is made of it costs a few thousand sequences and no more.
const MOST_COLOURS: usize = 4096;

/// How many numbers of one colour sequence are read: `ESC [ 1;2;3;...m` with a thousand numbers says no more than one with thirty-two.
const MOST_NUMBERS: usize = 32;

/// Whether `sequence`, as `sequences` takes it, is a colour sequence (SGR): `ESC [`, numbers with `;` or `:` between them, and `m`. Nothing else is one: a `ESC [ ? 2 5 l`, a
/// move of the cursor, a clear, an `ESC ]` string.
fn is_colour(sequence: &str) -> bool {
    sequence.strip_prefix("\u{1b}[").and_then(|rest| rest.strip_suffix('m')).is_some_and(|numbers| numbers.bytes().all(|byte| byte.is_ascii_digit() || byte == b';' || byte == b':'))
}

/// The colour of the words of a line, as far as a command card draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fg {
    /// The colour of the words round it.
    #[default]
    Plain,
    /// One of the sixteen of the terminal's palette (`0..=7`, then the bright ones).
    Ansi(u8),
    /// One of the 256 of the extended palette, from 16 on.
    Palette(u8),
    /// A true colour.
    Rgb(u8, u8, u8),
}

/// What the colour sequences of a line have said so far: the colour of the words, and whether they are bold, dim, in italics or underlined. Nothing else of what a terminal
/// can say with `ESC [ ... m` is kept: a background, a reversal and a concealment are let go, so that a command cannot hide its words or draw over the card's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Style {
    pub fg: Fg,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
}

impl Style {
    /// Whether this is how plain words are drawn.
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    /// Takes in the numbers of one colour sequence: `0` puts everything back, `1` `2` `3` `4` turn bold, dim, italics and the underline on and `22` `23` `24` turn them off, `30` to `37` and
    /// `90` to `97` are the sixteen colours, `38;5;n` one of the 256, `38;2;r;g;b` a true colour and `39` the colour of the words. A number that is none of these is let go.
    pub(crate) fn apply(&mut self, numbers: &[u32]) {
        let mut at = 0;
        while at < numbers.len() {
            match numbers[at] {
                0 => *self = Self::default(),
                1 => self.bold = true,
                2 => self.dim = true,
                3 => self.italic = true,
                4 => self.underline = true,
                22 => (self.bold, self.dim) = (false, false),
                23 => self.italic = false,
                24 => self.underline = false,
                39 => self.fg = Fg::Plain,
                n @ 30..=37 => self.fg = Fg::Ansi((n - 30) as u8),
                n @ 90..=97 => self.fg = Fg::Ansi((n - 90) as u8 + 8),
                // A colour that is the number of the palette or the three of a true colour. The same words for the background (48) and for the line (58) are read
                // and let go, so that their numbers are not taken for the codes that they look like (`48;5;1` is no bold).
                n @ (38 | 48 | 58) => {
                    let kept = n == 38;
                    match numbers.get(at + 1) {
                        Some(5) => {
                            if kept {
                                match numbers.get(at + 2) {
                                    Some(&n) if n < 16 => self.fg = Fg::Ansi(n as u8),
                                    Some(&n) if n < 256 => self.fg = Fg::Palette(n as u8),
                                    _ => {}
                                }
                            }
                            at += 2;
                        }
                        Some(2) => {
                            if kept
                                && let (Some(&r), Some(&g), Some(&b)) = (numbers.get(at + 2), numbers.get(at + 3), numbers.get(at + 4))
                                && r < 256
                                && g < 256
                                && b < 256
                            {
                                self.fg = Fg::Rgb(r as u8, g as u8, b as u8);
                            }
                            at += 4;
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
            at += 1;
        }
    }

    /// The colour sequence that puts a line in this style from plain: nothing for plain words.
    pub(crate) fn sequence(&self) -> String {
        if self.is_plain() {
            return String::new();
        }
        let mut out = String::from("\u{1b}[0");
        for (on, number) in [(self.bold, 1), (self.dim, 2), (self.italic, 3), (self.underline, 4)] {
            if on {
                out.push_str(&format!(";{number}"));
            }
        }
        match self.fg {
            Fg::Plain => {}
            Fg::Ansi(n) if n < 8 => out.push_str(&format!(";{}", 30 + n)),
            Fg::Ansi(n) => out.push_str(&format!(";{}", 90 + n - 8)),
            Fg::Palette(n) => out.push_str(&format!(";38;5;{n}")),
            Fg::Rgb(r, g, b) => out.push_str(&format!(";38;2;{r};{g};{b}")),
        }
        out.push('m');
        out
    }
}

/// The numbers of a colour sequence (`ESC [ 1;31 m`): none is the same as `0`. A number that has parts after colons (`38:5:196`, `38:2::255:0:0`, `4:3`) is read as the
/// terminals that have them read it: a colour is the same colour as with the semicolons, with or without the number of the colour space in it, and the style of an underline
/// is an underline, none being the end of it. A number with more digits than a number holds (`99999999999`) is a code that no terminal has, `u32::MAX`, and not `0`, which ends the style:
/// a terminal that reads such a number keeps it as the largest it can and does nothing for it, so the colours round it go on as they were.
fn numbers_of(sequence: &str) -> Vec<u32> {
    let body = sequence.trim_start_matches("\u{1b}[").trim_end_matches('m');
    if body.is_empty() {
        return vec![0];
    }
    let mut out = Vec::new();
    for group in body.split(';').take(MOST_NUMBERS) {
        // A part with nothing in it is `0`; one that is only digits and does not fit is the largest number (`is_colour` lets nothing else through).
        let mut parts = group.split(':').map(|part| if part.is_empty() { 0 } else { part.parse::<u32>().unwrap_or(u32::MAX) });
        let first = parts.next().unwrap_or(0);
        if !group.contains(':') {
            out.push(first);
            continue;
        }
        let rest: Vec<u32> = parts.collect();
        match (first, rest.as_slice()) {
            (38 | 48 | 58, [5, n]) => out.extend([first, 5, *n]),
            (38 | 48 | 58, [2, r, g, b]) | (38 | 48 | 58, [2, _, r, g, b]) => out.extend([first, 2, *r, *g, *b]),
            (4, [0]) => out.push(24),
            (4, _) => out.push(4),
            _ => {}
        }
    }
    out
}

/// Whether a character is a control that a screen does nothing with: the line break and the tab are text, and so is a carriage return that a line break follows.
fn is_dead(ch: char) -> bool {
    ch.is_control() && ch != '\n' && ch != '\t'
}

/// Whether `text` holds nothing that `colours_kept` takes out: no escape sequence, no dead control, no carriage return that is not followed by a line break.
fn is_clean(text: &str) -> bool {
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() != Some(&'\n') {
                return false;
            }
        } else if is_dead(ch) {
            return false;
        }
    }
    true
}

/// What `colours_kept` has made so far, and how the colours stand in it.
struct Kept {
    out: String,
    /// What the colour sequences that came before this place have made of the style.
    style: Style,
    /// What the line that is being written has said of it by itself: a line that does not say what the colours are as it begins is read as plain until it does.
    line: Style,
    /// How many colour sequences are in `out`, those the text had and those that were put in.
    colours: usize,
    /// Whether the next word begins a line.
    begins: bool,
}

impl Kept {
    /// The words between two sequences: a line break begins a line, and the first word of a line that is not plain says what the colours are again.
    fn words(&mut self, piece: &str) {
        let mut chars = piece.chars().peekable();
        while let Some(ch) = chars.next() {
            // A carriage return stays where a line break follows it, as `acp::wire::inert` leaves it; any other control is let go.
            let drop = if ch == '\r' { chars.peek() != Some(&'\n') } else { is_dead(ch) };
            if drop {
                continue;
            }
            match ch {
                '\n' => {
                    self.begins = true;
                    self.line = Style::default();
                }
                '\r' => {}
                _ if self.begins => {
                    self.begins = false;
                    if self.style != self.line && self.colours < MOST_COLOURS {
                        self.out.push_str(&self.style.sequence());
                        self.line = self.style;
                        self.colours += 1;
                    }
                }
                _ => {}
            }
            self.out.push(ch);
        }
    }
}

/// `text` with every escape sequence taken out but the colours of it (`ESC [ ... m`), and the controls that a screen does nothing with (what `acp::wire::inert` leaves out), for the output
/// of a command that a card draws in its colours. The colours that stand at the start of a line are put there again at the start of each line that follows, so that every line is
/// read by itself, whichever lines of the output a card keeps (the head of it and the end of it). The text without its colours is what `without_escapes` makes of it.
pub(crate) fn colours_kept(text: &str) -> Cow<'_, str> {
    let mut found = sequences(text).peekable();
    if found.peek().is_none() && is_clean(text) {
        return Cow::Borrowed(text);
    }
    let mut kept = Kept { out: String::with_capacity(text.len()), style: Style::default(), line: Style::default(), colours: 0, begins: true };
    let mut from = 0;
    for (at, len) in found {
        kept.words(&text[from..at]);
        let sequence = &text[at..at + len];
        if is_colour(sequence) && kept.colours < MOST_COLOURS {
            let numbers = numbers_of(sequence);
            kept.style.apply(&numbers);
            kept.line.apply(&numbers);
            kept.out.push_str(sequence);
            kept.colours += 1;
        }
        from = at + len;
    }
    kept.words(&text[from..]);
    Cow::Owned(kept.out)
}

// ---- the lines of a command's output with their colours -------------------------------------------------------------------

/// One line of what a command printed, as a window is told it where it has colours in it: its words (what `without_escapes` makes of the line, no escape in them) and the
/// stretches of them that are not plain, each as where it begins and ends in the words (bytes) and how it is drawn. The runs are in order and apart, and none is plain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inked {
    pub text: String,
    pub runs: Vec<(usize, usize, Style)>,
}

/// How many lines a text gives at the most, how long a line of them is at the most (the longest line that a card keeps whole), and how many runs a line keeps: what is more is
/// drawn plain, so that a command that paints every letter of a megabyte tells a few thousand numbers and no more.
pub const MOST_INKED: usize = 400;
const MOST_INKED_LINE: usize = 2000;
const MOST_RUNS: usize = 64;

/// The lines of `text` that have colours in them, each as its words and its runs (`Inked`): a line with no colour is none of them. The colours are read by `colours_kept`, so
/// that what is no colour is gone and each line says the colour that it began in; the lines are those that `str::lines` makes, as the lines of a card are.
pub fn inked_lines(text: &str) -> Vec<Inked> {
    if !text.contains('\u{1b}') {
        return Vec::new();
    }
    let kept = colours_kept(text);
    kept.lines().filter_map(inked_line).take(MOST_INKED).collect()
}

/// One line of what `colours_kept` made, as its words and its runs: none when none of its words has a colour, and none when it is longer than a card keeps whole.
fn inked_line(line: &str) -> Option<Inked> {
    let (mut text, mut runs) = (String::new(), Vec::new());
    let (mut style, mut began, mut at) = (Style::default(), 0, 0);
    // The words that stand since the last colour sequence wear the style that stood then; plain words are no run.
    let close = |text: &str, runs: &mut Vec<(usize, usize, Style)>, style: Style, began: usize| {
        if !style.is_plain() && text.len() > began && runs.len() < MOST_RUNS {
            runs.push((began, text.len(), style));
        }
    };
    for (place, len) in sequences(line) {
        text.push_str(&line[at..place]);
        let sequence = &line[place..place + len];
        if is_colour(sequence) {
            close(&text, &mut runs, style, began);
            style.apply(&numbers_of(sequence));
            began = text.len();
        }
        at = place + len;
    }
    text.push_str(&line[at..]);
    close(&text, &mut runs, style, began);
    (!runs.is_empty() && text.len() <= MOST_INKED_LINE).then_some(Inked { text, runs })
}

#[cfg(test)]
#[path = "colours_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "colour_number_tests.rs"]
mod number_tests;
