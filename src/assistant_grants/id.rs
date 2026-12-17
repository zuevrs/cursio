//! What stands for one yes and for one standing rule, and for nothing else.
//!
//! An id is random and is never made of what a task says, who asked or where it runs: the same words asked twice are two tasks and get two yes's, so that one yes can never be taken for
//! the other's. A yes names the task it is for by the task's own id (`assistant_tasks::id::OperationId`), and a rule is only ever named by its own.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

/// The hexadecimal digits that follow the word of an id: 128 bits.
const DIGITS: usize = 32;

/// Whether `text` is `word` and `DIGITS` lower case hexadecimal digits: the only shape of an id, so that one that is read back from a file is known for what it is.
fn shaped(text: &str, word: &str) -> bool {
    text.strip_prefix(word).is_some_and(|rest| rest.len() == DIGITS && rest.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Sixteen random bytes. The system's own generator where it has one; where it has none the keys that every `RandomState` is made with, which differ for every one that is made, with the
/// moment and a count: an id is no secret, it has only to be one that nothing else has.
fn random() -> [u8; 16] {
    let mut bytes = [0u8; 16];
    if crate::os_fs::random_bytes(&mut bytes).is_some() {
        return bytes;
    }
    use std::hash::{BuildHasher as _, Hasher as _};
    static TURN: AtomicU64 = AtomicU64::new(0);
    let moment = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    let turn = TURN.fetch_add(1, Ordering::Relaxed);
    for (at, half) in bytes.chunks_mut(8).enumerate() {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(moment);
        hasher.write_u32(std::process::id());
        hasher.write_u64(turn);
        hasher.write_usize(at);
        half.copy_from_slice(&hasher.finish().to_le_bytes());
    }
    bytes
}

/// A new id of the kind that `word` says, one that `taken` does not name. A generator that gives `taken` names sixteen times over is broken, and no id is made.
fn fresh(word: &str, taken: impl Fn(&str) -> bool) -> Option<String> {
    (0..16).map(|_| format!("{word}{}", hex(&random()))).find(|id| !taken(id))
}

macro_rules! id_type {
    ($(#[$meta:meta])* $name:ident, $word:expr) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// The id that `text` is, none for a text that has not the shape of one.
            pub fn parse(text: &str) -> Option<$name> {
                shaped(text, $word).then(|| $name(text.to_string()))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// A new id that `taken` does not name.
            pub fn fresh(taken: impl Fn(&$name) -> bool) -> Option<$name> {
                fresh($word, |text| taken(&$name(text.to_string()))).map($name)
            }
        }

        impl TryFrom<String> for $name {
            type Error = String;

            fn try_from(text: String) -> Result<$name, String> {
                if shaped(&text, $word) { Ok($name(text)) } else { Err("not an id of this kind".to_string()) }
            }
        }

        impl From<$name> for String {
            fn from(id: $name) -> String {
                id.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
                out.write_str(&self.0)
            }
        }
    };
}

id_type!(
    /// One yes to one task: `grant-` and 32 hexadecimal digits.
    GrantId,
    "grant-"
);
id_type!(
    /// One standing rule: `rule-` and 32 hexadecimal digits.
    RuleId,
    "rule-"
);
