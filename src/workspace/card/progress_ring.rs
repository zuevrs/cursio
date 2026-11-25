//! How far an agent has come, from 0 to 1 (b3717, his A1065a-b; Cursor's `progressColorId` on the status dot of the leading icon of an agent's row). The ring that was painted round the dot of a
//! row of the Sessions panel is gone with the panel (his A1089a); what is left is the number, which the harness tells of a row at work (`sessions progress:` in `card_describe`).
//!
//! What a row knows of how far an agent has come is one of two things. The first is the plan of the turn that goes on (`rail::Agent::plan`: the steps that are done of the steps
//! in all, where the agent has a Thread); it is what the agent itself means by its progress, so it is read first. The second is the number that the program of the pane writes
//! (`OSC 9;4`, `rail::progress_of`), for an agent that runs in a terminal. An agent that works or waits for the person has a number; one that is done or failed has none, since the dot
//! says how it ended.

use super::*;

/// How far this agent has come, from 0 to 1, where its row is to say it: the plan if it has one, else the number of the program, and none for an agent that is done or failed.
pub(super) fn fraction(agent: &rail::Agent) -> Option<f32> {
    matches!(agent.look, rail::Look::Working | rail::Look::Waiting).then(|| fraction_of(agent.plan, rail::progress_of(&agent.key))).flatten()
}

/// The fraction of a plan (steps done, steps in all) or else of a program's number in percent. A plan with no steps says nothing; one that has gone past its end is the end, and so is
/// a number past a hundred.
pub(super) fn fraction_of(plan: Option<(usize, usize)>, percent: Option<u8>) -> Option<f32> {
    match (plan, percent) {
        (Some((done, total)), _) if total > 0 => Some(done.min(total) as f32 / total as f32),
        (_, Some(percent)) => Some(f32::from(percent.min(100)) / 100.0),
        _ => None,
    }
}
