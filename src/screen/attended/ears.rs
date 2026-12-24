//! What the window's speech asks of the screen control for each word that a person says or types where a microphone would have been.
//!
//! The recognizer gives words that may still change and then its last words of a talk. Each goes to the spoken front through the one controller, as the person's own
//! (`Controller::hear`), and what comes back says what the window does with them: they go on as they always did (`Hearing::Go`), or they were for the screen, were carried out as
//! far as a word goes, and are not also a message to the agent (`Hearing::Taken`). Partial words are never taken and never sent on by anyone: they only hold a lease back from a
//! person who has begun to speak over the agent at work.
//!
//! Nothing listens until the host has installed the controller (`attended::install`): `Ears::shared` gives none then, and a window that has none goes on as it always did. A conversation
//! outlasts that, though: the host installs a controller when the person says yes to a window and takes it away when that share ends, and the person may begin the conversation before
//! the yes, or go on talking after a share and begin another. Its ears are `Ears::following`, which look for the controller at each word, so that a word is heard by the share that stands
//! when it is said and by none that came or went before. A Thread is called by the host (`thread_name`): the same name it gives `thread_began`, so that what is heard is heard for the
//! Thread whose lease it is.

use super::{Adapter, Controller, Heard, Mic};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

/// What the window does with words after the screen has heard them.
#[derive(Clone, Debug, PartialEq)]
pub enum Hearing {
    /// The words go on as they always did: they are not for the screen, or they mean nothing to it now, or nobody listens for it. Where they were talk to the agent, a lease that the
    /// Thread holds was held back by them.
    Go,
    /// The words were for the screen, which would not do what they ask, and why. They go on as they always did, and the person is told why nothing was done.
    Refused { code: String, reason: String },
    /// The words were for the screen and are not also a message to the agent: what they asked is done, or waits for the person's hand on the screen (`Told::needs`).
    Taken(Told),
}

impl Hearing {
    /// Whether the words go on to where they would have gone, the agent or the field. Only words that the screen took do not.
    pub fn goes_on(&self) -> bool {
        !matches!(self, Hearing::Taken(_))
    }
}

/// What the screen made of words that were for it: the boundary's answer, as the controller gave it.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub reply: Value,
}

impl Told {
    /// What was done or said, in words for a person.
    pub fn says(&self) -> &str {
        self.reply["reason"].as_str().unwrap_or_default()
    }

    /// What only the person gives, on the screen and by hand, before the words can be carried out: `authority` (to work one window) and `approval` (the yes to one step), and
    /// `within_ms`, how long the same words may be heard again after it was given. None where the words were carried out.
    pub fn needs(&self) -> Option<&Value> {
        self.reply["evidence"].get("needs").filter(|needs| needs.is_object())
    }
}

/// The name of the Thread that the window's entity number stands for: the one name the host uses for it everywhere, whether it opens the Thread, gives it a lease or has its words heard.
pub fn thread_name(number: u64) -> String {
    format!("thread-{number}")
}

/// Where ears get the controller from.
enum Source {
    /// The one that was given to them, whatever the host does with its own.
    Given(Arc<Controller>),
    /// Whichever the host has installed when a word comes, and none while it has none.
    Installed,
}

/// The ears of one Thread: they know which opening of the microphone is listened to and the place of its newest partial words, which the front needs to tell old words from new.
pub struct Ears {
    source: Source,
    front: Arc<dyn Adapter>,
    thread: String,
    capture: String,
    /// The most recent opening the host actually reported, even before a controller was installed.
    opened: Option<String>,
    latest: u32,
}

impl Ears {
    pub fn new(controller: Arc<Controller>, front: Arc<dyn Adapter>, thread: impl Into<String>) -> Ears {
        Ears { source: Source::Given(controller), front, thread: thread.into(), capture: String::new(), opened: None, latest: 0 }
    }

    /// The ears of `thread` on the controller that the host installed and the spoken front of the app, or none where the host has not installed one.
    pub fn shared(thread: impl Into<String>) -> Option<Ears> {
        let controller = super::shared()?;
        Some(Ears::new(controller, Arc::new(crate::screen::attended_voice::handle), thread))
    }

    /// The ears of `thread` for something that lasts longer than a share of a window, a conversation: each word goes to the controller that the host has installed when the word comes. Before
    /// the person's yes to a window there is none and every word goes on as it always did; when the share ends the next word finds none again, or the controller of the share that began
    /// after it. A word that came before the share began, or to a share that is over, never reaches one that it was not said to.
    pub fn following(thread: impl Into<String>) -> Ears {
        Ears { source: Source::Installed, front: Arc::new(crate::screen::attended_voice::handle), thread: thread.into(), capture: String::new(), opened: None, latest: 0 }
    }

