//! What a task changed and which checks were seen to end, kept apart from what the assistant says of it.
//!
//! A task reports in words. The words may be right, but they are the assistant's: nothing here believes them, and nothing here asks a model about them. What is kept instead is what Cursio itself could
//! see, each fact tied to the one task it is of: the Thread that did the work, the Worktree it worked in, the commit it started from, the commit the Worktree stands on now and how much of it is not
//! committed. The assistant's own sentences are read for two kinds of claim only (that checks passed, and that they were not run), kept in a list of their own, and set beside the facts.
//!
//! ## The rules
//!
//! - A check is only what was seen to end: a command of the task's Thread that Cursio saw finish, or a check of a pull request that GitHub reported. A check that passed is one that said so with a
//!   zero (a Thread does not tell a zero, so a command that ended without an error code is `unknown`, never `passed`). Passed, failed, skipped, not run and unknown are counted apart and never merged.
//! - What an assistant says is a `Statement`. It is shown, it is checked against the facts, and it is never counted as a check.
//! - Nothing is run to find out: no check is started, no model is asked, no network is called. A Worktree is read with git, read only, in a bounded time and a bounded number of bytes; a task on
//!   another Computer is not read from here at all.
//! - A result is said to be stale when the Worktree moved on after it was seen (another commit, other files, a file edited after the result, another task's Worktree or Thread), and it is said to be
//!   unavailable when it cannot be looked at (the Worktree is gone, the assistant may not be used in the folder any more, nothing was seen at all). A result is never made out to be current by
//!   the lack of a reason to say otherwise.
//! - What looks wrong is a warning and says how it was found. A path outside the folders that were agreed, and a test that a change turns off, are signals read from the diff, and are not proofs.
//!
//! ## The shape of it
//!
//! - `anchor`: where a Worktree stood at a look, what a fact is tied to (`Binding`), and which folder on the disk the Worktree was (`WorktreeId`).
//! - `changes`: the files a task changed, read from git's own lists.
//! - `look`: the door that reads a Worktree (`Witness`), the door that says whether it may be read (`Reach`), and a look.
//! - `check`: the checks that were seen to end, from a Thread, a pull request or a record of Cursio's own, and what each one makes of the files as they are now.
//! - `claim`: what the assistant says of its checks, and what the checks that were seen make of it.
//! - `link`: where each file and each check can be read (the diff at its line, the card of a command, a page), and the bounded lists of rows.
//! - `flag`: warnings read from the diff (a path outside the agreed folders, a test turned off), each with the line it came from.
//! - `stand`: whether a result still stands (stale after an edit, another commit or another task's facts; unavailable where nothing can be looked at).
//! - `assess`: all of it for one task, as a summary and details; `ledger`: the results that were taken in, one for each task.
//! - `git`: the real `Witness`, over `gitops::look`.
//!
//! ## How a window asks
//!
//! 1. The doors are put in once: the assistants of the person (`assistants::store::Store`) say whether the folder may still be read (`Reach`), and `GitWitness` reads it (`Witness`).
//! 2. The facts that the window already holds are gathered (`Facts`): the rows of the task's Thread and the agent's name for it, the pull request if one is known, the runs that were kept, and the
//!    stamp that was kept of the last result of this task.
//! 3. `assess` is called from a background task, never on the thread that draws: it waits for git for the time that `GitWitness` was given at most (20 seconds, unless said otherwise) and takes no lock.
//! 4. The result is taken into the `Ledger`: `Taken::Same` says that nothing changed, so that nothing is shown again and nothing is started because the same result came in again.
//! 5. `Assessment::summary` is always shown and `Assessment::details` when it is opened; each `Link` says where to go (the diff of a file at its line, the card of a command in the Thread, a page).

use super::id::OperationId;
use super::record::{Operation, Place};
use serde::{Deserialize, Serialize};

mod anchor;
mod assess;
mod blocks;
pub fn private_path(path: &str) -> bool { blocks::private_path(path) }
mod changes;
mod check;
mod claim;
pub(super) mod flag;
mod git;
mod ledger;
mod link;
mod look;
pub mod saved;
mod stand;

pub use anchor::{Anchor, Binding, Dirty, Mismatch, Stamp, WorktreeId};
pub use changes::{Change, Changes, Form, Held, Totals};
pub use check::{Check, Currency, Outcome, RunRecord, Source, Tally, check_command, from_pull, from_runs, from_thread, settle, tally};
pub use claim::{Claim, Verdict, claims};
pub use look::{Found, Look, Patch, Reach, Seen, Witness, look};

