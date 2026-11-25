//! What the hint says of itself, in the window's own plain words. The words live here, in one place, so that the cap that is
//! drawn after the grey text, the tooltip that opens when the pointer rests on it, and the tests that pin them cannot drift.

use super::Why;

/// The word beside the key cap that is drawn after the grey text until a suggestion has been taken with a key.
pub const ACCEPT: &str = "accept";

/// The key that takes all of what is offered, and is drawn in the cap after the grey text: the arrow, on every system.
pub const ALL_KEY: &str = "\u{2192}";

/// The key that takes one word of it: `⌥→` on a Mac, where Option with an arrow is a word's step. On a PC it is `Ctrl+Right`, which is the word's step there, and which
/// the pane's own handler reads (`view.rs`); Alt with the arrow is the PC window's move to the pane at the right (`windows.rs`), so it could not be the key there. The keys are
/// the window's (the server that a window on another computer talks to, `--no-default-features`, has no window and no key map to say them), and so are the three that tell them.
#[cfg(feature = "gui")]
pub fn word_key() -> &'static str {
    crate::keymap::live::chord_or("\u{2325}\u{2192}", "ctrl-right")
}

/// The keys that take what is offered and what each does, in the order they are told: the rows of the tooltip, which says
/// the same word as the cap (`accept`) so that the two are one thing.
#[cfg(feature = "gui")]
pub fn keys() -> [(&'static str, &'static str); 2] {
    [(ALL_KEY, tr!("Accept all")), (word_key(), tr!("Accept a word"))]
}

/// What the line under the setting `Show the rest of a command` says of the keys, and what its search is listed with.
#[cfg(feature = "gui")]
pub fn about() -> &'static str {
    crate::keymap::live::kept(tr_f!("{all} takes it, {word} one word", all = ALL_KEY, word = word_key()))
}

/// Where a suggestion came from, as the card says it.
pub fn origin(why: &Why) -> String {
    match why {
        Why::Folder { times: 1 } => tr!("From this folder, once").to_string(),
        // Only two or more reach here, and a language may word the count by its own rule (Russian has three forms).
        Why::Folder { times } => tr_n!(*times, "From this folder, {n} times", "From this folder, {n} times"),
        Why::History => tr!("From your history").to_string(),
    }
}

/// The rows of the tooltip that opens when the pointer rests on the grey text: where it came from, with no key, and then a row
/// for each key that takes it (the keys are told as the window tells them, one cap for each key, at the right edge).
#[cfg(feature = "gui")]
pub fn card(why: &Why) -> Vec<(String, Option<String>)> {
    std::iter::once((origin(why), None)).chain(keys().iter().map(|(keys, what)| (what.to_string(), Some(keys.to_string())))).collect()
}

#[cfg(test)]
mod language_tests;
