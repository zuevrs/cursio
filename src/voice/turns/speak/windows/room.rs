//! The thread that talks to the engine. Everything that asks the system anything is done here and nowhere else: the voices are listed here, the output is opened here, and every text is said, silenced
//! and asked about here, so the window that holds the voice never waits for the system. Commands come over a channel in the order that the window gave them, and how each text ended is put on the relay
//! that the window reads (`Speaker::poll`).
//!
//! The room says nothing that the window no longer wants: a text that the window let go of (stopped, replaced, or the voice was dropped) before the room began it never reaches the engine, and what the
//! engine tells later of a text that is not the one being said is nothing.
//!
//! The room does not say a text where the PC no longer plays. Windows may change the output it uses while the voice is open (a headset is plugged in, the headphones are pulled out, a screen with speakers goes
//! away), and an output that was made before keeps playing to the old place, or to none. So each text, and each beat while one is being said, first asks the output whether it has moved (`Output::moved`): a text that
//! was being said through it is silenced and told as cut, and the output is let go of here, on the thread that made it. The next text is said through a new output, which is given the voice and the pace that were
//! chosen for that text, so that what the person chose is what they hear again, and an output that cannot be made is told as that text's end and tried again for the next.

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
    /// Let the live stream finish, then release its cached SAPI token before reuse.
    retire_output: bool,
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
        retire_output: false,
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
            Command::Say { seq, text, language, prefs } => self.say(seq, &text, &language, &prefs),
            Command::Silence => {
                self.silence();
                // Only now is what was said not to be heard any more: the window waits for this before it opens a microphone.
                self.shared.silenced();
            }
            #[cfg(test)]
            Command::Settle(done) => self.settled.push(done),
        }
    }

    /// The voices are listed again and the output is opened, so that the first text does not wait for either. A voice that was dropped in the meantime opens nothing. An output that the PC no longer plays to is
    /// let go of first, so that what is opened is the one that it plays to now.
    fn prepare(&mut self) {
        if self.shared.closed() {
            return;
        }
        self.list();
        self.renew();
        if self.output.is_none() && !self.shared.closed() {
            self.output = self.engine.open().ok();
            // The first passage can already be waiting behind prepare. Reopening
            // transparently would send it to a device chosen after submission.
            let queued = self.shared.wanted();
            if self.output.as_mut().is_some_and(|output| output.moved()) {
                self.let_go_of_output();
                self.shared.cut_pending(queued);
            }
        }
    }

    /// An output that the PC has stopped playing to is let go of (`let_go_of_output`). One that it still plays to is left as it is.
    fn renew(&mut self) {
        if self.output.as_mut().is_some_and(|output| output.moved()) {
            self.let_go_of_output();
        }
    }

    /// The output is not where the PC plays any more: what is being said through it is silenced and told as cut, as the Mac's voice tells a text that the system stopped, and the output is let go of, here, on the
    /// thread that made it. The window is told only after the silence, so that it does not take the voice for quiet while it can still be heard. Nothing is said again in its place: the next text is
    /// said through a new output, and what the engine tells late of the old one is nobody's.
    fn let_go_of_output(&mut self) {
        self.retire_output = false;
        let live = self.live.take();
        if let Some(mut output) = self.output.take() {
            if live.is_some() {
                output.silence();
            }
            drop(output);
        }
        if let Some(live) = live {
            self.shared.relay.end(live.seq, Spoke::Cut);
        }
    }

    /// The voices that are installed, kept here and shown to the window. A list that cannot be had says that there is no voice, unless there was one before.
    fn list(&mut self) {
        match self.engine.voices() {
            Ok(voices) => {
                *locked(&self.shared.catalog) = Catalog::Listed(voices.clone());
                // The old ISpVoice can still hold an uninstalled token or the old default.
                if self.voices != voices {
                    self.retire_output = self.live.is_some();
                    if !self.retire_output {
                        self.output = None;
                    }
                }
                self.voices = voices;
            }
            Err(_) if self.voices.is_empty() => *locked(&self.shared.catalog) = Catalog::Unavailable,
            Err(_) => *locked(&self.shared.catalog) = Catalog::Listed(self.voices.clone()),
        }
    }

    fn say(&mut self, seq: usize, text: &str, language: &str, prefs: &Prefs) {
        if self.shared.closed() || !self.shared.wants(seq) {
            return;
        }
        // A prepare ahead of this command may have replaced the installed tokens.
        let voice = match self.voice_for(text, language, prefs) {
            Ok(voice) => voice,
            Err(no) => {
                self.silence();
                return self.refuse(seq, no);
            }
        };
        if self.shared.closed() || !self.shared.wants(seq) {
            return;
        }
        if self.retire_output {
            self.let_go_of_output();
        }
        // The output that was made for an earlier text may not be where the PC plays any more: this text is said where it does now, with the voice and the pace that were chosen for it.
        self.renew();
        if self.output.is_none() {
            match self.engine.open() {
                Ok(output) => self.output = Some(output),
                Err(fault) => return self.refuse(seq, fault.into()),
            }
            // Making an output takes a moment, in which the window may have let go of this text: it is not said, and the output that was made stays for the next.
            if self.shared.closed() || !self.shared.wants(seq) {
                return;
            }
        }
        let Some(output) = self.output.as_mut() else { return };
        // Opening can block across a device switch. Do not submit even
        // the first buffer to a handle that went stale during open.
        if output.moved() {
            self.let_go_of_output();
            self.shared.relay.end(seq, Spoke::Cut);
            return;
        }
        output.pace(prefs.pace);
        // Check again inside SAPI after token selection, immediately before Speak.
        let wanted = || !self.shared.closed() && self.shared.wants(seq);
        if !wanted() {
            return;
        }
        match output.say(voice.as_deref(), text, &wanted) {
            Ok(stream) if wanted() => self.live = Some(Live { seq, stream }),
            Ok(_) => {
                output.silence();
                self.live = None;
                self.renew();
            }
            Err(fault) => {
                // An output that failed is not trusted again: the next text makes a new one.
                self.output = None;
                self.live = None;
                let refresh = matches!(fault, super::engine::Fault::Unavailable) && wanted();
                self.refuse(seq, fault.into());
                if refresh {
                    self.list();
                }
            }
        }
    }

    /// Resolve against the latest worker catalog using the preferences captured by the window.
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
            // Release a failed purge before acknowledging silence to the window.
            self.renew();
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
        // What the output told is read first, so that a text that came to its end is told as that, whatever the PC did at that moment. Then, if the text that is still being said is said to a place that the
        // PC has left, it is stale and goes no further.
        if self.live.is_some() {
            self.renew();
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