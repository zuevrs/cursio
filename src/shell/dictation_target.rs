//! Where the words of a dictation go, at the window's level: the computer and the pane the talk began in, and what is told of them when the words come.
//!
//! The pane is the Workspace's (`workspace/dictation_target.rs`); what the window adds is the computer. A talk begins on the computer in front, with the keyboard in one of its panes, and its
//! words come to that pane of that computer: a window that has brought another computer forward meanwhile (even to come back) is a window the words are not typed into. The words come once; the
//! place is taken when they do and let go of when the talk ends without any (`dictation_over`).
//!
//! The screen control of the Thread hears the talk as a conversation is heard (`attended::Ears`): the key opens it, the levels of the microphone say when the person's sound began (`dictation_level`)
//! and the recognizer gives the words. What was said before the person lent a window anew is no word to the window that was lent after it, whichever of the three comes late, and what was said
//! after it is the person's to it, a stop above all.

use super::*;
use crate::chat_ui::Dictated;
use crate::screen::attended::{Ears, Hearing, thread_name};
use crate::voice::turns::Talking;
use crate::workspace::DictationSeat;
use gpui_kit::WeakEntity;

/// Where the talk that is going on began.
pub(super) struct Begun {
    /// The computer it began on, and how many times the computer in front had changed by then.
    pub(super) workspace: WeakEntity<Workspace>,
    computers: u64,
    /// The pane, or none where the computer had no pane to give the keyboard.
    pub(super) seat: Option<DictationSeat>,
    /// What the levels of its microphone say of when the person's sound began in it.
    sound: Sound,
}

/// The levels of the microphone of a talk, read for the moment that a person's sound began in it: the screen control is told of it once, before the recognizer gives a word.
#[derive(Default)]
struct Sound {
    talking: Talking,
    told: bool,
}

impl Sound {
    /// The next level, read at `now`: true once for a talk, at the level where a person's sound is taken to have begun (two frames above the room, which a click or a knock is not).
    fn begins(&mut self, level: f32, now: Instant) -> bool {
        self.talking.feed(level, now);
        if self.told || !self.talking.speaking(now) {
            return false;
        }
        self.told = true;
        true
    }
}

impl Shell {
    /// A talk began: where the keyboard is now is where its words are for. A talk that was still waiting for its words is over (the key cannot begin one while it is).
    pub(super) fn dictation_begins(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dictation_over(cx);
        let talk = self.voice.talks();
        let Some(workspace) = self.workspace() else { return };
        let seat = workspace.update(cx, |workspace, cx| workspace.dictation_begins(talk, window, cx));
        self.dictating = Some(Begun { workspace: workspace.downgrade(), computers: self.computers_moved, seat, sound: Sound::default() });
        // The screen control hears this talk knowing whether the agent of its Thread is at work: the first words of an order to one at rest hold nothing back.
        Self::dictation_works(self.dictating.as_ref(), cx);
        // The words of this talk are no older than its key: what the screen control holds back after this is newer than they are, and they let go of none of it.
        if let Some(mut ears) = Self::dictation_ears(self.dictating.as_ref()) {
            ears.opened(&format!("dictation-{talk}"), std::time::Duration::ZERO);
        }
    }

    /// The talk is over without its words: the place that was kept for them is let go of.
    pub(super) fn dictation_over(&mut self, cx: &mut Context<Self>) {
        let began = self.dictating.take();
        Self::dictation_let_go(began, cx);
    }

    /// Lets go of the place of a talk whose words are not going to a pane (they were for the quick-entry bar, or nobody can see the pane that they would be typed in).
    pub(super) fn dictation_let_go(began: Option<Begun>, cx: &mut Context<Self>) {
        let Some(Begun { workspace, seat: Some(seat), .. }) = began else { return };
        if let Some(workspace) = workspace.upgrade() {
            workspace.update(cx, |workspace, cx| workspace.dictation_ends(&seat, cx));
        }
    }

    /// The words of the talk that `began` have come: they go to the pane it began in, if everything that was true then is true still, and are kept or let go of if not.
    pub(super) fn dictate_where_it_began(&mut self, began: Begun, said: &Dictated, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(workspace), Some(seat)) = (began.workspace.upgrade(), began.seat) else { return };
        let same_computer = self.workspace().as_ref() == Some(&workspace) && began.computers == self.computers_moved;
        workspace.update(cx, |workspace, cx| workspace.dictation_arrives(&seat, same_computer, said, window, cx));
    }
}

