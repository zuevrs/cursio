//! A correction that a person made by hand to words that dictation typed, found, and the offer to remember it (`Offer`).
//!
//! What is read here is two texts and nothing else: the words that dictation typed into a range that was checked to be its own, and what stands in that
//! range now. Nothing that a person types elsewhere is handed over, so nothing else can be looked at. A correction is found only where whole words were put in
//! place of whole words (or a blank and a hyphen were put in place of one another between two words of one name); words that were only added or taken away, a
//! sentence that was written again, and words that no entry could find again (a path, an address, code) are no correction. This module reads and writes nothing:
//! the range, the draft and the file are the caller's, and so is the question that a person answers before anything is saved.

use super::{apply, Corrected, Here, Kind};
use crate::config::voice_terms::{admit, same_place, same_words, spans_of, Admitted, Refusal, TermEdit, VoiceTerm, MOST_HEARD_WORDS};

/// Some words that were put in place of others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Correction {
    /// The words as the recognizer heard them.
    pub heard: String,
    /// The words that stand there now.
    pub text: String,
}

/// Up to this many words on a side, a phrase may be changed whole; with more, a word that stayed on one side of it must show that the rest was a name
/// that was put right and not a sentence that was written again.
const WHOLE: usize = 3;

/// A word of a text, and where it stands.
struct Word<'a> {
    text: &'a str,
    from: usize,
    to: usize,
}

fn words(text: &str) -> Vec<Word<'_>> {
    spans_of(text).into_iter().map(|(from, to)| Word { text: &text[from..to], from, to }).collect()
}

/// What lies between the word at `at` and the next one.
fn gap_after<'a>(text: &'a str, words: &[Word], at: usize) -> &'a str {
    &text[words[at].to..words[at + 1].from]
}

/// A gap of blanks only.
fn is_blank(gap: &str) -> bool {
    !gap.is_empty() && gap.chars().all(char::is_whitespace)
}

/// A gap that joins the words of one name: `check-in`, `o'clock`, `snake_case`, `and/or`, `node.js`.
fn is_joiner(gap: &str) -> bool {
    !gap.is_empty() && gap.chars().all(|ch| matches!(ch, '-' | '\u{2010}' | '\u{2011}' | '\'' | '\u{2019}' | '_' | '/' | '.'))
}

/// Whether the two gaps differ the way a name written in two words and the same name written in one with a joiner do.
fn apart_or_joined(was: &str, now: &str) -> bool {
    (is_blank(was) && is_joiner(now)) || (is_joiner(was) && is_blank(now))
}

/// Where the bytes `a..b` of the typed words stood in the phrase as it was heard: what an entry put in moved what came after it. None where an end falls inside
/// such a change, since it cannot be said which part of the words heard that is.
fn heard_range(typed: &Corrected, a: usize, b: usize) -> Option<(usize, usize)> {
    let place = |at: usize| -> Option<usize> {
        let mut shift: isize = 0;
        for swap in &typed.swapped {
            let end = swap.at + swap.text.len();
            if at > swap.at && at < end {
                return None;
            }
            if end <= at {
                shift += swap.text.len() as isize - swap.heard.len() as isize;
            }
        }
        usize::try_from(at as isize - shift).ok()
    };
    Some((place(a)?, place(b)?))
}

