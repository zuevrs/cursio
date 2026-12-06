//! The word that is being typed, finished by the row that is lit: the rest of it stands dimmed after the caret and Right takes it (`Field::take_ghost`). Return and Tab still run the row that is lit, as
//! they always did; the dimmed rest is a way to finish typing and nothing else. Only the end of a word that is still being typed is finished: with a space typed, or with nothing, there is
//! nothing to offer, and neither is there where the word is whole already.

use crate::fuzzy::{boundary, lower};

/// The characters of `title` that finish the word that `typed` ends in, when a word of the title begins with what was typed (all of it, so that `terminal a` finishes `Terminal anchoring`), or
/// none: where a space ends what was typed, where the word is whole already, and where no word of the title begins as the typed words do.
pub(super) fn tail(typed: &str, title: &str) -> Option<String> {
    let typed = typed.trim_start();
    if typed.chars().next_back().is_none_or(boundary) {
        return None;
    }
    let wanted: Vec<char> = typed.chars().map(lower).collect();
    let chars: Vec<char> = title.chars().collect();
    let folded: Vec<char> = chars.iter().copied().map(lower).collect();
    let begins = |at: usize| !boundary(chars[at]) && (at == 0 || boundary(chars[at - 1]));
    let start = (0..chars.len()).filter(|at| begins(*at)).find(|at| folded[*at..].starts_with(&wanted))?;
    let from = start + wanted.len();
    let end = (from..chars.len()).find(|at| boundary(chars[*at])).unwrap_or(chars.len());
    (end > from).then(|| chars[from..end].iter().collect())
}
