//! The window's part of a spoken conversation with an agent (`voice::turns`; the strip that the Thread draws of it is `chat_ui/call_strip.rs`, what it is given `call_panel`).
//!
//! The conversation itself decides what to do at each moment, and knows nothing of a window. This is what the window does for it: it begins one when a person asks at a Thread's microphone, gives it
//! the key and the person's other asks, tells it what the Thread is and what the agent said, hands the words it has to the Thread by the way of its own (`ChatView::say_by_voice`, never the field), and
//! shows the Thread what it says of itself. It never answers an approval and never sends a thing twice: what the Thread does not take stays with the person.
//!
//! Dictation (`voice`) is left as it is. While a conversation is going on (not paused, not over) the key of dictation is the conversation's and a tap on the microphone says so; while dictation has the
//! microphone the conversation does not open it (`Turns::mic_taken`).
//!
//! A live call stays bound to its Thread across app and tab switches.

mod inbox;
mod carried;
#[cfg(any(target_os = "macos", windows))]
mod direct;
mod ears;
mod gear;
mod input;
mod handed;
mod pressed;

use super::*;
use crate::chat_ui::voice_orb::{self, Action as OrbAction};
use crate::speech::providers::{self, Provider};
use crate::call_panel::{CallChoice, CallPanelEvent, Gear, Model, What};
use crate::layout::PaneId;
use crate::session::{Attempt, Outcome};
use crate::voice::call::{self, Unavailable};
use crate::voice::turns::{Config, Fix, Lack, Look, Mode, Phase, Place as Where, Ready, Reading, Refusal, Submission, Submitted, TurnId, Turns};
#[cfg(test)]
use crate::voice::turns::Snapshot;
use std::time::SystemTime;

/// How often the conversation is looked after while it lasts: the devices are asked what happened and time goes on for it.
const BEAT: Duration = Duration::from_millis(100);
/// How often the Thread is looked at when nothing that it said asked for a look sooner.
const LOOK_EVERY: Duration = Duration::from_millis(500);

fn voice_message(text: &str) -> String {
    format!("{}{text}", crate::control::VOICE_PREFIX)
}

/// What the window keeps for a conversation.
#[derive(Default)]
pub(super) struct Talk {
    input: Option<Provider>,
    // A default input can disappear briefly while a headset connects.
    reconnect: Option<Instant>,
    turns: Option<Turns>,
    seat: Option<Seat>,
    #[cfg(any(target_os = "macos", windows))]
    direct: Option<direct::Direct>,
    beating: bool,
    task: Option<Task<()>>,
    /// The system is being read for what the conversation needs of it (`call_read_system`): dropped, it is not waited for any more.
    checking: Option<Task<()>>,
    /// How many conversations were given a seat in this window: each seat has its number (`Seat::number`), so that what comes late for one is told from what is for the next.
    seats: u64,
    /// What the screen control made of words that it heard in this conversation and the Thread has not been told of yet (`ears.rs`).
    overheard: ears::Overheard,
    onset: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// What the host came to for the presses that the conversation handed to it in place of the Thread, until the beat tells the conversation (`pressed.rs`).
    presses: pressed::Presses,
    /// The person's informed yes to hearing through the online dictation of Windows. It is kept for as long as this window is, in memory only: it is written nowhere, and a new run asks again.
    online_ok: bool,
    /// The voices that are installed, once they have been asked for (`call_read_voices`): the gear of the strip chooses among them.
    voices: std::rc::Rc<std::cell::RefCell<Option<Vec<crate::voice::turns::Voice>>>>,
    /// The model checked off the UI thread with this inventory.
    piper_check: Option<(String, String, bool)>,
    /// The voices were asked for: they are asked for once for a window.
    voices_asked: bool,
    /// What a test puts where the system's microphone and voice would be, used by the next conversation.
    #[cfg(test)]
    pub(super) devices: Option<Turns>,
    /// What a test puts where the reading of the system would be (`voice::turns::reading`): it makes the window read a PC before a conversation, as Windows does.
    #[cfg(test)]
    pub(super) reading: Option<Reading>,
    /// What a test puts where the answers of a Mac would be (`voice::turns::mac_says`: whether Cursio may listen, and what the recognizer of the language can do): it makes the window read a Mac before a
    /// conversation, as a shipped one does.
    #[cfg(all(test, target_os = "macos"))]
    pub(super) mac: Option<(crate::speech::Access, crate::voice::turns::Limits)>,
    /// Where a test says that the explanation of a first conversation is kept.
    #[cfg(test)]
    pub(super) folder: Option<std::path::PathBuf>,
    /// The clock of a test: the conversation is told this time and no other.
    #[cfg(test)]
    pub(super) clock: Option<std::rc::Rc<std::cell::Cell<Instant>>>,
}

impl Talk {
    // Drop the recognizer and speaker before opening the realtime channel.
    // The seat keeps HasTheVoice across connection, retry and local fallback.
    fn take_voice(&mut self) -> HasTheVoice {
        #[cfg(any(target_os = "macos", windows))]
        if self.direct.is_some() {
            self.checking = None;
            self.reconnect = None;
            self.turns = None;
        }
        HasTheVoice::new()
    }
}

/// What a reading of the system was asked for, and for which conversation (`call_read_system`): its answer is that conversation's, and for these settings, and no other's.
#[derive(Clone, PartialEq)]
struct ReadFor {
    /// The seat that asked (`Seat::number`).
    seat: u64,
    language: String,
    /// The person asked to stay on this PC.
    on_device: bool,
    /// The person said yes to hearing through the online dictation of Windows.
    online: bool,
    /// The recognizer that the person chose.
    recognizer: crate::config::VoiceRecognizer,
    cloud: Option<crate::config::voice_provider::CloudInput>,
}

/// The conversation that is on (or about to begin), and what is tied to it.
struct Seat {
    orb: Option<voice_orb::Orb>,
    inbox: Option<inbox::Inbox>,
    after_stop: Option<(Submission, Instant)>,
    /// Which conversation this is among the ones of this window: what comes late is for the seat that it names, or for nobody.
    number: u64,
    workspace: Entity<Workspace>,
    pane: PaneId,
    agent: String,
    thread: String,
    computer: String,
    /// The explanation of a first conversation, while it is up: nothing has begun, and no microphone is asked for.
    intro: Option<Intro>,
    /// The person chose to talk hands-free: it is switched on once the conversation has begun.
    hands_free: bool,
    /// The message that the Thread was handed, until the line has said what became of it.
    followed: Option<Followed>,
    focus: Option<bool>,
    /// Whether the conversation was last told that the person is in the app that the screen was handed to (`call_attend`).
    attended: bool,
    /// The conversation is carried over the person's press of "Switch to" (`call_carry_follows`), and how many of their presses of it were looked at: a count that has grown is a press made since.
    carry: Option<carried::Carry>,
    fronts: u64,
    dictating: bool,
    closed: bool,
    looked: Option<Instant>,
    wall: (SystemTime, Instant),
    /// When the conversation began (the press on Start, or the call itself where there was nothing to read first), and when it was over: the strip says how long it has gone.
    begun: Option<Instant>,
    over: Option<Instant>,
    shown: Option<Model>,
    /// What the gear was last given (`call_gear_refresh`).
    gear: Option<Gear>,
    /// The messages that the conversation handed to the Thread, in the order it handed them: the line that it leaves when it ends says how many there were, and is the way back to the first of them
    /// (`chat::call_note`). What the person wrote by hand in the Thread meanwhile is none of them.
    handed: Vec<Handed>,
    /// What the conversation knows of the helpers of the Thread, by the key of each event: the ends and questions that stood in the Thread when it began, and those that it was told since. What is not among them
    /// is news for the person, and is told once (`Workspace::voice_helper_news`). Kept by what each event is and not by how many the Thread holds, so that a Thread that is told again from its beginning gives
    /// the conversation none of its old events as news, in however many pieces it is told.
    helpers: Vec<u64>,
    /// The voice of the window is the conversation's for as long as the seat is (see `HasTheVoice`).
    _voice: HasTheVoice,
}

/// A conversation that is on, or about to begin, has the voice: nothing is read aloud over it, and an answer that was being read is silenced (`voice::reader::floor`). The seat holds it, so that every way the
/// seat goes (the strip's End, a failure, the window closing) lets go of it.
struct HasTheVoice;

impl HasTheVoice {
    fn new() -> HasTheVoice {
        crate::voice::reader::floor::call_begins();
        HasTheVoice
    }
}

impl Drop for HasTheVoice {
    fn drop(&mut self) {
        crate::voice::reader::floor::call_ends();
    }
}

struct Intro {
    place: Where,
    input: Option<String>,
    language: String,
    /// The person chose to talk hands-free: the explanation says how that goes.
    hands_free: bool,
    /// What is missing, where the system said that something is (`call_system_read`): the strip says it in words before anyone speaks.
    lack: Option<Lack>,
    /// The person pressed Try again and the same thing is still missing: the strip says that it was looked at once more, for nothing else on it would show that the press did anything (`call_model`).
    again: bool,
    /// What the strip said was missing when the person pressed Try again, until the system answers: an answer that says the same is `again` (`call_system_read`).
    before: Option<Lack>,
}

