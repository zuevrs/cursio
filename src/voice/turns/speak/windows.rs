//! The voices of Windows reading a reply aloud: SAPI, the speech engine that every Windows has, with the voices that are installed on it. The text is spoken here and goes nowhere: no voice is fetched,
//! no service is asked, no microphone is opened, and where no installed voice speaks the language of a reply it is shown and not read (`NoVoice`), never sent to a voice that does not.
//!
//! The system is asked from one thread of its own (`room`): the voices are listed there, the output is opened there, and every text is said, silenced and asked about there, so the window never waits
//! for it. What the window holds (`WindowsVoice`) only puts a command on that thread's queue and reads what the thread leaves in `Shared`: which voices there are, and how each text ended (on the same
//! `Relay` that the Mac's voice tells its ends through, so that a late word about a text that was stopped is told from the one being said). The engine is two small traits (`Engine`, `Output`), so
//! that all of it is tried on a stand-in that makes no sound; `sapi` is the system's own and the one part that the stand-in does not reach.

mod catalog;
mod engine;
mod room;
#[cfg(windows)]
mod sapi;
#[cfg(windows)]
pub(super) use sapi::watch_output;
#[cfg(test)]
mod tests;
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use tests::WindowsStandIn;

use super::{Prefs, Relay, Voice, choose_for, locked, preferences};
use crate::voice::turns::{NoVoice, Speaker, SpeechId, Spoke};
use engine::Engine;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, SendError, Sender};
use std::sync::{Arc, Mutex};

/// What the window knows of the voices that are installed.
#[derive(Default)]
enum Catalog {
    /// The room has not said yet: the room chooses a voice for the first text itself.
    #[default]
    Unknown,
    Listed(Vec<Voice>),
    /// A new reading can use languages installed since the last one.
    /// Keep the previous list to reject unsupported replacements immediately.
    Refreshing(Vec<Voice>),
    /// There is no engine on this PC, or it lists no voice that can be told apart by language.
    Unavailable,
}

/// What the room is asked to do.
enum Command {
    /// A reading is about to begin: the voices are listed again and the output is opened.
    Prepare,
    /// Capture window preferences here. The room resolves them after earlier catalog refreshes.
    Say { seq: usize, text: String, language: String, prefs: Prefs },
    /// Silence what is being said.
    Silence,
    /// Tell the sender when everything before this has been handled and the engine was asked how its texts ended (tests only).
    #[cfg(test)]
    Settle(Sender<()>),
}

/// What the window and the room share. Nothing in it waits for the system.
#[derive(Default)]
struct Shared {
    relay: Relay,
    catalog: Mutex<Catalog>,
    /// The number of the text that the window wants said now, 0 where it wants none: the room says no text but this one.
    wanted: AtomicUsize,
    /// The window let go of the voice.
    closed: AtomicBool,
    /// How many silences the window asked for that the room has not yet done: until the room has, what was being said may still be heard, whatever the window wants.
    silencing: AtomicUsize,
}

impl Shared {
    /// A silence is asked of the room.
    fn silence_asked(&self) {
        self.silencing.fetch_add(1, Ordering::SeqCst);
    }

    /// The room did a silence that was asked of it, or it is known that none will be done.
    fn silenced(&self) {
        // One less, and never below none (a silence that was never counted is no debt): a loop of the plain exchange, which every toolchain has under the same name.
        let mut held = self.silencing.load(Ordering::SeqCst);
        while held > 0 {
            match self.silencing.compare_exchange(held, held - 1, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => break,
                Err(now) => held = now,
            }
        }
    }

    /// No silence that was asked is still to be done.
    fn nothing_to_silence(&self) {
        self.silencing.store(0, Ordering::SeqCst);
    }

    /// Whether a silence that was asked for is still on its way.
    fn is_silencing(&self) -> bool {
        self.silencing.load(Ordering::SeqCst) > 0
    }

    fn want(&self, seq: usize) {
        self.wanted.store(seq, Ordering::SeqCst);
    }

    fn wanted(&self) -> usize {
        self.wanted.load(Ordering::SeqCst)
    }

    fn cut_pending(&self, seq: usize) {
        if seq != 0 && self.wanted.compare_exchange(seq, 0, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
            self.relay.end(seq, Spoke::Cut);
        }
    }

    fn wants(&self, seq: usize) -> bool {
        self.wanted() == seq
    }

    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }

    fn closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }
}

/// The voice of a Windows PC. It is used from the thread that draws the window, and makes no call of the system there.
pub struct WindowsVoice {
    engine: Arc<dyn Engine>,
    shared: Arc<Shared>,
    /// The room's queue, once the room has been started: it is started by the first thing that needs it.
    room: Option<Sender<Command>>,
    /// The number of the last text that was asked for. They are counted from 1, so that none is the 0 of `Shared::wanted`.
    asked: usize,
}

impl WindowsVoice {
    /// A voice over `engine`.
    fn new(engine: Arc<dyn Engine>) -> WindowsVoice {
        WindowsVoice { engine, shared: Arc::new(Shared::default()), room: None, asked: 0 }
    }

    /// The voice of this PC: SAPI.
    #[cfg(windows)]
    pub fn system() -> WindowsVoice {
        WindowsVoice::new(Arc::new(sapi::Sapi))
    }

