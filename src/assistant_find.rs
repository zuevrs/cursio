//! Search of the tasks that assistants gave to other agents: what was asked for, what the Thread that did it said and asked, and what it answered, from the search that is already in the
//! window (the palette's prefix `=`) and from no other.
//!
//! What is here is split by what each part may know (what it finds and the door it is looked through by are `task_find`, which the window knows too):
//!
//! - `access` is the gate: which tasks may be looked at NOW (the assistant in use, its Project, the Computer, the folder and the account, the conversation that handed the task out, and where the
//!   Thread that did the work lies, which says whose it is where the record says no account). Everything goes through it, before a task is matched, counted, cut into a sentence or gone to, and
//!   it keeps nothing for the next look.
//! - `query` reads what is typed: words, `@assistant` and `#project` (by name, and by id for the exact one).
//! - `engine` looks: the record of each task, and its Thread through the index of the words that the one search keeps (`session_index`), counted in what it reads and stopped when asked.
//! - `library` joins them to the two files and is what the palette is given.
//!
//! The window gives the palette `library::Library::here` (`workspace/goto.rs`): the files of this Computer, judged by its disk and its accounts. The tests look through `Library::at` with a stand-in
//! for the accounts, and `here_tests` runs the one the window has, in a profile of its own.

pub mod access;
pub mod engine;
#[cfg(feature = "gui")]
pub(crate) mod history;
#[cfg(all(test, feature = "gui"))]
mod page_tests;
pub mod library;
pub mod query;

#[cfg(test)]
mod access_tests;
#[cfg(test)]
mod account_tests;
#[cfg(test)]
mod another_account_tests;
#[cfg(test)]
mod bounded_tests;
#[cfg(test)]
mod dedupe_tests;
#[cfg(test)]
mod engine_tests;
#[cfg(test)]
pub mod fixtures;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod here_tests;
#[cfg(test)]
mod jump_tests;
#[cfg(test)]
mod query_tests;
#[cfg(test)]
mod replaced_tests;
#[cfg(test)]
mod restart_tests;
#[cfg(test)]
mod same_hit_tests;
