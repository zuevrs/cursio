//! A dictation that failed, and a second try at its sound on this computer: what the window does between `Retry` and the words.
//!
//! The sound is held by `Voice` (`dictation::keep`) and the place its words were for is held by the Thread (`chat_ui/dictation_seat.rs`), both for the same two minutes at most. `Retry` hears the sound on a
//! thread of its own, and what comes back is brought to the place the talk began at through the guards every other talk's words have (`dictation_target.rs`): written there while nothing about it has
//! changed, KEPT over the field for the person to put in when something has, and never anywhere else. Return is never pressed for them, and a send word in them is a word like the rest.
//!
//! Nothing is held for a place that is gone. The tab, the pane or the Thread that the talk began in closing, the Thread changing its agent or its account, and the welcome coming over the panes
//! each let the sound go at the next tick, and so does the end of the two minutes, which no failed try moves.

use super::*;
use crate::chat_ui::Dictated;
use crate::dictation::keep::Run;

impl Shell {
    /// `Retry`, in the strip over the field of the Thread where the talk began: the sound that is held is heard again by the recognizer on this computer.
    pub(super) fn dictation_retry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A place that is gone has nothing to be heard for: the sound goes, and nothing is run.
        if !self.dictation_place_holds(cx) {
            self.voice.discard();
            self.voice_moved(None, window, cx);
            return;
        }
        if let Some(Run { id, sound, language }) = self.voice.retry() {
            let local = self.voice.local();
            let task = cx.spawn_in(window, async move |this, cx| {
                // The recognizer may take its time, and it never takes the window's: the sound is overwritten when this closure is done with it.
                let outcome = cx.background_executor().spawn(async move { local.hear(sound.samples(), &language) }).await;
                let _ = this.update_in(cx, |this, window, cx| this.dictation_retried(id, outcome, window, cx));
            });
            self.keep_voice_task(task);
        }
        self.voice_moved(None, window, cx);
    }

    /// The second try ended: its words go to the place the talk began at, if the answer is for the sound that is held still.
    fn dictation_retried(&mut self, id: u64, outcome: Result<String, String>, window: &mut Window, cx: &mut Context<Self>) {
        // An answer for a sound that was let go of, that another try took the place of, or that came after the time was up is dropped here.
        let Some(words) = self.voice.retried(id, outcome) else {
            self.voice_moved(None, window, cx);
            return;
        };
        // The place may be gone since the try began: it is looked at once more, and the words are for it and for no other.
        let holds = self.dictation_place_holds(cx);
        let began = self.dictating.take();
        let said = Dictated { words: words.clone(), literal: words, send: false };
        match began {
            Some(began) if holds => self.dictate_where_it_began(began, &said, window, cx),
            began => Self::dictation_let_go(began, cx),
        }
        self.voice_moved(None, window, cx);
    }

    /// Time passes for the sound that is held: it is let go of when the two minutes are up, and when the place that its words were for is not there any more.
    pub(super) fn dictation_kept_tick(&mut self, cx: &mut Context<Self>) {
        if !self.voice.holds_failed() || self.voice.tick_kept() {
            return;
        }
        if !self.dictation_place_holds(cx) {
            self.voice.discard();
        }
    }

    /// Whether the place that the talk's words are for is there still: the tab and the pane where it began, the Thread it began in (which may be showing its program's screen meanwhile) and
    /// the agent and account that Thread had then. The welcome over the panes is no place to hold anything for.
    fn dictation_place_holds(&self, cx: &App) -> bool {
        if self.welcome.is_some() {
            return false;
        }
        let Some(super::dictation_target::Begun { workspace, seat: Some(seat), .. }) = &self.dictating else { return false };
        workspace.upgrade().is_some_and(|workspace| workspace.read(cx).dictation_place_holds(seat, cx))
    }
}

// What a second try does with the sound of a talk that failed, with a recognizer and a clock that are stand-ins.
#[cfg(all(test, feature = "offscreen"))]
mod tests;
