//! What of a saved reply is read aloud from a chosen paragraph, and the pieces that are said one at a time.
//!
//! A reply is cut into UNITS the way a person sees its paragraphs: a paragraph, a heading, one item of a list, a quotation. A unit that has words
//! is cut again into PIECES of about a sentence each, which is what the voice is given, one after the other: a pause or a stop is then at most a
//! sentence from where it was asked, and a reading that goes on says that one sentence again and nothing before it. What is no words (code, a table,
//! the output of a program, what a fold or a tag of thought hides) is a unit that is left out and kept in its place, so that a selection that begins
//! in it has a unit to start from, and the reading starts at the next one that has words.
//!
//! Nothing here knows of a window, a Thread or a voice: the reply is a string and the answer is plain data, so that the same cut is made for a reply that
//! was just said, one that came back from the session's history and one that was restored, and a test runs it with no devices.

use crate::voice::turns::{closes_fence, is_log_line, is_rule, is_table_row, language_of, opens_fence, plain, strip_bullet, with_stop};

/// How many letters a piece has at most: a sentence that is longer is cut at a comma, a colon or a space, so that a stop is never far from a place where
/// the voice could take it up again.
const PIECE_MOST: usize = 260;

/// Join a shorter piece to the next when both fit and use the same language.
const PIECE_LEAST: usize = 24;

/// How many letters of the beginning of a selection are looked for in the units: enough to tell two paragraphs apart, few enough to be found when the
/// screen drew a link or a long word differently from how it is cut here.
const HEAD: usize = 40;

/// What a unit is, for the words of the reply that are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Words,
    Heading,
    Item,
    Quote,
}

/// Why a unit is not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Left {
    /// A block of code between fences.
    Code,
    /// The rows of a table.
    Table,
    /// Lines that a program printed (a stack, a diff, a log).
    Log,
    /// What a fold that is shut, or a tag of thought, keeps from the screen.
    Hidden,
}

/// What of the reply was not read, for the line that says so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LeftOut {
    pub code: bool,
    pub table: bool,
    pub log: bool,
    pub hidden: bool,
}

impl LeftOut {
    pub(crate) fn any(self) -> bool {
        self.code || self.table || self.log || self.hidden
    }
}

/// A part of what is said that the voice is given at once, and the language it is in (as a tag, or empty where its letters tell none): the voice follows the
/// words, and the language is the tie-breaker for the ones that do not show their own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    /// The unit of the reply that the piece is from.
    pub unit: usize,
    pub text: String,
    pub language: String,
}

/// One paragraph of the reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unit {
    pub kind: Kind,
    /// Why it is not read: none for a unit that has words.
    pub left: Option<Left>,
    /// The letters and digits of what the screen draws of it, in lower case and nothing else (`folded`): what a selection of it is looked for in.
    key: String,
    /// What is said of it: plain sentences, empty where it is not read.
    words: String,
}

impl Unit {
    pub(crate) fn is_read(&self) -> bool {
        self.left.is_none() && !self.words.is_empty()
    }
}

/// A reply, cut for reading.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Passage {
    units: Vec<Unit>,
    left_out: LeftOut,
    /// The language of the reply as a whole: the tie-breaker of every unit that does not show its own.
    language: String,
}

