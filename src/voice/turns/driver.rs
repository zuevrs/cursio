//! The conversation as a window drives it: the order of it (`Machine`), the two devices, and the tap that tells the reply from what the Thread is told.
//!
//! The window owns one `Turns` and does five things with it:
//!
//! 1. calls `start` when the person asks for a conversation with the agent of a Thread, and `end` when they are done;
//! 2. hands it the key (`key_down`, `key_up`), the person's other asks (`listen`, `cancel`, `interrupt`, `pause`, `resume`, `resend`, `discard`, and the
//!    message that they put together: `edit`, `edited`, `send`) and the facts of the world (`focus`, `sleep`, `mic_taken`), as they happen;
//! 3. calls `observe` with what the Thread is now, at every change of it and about once a second, and `thread_event` with each event of the Thread
//!    (`chat::Event`) as the Thread takes it;
//! 4. calls `tick` while `wants_ticks` says so (about every 100 ms): the devices are asked what happened and time goes on;
//! 5. does what a call gives back: when it returns a `Submission`, hands the words to the Thread through the way that is apart from the composer
//!    (the Thread's normal validation, its permission paths and its record of the message as a turn of the person), and says what became of
//!    it with `submitted`. It never answers a question of the agent with them or touches the draft, and it never queues the words or steers a turn
//!    with them unless the `Submission` says `Delivery::Queue` or `Delivery::Steer`, which only the person's own press of `queue` or `steer` asks for.
//!
//! `snapshot` is what to draw. Nothing in here draws, waits or blocks.

use super::barge::Sound;
use super::ids::{Binding, Call, TurnId};
use super::machine::{Effect, Input, Machine};
use super::ports::{MicEvent, Microphone, Mute, Routes, Speaker};
use super::route::{NoRoutes, SystemRoutes};
use super::reply::ReplyTap;
use super::state::{Config, Delivery, Look, Snapshot, Spoke, Submitted};
use crate::chat::Event;
use crate::speech::Access;
use std::time::Instant;

/// Words that a conversation hands to the Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Submission {
    /// The number of this message. The outcome and the reply are told by it, and a retry has another.
    pub turn: TurnId,
    pub text: String,
    /// Where it goes: a turn of its own, or (only where the person asked for it of words that were kept) beside the turn that is at work.
    pub delivery: Delivery,
}

/// Why a conversation was not begun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The Thread takes no typed words.
    NoText,
    /// The Thread is not the one that the conversation was asked for (the look says another binding).
    Target,
}

pub struct Turns {
    mic: Box<dyn Microphone>,
    speaker: Box<dyn Speaker>,
    routes: Box<dyn Routes>,
    tap: ReplyTap,
    machine: Option<Machine>,
    language: String,
    on_device: bool,
}

impl Turns {
    pub fn new(mic: Box<dyn Microphone>, speaker: Box<dyn Speaker>) -> Turns {
        Turns { mic, speaker, routes: Box::new(NoRoutes), tap: ReplyTap::new(), machine: None, language: String::new(), on_device: true }
    }

    /// A conversation by the system's own microphone and recognizer, and, where the build has one, its voice.
    pub fn system() -> Turns {
        Turns::new(Box::new(super::mic::SenseMic::system()), super::speak::system()).with_routes(Box::new(SystemRoutes))
    }

    /// The conversation is told where the voice goes by `routes`. Without it the route is not known, which is no claim either way (`Route::Unknown`).
    pub fn with_routes(mut self, routes: Box<dyn Routes>) -> Turns {
        self.routes = routes;
        self
    }

    /// The sound path now: where the voice goes, what the open capture says is done to its sound, and whether the microphone can be watched. It asks the system and
    /// opens nothing. What it comes to is `barge::decide`'s, and the conversation is not told it unless the person asked to cut in by speaking.
    pub fn sound(&mut self) -> Sound {
        Sound { route: self.routes.route(), processing: self.mic.processing(), watch: self.mic.can_watch() }
    }

    /// A conversation with no voice: replies are shown and not read.
    pub fn silent(mic: Box<dyn Microphone>) -> Turns {
        Turns::new(mic, Box::new(Mute))
    }

    /// Begins a conversation tied to `binding`, which `look` must say is what the Thread is now. One that is going is ended first: the new one has
    /// nothing of it.
    pub fn start(&mut self, binding: Binding, config: Config, look: Look, now: Instant) -> Result<Call, Refused> {
        if !look.facts.takes_text {
            return Err(Refused::NoText);
        }
        if look.binding.as_ref() != Some(&binding) {
            return Err(Refused::Target);
        }
        self.end(now);
        let call = Call::next();
        self.language = config.language.clone();
        self.on_device = config.on_device;
        let mut machine = Machine::new(call, binding, config, now);
        let _ = machine.step(Input::Look(look), now);
        self.machine = Some(machine);
        self.speaker.prepare();
        Ok(call)
    }

