//! The window resolves the live Bot and its approved context at dispatch.
//! A receipt belongs to one send attempt and one generation of its binding.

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
        if !dispatch && self.standing.is_done() { return }
        let waiting = self.standing.waiting(|attempt| self.terminal.read(cx).sends().standing_taken(attempt));
        if waiting && !dispatch { return }
        let answer = self.standing_source.clone().and_then(|source| source(cx, dispatch));
        // A Bot starting over must not inherit the inline transcript of a
        // missing session. Leave explicit switches and non-Bot Threads alone.
        if answer.as_ref().is_some_and(|note| note.profile.is_some())
            && self.restart_prelude.as_deref().and_then(crate::handoff::pointer_of_prelude)
                .and_then(crate::handoff::carried_from).is_some_and(|brief| brief.file.is_none()
                    && self.terminal.read(cx).chat().is_some_and(|log| log.who.trim() == brief.from))
        {
            self.restart_prelude = None;
        }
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