/// The letters and digits of `words`, in lower case and nothing else. What the screen draws of a paragraph and what a selection of it gives back differ in
/// marks, spaces and line breaks (a link, a bullet, a table's bars), so two texts that say the same words are the same once they are folded.
pub(crate) fn folded(words: &str) -> String {
    words.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The unit being gathered while the lines of the reply are read.
struct Open {
    kind: Kind,
    left: Option<Left>,
    lines: Vec<String>,
}

impl Passage {
    /// The reply cut for reading. `person` is the language the person speaks (`ru-RU`), the tie-breaker for a text that does not show its own.
    pub(crate) fn of(reply: &str, person: &str) -> Passage {
        let mut units: Vec<Unit> = Vec::new();
        let mut left_out = LeftOut::default();
        let mut open: Option<Open> = None;
        let mut fence: Option<(char, usize)> = None;
        // The closing tag of what is hidden, while it is, and whether a shut fold has not shown its summary yet.
        let mut hidden: Option<&'static str> = None;
        let mut summary_pending = false;

        let flush = |open: &mut Option<Open>, units: &mut Vec<Unit>, left_out: &mut LeftOut| {
            if let Some(done) = open.take()
                && let Some(unit) = unit_of(done, left_out)
            {
                units.push(unit);
            }
        };
        // A heading of its own: the summary of a fold, a line of `#`.
        let heading = |words: String, units: &mut Vec<Unit>, left_out: &mut LeftOut| {
            if let Some(unit) = unit_of(Open { kind: Kind::Heading, left: None, lines: vec![words] }, left_out) {
                units.push(unit);
            }
        };

        for raw in reply.lines() {
            let line = raw.trim_end();
            let bare = line.trim_start();
            if let Some((mark, size)) = fence {
                gather(&mut open, Kind::Words, Some(Left::Code), bare);
                if closes_fence(bare, mark, size) {
                    fence = None;
                    flush(&mut open, &mut units, &mut left_out);
                }
                continue;
            }
            if let Some(close) = hidden {
                // The summary of a shut fold is on the screen where its body is not: it is read as a heading, in its place.
                if summary_pending && let Some(summary) = summary_of(bare) {
                    flush(&mut open, &mut units, &mut left_out);
                    heading(summary, &mut units, &mut left_out);
                    summary_pending = false;
                }
                gather(&mut open, Kind::Words, Some(Left::Hidden), bare);
                if bare.to_ascii_lowercase().contains(close) {
                    hidden = None;
                    summary_pending = false;
                    flush(&mut open, &mut units, &mut left_out);
                }
                continue;
            }
            if let Some(opened) = opens_fence(bare) {
                flush(&mut open, &mut units, &mut left_out);
                fence = Some(opened);
                gather(&mut open, Kind::Words, Some(Left::Code), bare);
                continue;
            }
            if let Some(close) = hiding_tag(bare) {
                flush(&mut open, &mut units, &mut left_out);
                let fold = close == "</details>";
                let summary = if fold { summary_of(bare) } else { None };
                let shown = summary.is_some();
                if let Some(summary) = summary {
                    heading(summary, &mut units, &mut left_out);
                }
                gather(&mut open, Kind::Words, Some(Left::Hidden), bare);
                if closes_on_its_line(bare, close) {
                    flush(&mut open, &mut units, &mut left_out);
                } else {
                    hidden = Some(close);
                    summary_pending = fold && !shown;
                }
                continue;
            }
            if bare.is_empty() || is_rule(bare) {
                flush(&mut open, &mut units, &mut left_out);
                continue;
            }
            if is_table_row(bare) {
                continue_left(&mut open, &mut units, &mut left_out, Left::Table, bare);
                continue;
            }
            if is_log_line(bare) {
                continue_left(&mut open, &mut units, &mut left_out, Left::Log, bare);
                continue;
            }
            if let Some(words) = heading_of(bare) {
                flush(&mut open, &mut units, &mut left_out);
                heading(words.to_string(), &mut units, &mut left_out);
                continue;
            }
            if bare.starts_with('>') {
                if open.as_ref().is_none_or(|current| current.kind != Kind::Quote || current.left.is_some()) {
                    flush(&mut open, &mut units, &mut left_out);
                }
                gather(&mut open, Kind::Quote, None, bare);
                continue;
            }
            if strip_bullet(bare).len() != bare.len() {
                flush(&mut open, &mut units, &mut left_out);
                gather(&mut open, Kind::Item, None, bare);
                continue;
            }
            // What goes on under an item, indented, is the item's own words; anything else is a paragraph of its own.
            let indented = line.len() - bare.len() >= 2;
            match open.as_ref() {
                Some(current) if current.left.is_none() && current.kind == Kind::Item && indented => gather(&mut open, Kind::Item, None, bare),
                Some(current) if current.left.is_none() && current.kind == Kind::Words => gather(&mut open, Kind::Words, None, bare),
                _ => {
                    flush(&mut open, &mut units, &mut left_out);
                    gather(&mut open, Kind::Words, None, bare);
                }
            }
        }
        flush(&mut open, &mut units, &mut left_out);

        let language = language_of(&units.iter().filter(|unit| unit.is_read()).map(|unit| unit.words.as_str()).collect::<Vec<_>>().join(" "), person).unwrap_or_default();
        Passage { units, left_out, language }
    }

    #[cfg(test)]
    pub(crate) fn units(&self) -> &[Unit] {
        &self.units
    }

    /// What of the reply is not read, anywhere in it.
    pub(crate) fn left_out(&self) -> LeftOut {
        self.left_out
    }

    /// The first unit from `unit` on that has words, or none where the rest of the reply is not read.
    #[cfg(test)]
    pub(crate) fn readable_from(&self, unit: usize) -> Option<usize> {
        (unit..self.units.len()).find(|at| self.units[*at].is_read())
    }

    /// What the voice is given, in order, from the first unit at or after `unit` that has words to the end of the reply. Empty where there is nothing to read.
    pub(crate) fn pieces_from(&self, unit: usize) -> Vec<Piece> {
        let mut pieces = Vec::new();
        // Keep every copy in the selection map. A selection in a replay
        // ends at that copy's boundary, even when it begins partway through.
        let width = one_copy(&self.units).len();
        if unit >= self.units.len() {
            return pieces;
        }
        let end = unit - unit % width + width;
        for (at, one) in self.units[..end].iter().enumerate().skip(unit) {
            if !one.is_read() {
                continue;
            }
            // The language of a paragraph that shows its own, and the reply's where it does not: a sentence of a few words in Cyrillic with no letter of its own
            // is said in the voice that the rest of its paragraph has.
            let language = language_of(&one.words, &self.language).unwrap_or_else(|| self.language.clone());
            for (text, tag) in cut_pieces(&one.words, &language) {
                pieces.push(Piece { unit: at, text, language: tag });
            }
        }
        pieces
    }

    /// The unit that a selection begins in, for the words `selected` that the screen gave back for it. A selection is looked for by its first letters, as the
    /// screen draws them (`folded`); where several units have them (a word that is in many paragraphs), the one whose own ending is the beginning of the selection
    /// is taken, and then the one nearest where the pointer was in the reply: `estimate` is how far down the reply that was, from 0 to 1, when it is known.
    /// None where the words are in no unit (a selection that began in another reply).
    pub(crate) fn locate(&self, selected: &str, estimate: Option<f32>) -> Option<usize> {
        let first = selected.lines().map(str::trim).find(|line| !line.is_empty())?;
        let first = strip_bullet(first);
        let head: String = folded(first).chars().take(HEAD).collect();
        if head.is_empty() {
            return None;
        }
        let whole = folded(selected);
        let total: usize = self.units.iter().map(|unit| unit.key.chars().count()).sum();
        // Every place a unit has the head at, as the unit and how far from the beginning of the reply (in letters).
        let mut before = 0;
        let mut found: Vec<(usize, usize, bool)> = Vec::new();
        for (at, unit) in self.units.iter().enumerate() {
            if let Some(place) = unit.key.find(&head) {
                let rest = &unit.key[place..];
                // Where the selection ends in this unit it is all of it a beginning of what is left; where it goes on, what is left of the unit is a beginning of it.
                let fits = if whole.len() <= rest.len() { rest.starts_with(&whole) } else { whole.starts_with(rest) };
                found.push((at, before + unit.key[..place].chars().count(), fits));
            }
            before += unit.key.chars().count();
        }
        if found.is_empty() {
            return None;
        }
        let fitting: Vec<(usize, usize, bool)> = found.iter().copied().filter(|(_, _, fits)| *fits).collect();
        let among = if fitting.is_empty() { found } else { fitting };
        match (estimate, among.len()) {
            (_, 1) => Some(among[0].0),
            (Some(estimate), _) if total > 0 => {
                let wanted = (estimate.clamp(0.0, 1.0) * total as f32) as i64;
                among.into_iter().min_by_key(|(_, place, _)| (*place as i64 - wanted).abs()).map(|(at, ..)| at)
            }
            _ => Some(among[0].0),
        }
    }

    /// The unit that stands `fraction` of the way down the reply (0 is the first, 1 the last), by the letters each has: for a selection that is found in none.
    pub(crate) fn unit_at(&self, fraction: f32) -> Option<usize> {
        let total: usize = self.units.iter().map(|unit| unit.key.chars().count()).sum();
        if self.units.is_empty() {
            return None;
        }
        let wanted = (fraction.clamp(0.0, 1.0) * total as f32) as usize;
        let mut before = 0;
        for (at, unit) in self.units.iter().enumerate() {
            before += unit.key.chars().count();
            if wanted < before {
                return Some(at);
            }
        }
        Some(self.units.len() - 1)
    }
}

/// The marks of a line as it is added to the unit that is being gathered.
fn gather(open: &mut Option<Open>, kind: Kind, left: Option<Left>, line: &str) {
    match open {
        Some(current) => current.lines.push(line.to_string()),
        None => *open = Some(Open { kind, left, lines: vec![line.to_string()] }),
    }
}

/// A line of a table or of a program's output, which joins the lines of its own kind that came before it and ends what else was being gathered.
fn continue_left(open: &mut Option<Open>, units: &mut Vec<Unit>, left_out: &mut LeftOut, left: Left, line: &str) {
    if open.as_ref().is_none_or(|current| current.left != Some(left))
        && let Some(done) = open.take()
        && let Some(unit) = unit_of(done, left_out)
    {
        units.push(unit);
    }
    gather(open, Kind::Words, Some(left), line);
}

/// A stream can replay a complete reply. Require exact equality across
/// the whole sequence so a refrain inside a longer answer stays in place.
fn one_copy<T: PartialEq>(all: &[T]) -> &[T] {
    for width in 1..=all.len() / 2 {
        if all.len().is_multiple_of(width) && all[width..] == all[..all.len() - width] {
            return &all[..width];
        }
    }
    all
}

/// The unit that a gathered block makes, or none where it has nothing (a heading of marks only).
fn unit_of(done: Open, left_out: &mut LeftOut) -> Option<Unit> {
    match done.left {
        Some(left) => {
            match left {
                Left::Code => left_out.code = true,
                Left::Table => left_out.table = true,
                Left::Log => left_out.log = true,
                Left::Hidden => left_out.hidden = true,
            }
            // What is left out is still found by its words: a selection that begins in a block of code starts the reading after it.
            let key = folded(&done.lines.join(" "));
            Some(Unit { kind: done.kind, left: Some(left), key, words: String::new() })
        }
        None => {
            let drawn = one_copy(&done.lines).iter().map(|line| plain(line)).filter(|words| !words.is_empty()).collect::<Vec<_>>().join(" ");
            if drawn.is_empty() {
                return None;
            }
            let key = folded(&drawn);
            let words = if drawn.ends_with(is_wide_stop) { drawn } else { with_stop(drawn) };
            Some(Unit { kind: done.kind, left: None, key, words })
        }
    }
}

/// The words of a heading line (`## Title`), or none where the line is not one.
fn heading_of(line: &str) -> Option<&str> {
    let marks = line.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&marks) {
        return None;
    }
    let rest = &line[marks..];
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| rest.trim().trim_end_matches('#').trim_end())
}

