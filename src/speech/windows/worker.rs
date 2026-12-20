//! The thread of one capture. Everything that can take time or wait on the system happens on it and nowhere else: reading what the PC can do, deciding the way, opening the microphone and the
//! recognizer, listening to the recognizer, and closing. The window's thread only sends it a word (`stop`, `abort`) and reads what it told (`try_recv`); neither waits.
//!
//! The thread has a bounded life: it ends when the capture says its last word, when its microphone went from under it, when it is told to abort, when nobody is left to tell (the handle was
//! dropped: the same as an abort), and at the latest when the capture's whole time (`Limits::whole`) is out. What it opened is dropped on its way out by whichever of these it is.
//!
//! A word to stop is the ask for the last words, and the recognizer is not asked at once: the microphone stays open for the tail of the talk (`Capture::last_words_due`), which is where the end
//! of a word that was still being said is taken. A word to abort that comes in that time ends it, and the recognizer is never asked.

use super::capture::{Capture, Limits};
use super::facts::{Missing, Policy, decide};
use super::provider::Provider;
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
    /// The language, where one was asked for: none is Windows' own.
    pub language: Option<Tag>,
    pub policy: Policy,
    /// The capture goes on a talk whose last words the capture before it said by itself, with the key still down. Where there is no microphone for it, it is the microphone that went from under that
    /// talk, and it is told as that (`Told::Lost`), and not as one that was never there: a person who talked into it a moment ago has not found a PC without one.
    pub continues: bool,
}

/// What a capture tells the window's thread, in the order that it happened.
pub enum Told {
    /// What the recognizer heard, or said last.
    Heard(Heard),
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
    heard: Receiver<Told>,
}

impl Worker {
    /// Starts the thread of capture `id`. Nothing is opened here: the thread decides the way first, and opens nothing that the decision does not allow.
    pub fn spawn(provider: Arc<dyn Provider>, id: u64, ask: Ask, limits: Limits) -> Result<Worker, String> {
        let (commands, command_rx) = channel();
        let (out, heard) = channel();
        std::thread::Builder::new()
            .name("speech-windows".to_string())
            .spawn(move || run(provider.as_ref(), id, &ask, limits, &command_rx, &out))
            .map_err(|error| tr_f!("The microphone would not open: {why}", why = crate::io_words::why(&error)))?;
        Ok(Worker { commands, heard })
    }

    /// Asks for the last words. A capture that is gone is no matter.
    pub fn stop(&self) {
        let _ = self.commands.send(Command::Stop);
    }

    /// Closes the capture at once and drops what it would say.
    pub fn abort(self) {
        let _ = self.commands.send(Command::Abort);
    }

    pub fn try_recv(&self) -> Result<Told, TryRecvError> {
        self.heard.try_recv()
    }
}

fn run(provider: &dyn Provider, id: u64, ask: &Ask, limits: Limits, commands: &Receiver<Command>, out: &Sender<Told>) {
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
    let mut recognizer = match provider.open(id, &way) {
        Ok(recognizer) => recognizer,
        Err(trouble) => {
            let _ = out.send(unable(ask.continues, &trouble, trouble.say()));
            return;
        }
    };
    let mut capture = Capture::new(id, limits, Instant::now());
    if stopped_early {
        capture.finishing(Instant::now());
    }
    let mut events = Vec::new();
    loop {
        match commands.recv_timeout(TICK) {
            Ok(Command::Stop) => {
                capture.finishing(Instant::now());
            }
            Ok(Command::Abort) | Err(RecvTimeoutError::Disconnected) => {
                recognizer.abort();
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        recognizer.poll(&mut events);
        let now = Instant::now();
        for heard in capture.step(now, std::mem::take(&mut events)) {
            if out.send(Told::Heard(heard)).is_err() {
                // Nobody is left to hear it.
                recognizer.abort();
                return;
            }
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
