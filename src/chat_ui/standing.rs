//! Who an assistant's Thread is for, told to its agent: the name and the role that the person gave the assistant go in front of the first message that the person says in the Thread, once.
//!
//! An assistant's Thread is an ordinary Thread of its agent, and nothing in the request that the agent gets says whose it is: two assistants of one agent and one model, with two roles, would be told the
//! same. The window knows the tie (`Workspace::standing_of`, the same one that names the Thread over its head) and gives the Thread the note (`acp::standing_note`); the Thread puts it in front of the next
//! message that can carry it, as it puts any words of the window's own (`restart_prelude`), and shows the person's words alone (`chat_restart::displayed_user_text`). It is said with the first message after
//! the Thread was opened, whether the conversation is a new one or one that was gone back to (the role may have been changed since), and not again while the Thread stays open. A Thread that is no
//! assistant's is given nothing and says nothing. What the note says gives no permission to do anything.

use super::*;

/// How the Thread asks the window what its assistant is told: none for a Thread that is no assistant's.
pub type Source = std::rc::Rc<dyn Fn(&App) -> Option<String>>;

impl ChatView {
    /// Gives the Thread the window's answer to whose Thread it is, in the words of the note. A Thread with none is nobody's.
    pub fn set_standing_source(&mut self, source: Source) {
        self.standing_source = Some(source);
    }

    /// Asks the window what the note is, in each frame until it has gone with a message, and keeps it: a message is said from places where the window is being changed, and what it says is not read
    /// from there.
    pub(super) fn look_for_standing(&mut self, cx: &mut Context<Self>) {
        if self.standing_told {
            return;
        }
        let note = self.standing_source.as_ref().and_then(|source| source(cx));
        if note != self.standing {
            self.standing = note;
        }
    }

    /// The Thread is an assistant's and has told nothing of who it is: the note goes in front of the message that is said next, where nothing else of the window's goes in front of it. A command
    /// of the agent goes alone and the note waits for words that are none (`chat_restart::take_prelude`).
    pub(super) fn take_up_the_standing(&mut self) {
        if self.standing_told || self.restart_prelude.is_some() {
            return;
        }
        if let Some(note) = self.standing.clone() {
            self.standing_told = true;
            self.restart_prelude = Some(note);
        }
    }
}
