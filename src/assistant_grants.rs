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
//!    with the brief as the first message (`handoff::first_prompt`). `Authority::spent` is told once the start is made.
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

pub mod confine;
pub mod packet;
pub mod refs;
pub mod scope;

#[cfg(test)]
mod confine_tests;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod refs_tests;
#[cfg(test)]
mod scope_tests;