/// The tags whose inside the screen does not show: the closing tag of the one that `line` opens, where it opens one. A fold is shut unless its tag says
/// `open`, and a tag of thought is never shown as words.
fn hiding_tag(line: &str) -> Option<&'static str> {
    let lower = line.to_ascii_lowercase();
    for (open, close) in [("<think>", "</think>"), ("<thinking>", "</thinking>"), ("<thought>", "</thought>"), ("<reasoning>", "</reasoning>")] {
        if lower.starts_with(open) {
            return Some(close);
        }
    }
    if lower.starts_with("<details") && !lower.split('>').next().is_some_and(|tag| tag.split_whitespace().any(|word| word == "open")) {
        return Some("</details>");
    }
    None
}

/// Whether the closing tag is on the line that opens, after it.
fn closes_on_its_line(line: &str, close: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    match lower.find('>') {
        Some(at) => lower[at..].contains(close),
        None => false,
    }
}

/// What the `<summary>` of the line says, without its tags, where the line has one.
fn summary_of(line: &str) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    let start = lower.find("<summary>")? + "<summary>".len();
    let end = lower[start..].find("</summary>").map_or(line.len(), |at| start + at);
    let words = line[start..end].trim();
    (!words.is_empty()).then(|| words.to_string())
}

fn is_wide_stop(c: char) -> bool {
    matches!(c, '。' | '！' | '？')
}