impl Shell {
    /// The screen control of the Thread that the talk began in, when the talk began in one and the host has a screen control to hear it (`attended::Ears`).
    fn dictation_ears(began: Option<&Begun>) -> Option<Ears> {
        let thread = began?.seat.as_ref()?.thread()?;
        Ears::shared(thread_name(thread))
    }

    /// The screen control of the Thread that the talk began in is told whether its agent is at work (`Workspace::dictation_works`) before it hears the talk. What is told is not believed for long,
    /// so it is told again at each of the words so far and before the last words, for a talk may last longer than that: a person who gives an agent at rest its order is no interruption of it,
    /// and one who speaks over an agent at work holds its window back. A talk that did not begin in a Thread tells nothing.
    fn dictation_works(began: Option<&Begun>, cx: &App) {
        let Some(Begun { workspace, seat: Some(seat), .. }) = began else { return };
        if let Some(workspace) = workspace.upgrade() {
            workspace.read(cx).dictation_works(seat, cx);
        }
    }

    /// The words so far of the talk are heard by the screen control of its Thread: a person who speaks over an agent at work holds it back before the sentence is over.
    pub(super) fn dictation_partial(&self, words: &str, cx: &App) {
        Self::dictation_works(self.dictating.as_ref(), cx);
        if let Some(mut ears) = Self::dictation_ears(self.dictating.as_ref()) {
            ears.partial(&format!("dictation-{}", self.voice.talks()), words);
        }
    }

    /// A level of the microphone of the talk that is going on, read at `now`. When the levels say that the person's sound began in it, the screen control of the Thread where the talk began is told,
    /// once, before any word comes: the key opened the talk, and the person may have lent a window anew since, so that its last words, or its first, which the recognizer gives late and sometimes
    /// only at the end, cannot say whether they were said to that window or to the one before it. What began after the new share is the person's to it, a stop above all, and what began before is
    /// not (`Ears::spoke`). A talk that did not begin in a Thread, or a host that has no screen control, is told nothing.
    pub(super) fn dictation_level(&mut self, level: f32, now: Instant) {
        let Some(began) = self.dictating.as_mut() else { return };
        if !began.sound.begins(level, now) {
            return;
        }
        if let Some(mut ears) = Self::dictation_ears(self.dictating.as_ref()) {
            ears.spoke(&format!("dictation-{}", self.voice.talks()));
        }
    }

    /// Whether the screen control of the Thread took the words of the talk that `began` (a stop, a point at the error): they are then no message to the agent, nothing is typed and no
    /// Return follows. Where the talk was not in a Thread, or the host has no screen control, they are not taken. The Thread that the talk began in is told what came of the words, as it is for typed
    /// ones and for those said in a conversation (`ChatView::screen_heard`): a line of what was done or why not, and the question on the screen that words waiting for the person's hand ask.
    pub(super) fn dictation_taken(&mut self, began: Option<&Begun>, words: &str, cx: &mut Context<Self>) -> bool {
        if let Some(thread) = began.and_then(|start| start.seat.as_ref()?.thread())
            && let Some(input) = super::strip_voice::Recording::for_talk(self.voice.talks(), thread, cx)
        {
            cx.refresh_windows();
            if !input.valid() { return true }
            // Failed recognition must not issue even a local screen command.
            if self.voice.draft_only() { return false }
            input.mark_final();
        }
        let Some(mut ears) = Self::dictation_ears(began) else { return false };
        Self::dictation_works(began, cx);
        let hearing = ears.said(&format!("dictation-{}", self.voice.talks()), words);
        if hearing != Hearing::Go
            && let Some(Begun { workspace, seat: Some(seat), .. }) = began
            && let Some(workspace) = workspace.upgrade()
        {
            workspace.update(cx, |workspace, cx| workspace.dictation_heard(seat, &hearing, cx));
        }
        if hearing.goes_on() {
            return false;
        }
        self.voice.cancel(Instant::now());
        true
    }
}

// The path of a talk from the key to its words, with a microphone that is a stand-in (the keyboard moves while the recognizer is still at work).
#[cfg(all(test, feature = "offscreen"))]
mod tests;
