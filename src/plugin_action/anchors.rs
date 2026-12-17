//! The chips that stand inside the words of a draft, and what becomes of them when a plugin rewrites the words.
//!
//! A chip of the field (an `@` mention of a file, a folder, a diff, a link) is one piece of the text that the field holds as an inline token: its words, the id that says what it stands for, and the short name that
//! it shows. A plugin that is given the draft is never given a chip's words or its path. It is given a MARK in their place (one letter of the private-use block, which no one types), and the kind and the short name of
//! what the chip stands for. What it answers must hold every mark exactly once and no other, and then each chip stands again where its mark stood, with the same words, the same id and the same name: a rewrite can
//! move a chip, and never lose one, copy one or make one up. The attachments of the draft, its citations and its pictures are not in the words at all, and are not looked at here: they stay where they are.
//!
//! This file is pure: words and chips in, a masked text out, and an answer back to words and chips. The field is written by `chat_ui::plugin_acts`.

use crate::scrollsave::SavedChip;
use std::ops::Range;

/// The letter of the first mark, and how many marks there are: a draft with more chips than this is not given to a plugin.
pub const MARK_FIRST: u32 = 0xE000;
pub const MAX_CHIPS: usize = 64;

/// A mark and the chip that it stands for, with the words that the chip stood for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub mark: char,
    pub chip: SavedChip,
    /// The words of the chip as the field held them (`@src/main.rs `), put back where the mark stands.
    pub words: String,
}

impl Anchor {
    /// What the chip stands for, as a plugin is told: the word before the first colon of its id (`file`, `folder`, `diff`, `url`...), or `chip` for an id that has none. Nothing after the colon is told: it
    /// is a path or an address.
    pub fn kind(&self) -> &str {
        match self.chip.id.split_once(':') {
            Some((kind, _)) if !kind.is_empty() && kind.len() <= 16 && kind.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_') => kind,
            _ => "chip",
        }
    }
}

/// The words of a stretch of the draft with each chip in it taken out for its mark, and the chips that were taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Masked {
    pub text: String,
    pub anchors: Vec<Anchor>,
}

/// Why words and chips cannot be given to a plugin or taken back from its answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The stretch is not the words of the draft (it is outside them, or does not begin and end on a character).
    Range,
    /// A chip lies half inside the stretch: the words that are selected cut it.
    Split,
    /// A chip overlaps another, or stands where its words are not: the field does not keep chips like that, so none is trusted.
    Chips,
    /// There are more chips in the stretch than there are marks.
    TooMany,
    /// The words hold a letter of the private-use block that a mark would be taken for.
    Marked,
    /// The answer has a mark that it was not given.
    Invented(char),
    /// The answer has a mark twice.
    Twice(char),
    /// The answer has no mark that it was given.
    Lost(char),
    /// The answer puts a letter against a chip so that the two are one character on the screen: the chip would not be a chip when it came back.
    Joined(char),
}

impl Trouble {
    /// What is said of it to a person, short: the draft cannot be given, or the plugin did something to a chip that is not allowed.
    pub fn words(self) -> String {
        match self {
            Trouble::Range | Trouble::Chips => tr!("The draft changed, so it was not sent to the plugin").to_string(),
            Trouble::Split => tr!("A chip of the draft is half selected: select all of it or none of it").to_string(),
            Trouble::TooMany => tr!("The draft has too many chips for a plugin: select a part of it").to_string(),
            Trouble::Marked => tr!("The words hold a character that is kept for chips").to_string(),
            Trouble::Invented(_) | Trouble::Twice(_) | Trouble::Lost(_) | Trouble::Joined(_) => tr!("It did not keep the chips of the draft as they were").to_string(),
        }
    }
}

fn is_mark(ch: char) -> bool {
    (MARK_FIRST..MARK_FIRST + MAX_CHIPS as u32).contains(&(ch as u32))
}

