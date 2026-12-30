//! The thread of one capture. Everything that can take time or wait on the system happens on it and nowhere else: reading what the PC can do, deciding the way, opening the microphone and the
//! recognizer, listening to the recognizer, and closing. The window's thread only sends it a word (`stop`, `abort`) and reads what it told (`try_recv`); neither waits.
//!
//! The thread has a bounded life: it ends when the capture says its last word, when its microphone went from under it, when it is told to abort, when nobody is left to tell (the handle was
//! dropped: the same as an abort), and at the latest when the capture's whole time (`Limits::whole`) is out. What it opened is dropped on its way out by whichever of these it is.
//!
//! A recognizer that ends by itself with words said (the key of the talk may still be down, and the conversation goes on with nothing to listen to) is closed with its input at once, and the
//! thread keeps the meter of the microphone alone (`watch`), so that an input that is lost before the talk is let go of is still told, once, as the loss that it is. It listens to no sound and
//! asks the PC for nothing, and ends with the first of the same ends as above, or when it is asked to stop.
//!
//! A word to stop is the ask for the last words, and the recognizer is not asked at once: the microphone stays open for the tail of the talk (`Capture::last_words_due`), which is where the end
//! of a word that was still being said is taken. A word to abort that comes in that time ends it, and the recognizer is never asked.

use super::capture::{Capture, Limits};
use super::facts::{Missing, Policy, decide};
use super::provider::{Event, Gauge, Provider, Reading, Stamped, pcm::{Input, Pcm}};
use super::tag::Tag;
use super::trouble::Trouble;
use crate::speech::Heard;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

/// How long the thread waits for a word of the window between two looks at the recognizer.
const TICK: Duration = Duration::from_millis(20);

enum Command {
    Stop,
    Abort,
}

/// What a capture is asked to listen to and under what rules.
pub struct Ask {
    /// An already running input, transferred from a playback watch.
    pub input: Option<Input>,
    /// The language, where one was asked for: none is Windows' own.
    pub language: Option<Tag>,
    pub policy: Policy,
    /// The capture goes on a talk whose last words the capture before it said by itself, with the key still down. Where there is no microphone for it, it is the microphone that went from under that
    /// talk, and it is told as that (`Told::Lost`), and not as one that was never there: a person who talked into it a moment ago has not found a PC without one.
    pub continues: bool,
    /// The capture goes on watching the microphone after its recognizer ended by itself with words said (`Told::Ended`), and not at once over: the conversation may not have let go of the talk (the
    /// key may be down), and a microphone that goes then is its loss to tell. Where it is not asked, a recognizer that ends by itself is the last that is told.
    pub watches: bool,
}

/// What a capture tells the window's thread, in the order that it happened.
pub enum Told {
    /// What the recognizer heard, or said last.
    Heard(Heard),
    /// The recognizer ended by itself with these words said in full, and nothing was asked of it: they are the last words of the talk, told once, as `Said` is. The recognizer and its input are closed;
    /// only the meter of the microphone is kept, and the capture goes on being told of nothing but that microphone going (`Lost`), until it is let go of, asked to stop, or out of its whole time
    /// (`Limits::whole`), when its channel closes with nothing more.
    Ended(String),
    /// The microphone went away from under a talk that was still listened to. It is the last thing that the capture tells: nothing is told after it, and the recognizer is let go of with it. `said`
    /// is what the talk had said in full before it went, to be told as the last words of the talk and before the loss, once: what was in progress is not in it.
    Lost { said: Option<String>, why: String },
}

/// What a capture that could not begin tells. One that goes on a talk (`Ask::continues`) finds the microphone gone where it finds none: that is the loss, and not a failure of its own.
fn unable(continues: bool, trouble: &Trouble, why: String) -> Told {
    if continues && *trouble == Trouble::NoDevice {
        Told::Lost { said: None, why: Trouble::DeviceLost.say() }
    } else {
        Told::Heard(Heard::Failed(why))
    }
}

/// The window's end of a capture's thread.
pub struct Worker {
    commands: Sender<Command>,
    pcm: Option<Arc<Pcm>>,
    heard: Receiver<Told>,
}

