//! The strip's microphone, answered by the window: the Thread's own dictation begins for it, and for no other press.
//!
//! The strip over the screen of a share has a microphone (`screen/attended_host/bridge/mic.rs`). A press of it is no recognizer of its own: it asks here, in the order it was asked, for the talk that the
//! Thread's own microphone begins (`Command::Dictate`, a tap), so that the system's leave, the settings, a call that has the microphone and the place of the words are the ones the Thread's microphone has.
//! What the window decides first is whether the press is still wanted and the Thread of the strip is the one in front: a press that was ended while it waited, or a Thread that the person has gone from,
//! begins nothing, and the person is told why where there is a reason to tell. The strip is lit while the microphone of that talk is open and not a moment after (`strip_voice_follows`), and the end of the
//! share, a stop or a second press of the microphone ends the talk (`Ask::End`).
//!
//! Nothing here opens a device, reads a word or authorizes a step. The words of the talk go as every talk's go (`dictation_target.rs`): the screen control of the Thread hears them first, and what it does not
//! take goes directly to the owning agent. The draft belongs to the Thread microphone.

use super::*;
use crate::screen::attended_host::bridge::{Ending, Press, Talks};
use crate::screen::attended_ui as share;
use crate::unpoisoned::Locked as _;
use crate::voice::call::Unavailable;
use futures::channel::mpsc::UnboundedSender;
use std::cell::Cell;
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};

/// Use only on the outbound message after local commands and recipient
/// checks. Keep the draft and any unsent recovery text exactly as dictated.
pub(crate) fn shared_turn(owner: &str, outbound: String) -> (String, Option<(u64, u64)>) {
    let words = crate::chat_restart::displayed_user_text(&outbound).trim_start();
    if words.is_empty() || words.starts_with(['/', '!']) { return (outbound, None) }
    let stamp = share::with(|ui| ui.is_of(owner).then(|| ui.control_stamp()));
    if let Some(context) = crate::screen::attended_host::station::active_share_prompt_context(owner) {
        return (crate::chat_restart::shared_window_prompt(&context, &outbound), stamp);
    }
    (outbound, None)
}

/// Only the synchronous start of a strip press can bind a dictation seat.
/// Its receipt lives on that seat through recognition, even after the mic goes dark.
#[derive(Default)]
struct StripInput {
    current: Weak<Recording>,
}

impl gpui_kit::Global for StripInput {}

pub(crate) struct Recording {
    owner: String,
    generation: u64,
    shell: gpui_kit::WeakEntity<Shell>,
    window: gpui_kit::AnyWindowHandle,
    talk: Cell<Option<u64>>,
    cancelled: Cell<bool>,
    heard: Cell<bool>,
}

impl Recording {
    pub(crate) fn bind(owner: &str, talk: u64, cx: &mut App) -> Option<Rc<Self>> {
        let input = cx.try_global::<StripInput>()?.current.upgrade()?;
        if input.owner != owner || input.talk.get().is_some() { return None }
        input.talk.set(Some(talk));
        Some(input)
    }

    pub(super) fn for_talk(talk: u64, owner: u64, cx: &App) -> Option<Rc<Self>> {
        let input = cx.try_global::<StripInput>()?.current.upgrade()?;
        (input.talk.get() == Some(talk) && input.owner == crate::screen::attended::thread_name(owner)).then_some(input)
    }

    /// A manual retry bypasses the controller, so it never gets marked final.
    pub(super) fn mark_final(&self) {
        self.heard.set(true);
    }

    pub(crate) fn heard_live(&self) -> bool {
        self.heard.get()
    }

    pub(crate) fn current(cx: &App) -> Option<Rc<Self>> {
        let input = cx.try_global::<StripInput>()?.current.upgrade()?;
        let shell = input.shell.upgrade()?;
        (input.valid() && input.talk.get().is_some_and(|talk| shell.read(cx).voice.accepts_input(talk))).then_some(input)
    }

    pub(crate) fn valid(&self) -> bool {
        !self.cancelled.get() && share::with(|ui| ui.control_stamp().0 == self.generation
            && ui.is_of(&self.owner) && ui.live().is_some())
    }

