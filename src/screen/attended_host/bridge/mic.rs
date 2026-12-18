//! The strip's microphone: what a press of it asks of the Thread's own dictation, and what that dictation tells back.
//!
//! The microphone on the strip is the person's voice to the agent of the Thread that holds the share. It has no recognizer, no device and no leave of its own: a press asks the window for the
//! talk that the Thread's own microphone begins (`Talks`), and the window decides whether one may begin (its settings, the system's leave, a call that has the microphone, the Thread in front)
//! and says what came of it through the press it was handed (`Press`). The strip is lit only by that answer, while the microphone is open, and goes dark as soon as it is not. A press that is
//! refused, that went stale or that is over never lights it and never leaves a microphone open behind it: the end of the share, a stop, a closed Thread and the loss of the shared window each end
//! the press, and a press that is over is not begun afterwards, however late the window gets to it.
//!
//! What is said goes where the words of a talk always go (`workspace/dictation_target.rs`): the screen control of the Thread hears them first, and what it does not take is written in the Thread's
//! draft. Nothing here reads a word, authorizes a step or speaks.

use super::{Face, ui};
use crate::unpoisoned::Locked as _;
use std::sync::{Arc, Mutex};

/// How a talk that the strip's microphone began is brought to an end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// The person pressed the microphone again: what was said so far is handed over, as the second tap of the Thread's own microphone hands it over.
    Finish,
    /// The share is over or the press is wanted no more: the microphone is closed and nothing that was heard is written.
    Cancel,
}

/// The Thread's own dictation, as the strip's microphone asks it. The window implements it, and nothing in the host opens a microphone, a recognizer or a device. Either call may come from
/// whichever thread noticed, and neither waits: what the window finds is told through the press.
pub trait Talks: Send + Sync {
    /// The person pressed the microphone. The window begins a talk in the Thread if it can and may, now or when it is next free to, and answers through `press`.
    fn begin(&self, press: Arc<Press>);

    /// What `press` began is to end as `how` says. A press that began nothing begins nothing afterwards: it is over, and `Press::wanted` says so.
    fn end(&self, press: Arc<Press>, how: Ending);
}

/// Where one press of the microphone stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Asked of the window, which has not answered.
    Asked,
    /// The window opened the microphone, and the strip says so.
    Open,
    /// Done: refused, ended or gone stale. Nothing is opened for it any more.
    Over,
}

/// One press of the strip's microphone, between the bridge that took it and the window that answers it. It is the only thing that lights the strip's microphone, and it can do so only once, while
/// the strip shows the share of the Thread that it was pressed for.
pub struct Press {
    thread: String,
    face: Arc<dyn Face>,
    stage: Mutex<Stage>,
}

impl Press {
    /// A press on the strip of the share that `thread` holds, asked of the window and not yet answered.
    pub fn new(thread: &str, face: Arc<dyn Face>) -> Arc<Press> {
        Arc::new(Press { thread: thread.to_string(), face, stage: Mutex::new(Stage::Asked) })
    }

    /// The Thread whose share the press is on, by the name the strip knows it by.
    pub fn thread(&self) -> &str {
        &self.thread
    }

    pub fn stage(&self) -> Stage {
        *self.stage.locked()
    }

    /// Whether the microphone may still be opened for this press: nobody has answered or ended it, and the strip still shows this Thread's share going on.
    pub fn wanted(&self) -> bool {
        self.stage() == Stage::Asked && self.shows_the_share()
    }

    fn shows_the_share(&self) -> bool {
        let mut shows = false;
        self.face.with(&mut |strip| shows = strip.live().is_some() && strip.is_of(&self.thread));
        shows
    }

    /// The window opened the microphone for this press: the strip is lit now, and not before. False, with nothing lit, where the press is over already or the strip has no share of this Thread
    /// any more: the window closes what it opened.
    pub fn opened(&self) -> bool {
        // The stage is held while the strip is looked at and lit, so that an end that comes from another thread is either before this (nothing is lit) or after it (the window is told to close).
        let mut stage = self.stage.locked();
        if *stage != Stage::Asked {
            return false;
        }
        let mut lit = false;
        self.face.with(&mut |strip| {
            if strip.live().is_some() && strip.is_of(&self.thread) {
                strip.apply(ui::Event::Listening(true));
                lit = true;
            }
        });
        *stage = if lit { Stage::Open } else { Stage::Over };
        lit
    }

    /// The microphone is not open for this press: it was refused, it could not begin, or the talk that it began is over. The strip goes dark. The same word again is nothing.
    pub fn closed(&self) {
        let before = std::mem::replace(&mut *self.stage.locked(), Stage::Over);
        if before != Stage::Over {
            self.dark();
        }
    }

    fn dark(&self) {
        self.face.with(&mut |strip| {
            if strip.is_of(&self.thread) {
                strip.apply(ui::Event::Listening(false));
            }
        });
    }

    /// The bridge ends the press, whatever the window has done with it: what it stood at is returned.
    fn take_back(&self) -> Stage {
        std::mem::replace(&mut *self.stage.locked(), Stage::Over)
    }
}

/// The strip's microphone as the bridge holds it: the window's talks, once the app has joined them, and the press that is going on.
#[derive(Default)]
pub(super) struct Mic {
    talks: Mutex<Option<Arc<dyn Talks>>>,
    press: Mutex<Option<Arc<Press>>>,
}

impl Mic {
    /// The Thread's own dictation is joined: from now on a press asks it for a talk.
    pub(super) fn join(&self, talks: Arc<dyn Talks>) {
        *self.talks.locked() = Some(talks);
    }

    /// The person pressed the microphone on. The window is asked once: what is asked and not answered yet, or open, is the same wish, and asking again would begin a second talk beside it. Where
    /// nothing is joined, or the strip has no Thread, the strip is told that nothing is heard and is not left lit.
    pub(super) fn listen(&self, face: &Arc<dyn Face>, owner: Option<String>) {
        let talks = self.talks.locked().clone();
        let (Some(talks), Some(owner)) = (talks, owner) else {
            face.with(&mut |strip| strip.apply(ui::Event::Listening(false)));
            return;
        };
        let press = {
            let mut going = self.press.locked();
            if going.as_ref().is_some_and(|press| press.stage() != Stage::Over) {
                return;
            }
            let press = Press::new(&owner, face.clone());
            *going = Some(press.clone());
            press
        };
        talks.begin(press);
    }

    /// The press that is going on ends, as `how` says: its talk is finished or cancelled, and a press that was not answered yet is never begun. `of` names the Thread whose share it must be on
    /// (what the controller told of another Thread is not this strip's business); none ends it whichever it is on.
    pub(super) fn end(&self, of: Option<&str>, how: Ending) {
        let press = {
            let mut going = self.press.locked();
            if going.as_ref().is_some_and(|press| of.is_some_and(|thread| press.thread() != thread)) {
                return;
            }
            going.take()
        };
        let Some(press) = press else { return };
        if press.take_back() != Stage::Open {
            return;
        }
        let talks = self.talks.locked().clone();
        if let Some(talks) = talks {
            talks.end(press, how);
        }
    }
}

impl Drop for Mic {
    /// A bridge that goes leaves no microphone open for it.
    fn drop(&mut self) {
        self.end(None, Ending::Cancel);
    }
}
