//! What stands for an assistant, for a binding and for a Project, and for nothing else.
//!
//! An id is random and is never made of what an assistant is called, whose it is or what it is for: a rename, a change of agent or a new account leaves the id as it was,
//! and a second assistant with the same name, the same role and the same owner has another one. Everything that points at an assistant (a Thread, a task, a note of memory, a
//! rule of what it may do) points by this id, so that a name that is given up and taken again is a different assistant to all of them.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::Path;

const ASSISTANT: &str = "asst-";
const BINDING: &str = "bind-";
const PROJECT: &str = "proj-";
/// The hexadecimal digits that follow the word of an id: 128 bits.
const DIGITS: usize = 32;

/// Whether `text` is `word` and `DIGITS` lower case hexadecimal digits: the only shape of an id, so that one that is read back from a file is known for what it is.
fn shaped(text: &str, word: &str) -> bool {
    text.strip_prefix(word).is_some_and(|rest| rest.len() == DIGITS && rest.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Sixteen random bytes. The system's own generator where it has one; where it has none (a sandbox with no `/dev/urandom`) the keys that every `RandomState` is made with, which
/// differ for every one that is made, and the moment: an id is no secret, it has only to be one that no other assistant has.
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
        }

        impl TryFrom<String> for $name {
            type Error = String;

            fn try_from(text: String) -> Result<$name, String> {
                if shaped(&text, $word) { Ok($name(text)) } else { Err(format!("`{text}` is not an id of this kind")) }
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
    /// The id of one assistant, for as long as it exists: archived and restored, renamed, given another agent, it is this one. `asst-` and 32 hexadecimal digits.
    AssistantId,
    ASSISTANT
);

id_type!(
    /// The id of one binding of an assistant to the conversation and the tasks that it has in one place with one agent on one account (`binding`). `bind-` and 32 hexadecimal digits.
    BindingId,
    BINDING
);

id_type!(
    /// The id of a Project as an assistant knows it: the Computer and the real place of its folder, and nothing of what it is called. `proj-` and 32 hexadecimal digits.
    ProjectId,
    PROJECT
);

impl AssistantId {
    /// A new id that `taken` does not name. None when the system's generator gave sixteen ids that are taken (it is broken: no assistant is made on it).
    pub fn fresh(taken: impl Fn(&AssistantId) -> bool) -> Option<AssistantId> {
        fresh(ASSISTANT, |text| AssistantId::parse(text).is_some_and(|id| taken(&id))).map(AssistantId)
    }
}

impl BindingId {
    /// A new id that `taken` does not name.
    pub fn fresh(taken: impl Fn(&BindingId) -> bool) -> Option<BindingId> {
        fresh(BINDING, |text| BindingId::parse(text).is_some_and(|id| taken(&id))).map(BindingId)
    }
}

impl ProjectId {
    /// The Project at `root` on the Computer `host` (empty for this one). `root` is the place as the system says it (`os_fs::canonical`, links followed), so that two ways to write
    /// one folder are one Project; the same folder on another Computer is another, and a folder that was moved is another place, which its old id no longer names.
    pub fn of(host: &str, root: &Path) -> ProjectId {
        let mut text = String::from("assistant-project\0");
        text.push_str(host);
        text.push('\0');
        text.push_str(&root.to_string_lossy());
        ProjectId(format!("{PROJECT}{}", &crate::sha256::hex(text.as_bytes())[..DIGITS]))
    }
}
