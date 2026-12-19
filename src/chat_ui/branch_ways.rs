//! What the window says a Thread's session can do from a message (`chat_branch`): the strip under the message offers `Fork from here` and `Go back to here` only where it can be done, says
//! before the press when what it does is a summary and not the session itself, and the arrow is refused BEFORE anything is changed where it cannot be made.
//!
//! The log alone knows what the agent said it can do and where the message is. What the window adds is whether it has a program to start the agent again with, whether the agent forks at a message
//! and what goes along where nothing was chosen (`Workspace::branch_facts`): those are asked through a source, as the other things of the window are, and a view with no window round it has none.
//! The source is not told which message: what it says holds for the whole Thread, and what depends on the message is worked out here from the log, without a hash or a read of the disk, because it is asked of each row that is drawn.

use super::*;
use crate::chat_branch::{At, Refusal, Session, Ways, WindowFacts};
use crate::chat_restart::fork_at;
use crate::handoff::HandoffMode;
use crate::reasons::{Reason, Spot};

/// Where the window says what only it knows about the session of this Thread (`Workspace::branch_facts`): none is no word of the window's, and the buttons stay as the log alone has them.
pub type Source = std::rc::Rc<dyn Fn(&App) -> Option<WindowFacts>>;

/// What a Thread keeps of it.
#[derive(Default)]
pub(super) struct Memory {
    source: Option<Source>,
}

/// The sentence that says why the arrow did nothing: the window's own refusals, which leave the Thread and the field as they were. None for a Thread that is at work, which the window answers
/// itself with the name of its agent (`restart_pane_from`, as it always did).
pub(super) fn why_not_back(refusal: Refusal) -> Option<Reason> {
    match refusal {
        Refusal::AtWork => None,
        Refusal::NotUp => Some(Reason::BackNeedsOpenThread),
        Refusal::NoProgram => Some(Reason::NoWayBack),
    }
}

impl ChatView {
    /// Where the window says what only it knows about the session of this Thread.
    pub fn set_branch_ways_source(&mut self, source: Source) {
        self.branch_ways.source = Some(source);
    }

    /// What `Fork from here` and `Go back to here` would do at the message `ix`, or why they cannot now. None where there is no window to say what only it knows, or no conversation, and for
    /// a Thread on another computer, which is cut in the window and never started again from a summary (`revert_to_here`).
    pub(crate) fn ways_at(&self, ix: usize, cx: &App) -> Option<Ways> {
        if !self.local {
            return None;
        }
        let facts = self.branch_ways.source.as_ref().and_then(|source| source(cx))?;
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        let session = Session::of(log).with(facts);
        // What the bar over the field chose goes, and where it chose nothing what Settings say. Less than everything is always a summary.
        let whole = self.handoff.mode.unwrap_or(facts.default_mode) == HandoffMode::Full;
        let (fork_at, back_at) = Self::ats(log, ix, whole);
        Some(Ways::of(&session, fork_at, back_at))
    }

    /// Where `Fork from here` and `Go back to here` would be made at the message `ix`, from the rows alone. The last turn is the history that the session holds only where the agent that answered it is the one
    /// the Thread is with (`fork_at::is_own_history`): after a switch of agent the session was told the rest in a brief.
    pub(crate) fn ats(log: &crate::chat::ChatLog, ix: usize, whole: bool) -> (At, At) {
        let end = Self::turn_end_after(&log.items, ix);
        let keep = Self::turn_keep_for_revert(&log.items, ix);
        let fork_at = At { last: end >= log.items.len() && fork_at::is_own_history(log, end), whole, named_point: fork_at::has_point(log, end) };
        let back_at = At { last: false, whole, named_point: fork_at::has_point(log, keep) };
        (fork_at, back_at)
    }

    /// Whether taking the Thread back to the message at `ix` is refused now, before anything is changed: the files are as they are, the list is whole, and the field keeps its words.
    /// The Thread says why in its note. A Thread on another computer is cut in the window only (`revert_to_here`), which needs no program to be started, and is not asked.
    pub(super) fn back_refused(&mut self, ix: usize, cx: &mut Context<Self>) -> bool {
        if !self.local {
            return false;
        }
        let Some(Err(why)) = self.ways_at(ix, cx).map(|ways| ways.back) else { return false };
        let Some(reason) = why_not_back(why) else { return false };
        self.terminal.update(cx, |terminal, cx| terminal.note(reason.at(Spot::Note), cx));
        true
    }
}