    /// Ends the conversation that is going, whatever it was doing: the microphone closes, the voice stops, the reply is no longer waited for.
    pub fn end(&mut self, now: Instant) {
        self.run([Input::End], now);
        self.tap.disarm();
        self.machine = None;
    }

    /// The window is closing or quitting.
    pub fn quit(&mut self, now: Instant) {
        self.run([Input::Quit], now);
        self.tap.disarm();
        self.machine = None;
    }

    pub fn active(&self) -> bool {
        self.machine.is_some()
    }

    pub fn call(&self) -> Option<Call> {
        self.machine.as_ref().map(Machine::call)
    }

    pub fn binding(&self) -> Option<&Binding> {
        self.machine.as_ref().map(Machine::binding)
    }

    pub fn snapshot(&self, now: Instant) -> Option<Snapshot> {
        self.machine.as_ref().map(|machine| machine.snapshot(now))
    }

    /// Callbacks that were let go of for naming what is not open (tests and logs).
    pub fn ignored(&self) -> u32 {
        self.machine.as_ref().map_or(0, Machine::ignored)
    }

    /// Whether `tick` has anything to do: time passes for the conversation, or a device may have something to say.
    pub fn wants_ticks(&self) -> bool {
        self.machine.as_ref().is_some_and(|machine| machine.wants_ticks() || self.mic.busy() || self.speaker.busy())
    }

    // The person.

    pub fn key_down(&mut self, repeat: bool, composing: bool, now: Instant) -> Option<Submission> {
        self.run([Input::KeyDown { repeat, composing }], now)
    }

