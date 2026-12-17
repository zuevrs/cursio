//! The first message of a task's Thread: the brief, framed as work that was carried over from the assistant (`handoff::first_prompt`), so that the Thread shows it the way it shows every handoff
//! and the agent knows where it came from and where it works. The brief is the only thing sent: no model is asked to write or sum it up.

use crate::handoff;
use std::path::Path;

/// The first message for a Thread that works in `folder`, for the assistant `from`, with the brief `brief` exactly as a person saw it.
pub(super) fn first_message(from: &str, folder: &Path, brief: &str) -> String {
    handoff::first_prompt(from, &folder.to_string_lossy(), handoff::Where::Inline(brief))
}
