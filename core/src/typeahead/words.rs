//! What the hint says of itself, in plain words. The words live here, in one place, so that the cap that is drawn after the grey text, the
//! tooltip that opens when the pointer rests on it, and the tests that pin them cannot drift. The words of its keys are the window's
//! (`keymap::typeahead_keys`): which key takes a word of it is a fact of the keymap in use.

use super::Why;

/// The word beside the key cap that is drawn after the grey text until a suggestion has been taken with a key.
pub const ACCEPT: &str = "accept";

/// The key that takes all of what is offered, and is drawn in the cap after the grey text: the arrow, on every system.
pub const ALL_KEY: &str = "\u{2192}";

/// Where a suggestion came from, as the card says it.
pub fn origin(why: &Why) -> String {
    match why {
        Why::Folder { times: 1 } => tr!("From this folder, once").to_string(),
        // Only two or more reach here, and a language may word the count by its own rule (Russian has three forms).
        Why::Folder { times } => tr_n!(*times, "From this folder, {n} times", "From this folder, {n} times"),
        Why::History => tr!("From your history").to_string(),
    }
}

#[cfg(test)]
mod language_tests;
