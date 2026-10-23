//! What the hint says of itself, in the window's own plain words. The words live here, in one place, so that the cap that is
//! drawn after the grey text, the tooltip that opens when the pointer rests on it, and the tests that pin them cannot drift.

use super::Why;

/// The word beside the key cap that is drawn after the grey text until a suggestion has been taken with a key.
pub const ACCEPT: &str = "accept";

/// The keys that take what is offered and what each does, in the order they are told: the rows of the tooltip, which says
/// the same word as the cap (`accept`) so that the two are one thing.
pub const KEYS: [(&str, &str); 2] = [("\u{2192}", "Accept all"), ("\u{2325}\u{2192}", "Accept a word")];

/// Where a suggestion came from, as the card says it.
pub fn origin(why: &Why) -> String {
    match why {
        Why::Folder { times: 1 } => "From this folder, once".to_string(),
        Why::Folder { times } => format!("From this folder, {times} times"),
        Why::History => "From your history".to_string(),
    }
}

/// The rows of the tooltip that opens when the pointer rests on the grey text: where it came from, with no key, and then a row
/// for each key that takes it (the keys are told as the window tells them, one cap for each key, at the right edge).
pub fn card(why: &Why) -> Vec<(String, Option<String>)> {
    std::iter::once((origin(why), None)).chain(KEYS.iter().map(|(keys, what)| (what.to_string(), Some(keys.to_string())))).collect()
}
