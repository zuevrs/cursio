//! How a message would TRAVEL if it were sent now (`Way`), kept apart from whether an action EXISTS (`Ability`). A Thread that mixes the two sends a message by a way that the agent never
//! confirmed, or tells a person that a button does nothing when it did something that nobody saw.
//!
//! The words of `Want` are the keys that the field already has (`chat_ui::send_ways`: Return, Command and Return, and Send now on a message that waits), and `Way` is what each comes to, written as
//! data of the session so that a spoken turn and an assistant that ask are answered as the field is; a test holds `SendFacts::may_steer` to the same answer.

use super::{Ability, Block, SessionActions};

/// What the sender asks for. A spoken turn asks the plain send, and the steer or the queue only where the person pressed the one or the other for words that were kept for a turn at work
/// (`ChatView::say_by_voice_as`). `Send now` is read where tests hold it to the key's own answer (`SendFacts::may_steer`), and is there for an assistant that asks what a key would do; a
/// reader that needs it in the window takes the gate off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// Plain send: what Return does. With no turn at work the message goes at once; with one it waits for the turn to end.
    Send,
    /// Into the turn that is at work, where the agent takes a message in (Command and Return); where it does not, what Return does.
    Steer(Message),
    /// `Send now` on a message that waits: into the turn where the agent takes it in, or by stopping the turn and making the message the next one.
    #[cfg(any(test, test_support))]
    SendNow(Message),
}

/// What a message is, as far as the way of putting it into a turn depends on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Message {
    /// It carries files.
    pub files: bool,
    /// It begins with `/` and no command of the window's own takes it: a command of the agent's screen, which the agent runs as its next prompt and never as words put into a turn.
    pub slash: bool,
}

/// How a message travels, if it is sent now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// No turn is at work: it goes at once as a turn of its own.
    NewTurn,
    /// Into the turn that is at work, which takes it in. Only the keys that steer reach it (`Want::Steer`), and a spoken turn that the person asked to steer.
    IntoTurn,
    /// It waits in the queue for the turn to end, and then goes as a turn of its own.
    AfterTurn,
    /// The turn is stopped, and the message is the next turn. Only `Send now` reaches it (`Want::SendNow`).
    #[cfg(any(test, test_support))]
    StopsThenSends,
    /// The agent is not up (it starts, is woken, or is let go of): the engine keeps the message and sends it when the agent is up. Never for a spoken turn.
    WhenUp,
    /// The account the agent runs on is no longer the one in use, so the engine begins the agent again, in a NEW session, and the message goes there. Never for a spoken turn:
    /// the words were meant for the session that the person was talking in.
    InNewSession,
    /// Nothing is sent, and nothing is kept to be sent later.
    Refused(Block),
}

impl SessionActions {
    /// How a message travels if it is sent now by this key. Pure: it asks the agent nothing and sends nothing.
    ///
    /// The refusal that comes first is the one that stops every way (no agent, the program ended, the line down). With the agent not up the message is kept for it. With a turn at work
    /// and a question that waits, the question gives way and the message goes after it, as it does for a typed message today (`ask_gives_way`), so it is never steered into the turn.
    pub fn way(&self, want: Want) -> Way {
        if let Ability::Blocked(block, _) = self.text {
            return Way::Refused(block);
        }
        if self.live.account_moved {
            return Way::InNewSession;
        }
        if self.live.asleep || self.live.waking || !self.live.ready {
            return Way::WhenUp;
        }
        if !self.live.working {
            return Way::NewTurn;
        }
        match want {
            Want::Send => Way::AfterTurn,
            want => self.way_at_work(want),
        }
    }

    /// Whether a message of this kind goes into the turn that is at work: the agent takes it in, the turn is neither ending nor waiting for an answer, and the message is of a kind that the
    /// agent takes in (not a command of the agent's screen, and files only where the agent takes them).
    fn may_steer(&self, message: Message) -> bool {
        self.steer.confirmed_in_principle()
            && !self.live.stopping
            && !self.live.pending.waits()
            && !message.slash
            && (!message.files || self.steer_files.confirmed_in_principle())
    }

    /// Command and Return, and Send now, with a turn at work.
    fn way_at_work(&self, want: Want) -> Way {
        match want {
            Want::Send => Way::AfterTurn,
            Want::Steer(message) if self.may_steer(message) => Way::IntoTurn,
            Want::Steer(_) => Way::AfterTurn,
            #[cfg(any(test, test_support))]
            Want::SendNow(message) if self.may_steer(message) => Way::IntoTurn,
            // The turn is stopped for it only where Stop reaches the agent: a message with files for an agent that takes words into a turn and no more is sent this way too, and a turn that is
            // already being stopped is not stopped twice.
            #[cfg(any(test, test_support))]
            Want::SendNow(_) if self.stop_and_send.confirmed_in_principle() && !self.live.stopping && !self.live.pending.waits() => Way::StopsThenSends,
            #[cfg(any(test, test_support))]
            Want::SendNow(_) => Way::AfterTurn,
        }
    }
}