/// The words of `text` in `range` with each chip of `chips` that stands in them taken out for its mark. `chips` are the field's, in order of place. A chip outside the stretch is not looked at; a chip that lies
/// half in it is refused.
pub fn mask(text: &str, range: Range<usize>, chips: &[SavedChip]) -> Result<Masked, Trouble> {
    let words = text.get(range.clone()).ok_or(Trouble::Range)?;
    let mut out = String::with_capacity(words.len());
    let mut anchors: Vec<Anchor> = Vec::new();
    let mut at = range.start;
    for chip in chips {
        if chip.end <= range.start || chip.start >= range.end {
            continue;
        }
        if chip.start < range.start || chip.end > range.end {
            return Err(Trouble::Split);
        }
        if chip.start >= chip.end || chip.start < at {
            return Err(Trouble::Chips);
        }
        if anchors.len() >= MAX_CHIPS {
            return Err(Trouble::TooMany);
        }
        let held = text.get(chip.start..chip.end).ok_or(Trouble::Chips)?;
        out.push_str(&text[at..chip.start]);
        let mark = char::from_u32(MARK_FIRST + anchors.len() as u32).ok_or(Trouble::TooMany)?;
        out.push(mark);
        anchors.push(Anchor { mark, chip: chip.clone(), words: held.to_string() });
        at = chip.end;
    }
    out.push_str(&text[at..range.end]);
    if out.chars().filter(|ch| is_mark(*ch)).count() != anchors.len() {
        return Err(Trouble::Marked);
    }
    Ok(Masked { text: out, anchors })
}

/// The words that an answer comes to, and the chips in them: `chips` stand at the places of the new words, counted from the start of `text`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rebuilt {
    pub text: String,
    pub chips: Vec<SavedChip>,
}

impl Masked {
    /// The answer of a plugin to these words, with each mark put back as the chip that it stood for. The answer holds every mark once; it may move them, and it may not drop one, say one twice or say
    /// another. A mark that stands against a letter that would join it into one character (a mark that is followed by an accent) is refused, for the chip could not stand there.
    pub fn rebuild(&self, answer: &str) -> Result<Rebuilt, Trouble> {
        let mut seen = vec![false; self.anchors.len()];
        let mut text = String::with_capacity(answer.len());
        let mut chips: Vec<SavedChip> = Vec::with_capacity(self.anchors.len());
        let mut marks: Vec<char> = Vec::with_capacity(self.anchors.len());
        for ch in answer.chars() {
            if !is_mark(ch) {
                text.push(ch);
                continue;
            }
            let number = (ch as u32 - MARK_FIRST) as usize;
            let Some(anchor) = self.anchors.get(number) else { return Err(Trouble::Invented(ch)) };
            if std::mem::replace(&mut seen[number], true) {
                return Err(Trouble::Twice(ch));
            }
            let start = text.len();
            text.push_str(&anchor.words);
            chips.push(SavedChip { start, end: text.len(), id: anchor.chip.id.clone(), label: anchor.chip.label.clone() });
            marks.push(ch);
        }
        if let Some(lost) = seen.iter().position(|seen| !seen) {
            return Err(Trouble::Lost(self.anchors[lost].mark));
        }
        // What follows a chip is looked at once the whole answer is made: a letter that joins the chip's last character is known only then.
        if let Some(at) = chips.iter().position(|chip| !crate::graphemes::is_edge(&text, chip.start) || !crate::graphemes::is_edge(&text, chip.end)) {
            return Err(Trouble::Joined(marks[at]));
        }
        Ok(Rebuilt { text, chips })
    }
}

/// The draft `text` with the stretch `range` of it replaced by `now`, and every chip of the draft where it stands after that: those before the stretch as they were, those in `now` at their new places, and
/// those after it moved by as much as the words grew or shrank. The chips of the stretch that `mask` took out are the ones that `now` has. None where `range` is not a stretch of the words.
pub fn replaced(text: &str, range: Range<usize>, chips: &[SavedChip], now: &Rebuilt) -> Option<(String, Vec<SavedChip>)> {
    let (before, after) = (text.get(..range.start)?, text.get(range.end..)?);
    text.get(range.clone())?;
    let mut out = String::with_capacity(before.len() + now.text.len() + after.len());
    out.push_str(before);
    out.push_str(&now.text);
    out.push_str(after);
    let moved = |chip: &SavedChip, start: usize| SavedChip { start, end: start + (chip.end - chip.start), id: chip.id.clone(), label: chip.label.clone() };
    let mut kept: Vec<SavedChip> = Vec::with_capacity(chips.len() + now.chips.len());
    kept.extend(chips.iter().filter(|chip| chip.end <= range.start).cloned());
    kept.extend(now.chips.iter().map(|chip| moved(chip, chip.start + range.start)));
    let behind = range.start + now.text.len();
    kept.extend(chips.iter().filter(|chip| chip.start >= range.end).map(|chip| moved(chip, chip.start - range.end + behind)));
    Some((out, kept))
}