    pub fn key_up(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::KeyUp], now)
    }

    pub fn listen(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Listen], now)
    }

    pub fn cancel(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Cancel], now)
    }

    /// Stops the voice. The agent is not touched.
    pub fn interrupt(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Interrupt], now)
    }

    pub fn mute(&mut self, on: bool, now: Instant) -> Option<Submission> {
        self.run([Input::Mute(on)], now)
    }

    pub fn hands_free(&mut self, on: bool, now: Instant) -> Option<Submission> {
        self.run([Input::HandsFree(on)], now)
    }

    pub fn pause(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Pause], now)
    }

    pub fn resume(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Resume], now)
    }

    /// Hands the words that were kept to the Thread again, as a message with a number of its own. Only for the person to ask.
    pub fn resend(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Resend], now)
    }

    pub fn discard(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Discard], now)
    }

    /// Hands the words that were kept for an agent at work to the Thread to wait behind its turn. Only for the person to ask, and only where `Snapshot::kept_ways` offered it.
    pub fn queue(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Queue], now)
    }

    /// Hands the words that were kept for an agent at work to the Thread to go into its turn. Only for the person to ask, and only where `Snapshot::kept_ways` offered it.
    pub fn steer(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Steer], now)
    }

    /// The person takes the message into their own hands: what is being said, waits to go or was kept is text that they can write in, and nothing goes until `send`.
    pub fn edit(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Edit], now)
    }

    /// What the field of the message holds now: its text, the caret in it (bytes) and whether letters of an input method are marked in it.
    pub fn edited(&mut self, text: &str, caret: usize, composing: bool, now: Instant) -> Option<Submission> {
        self.run([Input::Edited { text: text.to_string(), caret, composing }], now)
    }

    /// The person sends the message that they put together. Only for the person to ask.
    pub fn send(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Send], now)
    }

    // The world.

    /// The window is, or is not, the one in front in the app that is in front.
    pub fn focus(&mut self, active: bool, now: Instant) -> Option<Submission> {
        self.run([Input::Focus(active)], now)
    }

    pub fn sleep(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Sleep], now)
    }

    pub fn wake(&mut self, now: Instant) -> Option<Submission> {
        self.run([Input::Wake], now)
    }

    /// Ordinary dictation has the microphone, or has let go of it.
    pub fn mic_taken(&mut self, taken: bool, now: Instant) -> Option<Submission> {
        self.run([Input::MicTaken(taken)], now)
    }

    /// The microphone was taken away from an open capture or a watch (a device was unplugged, the input changed).
    pub fn mic_lost(&mut self, why: String, now: Instant) {
        let Some(capture) = self.machine.as_ref().and_then(|machine| machine.open_capture().or_else(|| machine.watching())) else { return };
        self.run([Input::MicLost { capture, why }], now);
    }

    // The Thread.

    /// The Thread was closed, or carried out of the window: the conversation is over, the microphone is let go of and the voice stops. What it was is kept to be shown
    /// until `end` is called, which puts the panel away.
    pub fn thread_closed(&mut self, now: Instant) -> Option<Submission> {
        let out = self.run([Input::ThreadClosed], now);
        self.tap.disarm();
        out
    }

    /// What the Thread is now. Said at every change of it, and about once a second.
    pub fn observe(&mut self, look: Look, now: Instant) -> Option<Submission> {
        self.run([Input::Look(look)], now)
    }

    /// One event of the Thread `thread`, as the Thread takes it. An event of another Thread is let go of.
    pub fn thread_event(&mut self, thread: u64, event: &Event, now: Instant) -> Option<Submission> {
        let Some(machine) = &self.machine else { return None };
        if machine.binding().thread != thread {
            return None;
        }
        let seen = self.tap.observe(event);
        self.run(seen.into_iter().map(Input::Saw), now)
    }

    /// What became of the words that a `Submission` carried.
    pub fn submitted(&mut self, turn: TurnId, outcome: Submitted, now: Instant) -> Option<Submission> {
        self.run([Input::Sent { turn, outcome }], now)
    }

    /// Asks the devices what happened and lets time go on.
    pub fn tick(&mut self, now: Instant) -> Option<Submission> {
        if self.machine.is_none() {
            return None;
        }
        let mut inputs: Vec<Input> = Vec::new();
        // The route comes first: a headset that was pulled out is known before what the microphone then heard of the voice.
        if self.machine.as_ref().is_some_and(Machine::wants_sound) {
            let sound = self.sound();
            inputs.push(Input::Sound(sound));
        }
        for event in self.mic.poll() {
            inputs.push(match event {
                MicEvent::Heard(capture, heard) => Input::Heard { capture, heard },
                MicEvent::Access(answer) => Input::Access(answer),
            });
        }
        for (speech, how) in self.speaker.poll() {
            inputs.push(Input::Spoke { speech, how });
        }
        inputs.push(Input::Tick);
        self.run(inputs, now)
    }

    /// Feeds inputs to the conversation and does what it asks for, which may ask for more inputs (a microphone that cannot be opened). The one
    /// message that may come out of it is returned: a conversation never has two at once.
    fn run(&mut self, inputs: impl IntoIterator<Item = Input>, now: Instant) -> Option<Submission> {
        let mut queue: std::collections::VecDeque<Input> = inputs.into_iter().collect();
        let mut out = None;
        // The voice could not be begun: the microphone is not opened to listen for a person over a voice that is not said.
        let mut voiceless = false;
        while let Some(input) = queue.pop_front() {
            let Some(machine) = self.machine.as_mut() else { break };
            for effect in machine.step(input, now) {
                match effect {
                    Effect::Open { id } => match self.mic.access() {
                        Access::Ready => {
                            if let Err(why) = self.mic.open(id, &self.language, self.on_device) {
                                queue.push_back(Input::OpenFailed { capture: id, why });
                            }
                        }
                        Access::Undecided => {
                            self.mic.ask();
                            queue.push_back(Input::AccessAsked { capture: id });
                        }
                        Access::Refused(why) => queue.push_back(Input::OpenFailed { capture: id, why }),
                    },
                    Effect::Stop(id) => self.mic.stop(id),
                    Effect::Cancel(id) => self.mic.cancel(id),
                    Effect::Submit { turn, text } => {
                        // Armed before the words leave, so that nothing the Thread says of them can come first.
                        self.tap.arm(turn, &text);
                        out = Some(Submission { turn, text, delivery: Delivery::Turn });
                    }
                    Effect::HandOver { turn, text, delivery, tracked } => {
                        // The reply of a message that is waited for already stays the one that is: words handed over beside its turn do not take the tap from it.
                        if tracked {
                            self.tap.arm(turn, &text);
                        }
                        out = Some(Submission { turn, text, delivery });
                    }
                    Effect::Speak { id, text } => {
                        voiceless = false;
                        if let Err(why) = self.speaker.speak(id, &text, &self.language) {
                            voiceless = true;
                            queue.push_back(Input::Spoke { speech: id, how: Spoke::Failed(why) });
                        }
                    }
                    Effect::Silence(id) => self.speaker.stop(id),
                    Effect::Disarm => self.tap.disarm(),
                    // A watch never asks the person: the question is for a talk that they began. Where the system was not asked yet, or said no, there is no watch.
                    Effect::Watch { .. } if voiceless => {}
                    Effect::Watch { id } => match self.mic.access() {
                        Access::Ready => {
                            if let Err(why) = self.mic.watch(id) {
                                queue.push_back(Input::OpenFailed { capture: id, why });
                            }
                        }
                        Access::Undecided => queue.push_back(Input::OpenFailed { capture: id, why: String::new() }),
                        Access::Refused(why) => queue.push_back(Input::OpenFailed { capture: id, why }),
                    },
                    Effect::Unwatch(id) => self.mic.unwatch(id),
                    Effect::Adopt { watch, id, preroll } => {
                        if let Err(why) = self.mic.adopt(watch, id, preroll) {
                            queue.push_back(Input::OpenFailed { capture: id, why });
                        }
                    }
                }
            }
        }
        out
    }
}

impl Drop for Turns {
    /// A conversation that is dropped lets go of the microphone and the voice.
    fn drop(&mut self) {
        let _ = self.run([Input::Quit], Instant::now());
    }
}
