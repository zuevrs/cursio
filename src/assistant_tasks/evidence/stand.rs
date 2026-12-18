//! Whether a result still stands.
//!
//! A result was true of the Worktree as it was seen. It stops being true when the Worktree moves on, and a result is never made out to be current by the lack of a reason to say otherwise: it is
//! current when something says so (an earlier look that was kept, or a report that is newer than every file of the change), unproven when nothing can be compared, stale when something moved, and
//! unavailable when the Worktree cannot be looked at at all. Nothing is run to find out.

use super::*;

/// What moved since the result was seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cause", rename_all = "snake_case")]
pub enum Cause {
    /// The Worktree stands on another commit.
    Revision { was: String, now: String },
    /// Other files differ from the commit than did, or the same files hold other things.
    Files,
    /// A file of the change was edited after the result was seen, or after the assistant reported.
    Edited,
    /// The result is of another task, Thread or Worktree than the one that is looked at.
    Other { which: Mismatch },
}

/// Where a result stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "standing", rename_all = "snake_case")]
pub enum Standing {
    /// What was seen is what the Worktree holds now, as far as an earlier look or the time of the report can tell.
    Current,
    /// Nothing earlier was kept to compare with and the assistant has not reported: what is shown is what the Worktree holds now, and nothing says that it is what the assistant did.
    Unproven,
    /// Something moved.
    Stale { causes: Vec<Cause> },
    /// Nothing can be said of the Worktree now.
    Unavailable { why: Why },
}

impl Standing {
    #[cfg(test)]
    pub fn is_current(&self) -> bool {
        matches!(self, Standing::Current)
    }

    /// Where a look leaves a task's result, against what was kept of an earlier look (`kept`) and when the assistant reported.
    pub fn of(look: &Look, task: &Operation, kept: Option<&Stamp>) -> Standing {
        match look {
            Look::Unavailable(why) => Standing::Unavailable { why: why.clone() },
            Look::Seen(seen) => of_seen(seen, task, kept),
        }
    }
}

fn of_seen(seen: &Seen, task: &Operation, kept: Option<&Stamp>) -> Standing {
    let mut causes = Vec::new();
    let reported = task.report.as_ref();
    // A report that came from a Thread other than the one that does the task is another task's, whatever the files say.
    if let Some(report) = reported {
        let said = report.link.thread.as_str();
        if !said.is_empty() && !seen.binding.thread.is_empty() && said != seen.binding.thread {
            causes.push(Cause::Other { which: Mismatch::Thread });
        }
    }
    if let Some(stamp) = kept {
        match stamp.binding.differs(&seen.binding) {
            Some(which) => causes.push(Cause::Other { which }),
            None => {
                if stamp.anchor.revision != seen.anchor.revision {
                    causes.push(Cause::Revision { was: stamp.anchor.revision.clone(), now: seen.anchor.revision.clone() });
                } else if stamp.anchor.state != seen.anchor.state {
                    causes.push(Cause::Files);
                }
                if seen.anchor.touched > stamp.at {
                    causes.push(Cause::Edited);
                }
            }
        }
    }
    if let Some(report) = reported
        && seen.anchor.touched > report.at
        && !causes.contains(&Cause::Edited)
    {
        causes.push(Cause::Edited);
    }
    if !causes.is_empty() {
        Standing::Stale { causes }
    } else if kept.is_some() || reported.is_some() {
        Standing::Current
    } else {
        Standing::Unproven
    }
}
