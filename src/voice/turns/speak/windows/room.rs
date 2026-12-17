//! The thread that talks to the engine. Everything that asks the system anything is done here and nowhere else: the voices are listed here, the output is opened here, and every text is said, silenced
//! and asked about here, so the window that holds the voice never waits for the system. Commands come over a channel in the order that the window gave them, and how each text ended is put on the relay
//! that the window reads (`Speaker::poll`).
//!
//! The room says nothing that the window no longer wants: a text that the window let go of (stopped, replaced, or the voice was dropped) before the room began it never reaches the engine, and what the
//! engine tells later of a text that is not the one being said is nothing.

use super::super::{Choice, Prefs, Voice, choose_for, locked};
use super::engine::{Ended, Engine, Output, Stream};
use super::{Catalog, Command, Shared};
use crate::voice::turns::{NoVoice, Spoke};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

/// How often the engine is asked how its texts ended, for as long as one is being said.
const TICK: Duration = Duration::from_millis(40);

/// The text that the engine is saying.
struct Live {
    seq: usize,
    stream: Stream,
}

struct Room {
    shared: Arc<Shared>,
    engine: Arc<dyn Engine>,
    output: Option<Box<dyn Output>>,
    voices: Vec<Voice>,
    live: Option<Live>,
    /// Who asked to be told that everything before it was done (tests only).
    #[cfg(test)]
    settled: Vec<std::sync::mpsc::Sender<()>>,
}

/// Runs the room on this thread until the window lets go of the voice. A panic of the engine ends the text that the window was waiting for, as a failure, and no more: the next command makes a room again.
pub(super) fn run(shared: Arc<Shared>, engine: Arc<dyn Engine>, commands: Receiver<Command>) {
    let kept = Arc::clone(&shared);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || keep(kept, engine, commands)));
    if outcome.is_err() {
        shared.relay.end(shared.wanted(), Spoke::Failed(NoVoice::Failed(String::new())));
        // A room that is gone silences nothing more: what it was asked to silence is not still on its way.
        shared.nothing_to_silence();
    }
}

fn keep(shared: Arc<Shared>, engine: Arc<dyn Engine>, commands: Receiver<Command>) {
    let mut room = Room {
        shared,
        engine,
        output: None,
        voices: Vec::new(),
        live: None,
        #[cfg(test)]
        settled: Vec::new(),
    };
    while !room.shared.closed() {
        // While a text is being said the engine is asked how it is going, so a command is waited for only until the next time to ask.
        let first = if room.live.is_some() {
            match commands.recv_timeout(TICK) {
                Ok(command) => Some(command),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match commands.recv() {
                Ok(command) => Some(command),
                Err(_) => break,
            }
        };
        // Everything that is already waiting is handled before the engine is asked anything, so that a text that was let go of in that time is not said.
        for command in first.into_iter().chain(commands.try_iter()) {
            room.handle(command);
        }
        room.pump();
        #[cfg(test)]
        room.settle();
    }
    room.end();
}

impl Room {
    fn handle(&mut self, command: Command) {
        match command {
            Command::Prepare => self.prepare(),
            Command::Say { seq, text, language, choice, prefs } => self.say(seq, &text, &language, choice, &prefs),
            Command::Silence => {
                self.silence();
                // Only now is what was said not to be heard any more: the window waits for this before it opens a microphone.
                self.shared.silenced();
            }
            #[cfg(test)]
            Command::Settle(done) => self.settled.push(done),
        }
    }

    /// The voices are listed again and the output is opened, so that the first text does not wait for either. A voice that was dropped in the meantime opens nothing.
    fn prepare(&mut self) {
        if self.shared.closed() {
            return;
        }
        self.list();
        if self.output.is_none() && !self.shared.closed() {
            self.output = self.engine.open().ok();
        }
    }

    /// The voices that are installed, kept here and shown to the window. A list that cannot be had says that there is no voice, unless there was one before.
    fn list(&mut self) {
        match self.engine.voices() {
            Ok(voices) => {
                *locked(&self.shared.catalog) = Catalog::Listed(voices.clone());
                self.voices = voices;
            }
            Err(_) if self.voices.is_empty() => *locked(&self.shared.catalog) = Catalog::Unavailable,
            Err(_) => {}
        }
    }

    fn say(&mut self, seq: usize, text: &str, language: &str, choice: Option<Choice>, prefs: &Prefs) {
        if self.shared.closed() || !self.shared.wants(seq) {
            return;
        }
        let voice = match choice {
            Some(Choice::System) => None,
            Some(Choice::Voice { id }) => Some(id),
            None => match self.voice_for(text, language, prefs) {
                Ok(voice) => voice,
                Err(no) => return self.refuse(seq, no),
            },
        };
        if self.output.is_none() {
            match self.engine.open() {
                Ok(output) => self.output = Some(output),
                Err(fault) => return self.refuse(seq, fault.into()),
            }
        }
        let Some(output) = self.output.as_mut() else { return };
        output.pace(prefs.pace);
        match output.say(voice.as_deref(), text) {
            Ok(stream) => self.live = Some(Live { seq, stream }),
            Err(fault) => {
                // An output that failed is not trusted again: the next text makes a new one.
                self.output = None;
                self.live = None;
                self.refuse(seq, fault.into());
            }
        }
    }

    /// The voice for a text that the window could not choose for, because it did not yet know the voices.
    fn voice_for(&mut self, text: &str, language: &str, prefs: &Prefs) -> Result<Option<String>, NoVoice> {
        if self.voices.is_empty() {
            self.list();
        }
        Ok(match choose_for(prefs, text, language, &self.voices)? {
            Choice::System => None,
            Choice::Voice { id } => Some(id),
        })
    }

    /// What was asked for cannot be said: the window is told that it failed, and nothing was said.
    fn refuse(&self, seq: usize, no: NoVoice) {
        self.shared.relay.end(seq, Spoke::Failed(no));
    }

    fn silence(&mut self) {
        if self.live.take().is_some()
            && let Some(output) = self.output.as_mut()
        {
            output.silence();
        }
    }

    /// Takes what the engine says of how its texts ended. Only the end of the text that is being said counts: what it says of one that was silenced or replaced is an old word.
    fn pump(&mut self) {
        let Some(output) = self.output.as_mut() else { return };
        for (stream, how) in output.ended() {
            let Some(seq) = self.live.as_ref().filter(|live| live.stream == stream).map(|live| live.seq) else { continue };
            self.live = None;
            match how {
                Ended::Finished => self.shared.relay.end(seq, Spoke::Finished),
                Ended::Failed(fault) => {
                    self.output = None;
                    self.refuse(seq, fault.into());
                }
            }
            // After a failure the output is gone, and with it the rest of what it had to tell.
            if self.output.is_none() {
                break;
            }
        }
    }

    /// The window let go of the voice: what is being said is silenced, and the engine is let go of here, on the thread that made it.
    fn end(mut self) {
        self.silence();
    }

    #[cfg(test)]
    fn settle(&mut self) {
        for done in self.settled.drain(..) {
            let _ = done.send(());
        }
    }
}