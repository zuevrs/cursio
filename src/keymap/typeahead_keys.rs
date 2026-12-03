//! What the hint says of its keys, in the window's words: the key that takes one word of a suggestion is a fact of the system and of the
//! keymap in use, so it is told here, where the keymap is. The words that name no key (`accept`, the arrow, where a suggestion came from)
//! are `typeahead::words`.

use super::live::{chord_or, kept};
use crate::typeahead::Why;
use crate::typeahead::words::{ALL_KEY, origin};

/// The key that takes one word of it: `⌥→` on a Mac, where Option with an arrow is a word's step. On a PC it is `Ctrl+Right`, which is the word's step there, and which
/// the pane's own handler reads (`view.rs`); Alt with the arrow is the PC window's move to the pane at the right (`windows.rs`), so it could not be the key there. The keys are
/// the window's (the server that a window on another computer talks to, `--no-default-features`, has no window and no key map to say them), and so are the three that tell them.
pub fn word_key() -> &'static str {
    chord_or("\u{2325}\u{2192}", "ctrl-right")
}

/// The keys that take what is offered and what each does, in the order they are told: the rows of the tooltip, which says
/// the same word as the cap (`accept`) so that the two are one thing.
pub fn keys() -> [(&'static str, &'static str); 2] {
    [(ALL_KEY, tr!("Accept all")), (word_key(), tr!("Accept a word"))]
}

/// What the line under the setting `Show the rest of a command` says of the keys, and what its search is listed with.
pub fn about() -> &'static str {
    kept(tr_f!("{all} takes it, {word} one word", all = ALL_KEY, word = word_key()))
}

/// The rows of the tooltip that opens when the pointer rests on the grey text: where it came from, with no key, and then a row
/// for each key that takes it (the keys are told as the window tells them, one cap for each key, at the right edge).
pub fn card(why: &Why) -> Vec<(String, Option<String>)> {
    std::iter::once((origin(why), None)).chain(keys().iter().map(|(keys, what)| (what.to_string(), Some(keys.to_string())))).collect()
}

#[cfg(test)]
mod tests;
