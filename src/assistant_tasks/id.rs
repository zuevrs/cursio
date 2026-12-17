//! The id of one task that an assistant hands to another agent, and of nothing else.
//!
//! An id is random and is never made of what the task says, who gave it or where it runs: the task keeps it through a restart, a start that the person asks for again, a Worktree that is
//! made for it and a Thread that is found for it, and everything that points at the task (a result that is owed to a Thread, a question, the link from an assistant's binding) points by it.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

const WORD: &str = "task-";
/// The hexadecimal digits that follow the word of an id: 128 bits.
const DIGITS: usize = 32;

/// Whether `text` is the word of an id and `DIGITS` lower case hexadecimal digits: the only shape of an id, so that one that is read back from a file is known for what it is.
fn shaped(text: &str) -> bool {
    text.strip_prefix(WORD).is_some_and(|rest| rest.len() == DIGITS && rest.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Sixteen random bytes. The system's own generator where it has one; where it has none (a sandbox with no `/dev/urandom`) the keys that every `RandomState` is made with, which differ for
/// every one that is made, with the moment and a count: an id is no secret, it has only to be one that no other task has.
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

/// The id of one task, for as long as it is kept: `task-` and 32 hexadecimal digits.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct OperationId(String);

impl OperationId {
    /// The id that `text` is, or none where it is not the shape of one.
    pub fn parse(text: &str) -> Option<OperationId> {
        shaped(text).then(|| OperationId(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A new id that `taken` does not name. None when the system's generator gave sixteen ids that are taken (it is broken: no task is made on it).
    pub fn fresh(taken: impl Fn(&OperationId) -> bool) -> Option<OperationId> {
        (0..16).map(|_| OperationId(format!("{WORD}{}", hex(&random())))).find(|id| !taken(id))
    }

    /// What one try to start the task is known by, to whatever starts Threads and to a look for the Thread that came of it afterwards: the id and the number of the try. A try that is made
    /// again is another number, so that a Thread that an earlier try may still be making is never taken for the new one's.
    pub fn key(&self, attempt: u32) -> String {
        format!("{}-{attempt}", self.0)
    }

    /// What one follow-up message to the task's Thread is known by to the door that sends it: never the key of a start, never the key of another message.
    pub fn follow_key(&self, seq: u32) -> String {
        format!("{}-f{seq}", self.0)
    }

    /// What the answer to one question of the task's Thread is known by: a question has one answer.
    pub fn answer_key(&self, seq: u32) -> String {
        format!("{}-a{seq}", self.0)
    }

    /// What the result of one round of the task is known by to the parent's side: a round is told once.
    pub fn report_key(&self, round: u32) -> String {
        format!("{}-r{round}", self.0)
    }

    /// What one try to stop the task's Thread is known by.
    pub fn stop_key(&self, attempt: u32) -> String {
        format!("{}-s{attempt}", self.0)
    }
}

/// What one run of Cursio marks its starts with: random, and new at every start of the program, so that a try that was marked by a run that is over is known for what it is. It is no id of a task.
pub fn run_token() -> String {
    format!("run-{}", hex(&random()[..8]))
}

impl TryFrom<String> for OperationId {
    type Error = String;

    fn try_from(text: String) -> Result<OperationId, String> {
        if shaped(&text) { Ok(OperationId(text)) } else { Err("not the id of a task".to_string()) }
    }
}

impl From<OperationId> for String {
    fn from(id: OperationId) -> String {
        id.0
    }
}

impl fmt::Display for OperationId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}
