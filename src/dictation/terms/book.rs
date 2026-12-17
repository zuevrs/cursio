//! The list of corrected words as a page of Settings shows it: which of the entries a search finds.
//!
//! Built for tests until the Dictation page of Settings takes it.

use crate::config::voice_terms::{words_of, VoiceTerm};

/// The entries that `query` finds, as their places in `terms` (the order of the file is the order they are shown in). A query is words, and each of them must be
/// found: as the beginning or the middle of a word of the words heard, of the words typed or of the name of the project (`label` says it), in whatever case and with
/// whatever marks between the words. A query with no words finds every entry.
pub fn find(terms: &[VoiceTerm], query: &str, label: impl Fn(&VoiceTerm) -> String) -> Vec<usize> {
    let wanted = words_of(query);
    terms
        .iter()
        .enumerate()
        .filter(|(_, term)| {
            let held = [words_of(&term.heard).join(" "), words_of(&term.text).join(" "), words_of(&label(term)).join(" ")].join(" ");
            wanted.iter().all(|word| held.contains(word.as_str()))
        })
        .map(|(at, _)| at)
        .collect()
}
