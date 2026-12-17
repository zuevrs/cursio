//! What a plugin is asked and what it answers when it gives the list of Threads at the side of the window or a section of the Board, as a model that has no window.
//!
//! A plugin's code is never given the window. It is given a picture of the Threads that is bounded and has no secrets in it (`snapshot`: the ids that the window made for the Threads, their titles and
//! states, which project each is in by a name and a key, and no transcript, no path and no command line), and it answers with a document of groups and rows that name Threads by those ids
//! (`document`). The window draws that document with its own controls, resolves each id against the Threads it has now, and drops what it does not know. How the question and the answer are
//! held between the window and the code (one question at a time, never one per frame, an answer that is late or old is ignored, a failure is remembered until the plugin is back) is
//! `provider`, a plain state machine that is given the time and owns no clock.
//!
//! The registration that makes a plugin an author of a list or a section is `plugin_host::sidebar_list` and `plugin_host::board_sections`; where the window draws what this module holds is
//! `workspace/plugin_list.rs` and `workspace/plugin_board.rs`.

pub mod document;
pub mod provider;
pub mod snapshot;

#[cfg(test)]
mod document_tests;
// The guide page says what this module and its registrations say (`docs/plugin_lists.md`).
#[cfg(test)]
mod guide_tests;
#[cfg(test)]
mod provider_tests;
#[cfg(test)]
mod snapshot_tests;