/// What a Mac says before a call begins: whether it can be heard, and the microphone that it would listen to, which the explanation of a first call names (`Shell::call_here`).
type Here = (Result<Ready, Lack>, Option<String>);

struct Followed {
    turn: TurnId,
    attempt: Attempt,
}

/// One message that the conversation handed to the Thread, as the line that the end leaves needs it.
struct Handed {
    attempt: Attempt,
    /// Which of the person's messages the Thread said it would show it as, counted from the first of the Thread (`ChatView::say_by_voice_placed`), or none where its book said none.
    place: Option<usize>,
    /// The words as they went, for the row to be told from another by when it has come back from the agent.
    words: String,
    /// The line said that it never left, so it is no message of the call (a message that was given again later is another).
    lost: bool,
}

impl Shell {
    /// A person asked, at the microphone of the Thread of `pane`, for a conversation with its agent. One by the key hears nothing until they hold the key or the button; one that they asked to be
    /// hands-free listens from its first moment, since no key is to be held for it (`call_start`).
    pub(super) fn begin_call(&mut self, source: &Entity<Workspace>, pane: PaneId, hands_free: bool, window: &mut Window, cx: &mut Context<Self>) {
        // What cannot be gone on with does not keep another Thread from its own conversation.
        if self.talk.seat.as_ref().is_some_and(|seat| !(seat.workspace == *source && seat.pane == pane) && self.call_is_spent(seat, cx)) {
            self.end_call(window, cx);
        }
        if let Some(seat) = &self.talk.seat {
            // The one that is going on is shown and left alone: another is not begun over it, nor is it moved to the Thread that was asked for now.
            if seat.workspace == *source && seat.pane == pane {
                if seat.intro.is_some() {
                    // It has not begun: the system is being read, or the explanation of a first one is up. The way that was asked for last is the way that it begins in.
                    self.call_way_asked(hands_free, cx);
                } else if hands_free {
                    // The person asked for it to listen by itself, so it does, as one that is begun so does.
                    self.call_do(window, cx, |turns, now| {
                        let sent = turns.hands_free(true, now);
                        let heard = turns.listen(now);
                        sent.or(heard)
                    });
                }
            } else {
                let text = crate::call_panel::unavailable_words(&Unavailable::Taken, &seat.agent);
                self.say_own_words(source, &text, true, window, cx);
            }
            return;
        }
        let taken = self.voice.has_the_microphone() || crate::speech::listening() != 0;
        let target = call::may_begin(self.config.voice.enabled, taken).and_then(|()| source.read(cx).voice_target(pane, cx));
        let target = match target {
            Ok(target) => target,
            Err(why) => {
                let agent = match &why {
                    Unavailable::OtherAgent(name) => name.clone(),
                    _ => String::new(),
                };
                let text = crate::call_panel::unavailable_words(&why, &agent);
                self.say_own_words(source, &text, true, window, cx);
                return;
            }
        };
        let language = self.call_language();
        #[cfg(any(target_os = "macos", windows))]
        let checking_runtime = if direct::Direct::eligible(&target) {
            crate::speech::mic_priority::install_live_audio();
            let ready = crate::codex_bridge::subscription::verification();
            self.talk.direct = (ready == Some(true)).then(|| direct::Direct::new(target.binding.clone()));
            ready.is_none()
        } else { false };
        let chosen = self.input_lack();
        // Only a pending device check or an actionable failure needs the setup strip.
        let reading = if chosen.is_some() { None } else { self.call_reading() };
        let here = if chosen.is_none() && reading.is_none() { self.call_here(&language) } else { None };
        let intro = if let Some(lack) = chosen {
            Some(Intro { place: Where::Nowhere, input: None, language: language.clone(), hands_free, lack: Some(lack), again: false, before: None })
        } else if reading.is_some() {
            Some(Intro { place: Where::Checking, input: None, language: language.clone(), hands_free, lack: None, again: false, before: None })
        } else if let Some((Err(lack), input)) = here {
            Some(Intro { place: Where::Nowhere, input, language, hands_free, lack: Some(lack), again: false, before: None })
        } else {
            None
        };
        let now = self.call_clock();
        self.talk.seats += 1;
        self.talk.seat = Some(Seat {
            orb: None,
            inbox: None,
            after_stop: None,
            number: self.talk.seats,
            workspace: source.clone(),
            pane,
            agent: target.agent.clone(),
            thread: target.thread.clone(),
            computer: target.computer.clone(),
            intro,
            hands_free,
            followed: None,
            focus: None,
            attended: false,
            carry: None,
            // The presses that were made before the conversation began are none of its.
            fronts: crate::screen::attended_ui::with(|ui| ui.fronts()),
            dictating: false,
            closed: false,
            looked: None,
            wall: (SystemTime::now(), now),
            begun: None,
            over: None,
            shown: None,
            gear: None,
            handed: Vec::new(),
            helpers: Vec::new(),
            _voice: self.talk.take_voice(),
        });
        #[cfg(any(target_os = "macos", windows))]
        if checking_runtime {
            let language = self.call_language();
            let Some(seat) = self.talk.seat.as_mut() else { return };
            let number = seat.number;
            let saved = seat.intro.replace(Intro { place: Where::Checking, input: None,
                language, hands_free, lack: None, again: false, before: None });
            self.talk.checking = Some(cx.spawn_in(window, async move |this, cx| {
                let ready = loop {
                    if let Some(ok) = crate::codex_bridge::subscription::verification() { break ok }
                    cx.background_executor().timer(BEAT).await;
                };
                this.update_in(cx, |this, window, cx| {
                    let Some(seat) = this.talk.seat.as_mut().filter(|s| s.number == number) else { return };
                    seat.intro = saved;
                    let Some(current) = seat.workspace.read(cx).voice_target(seat.pane, cx).ok()
                        .filter(|t| t.binding == target.binding) else { return this.end_call(window, cx) };
                    this.talk.checking = None;
                    if ready && direct::Direct::eligible(&current) {
                        this.talk.turns = None;
                        this.talk.reconnect = None;
                        this.talk.direct = Some(direct::Direct::new(current.binding));
                        this.direct_launch(window, cx);
                    } else if let Some(reading) = reading {
                        this.call_read_system(reading, window, cx);
                    } else if seat.intro.is_none() {
                        this.call_start(window, cx);
                    }
                    this.call_refresh(this.call_clock(), cx);
                }).ok();
            }));
            self.call_refresh(now, cx);
            return
        }
        #[cfg(any(target_os = "macos", windows))]
        if self.talk.direct.is_some() {
            self.direct_launch(window, cx);
            return;
        }
        if let Some(reading) = reading {
            self.call_read_system(reading, window, cx);
        } else if self.talk.seat.as_ref().is_some_and(|seat| seat.intro.is_none()) {
            self.call_start(window, cx);
        }
        self.call_refresh(now, cx);
        cx.notify();
    }

    /// The person asked again, in a way, for the conversation that has not begun: that is the way it begins in (`call_start`), as it is the way that the next one does (`call_mode_chosen`).
    fn call_way_asked(&mut self, hands_free: bool, cx: &mut Context<Self>) {
        let Some(seat) = self.talk.seat.as_mut() else { return };
        seat.hands_free = hands_free;
        if let Some(intro) = seat.intro.as_mut() {
            intro.hands_free = hands_free;
        }
        let now = self.call_clock();
        self.call_refresh(now, cx);
        cx.notify();
    }

    /// What the conversation reads of the system before it begins, where the system has to be read (Windows), or nothing where it is not (a Mac answers at once: `call_here`).
    fn call_reading(&self) -> Option<Reading> {
        let voice = &self.config.voice;
        let provider = self.call_provider();
        if provider != Provider::System {
            let result = input::ready(provider, voice, &self.call_language());
            return Some(std::sync::Arc::new(move |language, _, _| {
                result.clone().map(|place| Ready { place, language: language.to_owned() })
            }));
        }
        #[cfg(test)]
        if let Some(reading) = &self.talk.reading {
            return Some(reading.clone());
        }
        crate::voice::turns::reading()
    }

    /// What a reading of the system is asked for now, for the conversation that holds seat number `seat`: the language, whether to stay on this PC, the yes to hearing online, and the recognizer
    /// that the person chose.
    fn call_read_for(&self, seat: u64) -> ReadFor {
        ReadFor { seat, language: self.call_language(), on_device: self.config.voice.on_device, online: self.talk.online_ok, recognizer: self.config.voice.recognizer, cloud: self.config.voice.cloud_input.clone() }
    }

    /// What a Mac says of the conversation before it begins, and the microphone that it would listen to (`Here`), asked at once and with no moment of reading shown. None where nothing is asked of a Mac:
    /// a PC (`call_reading`), another system, and a window that is drawn for a test or a scripted run, unless a test says what a Mac says.
    #[cfg(target_os = "macos")]
    fn call_here(&self, language: &str) -> Option<Here> {
        let on_device = self.config.voice.on_device;
        #[cfg(test)]
        if let Some((access, limits)) = &self.talk.mac {
            return Some((crate::voice::turns::ready_on_a_mac(access, limits, language, on_device), limits.input.clone()));
        }
        let (access, mut limits) = crate::voice::turns::mac_says(language)?;
        limits.input = crate::speech::mic_priority::MacInput::current(&self.config.voice.mic_priority).map(|mic| mic.name());
        Some((crate::voice::turns::ready_on_a_mac(&access, &limits, language, on_device), limits.input))
    }

