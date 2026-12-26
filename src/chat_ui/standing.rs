//! Who an assistant's Thread is for, told to its agent: the name and the role that the person gave the assistant, and what the person decided for it in the place it works in, go in front of the first
//! message that the person says in the Thread, once.
//!
//! An assistant's Thread is an ordinary Thread of its agent, and nothing in the request that the agent gets says whose it is: two assistants of one agent and one model, with two roles, would be told the
//! same. The window knows the tie (`Workspace::standing_of`, the same one that names the Thread over its head) and gives the Thread the note (`acp::standing_note_with`); the Thread puts it in front of the
//! next message that can carry it, as it puts any words of the window's own (`restart_prelude`), and shows the person's words alone (`chat_restart::displayed_user_text`). It is said with the first message
//! after the Thread was opened, whether the conversation is a new one or one that was gone back to (the role may have been changed since), and not again while the Thread stays open. What the person
//! decided is in it only as the window says it is still to be told to this conversation, and the window is told once a message has really taken it (`standing_latch`), so that a conversation that is gone
//! back to is told what changed and not the same words again. A Thread that is no assistant's is given nothing and says nothing. What the note says gives no permission to do anything.

use super::*;

/// How the Thread asks the window what its assistant is told: none for a Thread that is no assistant's.
pub type Source = std::rc::Rc<dyn Fn(&App, bool) -> Option<StandingNote>>;

impl ChatView {
    /// Gives the Thread the window's answer to whose Thread it is, in the words of the note. A Thread with none is nobody's.
    pub fn set_standing_source(&mut self, source: Source) {
        self.standing_source = Some(source);
    }

    /// Asks the window what the note is, in each frame until it has gone with a message, and keeps it: a message is said from places where the window is being changed, and what it says is not read
    /// from there. Where the note went in front of a message, the window is told so, once, when what it is being changed for is over.
    pub(super) fn look_for_standing(&mut self, cx: &mut Context<Self>) {
        self.refresh_standing(false, cx);
    }

    pub(super) fn refresh_standing(&mut self, dispatch: bool, cx: &mut Context<Self>) {
        if (!dispatch && self.standing.is_done()) || self.standing.waiting(|attempt| {
            self.terminal.read(cx).sends().standing_taken(attempt)
        }) {
            return;
        }
        let answer = self.standing_source.clone().and_then(|source| source(cx, dispatch));
        // A receipt can arrive on the dispatch frame itself. Finish the preceding
        // turn before checking the next one against the same fresh snapshot.
        let pending = dispatch && !self.standing.is_done();
        let next = pending.then(|| answer.clone());
        if let Some(sent) = self.standing.look(answer, &mut self.restart_prelude) {
            cx.defer(move |cx| sent(cx));
        }
        if let Some(answer) = next.filter(|_| self.standing.is_done()) {
            let _ = self.standing.look(answer, &mut self.restart_prelude);
        }
    }

    pub(super) fn follow_standing(&mut self, attempt: crate::session::Attempt, cx: &mut Context<Self>) {
        if self.standing.track(attempt, &self.restart_prelude) {
            self.terminal.update(cx, |terminal, _| terminal.sends_mut().follow_standing(attempt));
        }
    }

    /// Both recipients can be behind another tab. Refresh their own standing even if neither has rendered yet.
    pub(crate) fn send_handover_after(&mut self, window: &Window, cx: &mut Context<Self>) {
        let words = self.draft(cx);
        let files: Vec<_> = self.files.iter().map(|file| file.path.clone()).collect();
        cx.defer_in(window, move |this, window, cx| {
            if !this.handover_matches(&words, &files, cx)
                || !this.files.iter().map(|file| &file.path).eq(files.iter()) {
                return;
            }
            this.look_for_standing(cx);
            this.send_reviewed(window, cx);
            this.look_for_standing(cx);
        });
    }

    /// The Thread is an assistant's and has told nothing of who it is: the note goes in front of the message that is said next, where nothing else of the window's goes in front of it. A command
    /// of the agent goes alone and the note waits for words that are none (`chat_restart::take_prelude`).
    pub(super) fn take_up_the_standing(&mut self) {
        self.standing.take_up(&mut self.restart_prelude);
    }
}