/// The words of `typed` (what was typed for the phrase as it was heard) that a person put other words in place of, so that `now` stands in the range: the words
/// as they were heard, and what is there now. None where there is no such change, where it is not one that an entry could make again, or where it is too much to be
/// a name put right.
pub fn found(phrase: &str, typed: &Corrected, now: &str, send_words: &[String]) -> Option<Correction> {
    if typed.text == now {
        return None;
    }
    let (was, is) = (words(&typed.text), words(now));
    let (common, same) = (was.len().min(is.len()), |a: usize, b: usize| was[a].text == is[b].text);
    let before = (0..common).take_while(|&at| same(at, at)).count();
    let after = (0..common - before).take_while(|&at| same(was.len() - 1 - at, is.len() - 1 - at)).count();
    let (mut old, mut new) = (before..was.len() - after, before..is.len() - after);
    if old.is_empty() && new.is_empty() {
        // The same words, and so only what is between them was changed: a name that was joined or taken apart is the one change that is looked for.
        let changed: Vec<usize> = (0..was.len().saturating_sub(1)).filter(|&at| gap_after(&typed.text, &was, at) != gap_after(now, &is, at)).collect();
        let (first, last) = (*changed.first()?, *changed.last()?);
        let all_joined = changed.iter().all(|&at| apart_or_joined(gap_after(&typed.text, &was, at), gap_after(now, &is, at)));
        if !all_joined || changed.len() != last - first + 1 {
            return None;
        }
        (old, new) = (first..last + 2, first..last + 2);
    } else if old.is_empty() || new.is_empty() {
        return None;
    } else {
        // A word that stayed beside the change and was joined to it, or taken apart from it, is a part of the name: `node js` for `Node.js`.
        if old.end < was.len() && new.end < is.len() && apart_or_joined(gap_after(&typed.text, &was, old.end - 1), gap_after(now, &is, new.end - 1)) {
            (old.end, new.end) = (old.end + 1, new.end + 1);
        }
        if old.start > 0 && new.start > 0 && apart_or_joined(gap_after(&typed.text, &was, old.start - 1), gap_after(now, &is, new.start - 1)) {
            (old.start, new.start) = (old.start - 1, new.start - 1);
        }
    }
    // What an entry typed is one piece: a change inside it, or one that reaches into it, is a change of all of it, and what was heard is what the entry found.
    loop {
        let (a, b) = (was[old.start].from, was[old.end - 1].to);
        let Some(swap) = typed.swapped.iter().find(|swap| a < swap.at + swap.text.len() && b > swap.at && !(a <= swap.at && b >= swap.at + swap.text.len())) else { break };
        let end = swap.at + swap.text.len();
        let first = was.iter().position(|word| word.from == swap.at)?;
        let last = was.iter().position(|word| word.to == end)?;
        let (more_before, more_after) = (old.start.saturating_sub(first), (last + 1).saturating_sub(old.end));
        old = old.start - more_before..old.end + more_after;
        new = new.start - more_before..new.end + more_after;
    }
    if old.len() > MOST_HEARD_WORDS || new.len() > MOST_HEARD_WORDS {
        return None;
    }
    let stayed = was.len() - old.len();
    if (old.len() > WHOLE || new.len() > WHOLE) && stayed < 2 {
        return None;
    }
    let (a, b) = (was[old.start].from, was[old.end - 1].to);
    let (from, to) = heard_range(typed, a, b)?;
    let heard = phrase.get(from..to)?;
    let text = &now[is[new.start].from..is[new.end - 1].to];
    let term = VoiceTerm { heard: heard.to_string(), text: text.to_string(), project: None, machine: None };
    let Ok(Admitted::New(term)) = admit(&[], term, send_words) else { return None };
    // The words must be ones that an entry finds again in the phrase they were heard in: whole words, in no path or address, with no mark between them.
    let again = apply(std::slice::from_ref(&term), Here::default(), Kind::Prose, phrase);
    again.swapped.iter().any(|swap| swap.heard == heard).then_some(Correction { heard: term.heard, text: term.text })
}

/// Where an entry that is saved is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The project the words were typed in, on its computer: its entries are used before the ones for all projects.
    Project,
    /// Every project.
    AllProjects,
}

/// What is kept already for the words of a correction, in the place the entry would be kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Nothing: saving adds an entry.
    New,
    /// Other words (these) are kept for them there: saving changes that entry, and the offer says so before it is saved.
    Changes(String),
}

/// What a dismissible action says after a correction: the pair, the place it would be kept in and what is there already. A person sees all of it before anything is saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub correction: Correction,
    pub scope: Scope,
    pub standing: Standing,
    /// For every project: the words that the project's own entry types for these words instead, where the project has one, and is used before this one. Saving for
    /// every project then changes nothing typed in that project, and the offer says so.
    pub overridden: Option<String>,
}

/// The scope that an offer opens with: the project the words were typed in, where there is one that is not taken out of the list.
pub fn default_scope(here: Here) -> Scope {
    if here.project.is_some() && !here.project_removed { Scope::Project } else { Scope::AllProjects }
}