    #[cfg(not(target_os = "macos"))]
    fn call_here(&self, _language: &str) -> Option<Here> {
        None
    }

    /// The system is read off the window's thread (the microphones and the installed languages are asked of Windows, and it is not quick), and the strip says so until it has the answer.
    fn call_read_system(&mut self, reading: Reading, window: &mut Window, cx: &mut Context<Self>) {
        let Some(seat) = self.talk.seat.as_ref().map(|seat| seat.number) else { return };
        let asked = self.call_read_for(seat);
        self.talk.checking = Some(cx.spawn_in(window, async move |this, cx| {
            let (language, on_device, online) = (asked.language.clone(), asked.on_device, asked.online);
            let read = cx.background_executor().spawn(async move { reading(&language, on_device, online) }).await;
            this.update_in(cx, |this, window, cx| this.call_system_read(&asked, read, window, cx)).ok();
        }));
    }

    /// A successful device check starts the call immediately. Failures stay on the strip for retry.
    ///
    /// An answer is the answer of the conversation that asked for it, to the settings that it asked with. One that names another seat (the conversation that asked was put away, and another began in
    /// its place) is nobody's, and opens nothing. One for settings that are not the person's now (the language, staying on this PC, the yes to hearing online or the recognizer was changed while the
    /// system was read) is let go of, and the system is read again for what is asked now: no call begins on an answer to a question that nobody asks any more.
    fn call_system_read(&mut self, asked: &ReadFor, read: Result<Ready, Lack>, window: &mut Window, cx: &mut Context<Self>) {
        let waiting = self.talk.seat.as_ref().filter(|seat| seat.number == asked.seat && seat.intro.is_some()).map(|seat| seat.number);
        let Some(seat) = waiting else { return };
        self.talk.checking = None;
        if *asked != self.call_read_for(seat)
            && let Some(reading) = self.call_reading()
        {
            if let Some(intro) = self.talk.seat.as_mut().and_then(|seat| seat.intro.as_mut()) {
                intro.place = Where::Checking;
                intro.lack = None;
            }
            self.call_read_system(reading, window, cx);
            let now = self.call_clock();
            self.call_refresh(now, cx);
            cx.notify();
            return;
        }
        let Some(intro) = self.talk.seat.as_mut().and_then(|seat| seat.intro.as_mut()) else { return };
        let before = intro.before.take();
        let begins = match read {
            Ok(ready) => {
                intro.place = ready.place;
                intro.language = ready.language;
                intro.lack = None;
                intro.again = false;
                true
            }
            Err(lack) => {
                // What stood there and is there still was looked at once more: the strip says so, as nothing else on it would show that the press for it did anything.
                intro.again = before.as_ref() == Some(&lack);
                intro.place = Where::Nowhere;
                intro.lack = Some(lack);
                false
            }
        };
        if begins {
            self.call_start(window, cx);
        }
        let now = self.call_clock();
        self.call_refresh(now, cx);
        cx.notify();
    }

    /// What is missing is said in the strip, in the place of the explanation or of the reading of the system that was there, and nothing begins on it: the one thing that mends it is the strip's own button.
    fn call_say_lack(&mut self, lack: Lack, cx: &mut Context<Self>) {
        self.talk.checking = None;
        let language = self.call_language();
        if let Some(seat) = self.talk.seat.as_mut() {
            let hands_free = seat.hands_free;
            // Said over the same words, it was looked at once more (`Intro::again`).
            let again = seat.intro.as_ref().is_some_and(|intro| intro.lack.as_ref() == Some(&lack));
            seat.intro = Some(Intro { place: Where::Nowhere, input: None, language, hands_free, lack: Some(lack), again, before: None });
        }
        let now = self.call_clock();
        self.call_refresh(now, cx);
        cx.notify();
    }