impl Worker {
    /// Starts the thread of capture `id`. Nothing is opened here: the thread decides the way first, and opens nothing that the decision does not allow.
    pub fn spawn(provider: Arc<dyn Provider>, id: u64, ask: Ask, limits: Limits) -> Result<Worker, String> {
        Self::spawn_for(provider, id, ask, limits, None)
    }

    pub(super) fn spawn_for(provider: Arc<dyn Provider>, id: u64, ask: Ask, limits: Limits,
        call: Option<&Arc<super::provider::pcm::Call>>) -> Result<Worker, String> {
        // Resolve before queuing work. Never follow a changed default after
        // waiting for language enumeration or a previous stream to close.
        let pending = if ask.input.is_none() && provider.native_input() {
            Some(Pcm::for_call(provider.as_ref(), false, call)?)
        } else { None };
        let pcm = ask.input.as_ref().map(|input| input.0.clone()).or_else(|| pending.clone());
        let (commands, command_rx) = channel();
        let (out, heard) = channel();
        std::thread::Builder::new()
            .name("speech-windows".to_string())
            .spawn(move || run(provider, id, ask, pending, limits, &command_rx, &out))
            .map_err(|error| tr_f!("The microphone would not open: {why}", why = crate::io_words::why(&error)))?;
        Ok(Worker { commands, heard, pcm })
    }

    /// Asks for the last words. A capture that is gone is no matter.
    pub fn stop(&self) {
        let _ = self.commands.send(Command::Stop);
    }

    /// Closes the capture at once and drops what it would say.
    pub fn abort(self) {
        // SAPI may be waiting in Read even while the recognizer is starting.
        if let Some(pcm) = self.pcm { pcm.discard(); }
        let _ = self.commands.send(Command::Abort);
    }

    pub fn try_recv(&self) -> Result<Told, TryRecvError> {
        self.heard.try_recv()
    }
}