/// The entry as it would be saved in `scope`.
fn entry(correction: &Correction, scope: Scope, here: Here) -> VoiceTerm {
    let (project, machine) = match scope {
        Scope::Project => (here.project.map(str::to_string), here.machine.map(str::to_string)),
        Scope::AllProjects => (None, None),
    };
    VoiceTerm { heard: correction.heard.clone(), text: correction.text.clone(), project, machine }
}

/// The offer for a correction in `scope`, against the entries that are kept. None where there is nothing to offer: the very same entry is kept already, the
/// scope is the project's and the Thread has none (or it is taken out of the list), or the entry would be refused (a send word, the list is full, ...).
pub fn offer(correction: &Correction, scope: Scope, terms: &[VoiceTerm], here: Here, send_words: &[String]) -> Option<Offer> {
    if scope == Scope::Project && default_scope(here) != Scope::Project {
        return None;
    }
    let term = entry(correction, scope, here);
    let standing = match admit(terms, term.clone(), send_words) {
        Ok(Admitted::New(_)) => Standing::New,
        Err(Refusal::Conflict) => Standing::Changes(terms.iter().find(|one| same_words(one, &term) && same_place(one, &term))?.text.clone()),
        _ => return None,
    };
    let overridden = (scope == Scope::AllProjects && default_scope(here) == Scope::Project)
        .then(|| {
            let mine = entry(correction, Scope::Project, here);
            terms.iter().find(|one| same_words(one, &mine) && same_place(one, &mine)).map(|one| one.text.clone())
        })
        .flatten()
        .filter(|text| *text != correction.text);
    Some(Offer { correction: correction.clone(), scope, standing, overridden })
}

impl Offer {
    /// The change that saves it, for the entries that are kept now.
    pub fn saving(&self, terms: &[VoiceTerm], here: Here) -> TermEdit {
        let now = entry(&self.correction, self.scope, here);
        match self.standing {
            Standing::New => TermEdit::Add(now),
            Standing::Changes(_) => {
                let was = terms.iter().find(|one| same_words(one, &now) && same_place(one, &now)).cloned().unwrap_or_else(|| now.clone());
                TermEdit::Replace { was, now }
            }
        }
    }
}

/// Why a press on an offer has nothing to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unwritten {
    /// The very same entry is kept in the place the offer is for (another Thread, Settings or a hand kept it since the offer was made): what was asked for is so, and writing it
    /// again would only put a second one beside it.
    Kept,
    /// The entries changed since the offer was made, so it no longer says what saving it would do. Pressing it again would say the same.
    Changed,
    /// The entry would be refused now. A change of the list or of the send words may take the reason away, so the offer can be pressed again.
    Refused(Refusal),
}

/// What a press on `asked` writes, for the entries that are kept now: the change that saves it, or why there is none. The offer was made against the entries that were kept then, and is held to
/// the rule of the list again before anything is written, as the reader of the file holds an entry to it.
pub fn weigh(asked: &Offer, terms: &[VoiceTerm], here: Here, send_words: &[String]) -> Result<TermEdit, Unwritten> {
    match admit(terms, entry(&asked.correction, asked.scope, here), send_words) {
        Ok(Admitted::Held) => Err(Unwritten::Kept),
        Ok(Admitted::New(_)) | Err(Refusal::Conflict) => match offer(&asked.correction, asked.scope, terms, here, send_words) {
            Some(again) if again == *asked => Ok(asked.saving(terms, here)),
            _ => Err(Unwritten::Changed),
        },
        Err(why) => Err(Unwritten::Refused(why)),
    }
}

/// What the window says of an entry that the list would not keep.
pub fn refusal_words(why: Refusal) -> &'static str {
    match why {
        Refusal::Empty => tr!("Both lines need words with a letter or a digit"),
        Refusal::Hidden => tr!("Only letters, digits and marks that can be seen"),
        Refusal::TooLong => tr!("Too long for a corrected word"),
        Refusal::Command => tr!("The words to type cannot begin with /, ! or #"),
        Refusal::Same => tr!("The words to type are the words heard"),
        Refusal::SendWord => tr!("The words heard end with a word that sends"),
        Refusal::Conflict => tr!("Other words are kept for these words already"),
        Refusal::Full => tr!("The list is full"),
    }
}
