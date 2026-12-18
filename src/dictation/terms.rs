//! What a person's corrected words (`[[voice_term]]`, `config::voice_terms`) do to the words that dictation heard, before they are typed.
//!
//! The order is fixed and it is the whole safety of it:
//!
//! 1. What the words MEAN is decided first, on the words as they were heard: the send word that ends them is taken off and Return is asked for
//!    (`dictation::typing`). Nothing below can add, take away or move that: a correction changes the text and never `send`.
//! 2. Words that are typed into a Terminal, or into a line that is a command (a Thread's draft that begins with `/`, `!` or `#`), are not changed at all.
//! 3. In a message, the entries of the project the words are typed in come first, then the entries for all projects; an entry of a project that was
//!    taken out of the list is not used. Only whole words are changed, leftmost first and the longest entry where two begin at one word, each word
//!    once: what an entry puts in is never read again (so one entry cannot turn into another, and none repeats itself).
//! 4. A piece that is a path, an address, a flag, a variable, code or a mention is left as it is, and no match reaches across it (`guard`).
//!
//! An entry is used only if the rule that keeps entries (`voice_terms::admit`) would keep it, so a list that was not read through `settle` cannot turn a phrase into a
//! command either. This module reads and writes nothing: the draft, the Terminal and the file are the caller's.

pub mod book;
mod guard;
pub mod learn;

use crate::config::VoiceTerm;
use crate::config::voice_terms::{Admitted, COMMAND_MARKS, admit, same_place, words_of};
use guard::{Piece, pieces};
use std::ops::Range;

/// What the words are typed into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A message of a Thread: prose that a person reads.
    Prose,
    /// A Terminal, a line that a program runs (a draft that begins with `/`, `!` or `#`), or code in a draft (a fenced block, a span between backticks): never changed.
    Command,
}

/// What the words that are written over `range` of `draft` are typed into: a message that a person reads, or what a program reads. The draft that the words make begins with a mark of a
/// command (a draft that begins so is a command, and what is dictated into it is part of it), and words that go into a fenced block or between two backticks of their line are code.
pub fn kind_at(draft: &str, range: Range<usize>, words: &str) -> Kind {
    let before = draft.get(..range.start).unwrap_or(draft);
    let after = draft.get(range.end..).unwrap_or("");
    let first = match before.trim_start().chars().next() {
        Some(first) => Some(first),
        None => words.trim_start().chars().next().or_else(|| after.trim_start().chars().next()),
    };
    if first.is_some_and(|first| COMMAND_MARKS.contains(&first)) {
        return Kind::Command;
    }
    if before.matches("```").count() % 2 == 1 {
        return Kind::Command;
    }
    let line = before.rsplit('\n').next().unwrap_or("").replace("```", "");
    if line.matches('`').count() % 2 == 1 { Kind::Command } else { Kind::Prose }
}

/// What the corrected words that are kept say, for the words of one talk and the project it was begun in: an owned copy, taken when the words come, so that what is offered after a
/// correction is offered against what was kept when the words were typed (the window asks again before anything is saved).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Corrections {
    /// The entries of the file, in its order.
    pub terms: Vec<VoiceTerm>,
    /// The spoken words that send (`voice.send_words`): a correction never reaches one.
    pub send_words: Vec<String>,
    /// The computer that the project's folder is on; none: this one.
    pub machine: Option<String>,
    /// The folder of the project of the Thread; none where it has none.
    pub project: Option<String>,
    /// Whether that project was taken out of the list: its entries are not used while it is.
    pub project_removed: bool,
}

impl Corrections {
    /// The project that the words are typed in, as the entries ask for it.
    pub fn here(&self) -> Here<'_> {
        Here { machine: self.machine.as_deref(), project: self.project.as_deref(), project_removed: self.project_removed }
    }
}

/// The project that the words are typed in.
#[derive(Clone, Copy, Debug, Default)]
pub struct Here<'a> {
    /// The computer that the project's folder is on; none: this one.
    pub machine: Option<&'a str>,
    /// The folder of the project; none where the Thread has none.
    pub project: Option<&'a str>,
    /// Whether the project was taken out of the list (Settings, Projects): its entries are not used while it is.
    pub project_removed: bool,
}

/// One change that was made in a phrase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swapped {
    /// The words as they stood in the phrase.
    pub heard: String,
    /// What stands there now.
    pub text: String,
    /// Where it stands: the byte of the corrected text at which it begins.
    pub at: usize,
    /// Whether the entry is one of the project's, and not one for all projects.
    pub of_project: bool,
}

/// A phrase and what was changed in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Corrected {
    pub text: String,
    pub swapped: Vec<Swapped>,
}