fn is_stop(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '\u{2026}') || is_wide_stop(c)
}

/// Whether the word before a full stop is one that a sentence goes on after (`Dr. Smith`): a short list that a person who writes in English or Russian meets
/// every day. A wrong guess costs a pause, never a word.
fn abbreviation(before: &str) -> bool {
    let word: String = before.chars().rev().take_while(|c| c.is_alphabetic()).collect::<Vec<_>>().into_iter().rev().collect::<String>().to_lowercase();
    matches!(
        word.as_str(),
        "mr" | "mrs" | "ms" | "dr" | "prof" | "sr" | "jr" | "st" | "vs" | "fig" | "eg" | "ie" | "approx" | "no" | "cf" | "г" | "гг" | "ул" | "им" | "др" | "пр" | "см" | "рис" | "стр" | "тыс" | "млн" | "руб" | "напр" | "т"
    )
}

/// The sentences of `words`, each as the voice is given it: cut after a full stop, a question mark, an exclamation mark or an ellipsis that a space follows
/// and a new sentence begins after, then the long ones cut again and the short ones joined to the next.
fn cut_pieces(words: &str, hint: &str) -> Vec<(String, String)> {
    let chars: Vec<(usize, char)> = words.char_indices().collect();
    let mut sentences: Vec<&str> = Vec::new();
    let (mut start, mut at) = (0usize, 0usize);
    while at < chars.len() {
        let (byte, c) = chars[at];
        if !is_stop(c) {
            at += 1;
            continue;
        }
        // The run of marks that ends the sentence together (`?!`, `...`, `.)`, `."`).
        let mut end = at + 1;
        while end < chars.len() && (is_stop(chars[end].1) || matches!(chars[end].1, ')' | ']' | '"' | '\'' | '\u{BB}' | '\u{201D}' | '\u{2019}')) {
            end += 1;
        }
        let stop_at = chars.get(end).map_or(words.len(), |(byte, _)| *byte);
        let ends = match chars.get(end) {
            None => true,
            Some((_, next)) if next.is_whitespace() => {
                let after = chars[end..].iter().map(|(_, c)| *c).find(|c| !c.is_whitespace());
                // A full stop that a small letter follows is the end of an abbreviation, not of a sentence; so is one after `Dr`.
                let plain_stop = c == '.' && !chars[at + 1..end].iter().any(|(_, c)| is_stop(*c));
                !(plain_stop && (after.is_some_and(char::is_lowercase) || abbreviation(&words[start..byte])))
            }
            Some(_) => is_wide_stop(c),
        };
        if ends {
            let sentence = words[start..stop_at].trim();
            if !sentence.is_empty() {
                sentences.push(sentence);
            }
            start = stop_at;
        }
        at = end;
    }
    let rest = words[start..].trim();
    if !rest.is_empty() {
        sentences.push(rest);
    }

    let mut cut: Vec<String> = Vec::new();
    for sentence in sentences {
        cut.extend(split_long(sentence));
    }
    // Both desktop adapters pick one installed voice per utterance. Keep a
    // missing language confined to its own sentence, even in a short reply.
    let mut joined: Vec<(String, String)> = Vec::new();
    for piece in cut {
        let tag = language_of(&piece, hint).unwrap_or_else(|| hint.to_string());
        if let Some((short, previous)) = joined.last_mut()
            && *previous == tag
            && short.chars().count() < PIECE_LEAST
            && short.chars().count() + 1 + piece.chars().count() <= PIECE_MOST
        {
            short.push(' ');
            short.push_str(&piece);
        } else {
            joined.push((piece, tag));
        }
    }
    joined
}

/// A sentence of more than `PIECE_MOST` letters, cut at the last comma, semicolon, colon or space that stands before the limit, again and again.
fn split_long(sentence: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = sentence.trim();
    while rest.chars().count() > PIECE_MOST {
        let limit = rest.char_indices().nth(PIECE_MOST).map_or(rest.len(), |(byte, _)| byte);
        let head = &rest[..limit];
        let cut = head
            .rfind([',', ';', ':'])
            .filter(|at| *at >= limit / 3)
            .map(|at| at + 1)
            .or_else(|| head.rfind(char::is_whitespace).filter(|at| *at > 0))
            .unwrap_or(limit);
        out.push(rest[..cut].trim().to_string());
        rest = rest[cut..].trim_start();
    }
    if !rest.is_empty() {
        out.push(rest.to_string());
    }
    out
}

#[cfg(test)]
mod tests;