    /// Reject a late result immediately. Close only this recording, including
    /// when the recognizer is processing a second tap in a different window.
    pub(crate) fn cancel(self: &Rc<Self>, cx: &mut App) {
        if !self.valid() { return }
        self.cancelled.set(true);
        let input = self.clone();
        cx.defer(move |cx| {
            let _ = input.window.update(cx, |_, window, cx| {
                let _ = input.shell.update(cx, |shell, cx| {
                    if input.talk.get() == Some(shell.voice.talks()) {
                        shell.command(Command::DictateCancel, window, cx);
                    }
                });
            });
        });
        cx.refresh_windows();
    }
}

/// What the strip's microphone asks of the window, in the order it was asked.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) enum Ask {
    /// The person pressed the microphone: a talk is to begin in the Thread of the strip, if it can and may.
    Begin(Arc<Press>),
    /// What the press began is to end: handed over as it is, or given up.
    End(Arc<Press>, Ending),
}

impl Ask {
    /// The press that this is about.
    pub(crate) fn press(&self) -> &Arc<Press> {
        match self {
            Ask::Begin(press) | Ask::End(press, _) => press,
        }
    }
}

/// Where the asks go: the window's own task, which answers them one at a time (`app.rs`).
static TO_THE_WINDOW: Mutex<Option<UnboundedSender<Ask>>> = Mutex::new(None);

/// The window begins to answer the strip's microphone.
pub(crate) fn listen(to_the_window: UnboundedSender<Ask>) {
    *TO_THE_WINDOW.locked() = Some(to_the_window);
}

/// Whether the window took the ask: none that listens (it is closing) takes none.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn send(ask: Ask) -> bool {
    TO_THE_WINDOW.locked().as_ref().is_some_and(|window| window.unbounded_send(ask).is_ok())
}

/// The window's own dictation, as the host asks it for the strip's microphone (`Station::join_talks`). It only passes the ask on: the window answers it where its own voice is.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) struct Port;

impl Talks for Port {
    fn begin(&self, press: Arc<Press>) {
        // With no window to answer, the strip is told that nothing is heard, and is not left waiting.
        if !send(Ask::Begin(press.clone())) {
            press.closed();
        }
    }

    fn end(&self, press: Arc<Press>, how: Ending) {
        if !send(Ask::End(press.clone(), how)) {
            press.closed();
        }
    }
}

/// The talk that the strip's microphone began, while its microphone is open: the press that asked for it, and the number of the talk (`Voice::talks`) that tells it from every other.
pub(super) struct Going {
    press: Arc<Press>,
    talk: u64,
    /// The press is the person's yes to the conversation listening from the strip while the screen is handed to the app of the shared window (`call_handed_begins`): there is no talk of the Thread's own to end, and the
    /// strip is lit for as long as the hand-over, the strip and the conversation stand (`call_is_handed`).
    call: bool,
}

impl Drop for Going {
    fn drop(&mut self) {
        self.press.closed();
    }
}

impl Going {
    /// The press of a conversation that is listened to from the strip.
    pub(super) fn of_the_call(press: Arc<Press>) -> Going {
        Going { press, talk: 0, call: true }
    }
}

impl Shell {
    /// One thing that the strip's microphone asks, answered where the window's own dictation is.
    pub(crate) fn strip_voice(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        match ask {
            Ask::Begin(press) => self.strip_voice_begins(&press, window, cx),
            Ask::End(press, how) => self.strip_voice_ends(&press, how, window, cx),
        }
    }