fn run(provider: Arc<dyn Provider>, id: u64, mut ask: Ask, pending: Option<Arc<Pcm>>, limits: Limits, commands: &Receiver<Command>, out: &Sender<Told>) {
    // What the PC can do and what was allowed decide the way before anything is opened: a way that is not allowed is not tried, and a failure is told without a microphone having been touched.
    let facts = provider.facts();
    let way = match decide(&facts, ask.language.as_ref(), &ask.policy) {
        Ok(way) => way,
        Err(missing) => {
            let told = match &missing {
                Missing::Microphone(trouble) => unable(ask.continues, trouble, missing.say()),
                _ => Told::Heard(Heard::Failed(missing.say())),
            };
            let _ = out.send(told);
            return;
        }
    };
    // A word that came while the PC was read: an abort ends it here, and a request for the last words is kept for when there is a recognizer to ask.
    let mut stopped_early = false;
    loop {
        match commands.try_recv() {
            Ok(Command::Abort) | Err(TryRecvError::Disconnected) => return,
            Ok(Command::Stop) => stopped_early = true,
            Err(TryRecvError::Empty) => break,
        }
    }
    if let Some(pcm) = &pending && matches!(way, super::facts::Way::OnThisPc { .. }) {
        let started = pcm.adopt(Duration::ZERO).map_err(|why| why.say())
            .and_then(|()| Input::produce(provider.clone(), pcm.clone(), ask.language.clone()));
        match started {
            Ok(input) => ask.input = Some(input),
            Err(why) => {
                let _ = out.send(Told::Heard(Heard::Failed(why)));
                return;
            }
        }
    }
    let opened = match (&ask.input, pending.as_deref()) {
        (Some(input), _) => provider.open_pcm(id, &way, input.0.clone()),
        (None, Some(pcm)) => provider.open_online(id, &way, pcm),
        (None, None) => provider.open(id, &way),
    };
    let mut recognizer = match opened {
        Ok(recognizer) => recognizer,
        Err(trouble) => {
            let _ = out.send(unable(ask.continues, &trouble, trouble.say()));
            return;
        }
    };
    let began = Instant::now();
    let whole = limits.whole;
    let mut capture = Capture::new(id, limits, began);
    if stopped_early {
        capture.finishing(Instant::now());
    }
    // Whether the talk was asked to end: a recognizer that ends then ends as it was asked to, and one that ends by itself is another thing.
    let mut asked = stopped_early;
    let mut events = Vec::new();
    loop {
        match commands.recv_timeout(TICK) {
            Ok(Command::Stop) => {
                asked = true;
                capture.finishing(Instant::now());
            }
            Ok(Command::Abort) | Err(RecvTimeoutError::Disconnected) => {
                recognizer.abort();
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        recognizer.poll(&mut events);
        // A producer error can wake SAPI with EOF. Check after polling so a
        // device loss always takes precedence over that apparent success.
        if let Some(input) = &ask.input {
            match input.0.levels() {
                Ok(levels) => events.extend(levels.into_iter().map(|level| Stamped { capture: id, event: Event::Level(level) })),
                Err(why) => events.insert(0, Stamped { capture: id, event: Event::Trouble(why) }),
            }
        }
        let now = Instant::now();
        // The microphone may go in the very look where the recognizer ends: the capture is over at its end and lets the loss go, and the meter that said it is taken by that look.
        let goes = events.iter().any(|stamped| stamped.capture == id && stamped.event == Event::Trouble(Trouble::DeviceLost));
        let heard = capture.step(now, std::mem::take(&mut events));
        // A recognizer that ended by itself with words said, and was not asked to: its words are told once below, after it is closed, and what is kept of it is its meter.
        let by_itself = if ask.watches && !asked && capture.is_done() {
            heard.iter().find_map(|heard| match heard {
                Heard::Said(said) if !said.is_empty() => Some(said.clone()),
                _ => None,
            })
        } else {
            None
        };
        for heard in heard {
            if by_itself.is_some() && matches!(heard, Heard::Said(_)) {
                continue;
            }
            if out.send(Told::Heard(heard)).is_err() {
                // Nobody is left to hear it.
                recognizer.abort();
                return;
            }
        }
        if let Some(said) = by_itself {
            // The microphone went in the look where the recognizer ended: its words and its loss are told together, as when it goes with words said, and there is no meter left to watch.
            if goes {
                let _ = out.send(Told::Lost { said: Some(said), why: Trouble::DeviceLost.say() });
                recognizer.abort();
                return;
            }
            // Its input and its recognition are closed here, and the meter is what goes on; with none, there is nothing to watch and the talk is over with its words, as it was.
            let Some(gauge) = recognizer.into_watch() else {
                let _ = out.send(Told::Heard(Heard::Said(said)));
                return;
            };
            if out.send(Told::Ended(said)).is_ok() {
                watch(gauge.as_ref(), began + whole, commands, out);
            }
            return;
        }
        // What the recognizer said before the microphone went is told first, and then that it went, once. The stream is closed with the loss, and is not left to the recognizer to find out. What was
        // final is told with the loss, as the last words of the talk, and what was in progress is not told at all.
        if let Some(why) = capture.take_lost() {
            let _ = out.send(Told::Lost { said: capture.take_said_before_loss(), why });
            recognizer.abort();
            return;
        }
        if capture.is_done() {
            recognizer.abort();
            return;
        }
        // The tail of a talk that was asked to end is over: the recognizer is asked for its last words, and what it says at once is taken in at the next look.
        if capture.last_words_due(now) {
            recognizer.finish();
        }
    }
}

/// What is left of a talk whose recognizer ended by itself: the meter of its microphone, looked at at every tick until `until`. Nothing is listened to, and nothing is asked of the PC. The one thing
/// that can still happen to the talk before the conversation lets go of it is that its microphone goes, and that is told once, as the loss that it is and with no words (they were told as the last
/// words of the talk). A meter that cannot be read says nothing, as it does while a talk is listened to. A word to stop or to abort, a handle that is dropped, and `until` end it, with nothing told.
fn watch(gauge: &dyn Gauge, until: Instant, commands: &Receiver<Command>, out: &Sender<Told>) {
    loop {
        match commands.recv_timeout(TICK) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Command::Stop | Command::Abort) | Err(RecvTimeoutError::Disconnected) => return,
        }
        if gauge.read() == Reading::Lost {
            let _ = out.send(Told::Lost { said: None, why: Trouble::DeviceLost.say() });
            return;
        }
        if Instant::now() >= until {
            return;
        }
    }
}
