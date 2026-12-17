//! Which of the things that ask the person something stands over the field: ONE, the first of the order below (his A1146: over the field there is nothing unless something asks for the
//! person; Cursor shows ONE tray at a time, the one that blocks before the one a pill opened: `ComposerAnchorTrayOverlay`, composer/m07106). Before this the strips of the flow stacked, up to
//! twelve of them (a switch of agent, a spent budget, a restart, an offer to compact, a lost answer, the branch, the plan's limit ...), each with a frame of its own.
//!
//! This file is the order and the one rule, as data: `Over` says what may stand and in which order, and `Held` says whether the place over the field is taken while the kinds are asked in that
//! order, so that a later one is not even kept. What each strip says and how it is drawn is its own file. The Thread's own question (`ask_dock`) is above all of them and is asked first
//! (`Held::begin`). Not in the order: what the person started and keeps (`changing`, the banner of a message that is being edited, and `hearing`, the strip of the dictation), which stand nearest the
//! field whatever else stands, and what only TELLS (the line of the cache, which gives way to the offer to compact and to the budget, and the programs the agent left running, which give way to a
//! switch of agent that asks about the same ones). Every card of the place, in the order or out of it, is drawn by `foot_card.rs`: one shape, one gap to the field.

/// What may stand over the field and ask the person something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Over {
    /// A switch of agent that would end the programs the old one left running (`leaving.rs`): the switch waits for the answer.
    Leaving,
    /// The spent budget of a Task (`budget_guard.rs`): nothing is sent while it stands.
    Budget,
    /// An agent that died in the middle of a turn and was opened again (`continue_where.rs`).
    Continuing,
    /// The offer to compact a quiet Thread that holds a lot (`compact_offer.rs`).
    Compact,
    /// The words of an answer that a question took with it when it went (`ask_dock/lost_answer.rs`).
    Lost,
    /// The folder is on another branch than the Thread (`branch_notice.rs`).
    Notice,
    /// A new Thread's plan is full before the first message (`limit_ahead.rs`).
    Ahead,
    /// A message of the person's that the agent may not have (`unsent.rs`): the person says what becomes of it before anything is said on.
    Unsent,
    /// What another agent would receive, shown before the switch to it is made (`handoff_preview.rs`): the person asked for it, and the switch waits for the answer.
    Preview,
    /// The Markdown of a run of messages that the person picked to copy, shown before it is copied (`range_copy.rs`): the person asked for it, and nothing is copied until Copy is pressed.
    Range,
    /// Work that the assistant of the Thread would hand to another agent, and the yes that may become a rule (`delegate.rs`): nothing is started before the person presses.
    Delegate,
    /// A message that was set for a later moment and is held for the person (`later_send.rs`): it was not said, and the person says what becomes of it.
    Later,
    /// What a plugin made of words that the person chose, shown before anything is done with it, the asking that waits for the plugin, and the rewrite of the draft that can be taken back (`plugin_acts.rs`).
    PluginAct,
}

impl Over {
    /// All of them, in the order in which they may stand: what stops the person from going on first (a switch that waits, a budget that holds every send), then the person's own message that
    /// may not have arrived (a press of `Continue` would go on from a turn that the agent never began), then what offers a way on (to go on after a restart, to compact), then what gives back or
    /// tells (a lost answer, the branch, the plan's limit).
    pub(super) const ORDER: [Over; 13] = [Over::Leaving, Over::Preview, Over::Range, Over::Delegate, Over::PluginAct, Over::Budget, Over::Unsent, Over::Continuing, Over::Compact, Over::Lost, Over::Notice, Over::Ahead, Over::Later];
}

/// Whether the place over the field is taken, while the kinds are asked one after another in the order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Held(bool);

impl Held {
    /// The place is taken from the start where the Thread's own question stands.
    pub(super) fn begin(asking: bool) -> Held {
        Held(asking)
    }

    /// Whether the place is taken: it is what each strip is told as its `asking`, and a strip that is told so draws nothing.
    pub(super) fn is_taken(self) -> bool {
        self.0
    }

    /// What a kind drew, given the place if it is free: the first kind that draws takes it, and what a later kind drew while it was taken is not kept.
    pub(super) fn take<T>(&mut self, drawn: Option<T>) -> Option<T> {
        if self.0 {
            return None;
        }
        if drawn.is_some() {
            self.0 = true;
        }
        drawn
    }
}
