//! What the hint says of itself, in the window's own plain words. The words live here, in one place, so that the cap that is
//! drawn after the grey text, the card that opens when the pointer rests on it, and the tests that pin them cannot drift.

use super::Why;

/// The word beside the key cap that is drawn after the grey text until a suggestion has been taken with a key.
pub const ACCEPT: &str = "accept";

/// The keys that take what is offered and what each takes, in the order they are told.
pub const KEYS: [(&str, &str); 2] = [("\u{2192}", "all"), ("\u{2325}\u{2192}", "a word")];

/// Where a suggestion came from, as the card says it.
pub fn origin(why: &Why) -> String {
    match why {
        Why::Folder { times: 1 } => "From this folder, once".to_string(),
        Why::Folder { times } => format!("From this folder, {times} times"),
        Why::History => "From your history".to_string(),
    }
}