    fn strip_voice_begins(&mut self, press: &Arc<Press>, window: &mut Window, cx: &mut Context<Self>) {
        // A press that was ended, or whose share is gone, while it waited here is no wish any more: nothing is opened for it.
        if !press.wanted() {
            press.closed();
            return;
        }
        // One talk at a time. A talk that is going on, or whose last words are awaited, is the person's own whoever began it: it is left exactly as it is, the pill and the bar over the Thread's field
        // with it, and is never joined, ended or written over by a press of the strip.
        if self.voice.has_the_microphone() || self.strip_talk.is_some() {
            press.closed();
            return;
        }
        // A conversation that is carried over the person's "Switch to" has the strip lit by itself, and a press of the microphone is the person's own word: it takes the carrying over where it can (`call_handed_begins`),
        // and where it cannot the conversation is where the person is, as it is when nothing carries it.
        self.call_carry_ends();
        // The words of a talk are for the Thread that has the keyboard when it begins. The strip speaks to the Thread in front and to no other: not to one that the person has gone to, and not to
        // one that the welcome or a Board covers.
        let in_front = self.workspace().and_then(|workspace| workspace.read(cx).focused_thread_name());
        let covered = self.visible && self.welcome.is_some();
        if covered || in_front.as_deref() != Some(press.thread()) {
            return self.strip_voice_refused(press, tr!("Bring this Thread in front to speak to its agent").to_string(), window, cx);
        }
        if !self.config.voice.enabled {
            return self.strip_voice_refused(press, crate::call_panel::unavailable_words(&Unavailable::Off, ""), window, cx);
        }
        // The person handed the screen to the app of the shared window and a conversation is tied to this Thread: it stood still when Cursio left the front, and this press, on the strip that is in sight over that app, is
        // the person's yes to its listening from there, for as long as the hand-over stands. Everything that makes the conversation stand still again is checked at every beat (`call_is_handed`).
        if self.call_can_be_handed_to(press.thread(), cx) {
            return self.call_handed_begins(press, window, cx);
        }
        // A call that has the microphone is not talked over: it says so on the pill itself.
        if self.call_refuses_dictation(cx) {
            self.voice_moved(None, window, cx);
            press.closed();
            return;
        }
        let input = Rc::new(Recording {
            owner: press.thread().to_owned(), generation: share::with(|ui| ui.control_stamp().0),
            shell: cx.weak_entity(), window: window.window_handle(), talk: Cell::new(None), cancelled: Cell::new(false), heard: Cell::new(false),
        });
        cx.default_global::<StripInput>().current = Rc::downgrade(&input);
        self.command(Command::Dictate, window, cx);
        if !self.voice.listening() {
            // The system asked or refused, or there was no microphone to open: the pill and the strip over the Thread's field say which, and the strip of the screen stays dark.
            press.closed();
            return;
        }
        if input.talk.get() == Some(self.voice.talks()) && input.valid() && press.opened() {
            crate::screen::attended_host::station::prepare_share_turn(press.thread());
            self.strip_talk = Some(Going { press: press.clone(), talk: self.voice.talks(), call: false });
        } else {
            // A press that ended or lost its Thread while the microphone opened owns no words.
            press.closed();
            self.command(Command::DictateCancel, window, cx);
        }
    }

    /// The press begins nothing: the person is told why on the pill, and the strip stays dark.
    fn strip_voice_refused(&mut self, press: &Arc<Press>, why: String, window: &mut Window, cx: &mut Context<Self>) {
        self.voice.notice(why, Instant::now());
        self.voice_moved(None, window, cx);
        press.closed();
    }

    fn strip_voice_ends(&mut self, press: &Arc<Press>, how: Ending, window: &mut Window, cx: &mut Context<Self>) {
        let (talk, call) = match &self.strip_talk {
            Some(going) if Arc::ptr_eq(&going.press, press) => (going.talk, going.call),
            _ => return,
        };
        // The conversation was being listened to by this press: it is let go of as the person is not where the conversation is, which is where it was left when they went (`call_handed_ends`).
        if call {
            return self.call_handed_ends(press, how, window, cx);
        }
        // Only the talk that this press began is ended, and only while its microphone is open: a talk of the Thread's own that came after it is the person's.
        if self.voice.talks() == talk && self.voice.listening() {
            let command = match how {
                // The second tap of the Thread's own microphone hands over what was said.
                Ending::Finish => Command::Dictate,
                Ending::Cancel => Command::DictateCancel,
            };
            self.command(command, window, cx);
        }
        self.strip_voice_follows();
    }

    /// Whatever moved dictation on: the strip is lit while the microphone of the talk that its press began is open, and not a moment after. A talk that ended on its own (a pause in the words, nothing said,
    /// a recognizer that failed, a cancel in the strip over the Thread's field) darkens it the same way.
    pub(super) fn strip_voice_follows(&mut self) {
        let Some(going) = &self.strip_talk else { return };
        // A conversation that is listened to from the strip is lit while the hand-over, the strip and the conversation stand; it is the conversation that listens, and not a talk of the Thread's own.
        let held = if going.call { self.call_is_handed() } else { self.voice.talks() == going.talk && self.voice.listening() };
        if held {
            return;
        }
        self.strip_talk = None;
    }

    /// The press of the strip's microphone that a conversation is listened to by, while one is.
    pub(super) fn strip_call_press(&self) -> Option<&Arc<Press>> {
        self.strip_talk.as_ref().filter(|going| going.call).map(|going| &going.press)
    }
}
