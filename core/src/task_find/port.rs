//! The one door that the window looks through the tasks of assistants by.
//!
//! The palette asks it and knows nothing of the stores behind it: the stores are read again, and every task is judged again, at each call (`access`), so that what a look finds and what a
//! pick opens are what the person may see NOW and not what they might see when the list was made.

use super::hit::{Found, Gone, Hit, Source};
use crate::session_index::Index;
use std::sync::atomic::AtomicBool;

/// The tasks of the assistants that a person keeps, looked through.
pub trait Tasks: Send + Sync {
    /// What the words and filters in `typed` (what stands after the prefix in the field) find among the tasks that may be looked at now, in the Threads of `index` where it has them. It reads files,
    /// so it is for a thread of its own: `stop` is set when the answer is not wanted any more, and the look leaves the rest.
    fn find(&self, typed: &str, index: Option<&Index>, stop: &AtomicBool) -> Found;

    /// Where the hit is to be gone to, after the task has been judged again: a task that may not be looked at now is `Gone::Closed` and nothing else is given in its place.
    fn open(&self, hit: &Hit) -> Result<Source, Gone>;

    /// A number that changes when what may be looked at changes (an assistant let go of or put away, a Project taken back, an account that is another). A window that shows rows asks it
    /// every little while and takes the rows away as soon as it moves: nothing that was found stays on the screen after the leave to look at it went.
    fn stamp(&self) -> u64;
}