    /// The person pressed Try again under what a conversation lacks (`CallPanelEvent::Retry`): what the system says is read once more, for the language and the staying on this computer that are set now,
    /// and the conversation begins in this Thread if it can. Nothing reads the system by itself meanwhile, so what the person mended is found when they say so and not before. The strip that stands is
    /// the only one this is for: a press that comes late, while a reading is out, for a conversation that has begun, or under a yes that is asked for (`Fix::Consent`, which is its own button) is
    /// nobody's, so that one press is one reading and one conversation.
    fn call_retry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.talk.seat.as_ref().and_then(|seat| seat.intro.as_ref()).filter(|intro| intro.place == Where::Nowhere).and_then(|intro| intro.lack.clone());
        let Some(before) = before.filter(|lack| lack.fix != Fix::Consent) else { return };
        // The choice of the recognizer is answered first, as at every beginning: the one on this computer may have been chosen, or let go of, since.
        if let Some(lack) = self.input_lack() {
            self.call_say_lack(lack, cx);
            return;
        }
        let language = self.call_language();
        if let Some(reading) = self.call_reading() {
            // A PC is read off the window's thread, and the strip says so until it has the answer.
            let Some(intro) = self.talk.seat.as_mut().and_then(|seat| seat.intro.as_mut()) else { return };
            intro.place = Where::Checking;
            intro.lack = None;
            intro.again = false;
            intro.before = Some(before);
            self.call_read_system(reading, window, cx);
            let now = self.call_clock();
            self.call_refresh(now, cx);
            cx.notify();
        } else if let Some((read, input)) = self.call_here(&language) {
            // A Mac answers at once, and names the microphone that it would listen to, which the explanation of a first call says.
            let Some(seat) = self.talk.seat.as_mut() else { return };
            let number = seat.number;
            if let Some(intro) = seat.intro.as_mut() {
                intro.before = Some(before);
                if input.is_some() {
                    intro.input = input;
                }
            }
            let asked = self.call_read_for(number);
            self.call_system_read(&asked, read, window, cx);
        }
    }

    /// The person said yes to hearing through the online dictation of Windows, in the words that ask for it (`Fix::Consent`): it is given for this run of the window and written nowhere, the engine is
    /// told, and the system is read again under it.
    fn call_allow_online(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A yes is given to the words that ask for it and to nothing else: a press that comes when no such question stands on the strip (a late one, or one for another conversation) is nobody's.
        let asked = self.talk.seat.as_ref().and_then(|seat| seat.intro.as_ref()).and_then(|intro| intro.lack.as_ref()).is_some_and(|lack| lack.fix == Fix::Consent);
        if !asked {
            return;
        }
        self.talk.online_ok = true;
        if let Some(turns) = self.talk.turns.as_mut() {
            turns.allow_online(true);
        }
        let Some(reading) = self.call_reading() else { return };
        let Some(intro) = self.talk.seat.as_mut().and_then(|seat| seat.intro.as_mut()) else { return };
        intro.place = Where::Checking;
        intro.lack = None;
        self.call_read_system(reading, window, cx);
        let now = self.call_clock();
        self.call_refresh(now, cx);
        cx.notify();
    }

    /// Where the system lets what the conversation needs be allowed or added: macOS' System Settings, at the Keyboard settings for a language and at the leave that is off otherwise, or the Settings of
    /// Windows at the page of what is missing. Nothing is changed there: the person does it, and says so with Try again. Where this macOS has no such pane, System Settings itself is opened
    /// instead, once, as the Settings' own buttons do (`settings_ui::open_system_pane`); the system is asked for nothing more.
    fn call_open_access(&mut self, cx: &mut Context<Self>) {
        let fix = self.talk.seat.as_ref().and_then(|seat| seat.intro.as_ref()).and_then(|intro| intro.lack.as_ref()).map(|lack| lack.fix);
        let pane = crate::os_words::by_system(|| call::mac_pane(fix, &crate::speech::standing()), || call::windows_pane(fix));
        crate::settings_ui::open_system_pane(pane, cx);
    }

    /// Whether nothing of the conversation that holds the seat can be gone on with: it is the explanation of a first one that nobody answered, or its Thread is gone and with it the strip that
    /// could have dismissed it. Another Thread may begin its own then, instead of being told that a call is on.
    fn call_is_spent(&self, seat: &Seat, cx: &App) -> bool {
        seat.intro.is_some() || !seat.workspace.read(cx).voice_pane_is_here(seat.pane)
    }

    /// The conversation begins: its engine is tied to the Thread that was found, and the Thread starts to keep what its agent says.
    fn call_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(any(target_os = "macos", windows))]
        if self.talk.direct.is_some() { return }
        let Some((workspace, pane)) = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.pane)) else { return };
        // However a conversation comes to begin (a system that was read, an explanation that was answered), it never begins over the system's recognizer for a person who chose the one on this
        // computer, which may have been chosen since. Nothing below is made or opened before this.
        if let Some(lack) = self.input_lack() {
            self.call_say_lack(lack, cx);
            return;
        }
        let now = self.call_clock();
        let target = match workspace.read(cx).voice_target(pane, cx) {
            Ok(target) => target,
            Err(why) => {
                self.call_failed(&why, window, cx);
                return;
            }
        };
        // The strip names what the Thread is now: while the explanation was up it may have been given another agent or another name.
        if let Some(seat) = self.talk.seat.as_mut() {
            seat.agent = target.agent.clone();
            seat.thread = target.thread.clone();
            seat.computer = target.computer.clone();
        }
        // Hands-free is only ever on by the person's own choice (the menu's row, or the strip's switch); the engine is told that they may, so that the switch of the strip works.
        let config = Config { hands_free: true, language: self.call_language(), on_device: self.config.voice.on_device, ..Config::default() };
        let turns = match self.talk.turns.take() {
            Some(turns) => turns,
            None => self.call_devices(),
        };
        #[cfg(any(target_os = "macos", windows))]
        let turns = turns.with_microphones(&self.config.voice.mic_priority);
        let mut turns = turns;
        let provider = self.call_provider();
        if let Provider::External(id) = provider
            && self.talk.seat.as_ref().and_then(|seat| seat.intro.as_ref()).map(|intro| intro.place) != Some(Where::External(id)) {
            self.call_say_lack(Lack { words: tr!("Voice input changed. Check the provider and try again.").into(),
                fix: Fix::OwnSettings, own_settings_too: false }, cx);
            return;
        }
        if (provider != Provider::System || self.talk.input.is_some_and(|last| last != provider))
            && !turns.select_input(provider, config.language.clone(), self.config.voice.cloud_input.as_ref(), self.talk.online_ok) {
            self.call_say_lack(Lack { words: tr!("Voice input unavailable").into(), fix: Fix::OwnSettings, own_settings_too: false }, cx);
            return;
        }
        self.talk.input = Some(provider);
        self.publish_input(cx);
        // What was said yes to for hearing online (Windows) is the engine's too, for as long as this window is; a language that needs it is refused, in words, where it was not.
        turns.allow_online(self.talk.online_ok);
        #[cfg(windows)]
        turns.reply_voice(&self.config.voice);
        match turns.start(target.binding.clone(), config.for_system_call(), target.look(), now) {
            Ok(_) => {}
            Err(_) => {
                self.talk.turns = Some(turns);
                self.call_failed(&Unavailable::NotAThread, window, cx);
                return;
            }
        }
        // What is said is heard by the screen control of the Thread first, where the host has one (`ears.rs`).
        turns.conversation(self.config.voice.conversation_port, &self.config.voice.conversation_model);
        #[cfg(any(target_os = "macos", windows))]
        turns.reply_voice(&self.config.voice);
        // The first sound can arrive before the first periodic look. Give the controller this Thread's actual state before opening the microphone.
        self.call_works(&workspace, pane, &target.look(), cx);
        turns.overhear(self.call_ears(&workspace, pane, cx));
        workspace.update(cx, |workspace, cx| workspace.voice_tap(pane, true, cx));
        // The engine is told where the person is before it is asked to listen: a call can begin when the person is not at its Thread (the answer of the system that was read comes late), and a
        // microphone that is opened there is open where it cannot be seen, if only until the next beat.
        // A delayed device check must not open a new microphone after the
        // user left. Once started, the call stays live across app switches.
        let in_front = self.call_in_front(window, cx) && self.visible && crate::notify::window_active(window);
        let _ = turns.focus(in_front, now);
        // The engine begins in hands-free when it is allowed it, so a conversation that the person did not ask to be hands-free is put back to push to talk: the key that is held is
        // their turn, and the microphone is not opened by anything but the key.
        let wants_hands_free = self.talk.seat.as_ref().is_some_and(|seat| seat.hands_free);
        let _ = turns.hands_free(wants_hands_free, now);
        // A conversation that was asked to be hands-free listens from its first moment: that is what the person asked it for, and a strip that said Ready and waited for a key to be held would be
        // the push to talk that they did not ask for. Where the Thread cannot be listened to just now, the engine says why, as it does for a key; where the person is not at it, it stands still
        // until they are back and resume it, as one does that they left.
        if wants_hands_free {
            let _ = turns.listen(now);
            if !in_front {
                let _ = turns.focus(false, now);
            }
        }
        self.talk.turns = Some(turns);
        // What the helpers had told before the call began is not news in it.
        let reports = workspace.read(cx).voice_reports(pane, cx);
        if let Some(seat) = self.talk.seat.as_mut() {
            if !crate::flavour::scripted() { seat.inbox = inbox::Inbox::open(pane); }
            seat.focus = Some(in_front);
            seat.intro = None;
            seat.wall = (SystemTime::now(), now);
            seat.begun = Some(now);
            seat.helpers = reports;
        }
        self.call_beat_on(window, cx);
    }

    /// The system's devices, or a test's.
    fn call_devices(&mut self) -> Turns {
        #[cfg(test)]
        if let Some(turns) = self.talk.devices.take() {
            return turns;
        }
        Turns::system()
    }

    /// A conversation that could not begin, or can no longer be held: the strip goes and the person is told, in the words the window uses for the same thing.
    fn call_failed(&mut self, why: &Unavailable, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.agent.clone()));
        self.end_call(window, cx);
        if let Some((workspace, agent)) = source {
            let text = crate::call_panel::unavailable_words(why, &agent);
            self.say_own_words(&workspace, &text, true, window, cx);
        }
    }

    /// The conversation is over, whichever way: the microphone is let go of before anything else is done, the voice stops, the Thread is no longer listened to and its strip goes. The
    /// keyboard, where it was on a button of the strip, is the Thread's again (`ChatView::call_pressed`).
    pub(super) fn end_call(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.finish_call(self.call_clock(), cx);
    }

    // A live call captured the old port and voice. Drop the current reply without replaying it.
    #[cfg(any(target_os = "macos", windows))]
    pub(super) fn revoke_speech_service(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(any(target_os = "macos", windows))]
        if self.talk.direct.is_some() { return }
        let voice = self.config.voice.clone();
        self.call_do(window, cx, move |turns, now| {
            if !turns.local_service() { return None; }
            let action = if turns.snapshot(now).is_some_and(|s| s.saying.is_some()) { turns.interrupt(now) } else { None };
            turns.reply_voice(&voice);
            action
        });
    }

    fn finish_call(&mut self, now: Instant, cx: &mut Context<Self>) {
        self.talk.reconnect = None;
        #[cfg(any(target_os = "macos", windows))]
        { self.talk.direct = None; }
        // What the person put together in the conversation and did not send is asked for before it ends, which lets go of it: the Thread keeps it below, over its field (`voice_keep_unsent`).
        let unsent = self.talk.turns.as_ref().and_then(Turns::unsent);
        self.call_leave_line(now, cx);
        if let Some(mut turns) = self.talk.turns.take() {
            turns.end(now);
            self.talk.turns = Some(turns);
        }
        // The last words of the conversation may have been for the screen: the Thread is told before the conversation lets it go.
        if let Some((workspace, pane)) = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.pane)) {
            self.call_told(&workspace, pane, cx);
        }
        if let Some(seat) = self.talk.seat.take() {
            // A conversation that was carried over a press of "Switch to" leaves nothing lit behind it.
            if let Some(carry) = &seat.carry {
                carry.dark();
            }
            seat.workspace.update(cx, |workspace, cx| {
                workspace.voice_tap(seat.pane, false, cx);
                workspace.voice_set_bar(seat.pane, None, cx);
                if let Some(words) = &unsent {
                    workspace.voice_keep_unsent(seat.pane, words, cx);
                }
            });
            self.call_hold_nothing(&seat.workspace, cx);
        }
        // The strip's microphone that the conversation was listened to by has nothing to listen to now: it goes dark.
        self.strip_voice_follows();
        self.talk.task = None;
        self.talk.checking = None;
        self.talk.beating = false;
        cx.notify();
    }

    /// The conversation that ends leaves one line in its Thread: how long it went, and the way back to what was said in it (`chat::call_note`, drawn by `chat_ui::notes::call_end`). What was said is
    /// the Thread's own rows, as it always was: there is no second chat, no recording and no store of its own. A conversation that never began, whose Thread was closed, or that is over already
    /// leaves none, and a window that quits leaves none either: nothing is written for a Thread that is going away.
    fn call_leave_line(&mut self, now: Instant, cx: &mut Context<Self>) {
        let Some(seat) = self.talk.seat.as_ref() else { return };
        let Some(begun) = seat.begun else { return };
        if seat.intro.is_some() || seat.closed {
            return;
        }
        let (workspace, pane) = (seat.workspace.clone(), seat.pane);
        let secs = seat.over.unwrap_or(now).saturating_duration_since(begun).as_secs();
        // The line has said what became of every message but the last, which may be waiting still: it is asked once more, for a message that never left is no message of the call.
        let waiting = seat.followed.as_ref().map(|followed| followed.attempt);
        let waiting_lost = waiting.is_some_and(|attempt| matches!(workspace.read(cx).voice_outcome(pane, attempt, cx), Some(Outcome::NotSent)));
        let said: Vec<&Handed> = seat.handed.iter().filter(|handed| !handed.lost && !(waiting_lost && Some(handed.attempt) == waiting)).collect();
        let ended = crate::chat::call_note::Ended { secs, messages: said.len() };
        // The first message of the call, by where the Thread counted it and what it said: the end finds its row among the Thread's and believes it only where it is that row.
        let first = said.first().and_then(|handed| handed.place.map(|place| (place, handed.words.clone())));
        workspace.update(cx, |workspace, cx| workspace.voice_say_end(pane, ended, first, cx));
    }

    /// The first explanation was read and the conversation may begin.
    fn call_intro_answered(&mut self, begin: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !begin {
            self.end_call(window, cx);
            return;
        }
        // Where the system is still being read, or said what is missing, nothing begins on a press that came for the explanation: the strip offers no such button then.
        if self.talk.seat.as_ref().and_then(|seat| seat.intro.as_ref()).is_none_or(|intro| intro.place == Where::Checking || intro.lack.is_some()) {
            return;
        }
        // The recognizer on this computer may have been chosen while the explanation stood: what was read of the system is no longer what the call would hear with, and the person is told as at the first press.
        if let Some(lack) = self.input_lack() {
            self.call_say_lack(lack, cx);
            return;
        }
        self.call_mark_intro_seen();
        self.call_start(window, cx);
        let now = self.call_clock();
        self.call_refresh(now, cx);
    }

    // ---- what the window gives it -------------------------------------------------------------------------------------------

    fn call_clock(&self) -> Instant {
        #[cfg(test)]
        if let Some(clock) = &self.talk.clock {
            return clock.get();
        }
        Instant::now()
    }

    fn call_folder(&self) -> std::path::PathBuf {
        #[cfg(test)]
        if let Some(folder) = &self.talk.folder {
            return folder.clone();
        }
        crate::config::data_dir()
    }

    fn call_mark_intro_seen(&self) {
        call::mark_intro_seen_in(&self.call_folder());
    }

    /// The language that the recognizer listens in, as dictation's settings give it.
    #[cfg(any(target_os = "macos", windows, test))]
    fn call_language(&self) -> String {
        crate::voice::language_for(&self.config.voice.language, crate::keymap::live::layout().and_then(|layout| layout.typing_language()))
    }

    #[cfg(not(any(target_os = "macos", windows, test)))]
    fn call_language(&self) -> String {
        String::new()
    }

    /// The key is pressed to begin and pressed to end, and not held: the person set it so, or the system never says that it came up (the keys of Windows that work from any program), where the
    /// button of the strip is the one that is held.
    fn call_key_toggles(&self) -> bool {
        self.config.voice.mode == crate::config::VoiceMode::Toggle || !crate::hotkey::reports_release()
    }

    /// The key that talks, as the settings give it, for the strip's hint: none where no key of the system reaches a conversation (a PC holds none for it, `hotkey::holds_the_talk_key`), so that
    /// nothing tells a person to press a key that does nothing, and the button of the strip is what is named.
    fn call_key_words(&self) -> String {
        if !crate::hotkey::holds_the_talk_key() {
            return String::new();
        }
        crate::hotkey::parse(&self.config.voice.key).map(|key| key.describe()).unwrap_or_default()
    }

    /// A conversation is on and it is not standing still or over: the key of dictation is its.
    pub(super) fn call_owns_the_key(&self) -> bool {
        #[cfg(any(target_os = "macos", windows))]
        if self.talk.direct.as_ref().is_some_and(direct::Direct::busy) { return true }
        let Some(seat) = &self.talk.seat else { return false };
        if seat.intro.is_some() {
            return false;
        }
        let now = self.call_clock();
        self.talk.turns.as_ref().and_then(|turns| turns.snapshot(now)).is_some_and(|snapshot| !matches!(snapshot.phase, Phase::Paused(_) | Phase::Ended(_)))
    }

    /// The dictation key went down or came up, and the conversation has it: held while talking, or, where the person set the key to toggle, pressed to begin and pressed to end.
    pub(super) fn call_hotkey(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.call_key_toggles() {
            self.call_talk(down, window, cx);
            return;
        }
        if !down {
            return;
        }
        let now = self.call_clock();
        let snapshot = self.talk.turns.as_ref().and_then(|turns| turns.snapshot(now));
        // Hands-free answers each press itself (it listens, or drops what it is hearing), whichever way the key is set: a press never means "let go" there.
        let hands_free = snapshot.as_ref().is_some_and(|snapshot| snapshot.mode == Mode::HandsFree);
        let listening = snapshot.is_some_and(|snapshot| snapshot.listening);
        self.call_talk(hands_free || !listening, window, cx);
    }

    /// The person's turn to talk begins (the key or the strip's button went down) or ends (it came up).
    fn call_talk(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        if down { self.cut_speech(); }
        self.call_do(window, cx, |turns, now| if down { turns.key_down(false, false, now) } else { turns.key_up(now) });
    }

    // Window activation changes on an app switch. Only the selected
    // workspace and pane decide whether this call still owns the Thread.
    fn call_in_front(&self, _window: &Window, cx: &App) -> bool {
        self.call_seat_in_front(cx)
    }

    pub(super) fn call_focus(&mut self, window: &Window, cx: &mut Context<Self>) {
        // Before the person is judged to be elsewhere: the window leaves the front while the app that they asked for comes to it, and a conversation that was carried over that press is told so first.
        self.call_carry_follows(window, cx);
        let active = self.call_in_front(window, cx);
        let Some(seat) = self.talk.seat.as_mut() else { return };
        if seat.focus == Some(active) {
            return;
        }
        seat.focus = Some(active);
        let now = self.call_clock();
        let Some(turns) = self.talk.turns.as_mut() else { return };
        let submission = turns.focus(active, now);
        self.call_after(submission, now, cx);
    }

    /// Does what the person asked of the engine, hands on what it gives back, and draws.
    fn call_do(&mut self, window: &mut Window, cx: &mut Context<Self>, act: impl FnOnce(&mut Turns, Instant) -> Option<Submission>) {
        #[cfg(any(target_os = "macos", windows))]
        if self.talk.direct.is_some() { return }
        let now = self.call_clock();
        if self.talk.seat.as_ref().is_none_or(|seat| seat.intro.is_some()) {
            return;
        }
        let Some(turns) = self.talk.turns.as_mut() else { return };
        let submission = act(turns, now);
        if let Some(submission) = submission {
            self.call_submit(submission, window, cx);
        }
        self.call_refresh(now, cx);
        self.call_beat_on(window, cx);
    }

    /// Words that the engine gave back from a call that has no window at hand (the focus): they are handed over the next time there is one, which is the next beat.
    fn call_after(&mut self, submission: Option<Submission>, now: Instant, cx: &mut Context<Self>) {
        if let Some(submission) = submission {
            // Nothing a change of focus gives back can be words: the engine keeps what was being said when the window is left as text for the person to write over, and sends none of it. A message that does come is refused rather than sent unseen.
            if let Some(turns) = self.talk.turns.as_mut() {
                let _ = turns.submitted(submission.turn, Submitted::Refused(Refusal::NotReady), now);
            }
        }
        self.call_refresh(now, cx);
    }

    fn cut_speech(&mut self) {
        if let Some(inbox) = self.talk.seat.as_mut().and_then(|seat| seat.inbox.as_mut()) {
            inbox.interrupt();
        }
    }

    /// The words of a conversation go to the Thread, by the way that is the conversation's alone, and the Thread's answer is waited for on the next beats.
    fn call_submit(&mut self, submission: Submission, _window: &mut Window, cx: &mut Context<Self>) {
        // Direct accepts work only through its call-bound handoff inbox.
        #[cfg(any(target_os = "macos", windows))]
        if self.talk.direct.is_some() { return }
        let mut next = Some(submission);
        let mut turns_taken = 0;
        while let Some(submission) = next.take() {
            turns_taken += 1;
            if turns_taken > 4 {
                break;
            }
            let Some((workspace, pane)) = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.pane)) else { return };
            // The one order that the conversation decided is for the window's host and not for the agent goes there, once, and never to the Thread in its place (`pressed.rs`).
            if let Some(press) = submission.press.clone() {
                self.call_press(submission.turn, press, &workspace, pane, cx);
                continue;
            }
            let now = self.call_clock();
            // The Thread is asked outside an update of the window's model: it reads the model while it checks the words (where it would be started, which choice the first message has), and a
            // model that is being updated cannot be read.
            let stop = submission.is_stop_agent();
            if stop { self.cut_speech(); }
            let words = voice_message(&submission.text);
            if stop && let Some(seat) = &mut self.talk.seat { seat.after_stop = None; }
            let chat = workspace.read(cx).voice_chat_to_say(pane, cx);
            let said = match chat {
                // The call that says it goes with the message, so that the Thread can tell this call's words from the ones of a call before it that the agent tells late.
                Some((chat, account_moved)) => {
                    let facts = chat.read(cx).voice_facts(cx);
                    if !account_moved && submission.should_interrupt_agent(&facts) {
                        chat.update(cx, |chat, cx| chat.stop_for_voice(cx));
                        if let Some(seat) = self.talk.seat.as_mut() {
                            seat.after_stop = (!stop).then_some((submission, now));
                        }
                        continue;
                    }
                    if stop { continue }
                    chat.update(cx, |chat, cx| {
                        chat.say_by_voice_placed(&words, account_moved, submission.delivery, Some(submission.turn.call()), cx)
                    })
                }
                None => Err(Refusal::NoText),
            };
            match said {
                Ok((attempt, place)) => {
                    if let Some(seat) = self.talk.seat.as_mut() {
                        seat.followed = Some(Followed { turn: submission.turn, attempt });
                        seat.handed.push(Handed { attempt, place, words, lost: false });
                    }
                }
                Err(refusal) => {
                    if let Some(turns) = self.talk.turns.as_mut() {
                        next = turns.submitted(submission.turn, Submitted::Refused(refusal), now);
                    }
                }
            }
        }
    }

    // ---- the beat -----------------------------------------------------------------------------------------------------------

    /// Time goes on for the conversation while it lasts.
    fn call_beat_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.talk.beating || self.talk.seat.is_none() {
            return;
        }
        self.talk.beating = true;
        self.talk.task = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(BEAT).await;
                let more = this.update_in(cx, |this, window, cx| this.call_beat(window, cx));
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        }));
    }

    fn call_beat(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let now = self.call_clock();
        let more = self.call_tick_at(now, window, cx);
        if !more {
            self.talk.beating = false;
        }
        more
    }

    /// One beat, at `now`: what the Mac did, what the window did, what the Thread said, what became of the words, and the devices. Whether there is more to look after.
    pub(super) fn call_tick_at(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let more = self.advance_call(now, window, cx);
        self.sync_voice_orb(window, cx);
        more
    }

    fn sync_voice_orb(&mut self, window: &Window, cx: &mut Context<Self>) {
        let foreground = self.visible && crate::notify::window_active(window);
        let current = self.workspace();
        let Some(seat) = self.talk.seat.as_mut() else { return };
        let workspace = seat.workspace.read(cx);
        let in_thread = current.as_ref() == Some(&seat.workspace) && workspace.call_strip_visible(seat.pane);
        let theme = workspace.theme;
        let (Some(chat), Some(model)) = (workspace.voice_chat_to_stop(seat.pane), seat.shown.as_ref()) else {
            seat.orb = None;
            return;
        };
        let main = window.window_handle();
        let shell = cx.weak_entity();
        let number = seat.number;
        voice_orb::sync(&mut seat.orb, &chat, model, foreground, in_thread, theme, cx, move |action, cx| {
            let shell = shell.clone();
            cx.defer(move |cx| {
                let _ = main.update(cx, |_, window, cx| {
                    let _ = shell.update(cx, |shell, cx| shell.orb_pressed(number, action, window, cx));
                });
            });
        });
    }

    fn orb_pressed(&mut self, number: u64, action: OrbAction, window: &mut Window, cx: &mut Context<Self>) {
        let Some(seat) = self.talk.seat.as_ref().filter(|s| s.number == number && s.orb.is_some()) else { return };
        match action {
            OrbAction::Return => {
                let (workspace, pane) = (seat.workspace.clone(), seat.pane);
                let Some(ix) = self.position_of(&workspace) else { return };
                if ix != self.active { self.select(ix, window, cx); }
                self.show(window, cx);
                workspace.update(cx, |ws, cx| ws.return_to_call(pane, window, cx));
            }
            OrbAction::End => self.end_call(window, cx),
            OrbAction::Mute(on) => {
                #[cfg(any(target_os = "macos", windows))]
                if self.talk.direct.is_some() {
                    self.direct_mute(number, on, cx);
                    self.sync_voice_orb(window, cx);
                    return;
                }
                if on { self.cut_speech(); }
                self.call_do(window, cx, |turns, now| {
                    if turns.snapshot(now).is_some_and(|s| s.mode == Mode::PushToTalk) {
                        return if on { turns.cancel(now) } else { None };
                    }
                    let result = turns.mute(on, now);
                    if on { result } else { result.or_else(|| turns.listen(now)) }
                });
            }
        }
        self.sync_voice_orb(window, cx);
    }

    fn advance_call(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((workspace, pane, listened)) = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.pane, seat.intro.is_none())) else { return false };
        #[cfg(any(target_os = "macos", windows))]
        if self.talk.direct.is_some() { return self.direct_tick(now, window, cx) }
        if !listened || self.talk.turns.is_none() {
            return false;
        }
        self.call_watch_sleep(now);
        self.call_focus(window, cx);
        self.call_attend(cx);
        // A press of the strip's microphone that the conversation was listened to by is over with the hand-over it stood on, and the strip goes dark with it.
        self.strip_voice_follows();
        let dictating = self.voice.has_the_microphone();
        let here = workspace.read(cx).voice_pane_is_here(pane);
        // Whatever the engine hands back is handed on, each of them: none is dropped for another.
        let mut submissions: Vec<Submission> = Vec::new();
        let mut asked_for_a_look = false;
        if let Some(turns) = self.talk.turns.as_mut()
            && let Some(seat) = self.talk.seat.as_mut()
        {
            if seat.dictating != dictating {
                seat.dictating = dictating;
                submissions.extend(turns.mic_taken(dictating, now));
            }
            if !here && !seat.closed {
                seat.closed = true;
                submissions.extend(turns.thread_closed(now));
            }
        }
        // What became of the words that the Thread was handed.
        let followed = self.talk.seat.as_ref().and_then(|seat| seat.followed.as_ref().map(|followed| (followed.turn, followed.attempt)));
        if let Some((turn, attempt)) = followed
            && let Some(outcome) = workspace.read(cx).voice_outcome(pane, attempt, cx)
        {
            let verdict = match outcome {
                Outcome::Heard => Submitted::Accepted,
                Outcome::NotSent => Submitted::Refused(Refusal::LinkDown),
                Outcome::Unsure => Submitted::Uncertain,
            };
            if let Some(seat) = self.talk.seat.as_mut() {
                seat.followed = None;
                // A message that never left is no message of the call; one that may have arrived is one, as the book keeps it too.
                if matches!(outcome, Outcome::NotSent)
                    && let Some(lost) = seat.handed.iter_mut().find(|handed| handed.attempt == attempt)
                {
                    lost.lost = true;
                }
            }
            if let Some(turns) = self.talk.turns.as_mut() {
                submissions.extend(turns.submitted(turn, verdict, now));
            }
            asked_for_a_look = true;
        }
        // What the agent said since the last beat, in the order it said it.
        if here {
            let events = workspace.update(cx, |workspace, cx| workspace.voice_events(pane, cx));
            asked_for_a_look |= !events.is_empty();
            if let Some(turns) = self.talk.turns.as_mut() {
                for event in &events {
                    submissions.extend(turns.thread_event(u64::from(pane), event, now));
                }
            }
        }
        // What the Thread is now: at every change that was heard, and every half second besides.
        let due = self.talk.seat.as_ref().is_some_and(|seat| seat.looked.is_none_or(|at| now.saturating_duration_since(at) >= LOOK_EVERY));
        if here && (due || asked_for_a_look) {
            let look: Look = workspace.read(cx).voice_look(pane, cx);
            // The screen control hears what is said in this beat after this look, and is told by it whether anything is in motion to be spoken over.
            self.call_works(&workspace, pane, &look, cx);
            if let Some(seat) = self.talk.seat.as_mut() {
                seat.looked = Some(now);
            }
            if let Some(turns) = self.talk.turns.as_mut() {
                submissions.extend(turns.observe(look, now));
            }
            // What the helpers that this Thread's agent started, and the tasks that its assistant handed out, have to tell, a question or an end, since the last look: said once by the voice, where
            // the conversation can say it. The Thread shows them as it always did, and a question is answered there and nowhere else.
            let seen = self.talk.seat.as_ref().map(|seat| seat.helpers.clone()).unwrap_or_default();
            let (known, news) = workspace.read(cx).voice_helper_news(pane, &seen, cx);
            if let Some(seat) = self.talk.seat.as_mut() {
                seat.helpers = known;
            }
            if let Some(turns) = self.talk.turns.as_mut() {
                for (key, words) in news {
                    submissions.extend(turns.announce(key, words, now));
                }
            }
        }
        // What the host came to for a press that was handed to it: said once by the conversation, as the answer to what the person asked.
        submissions.extend(self.call_presses_over(now));
        // Wait inside the engine's send deadline. Never send a late
        // replacement to another session or across a pause.
        if let Some(seat) = &mut self.talk.seat
            && let Some((mut order, since)) = seat.after_stop.take()
            && let Some(turns) = &mut self.talk.turns {
            let look = workspace.read(cx).voice_look(pane, cx);
            if now.saturating_duration_since(since) >= Duration::from_secs(5)
                || look.binding.is_none() || look.binding.as_ref() != turns.binding()
                || turns.snapshot(now).is_none_or(|s| matches!(s.phase, Phase::Paused(_) | Phase::Ended(_))) {
                submissions.extend(turns.submitted(order.turn, Submitted::Refused(Refusal::NotReady), now));
            } else if look.facts.working {
                seat.after_stop = Some((order, since));
            } else {
                order.delivery = crate::voice::turns::Delivery::Turn;
                submissions.push(order);
            }
        }
        if let Some(turns) = self.talk.turns.as_mut() {
            #[cfg(any(target_os = "macos", windows))]
            turns.microphone_order(&self.config.voice.mic_priority);
            let before = turns.snapshot(now);
            let idle_input = before.as_ref().is_some_and(|s| s.listening && s.armed && !s.muted && s.words.is_empty()
                && s.mode == Mode::HandsFree && s.phase == Phase::Listening);
            let prior = before.and_then(|state| state.kept);
            // Publish the device pause and flush the old capture for at least one
            // beat, even when a fallback is already connected.
            submissions.extend(turns.tick(now));
            let paused = turns.snapshot(now).filter(|s| s.phase == Phase::Paused(crate::voice::turns::Pause::Device));
            let can_resume = here && !dictating && self.talk.seat.as_ref().is_some_and(|seat| seat.focus == Some(true))
                && paused.as_ref().is_some_and(|s| s.mode == Mode::HandsFree && !s.muted && s.kept.is_none() && !s.ask_waits);
            if !can_resume {
                self.talk.reconnect = None;
            } else if idle_input && paused.as_ref().is_some_and(|s| {
                matches!(&s.notice, Some(crate::voice::turns::Notice::Failed(why)) if why == tr!(crate::speech::MIC_GONE))
            }) {
                self.talk.reconnect = Some(now);
            } else if let Some(since) = self.talk.reconnect {
                if now.saturating_duration_since(since) > Duration::from_secs(5) {
                    self.talk.reconnect = None;
                } else if now > since && turns.replacement_ready() {
                    self.talk.reconnect = None;
                    submissions.extend(turns.resume(now));
                }
            }
            if let Some(snapshot) = turns.snapshot(now) {
                use crate::voice::turns::KeptWhy;
                if let Some(inbox) = self.talk.seat.as_mut().and_then(|seat| seat.inbox.as_mut()) {
                    if self.talk.onset.swap(false, std::sync::atomic::Ordering::AcqRel) || snapshot.muted
                        || matches!(snapshot.phase, Phase::Paused(_) | Phase::Ended(_) | Phase::Pending | Phase::Finalizing)
                        || (snapshot.listening && !snapshot.words.trim().is_empty()) {
                        inbox.interrupt();
                    } else {
                        inbox.tick(&self.config.voice);
                    }
                }
                // The engine can keep a busy utterance before it reaches call_submit.
                // Only complete, unsent speech can interrupt a running turn.
                if snapshot.kept != prior && snapshot.kept.is_some_and(|k| k.why == KeptWhy::NotSent(Refusal::Busy))
                    && !snapshot.muted && !matches!(snapshot.phase, Phase::Paused(_) | Phase::Ended(_) | Phase::Editing) {
                    if snapshot.kept_ways.steer {
                        submissions.extend(turns.steer(now));
                    } else if snapshot.kept_ways.queue && let Some(mut order) = turns.queue(now) {
                        order.delivery = crate::voice::turns::Delivery::Steer;
                        submissions.push(order);
                    }
                }
            }
        }
        // What the screen control made of the words that were said since the last beat, told to the Thread whose ears heard them.
        self.call_told(&workspace, pane, cx);
        for submission in submissions {
            self.call_submit(submission, window, cx);
        }
        self.call_refresh(now, cx);
        self.talk.turns.as_ref().is_some_and(|turns| turns.active())
    }

    /// The Mac slept if the wall clock went on and the clock that stops in sleep did not. (A test's clock is its own and has no such thing.)
    #[cfg(not(test))]
    fn call_watch_sleep(&mut self, now: Instant) {
        let Some(seat) = self.talk.seat.as_mut() else { return };
        let (then_wall, then_kept) = seat.wall;
        let wall = SystemTime::now();
        seat.wall = (wall, now);
        let gap = wall.duration_since(then_wall).unwrap_or_default();
        if call::slept(gap, now.saturating_duration_since(then_kept))
            && let Some(turns) = self.talk.turns.as_mut()
        {
            let _ = turns.sleep(now);
        }
    }

    #[cfg(test)]
    fn call_watch_sleep(&mut self, _now: Instant) {}

    /// The Mac went to sleep, as a test says it (the system tells a window nothing of it).
    #[cfg(test)]
    pub(super) fn call_slept(&mut self, cx: &mut Context<Self>) {
        let now = self.call_clock();
        if let Some(turns) = self.talk.turns.as_mut() {
            let _ = turns.sleep(now);
        }
        self.call_refresh(now, cx);
    }

    // ---- what is drawn --------------------------------------------------------------------------------------------------------

    /// The Thread gets what the conversation says of itself, for its strip.
    fn call_refresh(&mut self, now: Instant, cx: &mut Context<Self>) {
        self.call_hold_unsent(cx);
        self.call_gear_refresh(now, cx);
        // The clock of a conversation that is over stops where it ended.
        let phase = self.talk.turns.as_ref().and_then(|turns| turns.snapshot(now)).map(|snapshot| snapshot.phase);
        if matches!(phase, Some(Phase::Ended(crate::voice::turns::End::Person))) {
            return self.finish_call(now, cx);
        }
        let over = matches!(phase, Some(Phase::Ended(_)));
        if let Some(seat) = self.talk.seat.as_mut()
            && over
            && seat.over.is_none()
        {
            seat.over = Some(now);
            seat.inbox = None;
        }
        let Some(model) = self.call_model(now) else { return };
        let Some(seat) = self.talk.seat.as_mut() else { return };
        if seat.shown.as_ref() == Some(&model) {
            return;
        }
        seat.shown = Some(model.clone());
        let (workspace, pane) = (seat.workspace.clone(), seat.pane);
        workspace.update(cx, |workspace, cx| workspace.voice_set_bar(pane, Some(model), cx));
        cx.notify();
    }

    fn call_model(&self, now: Instant) -> Option<Model> {
        let seat = self.talk.seat.as_ref()?;
        #[cfg(any(target_os = "macos", windows))]
        if let Some(direct) = &self.talk.direct {
            let elapsed = seat.begun.map(|t| Duration::from_secs(seat.over.unwrap_or(now).saturating_duration_since(t).as_secs()));
            return Some(Model { agent: seat.agent.clone(), thread: seat.thread.clone(), computer: seat.computer.clone(),
                key: String::new(), toggles: false, what: direct.what(seat.number), elapsed });
        }
        let what = match &seat.intro {
            Some(intro) => What::Intro {
                place: intro.place,
                input: intro.input.clone(),
                language: intro.language.clone(),
                hands_free: intro.hands_free,
                lack: intro.lack.clone().map(|lack| if intro.again { Lack { words: tr_f!("Checked again. {words}", words = lack.words), ..lack } } else { lack }),
            },
            None => What::Call { snapshot: Box::new(self.talk.turns.as_ref().and_then(|turns| turns.snapshot(now))?) },
        };
        // Whole seconds, so that the strip is given a new model once a second and not at every beat.
        let elapsed = seat.begun.map(|begun| Duration::from_secs(seat.over.unwrap_or(now).saturating_duration_since(begun).as_secs()));
        Some(Model { agent: seat.agent.clone(), thread: seat.thread.clone(), computer: seat.computer.clone(), key: self.call_key_words(), toggles: self.call_key_toggles(), what, elapsed })
    }

    /// What the conversation is doing, for a test and a script: `call: Codex, Thread, Listening, PushToTalk, muted false, ...`, or nothing where none is on. These are the words of a report and
    /// not those of the window, which a test does not pin.
    pub(super) fn describe_call(&self) -> String {
        let Some(model) = self.call_model(self.call_clock()) else { return String::new() };
        match &model.what {
            #[cfg(any(target_os = "macos", windows))]
            What::Direct { stage, .. } => format!("{stage:?}\n"),
            What::Intro { .. } => format!("call: {}, {}, first time\n", model.agent, model.thread),
            What::Call { snapshot } => format!(
                "call: {}, {}, {:?}, {:?}, muted {}, approval waits {}, words {:?}, kept {}, message {:?}\n",
                model.agent,
                model.thread,
                snapshot.phase,
                snapshot.mode,
                snapshot.muted,
                snapshot.ask_waits,
                snapshot.words,
                snapshot.kept.is_some(),
                snapshot.message,
            ),
        }
    }

    /// A way of the strip that the conversation has in the Thread of `pane` was pressed. A press from a Thread that the conversation is not tied to is nobody's: it is let go (the strip of a
    /// conversation is only ever drawn in the Thread that it is tied to, so this is a press that came late).
    pub(super) fn call_pressed(&mut self, source: &Entity<Workspace>, pane: PaneId, event: &CallPanelEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.talk.seat.as_ref().is_some_and(|seat| seat.workspace == *source && seat.pane == pane) {
            self.call_panel_does(event, window, cx);
        }
    }

    /// What a press on the strip asks, done (a test makes the asks of the strip without its buttons).
    pub(super) fn call_panel_does(&mut self, event: &CallPanelEvent, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(any(target_os = "macos", windows))]
        if let Some(direct) = &self.talk.direct {
            match event {
                CallPanelEvent::Choose(CallChoice::SoundSettings) => {
                    crate::settings_ui::open_system_pane(crate::screen::SOUND_PANE, cx);
                    return;
                }
                CallPanelEvent::OpenAccess => {
                    crate::settings_ui::open_system_pane(crate::screen::MICROPHONE_PANE, cx);
                    return;
                }
                CallPanelEvent::OpenOwnSettings if direct.voice_settings_available() => return self.open_settings_link("cursio://settings/dictation", window, cx),
                CallPanelEvent::DirectMute { call, muted } => return self.direct_mute(*call, *muted, cx),
                CallPanelEvent::Retry => return self.direct_retry(window, cx),
                CallPanelEvent::DirectTask => return self.direct_begin(false, true, window, cx),
                CallPanelEvent::DirectWindow => return self.direct_window(window, cx),
                CallPanelEvent::Direct => return self.direct_begin(false, false, window, cx),
                CallPanelEvent::DirectWithHistory => return self.direct_begin(true, true, window, cx),
                CallPanelEvent::Begin if !direct.busy() && !direct.scoped => {
                    if let (Some(call), Some(seat)) = (self.talk.direct.take(), self.talk.seat.as_mut()) {
                        call.restore_local(seat);
                    }
                    if let Some(reading) = self.call_reading() {
                        self.call_read_system(reading, window, cx);
                    } else if self.talk.seat.as_ref().is_some_and(|seat| seat.intro.is_none()) {
                        self.call_start(window, cx);
                    }
                    self.call_refresh(self.call_clock(), cx);
                    return;
                }
                CallPanelEvent::Close | CallPanelEvent::End | CallPanelEvent::NotNow => return self.end_call(window,cx),
                _ => return,
            }
        }
        if matches!(event, CallPanelEvent::StopSpeaking | CallPanelEvent::Pause | CallPanelEvent::Listen) {
            self.cut_speech();
        }
        match event {
            #[cfg(any(target_os = "macos", windows))]
            CallPanelEvent::Direct | CallPanelEvent::DirectTask | CallPanelEvent::DirectWithHistory | CallPanelEvent::DirectWindow | CallPanelEvent::DirectMute { .. } => {}
            CallPanelEvent::TalkDown => self.call_talk(true, window, cx),
            CallPanelEvent::TalkUp => self.call_talk(false, window, cx),
            CallPanelEvent::Listen => self.call_do(window, cx, |turns, now| {
                if turns.snapshot(now).is_some_and(|s| s.muted) { return turns.mute(false, now).or_else(|| turns.listen(now)) }
                turns.listen(now)
            }),
            CallPanelEvent::StopListening | CallPanelEvent::CancelPhrase => self.call_do(window, cx, |turns, now| turns.cancel(now)),
            CallPanelEvent::StopSpeaking => self.call_do(window, cx, |turns, now| turns.interrupt(now)),
            CallPanelEvent::StopTask => {
                if let Some((workspace, pane)) = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.pane)) {
                    // Outside an update of the window's model, as the words are (`call_submit`).
                    if let Some(chat) = workspace.read(cx).voice_chat_to_stop(pane) {
                        chat.update(cx, |chat, cx| chat.stop_for_voice(cx));
                    }
                }
            }
            CallPanelEvent::HandsFree(on) => {
                let on = *on;
                self.call_do(window, cx, move |turns, now| turns.hands_free(on, now));
                // What the person chose here is the way that the next conversation begins.
                self.call_mode_chosen(on, window, cx);
            }
            CallPanelEvent::Resume => self.call_do(window, cx, |turns, now| turns.resume(now)),
            CallPanelEvent::Pause => self.call_do(window, cx, |turns, now| turns.pause(now)),
            CallPanelEvent::Resend => self.call_do(window, cx, |turns, now| turns.resend(now)),
            CallPanelEvent::Discard => self.call_do(window, cx, |turns, now| turns.discard(now)),
            CallPanelEvent::Queue => self.call_do(window, cx, |turns, now| turns.queue(now)),
            CallPanelEvent::Steer => self.call_do(window, cx, |turns, now| turns.steer(now)),
            CallPanelEvent::Edit => self.call_do(window, cx, |turns, now| turns.edit(now)),
            CallPanelEvent::Send => self.call_do(window, cx, |turns, now| turns.send(now)),
            CallPanelEvent::Edited { text, caret, composing } => {
                let (text, caret, composing) = (text.clone(), *caret, *composing);
                self.call_do(window, cx, move |turns, now| turns.edited(&text, caret, composing, now));
            }
            CallPanelEvent::End | CallPanelEvent::Close => self.end_call(window, cx),
            CallPanelEvent::Begin => self.call_intro_answered(true, window, cx),
            CallPanelEvent::NotNow => self.call_intro_answered(false, window, cx),
            CallPanelEvent::OpenAccess => self.call_open_access(cx),
            CallPanelEvent::OpenOwnSettings => self.open_settings_link("cursio://settings/dictation", window, cx),
            CallPanelEvent::AllowOnline => self.call_allow_online(window, cx),
            CallPanelEvent::Choose(choice) => self.call_chose(choice, window, cx),
            CallPanelEvent::Retry => self.call_retry(window, cx),
        }
    }

    pub(super) fn call_blocks_draft(&self, cx: &App) -> bool {
        self.call_owns_the_key() || self.talk.seat.as_ref().is_some_and(|seat| seat.intro.is_some() || !self.call_is_spent(seat, cx))
    }

    /// Dictation was asked for while a conversation has the key: it is not begun, and the pill says why.
    pub(super) fn call_refuses_dictation(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.call_blocks_draft(cx) {
            return false;
        }
        self.voice.notice(tr!("A call has the microphone. Use its button, or end it").to_string(), Instant::now());
        cx.notify();
        true
    }

    /// The window is quitting or closing: the microphone is let go of.
    pub(super) fn call_quit(&mut self, cx: &mut Context<Self>) {
        let now = self.call_clock();
        #[cfg(any(target_os = "macos", windows))]
        { self.talk.direct = None; }
        if let Some(turns) = self.talk.turns.as_mut() {
            turns.quit(now);
        }
        if let Some(seat) = self.talk.seat.take() {
            if let Some(carry) = &seat.carry {
                carry.dark();
            }
            seat.workspace.update(cx, |workspace, cx| workspace.voice_set_bar(seat.pane, None, cx));
            self.call_hold_nothing(&seat.workspace, cx);
        }
        self.talk.task = None;
        self.talk.checking = None;
        self.talk.beating = false;
        cx.notify();
    }

    /// The end of the app, or the close of the window, lets go of the message that a conversation has not sent (`call_quit`): the words that the person put together in it and the ones that the Thread
    /// refused (`Turns::unsent`) are held by the window alone, and nothing else keeps them. A way out that would drop them asks first, as it does for text that was changed and not saved (`texts_wait`):
    /// the first press names the call and the end waits, the same press again, after the time to read it, goes on (`Workspace::ask_before_dropping_call_message`). A press that is not the answer, or one
    /// that is left to lapse, changes nothing: the words stay in the conversation with the same Thread, unsent, and nothing is handed over, moved or kept. Words that may have gone are no part of it
    /// (`KeptWhy::Uncertain`: the Thread's own book has them), and neither is a window that is only put away. It asks in a run that is scripted too. A yes stands for those words for as long as a question
    /// does (`Workspace::ask_before_dropping_words`), so that the question that comes after it in the same end, which also waits for its own yes, does not ask about them again. True when it asked and the end waits.
    pub(super) fn call_message_waits(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(words) = self.talk.turns.as_ref().and_then(Turns::unsent) else { return false };
        let Some((pane, agent)) = self.talk.seat.as_ref().map(|seat| (seat.pane, seat.agent.clone())) else { return false };
        // The question is put in the window in front, where it is read: the Thread of the call may be in another tab, or on another computer.
        let front = self.workspace().unwrap_or_else(|| self.local());
        !front.update(cx, |workspace, cx| workspace.ask_before_dropping_call_message(pane, &agent, &words, false, cx))
    }

    /// The windows that ask before they drop the words that the conversation has not sent are told what it holds now (`Workspace::voice_hold_unsent`): the one that has its Thread, which asks before the Thread
    /// or its tab is closed, and the first window of the app where that is another, which asks before the restart for an update. Said at every look, so it is what the conversation holds and no older.
    fn call_hold_unsent(&self, cx: &mut Context<Self>) {
        let Some((workspace, pane, agent)) = self.talk.seat.as_ref().map(|seat| (seat.workspace.clone(), seat.pane, seat.agent.clone())) else { return };
        let words = self.talk.turns.as_ref().and_then(Turns::unsent);
        workspace.update(cx, |workspace, _| workspace.voice_hold_unsent(Some(pane), &agent, words.as_deref()));
        let local = self.local();
        if local != workspace {
            local.update(cx, |local, _| local.voice_hold_unsent(None, &agent, words.as_deref()));
        }
    }

    /// The conversation is over, or is gone with its window: the windows are told it holds nothing (`call_hold_unsent`), whatever words it had were asked about or are the Thread's now.
    fn call_hold_nothing(&self, workspace: &Entity<Workspace>, cx: &mut Context<Self>) {
        workspace.update(cx, |workspace, _| workspace.voice_hold_unsent(None, "", None));
        let local = self.local();
        if local != *workspace {
            local.update(cx, |local, _| local.voice_hold_unsent(None, "", None));
        }
    }

    /// Whether a spoken conversation is going on with the Thread of `pane` on this Mac: work that its assistant hands out while one is on may have been asked for in speech, so it is shown to be
    /// pressed on, and the words of a conversation are never taken for the yes (`Workspace::hand_asked`).
    pub(super) fn call_is_on(&self, pane: PaneId) -> bool {
        self.talk.seat.as_ref().is_some_and(|seat| seat.pane == pane && seat.workspace == self.local())
    }

    /// The conversation as it stands, for a test.
    #[cfg(test)]
    pub(super) fn call_snapshot(&self) -> Option<Snapshot> {
        self.talk.turns.as_ref().and_then(|turns| turns.snapshot(self.call_clock()))
    }

    /// What the Thread was last given, for a test.
    #[cfg(test)]
    pub(super) fn call_panel_model(&self) -> Option<Model> {
        self.talk.seat.as_ref().and_then(|seat| seat.shown.clone())
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests;
