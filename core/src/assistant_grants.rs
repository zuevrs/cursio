//! What an assistant may hand to another agent: only the material a person was shown, only the rights they gave, only in the project it was asked in.
//!
//! The tasks (`assistant_tasks`) decide WHEN a handed-over task may start and what is written down about it; they ask one door, `Authority`, whether a grant covers it, and the door they come with
//! covers nothing. This module is the owner of that door. It makes nothing run and speaks to no agent: it decides, from what a person said and what is true now, whether one task may go.
//!
//! ## The path that a handed-over task takes (traced)
//!
//! 1. An assistant's Thread, or an Automation, asks for work to go to the agent that does the assistant's work. `Tasks::propose` asks the assistant's own rules first (`assistants::permit`: it is in
//!    use, the folder is one of a Project it was allowed in, the agent is the one that was set up and can be used now) and writes the task down as `Proposed`, bound by `Operation::digest` to who
//!    asks, who does it and as which account, where, with what access and which brief.
//! 2. A person's yes: `Dispatcher::approve` asks `Authority::check` and keeps the grant's id in the task.
//! 3. `Dispatcher::dispatch` asks every rule again, claims one try, makes a Worktree for a task that changes files (`place`, through `helper_worktree`), asks again, and only then calls the `Starter`
//!    with exactly the approved brief as the first message. `Authority::spent` is told once the start is made.
//! 4. The `Starter` begins the child's Thread through the door that every Thread is begun by. The task keeps the Thread's id.
//!
//! Three things were not enforced by any of that, and this module makes each so, or refuses. The preview a person said yes to was not tied to what is started. A Worktree keeps edits apart from
//! the folder a person works in but is not a fence (`confine`): the child runs as the person and is held only by its own mode. And nothing said that a yes is for one task, once.
//!
//! ## What is here
//!
//! - `scope`: the only words of what may be allowed. There is none for merging, publishing, pushing, answering the task's own permission questions, another account or another Project.
//! - `confine`: whether an agent can be held to what a task was given; no until a starter says so, and never for an agent whose card cannot say how.
//! - `packet`: the preview, everything a person is shown before they say yes, made once, sealed, and carrying nothing that it does not show. `refs`: the files it names, looked at again at the start.
//!   What the assistant decided is no part of it unless a person chose it for this one task (`Preview::build_with`, `Handoffs::offer_with`): such a task is `Material::Decisions`, which no standing rule
//!   covers and none is made from, so it is asked for each time.
//! - `record`, `id`, `refusal`, `file`, `book`, `ledger`: one yes for one task (and its state), a standing rule, the log of ids and codes, the file they are kept in, the rules of every change, and the
//!   handle that reads it and changes it under one turn so that a yes is used once.
//! - `rule`: what a yes and a rule are held to while they stand (the assistant as it was, the project, the tie), and when they end.
//! - `authority`: the door that the tasks ask, answered from the yes of that very task. `guard`: the one place a task leaves from, which takes the yes and checks what is sent against what was shown.
//! - `handoffs`: the narrow door for a Thread and the window: offer, approve, decline, revoke, start, stop; and a person's opt-in rules.
//!
//! ## What is not enforced here, and is said so
//!
//! The guard refuses a message to a Thread that exists and an answer to its question: those are new words that no preview showed. Cursio does not put the child in a sandbox of its own: it is held by the
//! agent's own mode, and only a starter that begins Threads in that mode may say so (`confine::Confinement`); until one does, nothing is handed over.

pub mod authority;
pub mod book;
pub mod confine;
pub mod file;
pub mod guard;
pub mod handoffs;
pub mod id;
pub mod ledger;
pub mod packet;
pub mod record;
pub mod refs;
pub mod refusal;
pub mod rule;
pub mod rule_offer;
pub mod scope;
pub mod scrub;

#[cfg(test)]
mod book_tests;
#[cfg(test)]
mod confine_tests;
#[cfg(test)]
mod decisions_tests;
#[cfg(test)]
mod file_tests;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod handoffs_tests;
#[cfg(test)]
mod isolation_tests;
#[cfg(all(test, windows))]
mod links_windows_tests;
#[cfg(test)]
mod policy_tests;
#[cfg(test)]
mod refs_tests;
#[cfg(test)]
mod rig;
#[cfg(test)]
#[path = "assistant_tasks/recover/grant_tests.rs"]
mod grant_restart_tests;
#[cfg(test)]
mod rules_tests;
#[cfg(test)]
mod scope_tests;
#[cfg(test)]
mod withdrawal_tests;
#[cfg(all(test, windows))]
mod worktree_windows_tests;
