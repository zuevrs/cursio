//! Where a person is in the four steps of `Set up this PC`, and what a look changed against the look before it. Pure, over the states that `pc_setup::steps` judged: the page
//! puts sentences round them (`pc_setup_page.rs`), and nothing here reads the PC, runs a program or asks for rights.
//!
//! The steps are in the order a Mac reaches the PC, so the first one that is not ready is the nearest thing in the way. The page points to it, opens it, and follows it: when a look
//! confirms that it is ready the pointer moves on to the next one, and when a look finds that a step that was ready is not (the service was stopped again, the key file was
//! replaced) the pointer goes back to it and the page says so, never leaving a person on a later step whose way is shut.

use crate::pc_setup::{State, Step, Which};

/// The first step that is not ready: the one the page points to. Before the first look is in, and when every step is ready, it points nowhere.
pub(super) fn first_incomplete(steps: &[Step]) -> Option<Which> {
    steps.iter().find(|step| !matches!(step.state, State::Ready | State::Looking)).map(|step| step.which)
}

/// What a look changed in the steps, against the look before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    /// A step that was not ready is ready now: the look confirmed what was done.
    Done(Which),
    /// A step that was ready is not any more, and how it stands now.
    Undone(Which, State),
}

/// How each step stands, as a look leaves it: what the next look is compared with.
pub(super) fn states(steps: &[Step]) -> Vec<(Which, State)> {
    steps.iter().map(|step| (step.which, step.state)).collect()
}

/// What `now` changed against `before`. A step that was not judged yet counts for nothing. Of the steps that are not ready any more only the first is told: the ones after it that
/// are not ready either (the step of the Mac waits for the three above it) stand behind it for the same reason. The step of the Mac coming to be ready is not told as something done:
/// it is ready because the three above it are, and the page says that as a whole.
pub(super) fn changes(before: &[(Which, State)], now: &[Step]) -> Vec<Change> {
    let mut out = Vec::new();
    let mut undone = false;
    for step in now {
        let Some(&(_, was)) = before.iter().find(|(which, _)| *which == step.which) else { continue };
        match (was, step.state) {
            (State::Looking, _) | (_, State::Looking) => {}
            (State::Ready, State::Ready) => {}
            (State::Ready, state) => {
                if !undone {
                    out.push(Change::Undone(step.which, state));
                    undone = true;
                }
            }
            (_, State::Ready) if step.which != Which::Mac => out.push(Change::Done(step.which)),
            _ => {}
        }
    }
    out
}

/// What the person is to do about a step that is not ready: the one thing, in a sentence. The page says it under the title of the step that it points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    /// Paste the commands that the step shows, in a PowerShell opened as administrator, then look again.
    Paste,
    /// Put right what the step marks (it has no commands: a PC with no network is not mended by a line of PowerShell), then look again.
    Mend,
    /// The look could not tell: look again, and read what it found.
    Look,
}

/// What a step that is not ready asks of a person, or nothing for a step that is ready or waits behind the ones above it.
pub(super) fn action_of(step: &Step) -> Option<Action> {
    match step.state {
        State::Todo if step.commands.is_some() => Some(Action::Paste),
        State::Todo => Some(Action::Mend),
        State::Unsure => Some(Action::Look),
        State::Ready | State::Looking | State::Waits => None,
    }
}