// What the window reads the result of a task with (`workspace/delegate/evidence.rs`, `chat_ui/evidence.rs`).
pub use assess::{Assessment, Facts, Gap, assess};
pub use flag::Signal;
pub use git::GitWitness;
pub use ledger::{Ledger, Taken};
pub use link::Link;
pub use stand::{Cause, Standing};

// Named by the tests of the engine and by nothing else yet: whatever reads the result of a task takes its names out of this list, and takes the mark off them.
#[cfg(any(test, test_support))]
pub use check::{Ended, Observed, Told, Visible, is_check};
#[cfg(any(test, test_support))]
pub use claim::{Said, judge, statements};
pub use flag::Agreed;
#[cfg(any(test, test_support))]
pub use flag::{Flag, Level, is_test_path};
#[cfg(test)]
pub use look::{NoReach, NoWitness};

/// Why nothing can be said of a task's files, now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Why {
    /// The task runs on another Computer. What that Computer says of it is its own to say: nothing is read from here.
    Elsewhere { host: String },
    /// The task changes no files (it only reads), so it has no Worktree. What a person changes in the project meanwhile is not its work.
    NoWorktree,
    /// The Worktree is not there any more: it was removed, or never made, or the folder at its place is younger than the result of the task, or is another folder than the one that the task ended in, or
    /// that the result was first looked at in (another task was given the name that it left free).
    Gone,
    /// The Worktree was made from a commit that was not recorded whole (an older record holds nine characters of its name, which can name two objects), so what is the task's cannot be told from what was there.
    NoBase,
    /// The assistant may not be used for the task's folder any more, or nothing was said that it may.
    Revoked { words: String },
    /// Nothing was put in the place of the one that reads a Worktree.
    #[cfg(any(test, test_support))]
    NoWitness,
    /// git or the disk would not say, in their words.
    Unreadable { words: String },
}

#[cfg(any(test, test_support))]
impl Why {
    /// One line that says what is the matter, for a person or for a note beside a result.
    pub fn words(&self) -> String {
        match self {
            Why::Elsewhere { host } => format!("the task runs on {host}, which is looked at there and not from here"),
            Why::NoWorktree => "the task changes no files, so it has no Worktree to look at".to_string(),
            Why::Gone => "the Worktree of the task is not there any more".to_string(),
            Why::NoBase => "the commit that the Worktree was made from was not recorded, so its files cannot be told from what was there".to_string(),
            Why::Revoked { words } => format!("the assistant may not be used in the task's folder now: {words}"),
            Why::NoWitness => "nothing was put in the place of what reads a Worktree".to_string(),
            Why::Unreadable { words } => format!("the Worktree could not be read: {words}"),
        }
    }
}

/// Words made into one line and no longer than a note is, for what comes from a program or a person.
fn plain(words: &str) -> String {
    super::one_line(words)
}

/// A line of what a program wrote, for showing: the secrets are taken out before it is cut (a secret that is cut in half is no longer one that can be told), its control characters are left out, and it
/// is at most `most` characters. Its indentation stays.
fn masked(text: &str, most: usize) -> String {
    let roomy = crate::graphemes::head_bytes(text, 8 * 1024);
    let clean: String = crate::report::redact(roomy).chars().filter(|one| !one.is_control() || *one == '\t').collect();
    crate::graphemes::head(&clean, most).to_string()
}

/// Words of a program or a person for showing in one line of single spaces, with the secrets taken out before the cut, at most `most` characters.
fn shown(text: &str, most: usize) -> String {
    let roomy = crate::graphemes::head_bytes(text, 8 * 1024);
    let line = plain(&crate::report::redact(roomy));
    crate::graphemes::head(&line, most).to_string()
}

#[cfg(test)]
mod assess_tests;
#[cfg(test)]
mod bounds_tests;
#[cfg(test)]
mod check_tests;
#[cfg(test)]
mod claim_tests;
#[cfg(test)]
mod flag_tests;
#[cfg(test)]
mod ledger_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod made_tests;
#[cfg(test)]
mod reopen_tests;
#[cfg(test)]
mod scene;
#[cfg(test)]
mod stand_tests;
