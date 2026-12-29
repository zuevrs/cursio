//! What a tool says when the hold of the door ended it before it was done (build90 q1).
//!
//! A client gives up a call that takes too long (dsh does at 60 s, and tells its model an error). So the door gives every call a HOLD
//! (`mcp_http::HOLD`, 50 s) and ends a call that is still going there, in time, with a RESULT: that the call ended is the door's doing and no
//! failure of the tool. The tool that asks the person has its own ending (`ask::PENDING`: its question stays on the screen and the next call takes
//! it up). A command that is run for any other tool is stopped at the hold, and this says what that stop leaves. It differs by what the tool does:
//!
//! - a tool that only reads or only waits (`pane_wait`, `checks`, `browser_wait`, `pane_read`, `git_diff` ...) loses nothing: it is called again;
//! - a tool that STARTS work and may wait for it (`agent_start`, `agent_prompt`, `worktree_new`, `run`) has started it: it must NOT be called again
//!   (that would start the work a second time); the work is found with `pane_list` and waited for with `pane_wait`;
//! - every other tool that does something (`git_push`, `git_commit`, `pr_create`, `worktree_archive`, `agent_stop`, `screen_type`, `browser_click` ...)
//!   was stopped where it was: what it did is not known, and the state is looked at before it is called again.
//!
//! `cursio mcp` over stdio has no hold, and a call there takes what it takes.

use super::said;
use serde_json::Value;
use std::time::Duration;

/// How a tool ends when the hold stops it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ending {
    /// It can be called again as it was, and loses nothing.
    Again,
    /// It started work that goes on: it is not called again.
    Started,
    /// It was stopped half way: what it did is not known.
    Unknown,
}

/// The tools that start work and may wait for it (`wait`), so that a stop at the hold leaves the work running. `run` (build137, I06) is one: its
/// command is a pane of its own, and the door ending the wait is a process that was stopped, which cannot close that pane, so the command goes on
/// and a second call would run it a second time.
pub(super) const STARTS: &[&str] = &["agent_start", "agent_prompt", "worktree_new", "run"];

/// How a tool ends at the hold: by what it does (`reads`: it only looks, or only waits).
pub(super) fn ending_of(name: &str, reads: bool) -> Ending {
    if STARTS.contains(&name) {
        Ending::Started
    } else if reads {
        Ending::Again
    } else {
        Ending::Unknown
    }
}

/// How long the hold was, in words: whole seconds, or `a moment` for a hold that a test shortened under one.
pub(super) fn after(hold: Duration) -> String {
    match hold.as_secs() {
        0 => "a moment".to_string(),
        1 => "1 second".to_string(),
        seconds => format!("{seconds} seconds"),
    }
}

/// What became of a call that the hold stopped, and what to do, in the tool's own words.
pub(super) fn words(name: &str, ending: Ending, hold: Duration) -> String {
    let when = after(hold);
    match ending {
        Ending::Again => format!(
            "{name} is still running after {when}, so it was stopped here to give you an answer before your client gives up the call. It only looks, \
             so call {name} again with the same arguments to go on."
        ),
        Ending::Started => format!(
            "{name} started its work and it is still going after {when}, so it was stopped waiting here to give you an answer before your client \
             gives up the call. Do not call {name} again: that would start the work a second time. Find the pane with pane_list and wait for it with pane_wait."
        ),
        Ending::Unknown => format!(
            "{name} was still running after {when}, so it was stopped here to give you an answer before your client gives up the call. What it did \
             before it was stopped is not known: look at the state first (pane_list, git_status, browser_snapshot) before you call {name} again."
        ),
    }
}

/// The line that stands over what a command had printed when the hold stopped it. A window that reads the answer of a start (the pane that it made is printed after the words of the
/// hold, not first) finds the pane after this line.
pub const PRINTED_SO_FAR: &str = "What it had printed so far:";

/// The result of a call that the hold stopped: what became of it and what to do (`words`), and what the command had printed so far when it printed
/// something (it may name the pane that was started).
pub(super) fn result(name: &str, ending: Ending, hold: Duration, printed: &str) -> Value {
    let mut words = words(name, ending, hold);
    let printed = printed.trim();
    if !printed.is_empty() {
        words.push('\n');
        words.push_str(PRINTED_SO_FAR);
        words.push('\n');
        words.push_str(printed);
    }
    said(&words, false)
}
