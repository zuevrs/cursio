//! The end of the commands that a stopped turn started, and what the Thread says of it (`build230`, items 2 and 3 of the order that a Stop ends the
//! command it started).
//!
//! A Stop asks the agent to end the turn, and some agents end the turn and leave the shell command to go on: Codex's unified exec keeps a command that
//! went past its yield time as a background terminal of the Thread's own Codex (seen live, 26 s and more after the Stop), and Claude Code's Stop does
//! not end one that a Send now moved to the background. A card that says so (`stop_ends_commands`) has this done for it, in steps that the engine
//! only SAYS, for it never touches the system (`tree.rs` does, from the program of the pane):
//! - each turn that begins asks for a record of what runs under the agent (`Out::TurnBegins`), which replaces the record of the turn before;
//! - a Stop of the person that turned the turn into `Done(stopped)` sets a wait (`WAIT`): the agent that ends its own commands has done it by then;
//! - when the wait is over, or a new turn begins first, `Out::EndCommands` is told once, and the program ends the commands that are new since the record
//!   (a shell, or a program that runs on a terminal that is not its parent's, as Codex runs a single program) and what they started: SIGTERM, and
//!   SIGKILL 3 s later (`tree::end_new_since`);
//! - the program says how many it asked to end (`Ev::CommandsEnded`), and the Thread says what became of them under the Stop: `COMMAND_ENDED` when
//!   there were some, and the note that the card says for a Stop that left a command (`stop_leaves_commands_note`: `The command goes on. Ask Codex to
//!   end it, or close this Thread.`) when there were none, for then the command is where it was.
//!
//! The card's note is therefore not said when the Stop is pressed, for a card that ends commands, but kept until the end has looked: the Thread never
//! says that a command goes on, and a moment later that it was ended. A Stop that no end follows (a Send now, a turn that ended in another way, an
//! agent that was begun again) says the note as it always did. Only a Stop of the person's: a turn that ended by itself, one that failed, and one that
//! was stopped so that a message could go first (Send now) ask for nothing, so the commands of those are what they were. A card that does not say it
//! is not asked for a record, and nothing is looked at.

use super::*;
use std::collections::VecDeque;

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
    /// The note that the Stop that is being pressed or has just ended its turn would have said at once (`stop_leaves_commands_note`), kept until the
    /// end of its commands has looked. Taken by the end that is told (`asked`), or said at once where no end follows.
    held: Option<&'static str>,
    /// One for each end that was told and is not answered yet (`Ev::CommandsEnded`), the oldest first: the note of the Stop that asked for it, which is
    /// said if the end found nothing. A new turn can begin before the answer comes, so there may be more than one.
    asked: VecDeque<Option<&'static str>>,
}

impl CommandEnd {
    /// Whether the clock has something to do here: the end of the commands of a Stop is told when its time comes.
    pub(super) fn counts_time(&self) -> bool {
        self.due.is_some()
    }
}

impl Engine {
    /// A turn begins. A Stop that is still waiting for its end is ended first (the new record must not hold what that Stop meant to end, and the new
    /// turn must not meet it), then the record of this turn is asked for where the card ends commands.
    pub(super) fn command_end_begins(&mut self, out: &mut Vec<Out>) {
        if self.command_end.due.take().is_some() {
            self.command_end_asks(out);
        }
        // A note that no end came for (the turn that was stopped never ended: the agent went) is not said late, in the turn that begins now.
        self.command_end.held = None;
        self.command_end.recorded = self.vendor().is_some_and(|vendor| vendor.acp_quirks.stop_ends_commands());
        if self.command_end.recorded {
            out.push(Out::TurnBegins);
        }
    }

    /// The end is asked of the program, once, for the Stop whose note is held (if it has one).
    fn command_end_asks(&mut self, out: &mut Vec<Out>) {
        self.command_end.asked.push_back(self.command_end.held.take());
        out.push(Out::EndCommands);
    }

    /// The Stop is pressed and the card has a note for it (`note`): for a card that ends the commands of a stopped turn the note is kept, and None is
    /// what is said now; for any other card, and for a Stop that no end follows (`drop_waiting` is false for Send now), it is said as it was.
    pub(super) fn command_end_holds(&mut self, drop_waiting: bool, note: Option<&'static str>) -> Option<&'static str> {
        if drop_waiting && self.command_end.recorded {
            self.command_end.held = note;
            return None;
        }
        note
    }

    /// The turn ended (`reason` is the agent's `stopReason`). If it ended as stopped by the person's own Stop, the end of what it started is due after
    /// `WAIT`. A turn that ended in any other way, or was stopped for a message that goes first, sets nothing, and a Stop that came when no record was
    /// asked for (a card that does not end commands) sets nothing either: the note that was kept for the Stop, if one was, is said now, for no end
    /// is coming to say what became of the command.
    pub(super) fn command_end_stopped(&mut self, reason: &str, out: &mut Vec<Out>) {
        if reason == "cancelled" && self.cancelling.is_some() && !self.hurry.cut() && self.command_end.recorded {
            self.command_end.due = Some(self.now + WAIT);
        } else if let Some(words) = self.command_end.held.take() {
            self.command_goes_on_note(Some(words), out);
        }
    }

    /// The tick tells the end when its time has come.
    pub(super) fn command_end_tick(&mut self, out: &mut Vec<Out>) {
        if self.command_end.due.is_some_and(|due| self.now >= due) {
            self.command_end.due = None;
            self.command_end_asks(out);
        }
    }

    /// The program has ended what it found for the oldest end that was told, and says how many it asked to end (none where it could not look, as where
    /// the agent was gone). The Thread says what became of the commands under the Stop: that the command was ended where something was, and else the
    /// card's own note, if it had one, for the command is where it was.
    pub(super) fn command_end_ended(&mut self, found: usize, out: &mut Vec<Out>) {
        let Some(held) = self.command_end.asked.pop_front() else {
            return;
        };
        if found > 0 {
            self.command_goes_on_note(Some(chat::COMMAND_ENDED), out);
            // A command that the agent said went to the background is among the commands that were ended: its row is over (`background.rs`).
            self.background_stopped(out);
        } else {
            self.command_goes_on_note(held, out);
        }
    }
}