/// An entry that may be used, with its words in the one small form.
struct Entry {
    folded: Vec<String>,
    term: VoiceTerm,
}

/// The entries of `terms` that are used for one scope, the longest phrase first (and the first of the file where two are as long).
fn entries(terms: &[VoiceTerm], here: Here, of_project: bool) -> Vec<Entry> {
    let place = VoiceTerm { project: here.project.map(str::to_string), machine: here.machine.map(str::to_string), ..VoiceTerm::default() };
    let mut entries: Vec<Entry> = terms
        .iter()
        .filter_map(|term| match admit(&[], term.clone(), &[]) {
            Ok(Admitted::New(term)) => Some(term),
            _ => None,
        })
        .filter(|term| if of_project { !here.project_removed && term.project.is_some() && same_place(term, &place) } else { term.project.is_none() })
        .map(|term| Entry { folded: words_of(&term.heard), term })
        .collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.folded.len()));
    entries
}

/// The piece at which `entry` ends, when its words are the words of the pieces from `at` on, whole pieces, with nothing between two of them but a blank.
fn ends_at(pieces: &[Piece], taken: &[bool], at: usize, entry: &Entry) -> Option<usize> {
    let mut have = 0;
    for (ix, piece) in pieces.iter().enumerate().skip(at) {
        if piece.guarded || taken[ix] || piece.folded.is_empty() {
            return None;
        }
        // A comma, a quote or a bracket between two pieces is a break in what was said: it is not one phrase.
        if ix > at && !(pieces[ix - 1].bare_end && piece.bare_start) {
            return None;
        }
        let next = have + piece.folded.len();
        if next > entry.folded.len() || entry.folded[have..next] != piece.folded[..] {
            return None;
        }
        if next == entry.folded.len() {
            return Some(ix);
        }
        have = next;
    }
    None
}

/// The phrase with the words of the entries put in their place, and what was put.
pub fn apply(terms: &[VoiceTerm], here: Here, kind: Kind, phrase: &str) -> Corrected {
    let unchanged = || Corrected { text: phrase.to_string(), swapped: Vec::new() };
    if kind == Kind::Command || terms.is_empty() || phrase.trim().is_empty() {
        return unchanged();
    }
    let pieces = pieces(phrase);
    let mut taken = vec![false; pieces.len()];
    // Where each change goes (first byte, end), what goes there, and whether the entry is the project's.
    let mut found: Vec<(usize, usize, String, bool)> = Vec::new();
    for of_project in [true, false] {
        let usable = entries(terms, here, of_project);
        let mut at = 0;
        while at < pieces.len() {
            match usable.iter().find_map(|entry| ends_at(&pieces, &taken, at, entry).map(|last| (last, entry))) {
                Some((last, entry)) => {
                    let (from, to) = (pieces[at].words[0].0, pieces[last].words[pieces[last].words.len() - 1].1);
                    taken[at..=last].iter_mut().for_each(|one| *one = true);
                    found.push((from, to, entry.term.text.clone(), of_project));
                    at = last + 1;
                }
                None => at += 1,
            }
        }
    }
    found.sort_by_key(|(from, ..)| *from);
    let mut text = String::with_capacity(phrase.len());
    let mut swapped = Vec::new();
    let mut done = 0;
    for (from, to, put, of_project) in found {
        text.push_str(&phrase[done..from]);
        let at = text.len();
        text.push_str(&put);
        done = to;
        // An entry that spells the words as they were heard changes nothing, and is not told as a change.
        if phrase[from..to] != put {
            swapped.push(Swapped { heard: phrase[from..to].to_string(), text: put, at, of_project });
        }
    }
    text.push_str(&phrase[done..]);
    Corrected { text, swapped }
}

/// What to type for the words that were said and whether Return follows, with the corrected words put in: what the words mean (the send word) is decided on the words as they
/// were heard, before anything is changed, and the answer to whether Return follows is the one `dictation::typing` gave. In the window the two steps are apart (`Voice::typing` decides
/// at the Shell, the Thread puts the words in when they come), and this is the whole of it in one place for the tests that hold the order.
#[cfg(test)]
pub fn typed(words: &str, send: bool, send_words: &[String], terms: &[VoiceTerm], here: Here, kind: Kind) -> (super::Typing, Vec<Swapped>) {
    let said = super::typing(words, send, send_words);
    if said.text.is_empty() {
        return (said, Vec::new());
    }
    let corrected = apply(terms, here, kind, &said.text);
    (super::Typing { text: corrected.text, send: said.send }, corrected.swapped)
}

#[cfg(test)]
mod book_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod learn_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod windows_scope_tests;