    /// The voices that this PC has installed, as SAPI lists them, with none made for fun (none is: SAPI has no such voices). It makes a call of the system that takes a moment, so it is for a
    /// thread that is not the window's (`Settings` asks from one).
    #[cfg(windows)]
    pub fn installed() -> Vec<Voice> {
        sapi::Sapi.voices().unwrap_or_default()
    }

    /// Starts the room's thread. The thread owns the engine's output and ends when the voice is dropped.
    fn start(&self) -> Result<Sender<Command>, NoVoice> {
        let (commands, inbox) = mpsc::channel();
        let shared = Arc::clone(&self.shared);
        let engine = Arc::clone(&self.engine);
        std::thread::Builder::new().name(String::from("voice")).spawn(move || room::run(shared, engine, inbox)).map_err(|error| NoVoice::Failed(crate::io_words::why(&error)))?;
        Ok(commands)
    }

    /// Puts `command` on the room's queue. A room whose thread ended (the engine panicked in it) is made again, once.
    fn send(&mut self, mut command: Command) -> Result<(), NoVoice> {
        for _ in 0..2 {
            let room = match self.room.take() {
                Some(room) => room,
                None => self.start()?,
            };
            match room.send(command) {
                Ok(()) => {
                    self.room = Some(room);
                    return Ok(());
                }
                Err(SendError(back)) => command = back,
            }
        }
        Err(NoVoice::Failed(String::new()))
    }

    /// The voice for a text, where the voices are known and with what the person chose: none where there is none that speaks it.
    fn check(&self, prefs: &Prefs, text: &str, language: &str) -> Result<(), NoVoice> {
        match &*locked(&self.shared.catalog) {
            Catalog::Unknown => Ok(()),
            Catalog::Unavailable => Err(NoVoice::Unavailable),
            Catalog::Refreshing(_) if self.shared.relay.is_quiet() => Ok(()),
            Catalog::Listed(voices) | Catalog::Refreshing(voices) => choose_for(prefs, text, language, voices).map(|_| ()),
        }
    }

    /// What is being said is let go of: nothing that the engine tells of it from now on is told on.
    fn let_go(&self) {
        self.shared.relay.forget();
        self.shared.want(0);
    }

    /// What is being said, or waits to be, is let go of and silenced.
    fn cut(&mut self) {
        self.let_go();
        // The room silences on its own thread and takes a moment to: until it has, what was said may still be heard (`audible`).
        self.shared.silence_asked();
        if self.send(Command::Silence).is_err() {
            self.shared.silenced();
        }
    }

    /// A handle that a test waits on (`tests::Probe::settle`) for the room to have handled all that was asked.
    #[cfg(test)]
    fn probe(&mut self) -> tests::Probe {
        let room = match self.room.clone() {
            Some(room) => room,
            None => {
                let room = self.start().expect("the room starts");
                self.room = Some(room.clone());
                room
            }
        };
        tests::Probe::of(room)
    }
}

impl Speaker for WindowsVoice {
    fn prepare(&mut self) {
        // A reinstalled selection may still be missing from the window catalog.
        // Let the queued prepare refresh it before the worker resolves the token.
        let prefs = preferences();
        {
            let mut catalog = locked(&self.shared.catalog);
            if prefs.anywhere || !prefs.voice.is_empty() || matches!(*catalog, Catalog::Unavailable) || matches!(&*catalog, Catalog::Listed(voices) if voices.is_empty()) {
                *catalog = Catalog::Unknown;
            } else if let Catalog::Listed(voices) = &mut *catalog {
                *catalog = Catalog::Refreshing(std::mem::take(voices));
            }
        }
        let _ = self.send(Command::Prepare);
    }

    fn speak(&mut self, id: SpeechId, text: &str, language: &str) -> Result<(), NoVoice> {
        // What the person chose is read here, on the window's own thread, where it was set.
        let prefs = preferences();
        if let Err(no) = self.check(&prefs, text, language) {
            if !self.shared.relay.is_quiet() {
                self.cut();
            }
            return Err(no);
        }
        self.asked += 1;
        let seq = self.asked;
        self.shared.relay.begin(seq, id);
        self.shared.want(seq);
        if let Err(no) = self.send(Command::Say { seq, text: text.to_string(), language: language.to_string(), prefs }) {
            self.let_go();
            return Err(no);
        }
        Ok(())
    }

    fn stop(&mut self, id: SpeechId) {
        if self.shared.relay.is_live(id) {
            self.cut();
        }
    }

    fn poll(&mut self) -> Vec<(SpeechId, Spoke)> {
        self.shared.relay.take()
    }

    fn busy(&self) -> bool {
        self.shared.relay.busy()
    }

    /// A text is being said or is waiting to be, or it was told to stop and the room has not yet stopped it. A text that ended is not heard any more, whether or not its end was read.
    fn audible(&self) -> bool {
        !self.shared.relay.is_quiet() || self.shared.is_silencing()
    }
}

impl Drop for WindowsVoice {
    fn drop(&mut self) {
        // A voice that is dropped falls silent and tells nobody: the room is told that nothing is wanted, and its queue is closed, which ends it after it let go of the engine.
        self.shared.close();
        self.let_go();
    }
}
