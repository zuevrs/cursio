//! What stands for one decision: random, and never made of its words or of whose it is.
//!
//! A decision is pointed at by this id and by nothing else (a row of the list, a mark that it was handed to a conversation, a link from a result), so that the same words said again later, or
//! words that were changed, are still the one decision, and a decision that was removed and written again is another.

use serde::{Deserialize, Serialize};
use std::fmt;

const WORD: &str = "dec-";
/// The hexadecimal digits that follow the word of an id: 128 bits.
const DIGITS: usize = 32;

/// The id of one decision. `dec-` and 32 lower case hexadecimal digits.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DecisionId(String);

/// Whether `text` is the word and `DIGITS` lower case hexadecimal digits: the only shape of an id, so that one read back from a file is known for what it is.
fn shaped(text: &str) -> bool {
    text.strip_prefix(WORD).is_some_and(|rest| rest.len() == DIGITS && rest.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
}

/// Sixteen random bytes: the system's own generator where it has one, else the keys that every `RandomState` is made with and the moment (an id is no secret, it has only to be new).
fn random() -> [u8; 16] {
    let mut bytes = [0u8; 16];
    if crate::os_fs::random_bytes(&mut bytes).is_some() {
        return bytes;
    }
    use std::hash::{BuildHasher as _, Hasher as _};
    let moment = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    for half in bytes.chunks_mut(8) {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(moment);
        hasher.write_u32(std::process::id());
        half.copy_from_slice(&hasher.finish().to_le_bytes());
    }
    bytes
}

impl DecisionId {
    /// The id that `text` is, none for a text that has not the shape of one.
    pub fn parse(text: &str) -> Option<DecisionId> {
        shaped(text).then(|| DecisionId(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A new id that `taken` does not name. None when the system's generator gave sixteen ids that are taken (it is broken: nothing is made on it).
    pub fn fresh(taken: impl Fn(&DecisionId) -> bool) -> Option<DecisionId> {
        (0..16)
            .map(|_| {
                let digits: String = random().iter().map(|byte| format!("{byte:02x}")).collect();
                DecisionId(format!("{WORD}{digits}"))
            })
            .find(|id| !taken(id))
    }
}

impl TryFrom<String> for DecisionId {
    type Error = String;

    fn try_from(text: String) -> Result<DecisionId, String> {
        if shaped(&text) { Ok(DecisionId(text)) } else { Err(format!("`{text}` is not the id of a decision")) }
    }
}

impl From<DecisionId> for String {
    fn from(id: DecisionId) -> String {
        id.0
    }
}

impl fmt::Display for DecisionId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}
