//! The end of the commands that a stopped turn started (`build230`, item 2 of the order that a Stop ends the command it started).
//!
//! A Stop asks the agent to end the turn, and some agents end the turn and leave the shell command to go on: Codex's unified exec keeps a command that
//! went past its yield time as a background terminal of the Thread's own Codex (seen live, 26 s and more after the Stop), and Claude Code's Stop does
//! not end one that a Send now moved to the background. A card that says so (`stop_ends_commands`) has this done for it, in three steps that the engine
//! only SAYS, for it never touches the system (`tree.rs` does, from the program of the pane):
//! - each turn that begins asks for a record of what runs under the agent (`Out::TurnBegins`), which replaces the record of the turn before;
//! - a Stop of the person that turned the turn into `Done(stopped)` sets a wait (`WAIT`): the agent that ends its own commands has done it by then;
//! - when the wait is over, or a new turn begins first, `Out::EndCommands` is told once, and the program ends the shells that are new since the record
//!   and what they started: SIGTERM, and SIGKILL 3 s later (`tree::end_new_since`).
//!
//! Only a Stop of the person's: a turn that ended by itself, one that failed, and one that was stopped so that a message could go first (Send now)
//! ask for nothing, so the commands of those are what they were. A card that does not say it is not asked for a record, and nothing is looked at.

use super::*;

/// How long after the Stop that turned a turn into `Done(stopped)` the end of its commands waits. An agent that ends its own commands at a Stop (every
/// card but Codex's, and Claude Code's for a command that was not moved) has done it by this time, and the look afterwards finds nothing to end.
pub(super) const WAIT: Duration = Duration::from_millis(1500);

/// What the engine keeps of it.
#[derive(Debug, Default)]
pub(super) struct CommandEnd {
    /// The record that the program was asked for when the turn began is the one that a Stop of this turn is judged by: false where the card does not
    /// end commands, and until the first turn begins.
    recorded: bool,
    /// When the end is due: set by a Stop of the person's that ended the turn, and taken when `Out::EndCommands` is told. None while no Stop waits.
    due: Option<Duration>,
}

impl Engine {
    /// A turn begins. A Stop that is still waiting for its end is ended first (the new record must not hold what that Stop meant to end, and the new
    /// turn must not meet it), then the record of this turn is asked for where the card ends commands.
    pub(super) fn command_end_begins(&mut self, out: &mut Vec<Out>) {
        if self.command_end.due.take().is_some() {
            out.push(Out::EndCommands);
        }
        self.command_end.recorded = self.vendor().is_some_and(|vendor| vendor.acp_quirks.stop_ends_commands());
        if self.command_end.recorded {
            out.push(Out::TurnBegins);
        }
    }

    /// The turn ended as stopped by the person's own Stop (`reason` is the agent's `stopReason`): the end of what it started is due after `WAIT`. A turn
    /// that ended in any other way, or was stopped for a message that goes first, sets nothing, and a Stop that came when no record was asked for
    /// (a card that does not end commands) sets nothing either.
    pub(super) fn command_end_stopped(&mut self, reason: &str) {
        if reason == "cancelled" && self.cancelling.is_some() && !self.hurry.cut() && self.command_end.recorded {
            self.command_end.due = Some(self.now + WAIT);
        }
    }

    /// The tick tells the end when its time has come.
    pub(super) fn command_end_tick(&mut self, out: &mut Vec<Out>) {
        if self.command_end.due.is_some_and(|due| self.now >= due) {
            self.command_end.due = None;
            out.push(Out::EndCommands);
        }
    }
}