    pub fn thread(&self) -> &str {
        &self.thread
    }

    fn controller(&self) -> Option<Arc<Controller>> {
        match &self.source {
            Source::Given(controller) => Some(controller.clone()),
            Source::Installed => super::shared(),
        }
    }

    /// The microphone was opened for `capture`, and the sound that it takes began `ago` before now. Words of an opening are as old as it: a hold that began after it is newer than they
    /// are, and they do not let go of it. Only the newest opening that was told here can let go of one.
    pub fn opened(&mut self, capture: &str, ago: Duration) {
        self.open(capture);
        self.opened = Some(capture.to_string());
        if let Some(controller) = self.controller() {
            controller.talk_began(&self.thread, capture, u64::try_from(ago.as_millis()).unwrap_or(u64::MAX));
        }
    }

    /// A person's sound began in opening `capture` of the microphone, as its levels say, before the recognizer gave a word of it. The screen control keeps when, so that words that come late, a last
    /// word that has no word before it above all, are told from words said after a change of the share (`Controller::talk_spoke`). An agent working the window is held back right away.
    pub fn spoke(&mut self, capture: &str) {
        // A call keeps these ears. Dictation builds fresh ears for each event and the controller
        // checks its capture against the opening reported at key-down.
        if self.opened.as_deref().is_some_and(|current| current != capture) {
            return;
        }
        self.open(capture);
        if let Some(controller) = self.controller() {
            controller.talk_spoke(&self.thread, capture);
        }
    }

    /// The words so far of opening `capture` of the microphone, which may still change. Nothing is taken by them and nothing is told of them: where the agent works a window and the
    /// words are not on their way to being a command, the lease is held back, so that nobody is worked over. The first of them also says when the talk's words began: its last words are no word to
    /// a window that the person lent after that (`Controller::hear`), however late the recognizer gives them.
    pub fn partial(&mut self, capture: &str, words: &str) {
        if words.trim().is_empty() {
            return;
        }
        self.open(capture);
        self.latest = self.latest.saturating_add(1);
        let Some(controller) = self.controller() else { return };
        let said = json!({ "kind": "partial", "source": "voice", "text": words, "capture": capture, "seq": self.latest });
        let _ = controller.hear(&*self.front, &self.thread, &said, Some(&self.mic()));
    }

    /// The last words of opening `capture` of the microphone. Nothing said is nothing to hear: it holds nothing back and is not asked of the front.
    pub fn said(&mut self, capture: &str, words: &str) -> Hearing {
        if words.trim().is_empty() {
            return Hearing::Go;
        }
        self.open(capture);
        let said = json!({ "kind": "final", "source": "voice", "text": words, "capture": capture });
        self.carry(&said, Some(&self.mic()))
    }

    /// Words typed where a microphone would have been: the same words and the same rules.
    pub fn typed(&self, words: &str) -> Hearing {
        if words.trim().is_empty() {
            return Hearing::Go;
        }
        self.carry(&json!({ "kind": "final", "source": "typed", "text": words }), None)
    }

    /// A message that is no words for the screen to read, one with files in it, is still the person talking to the agent: a lease that the Thread holds is held back by it, and a step that
    /// waited for their yes is not waited for any more, as it is for words (`Controller::hear`). Nothing is taken and nothing is told.
    pub fn talked(&self) {
        let Some(controller) = self.controller() else { return };
        controller.talked(&self.thread);
    }

    /// Says whether the agent of this Thread is at work now, as the window knows it (a turn is running, or a message waits for one): the person's words are held against a lease only where an
    /// agent may be in motion, and the first words of an order to one that is at rest are not what stops it (`Controller::agent_works`). A window that does not say leaves every word as talk.
    pub fn agent_works(&self, working: bool) {
        if let Some(controller) = self.controller() {
            controller.agent_works(&self.thread, working);
        }
    }

    fn carry(&self, said: &Value, mic: Option<&Mic>) -> Hearing {
        let Some(controller) = self.controller() else { return Hearing::Go };
        match controller.hear(&*self.front, &self.thread, said, mic) {
            Heard::Pass | Heard::Ignore => Hearing::Go,
            Heard::Refused { code, reason } => Hearing::Refused { code, reason },
            Heard::Asked { consume: true, reply } => Hearing::Taken(Told { reply }),
            Heard::Asked { consume: false, .. } => Hearing::Go,
        }
    }

    /// A new opening of the microphone begins its partial words again from the first.
    fn open(&mut self, capture: &str) {
        if self.capture != capture {
            self.capture = capture.to_string();
            self.latest = 0;
        }
    }

    fn mic(&self) -> Mic {
        Mic { capture: self.capture.clone(), latest: self.latest }
    }
}
