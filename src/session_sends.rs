//! What became of a message that the window gave to the line to its server.
//!
//! `Session::input` answers true once the frame is in the queue of the thread that writes to the line, and that is before a byte of it is on the
//! line: a write that then fails, or a line that breaks before the server has read the frame, loses a message that the window thinks it said. A message
//! that the window follows carries a mark (`Attempt`), and the ledger of the connection it went out on (`Wire`) says, once for each, what became of it:
//!
//! - `NotSent`: the write failed before the whole frame was on the line, so the server cannot have it. What was queued behind it did not leave either.
//! - `Heard`: the server read it. The proof is the answer to a question that was put on the line after the message (the list of its panes, which every
//!   server answers, in the order that it was asked). A frame that the server says on its own proves nothing of the kind: it may have been said before
//!   the server read the message, and the line may still break before it does.
//! - `Unsure`: the whole frame was written and the line ended before that answer came. The server may have it and may not, and nothing here can tell.
//!
//! Nothing here says a message again. Whoever sent it is told what became of it and decides, so that a message is never said twice because a line was
//! slow, and never lost because a line was fast. A frame that is not marked (a key that is typed) is written as before and is no business of the ledger.
//!
//! The ledger knows only the std library, so that its tests run without the rest of the window.

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many marked messages may be afloat on one connection at once: a message that would make one more is refused, as one is on a line that is down.
/// A server that answers keeps the ledger empty, so the bound is reached only on a line that has taken thirty-two messages and answered none.
pub const MOST_AFLOAT: usize = 32;

/// One try to say one message. The number is the window's own, given when the person sends, and it is never taken from the words: two messages of the
/// same words, or with the same files, are two tries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Attempt(u64);

impl Attempt {
    /// A try that no other of this process has been.
    pub fn next() -> Attempt {
        static COUNT: AtomicU64 = AtomicU64::new(1);
        Attempt(COUNT.fetch_add(1, Ordering::Relaxed))
    }
}

/// What became of one try, said once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The server read it.
    Heard,
    /// It did not leave the window, and the server cannot have it.
    NotSent,
    /// It was written whole and the line ended before the server was heard to have read it: it may have arrived.
    Unsure,
}

/// The news of one try, for the pane that it was typed into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub pane: u32,
    pub attempt: Attempt,
    pub outcome: Outcome,
}

/// How far a marked message has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// On its way to the thread that writes: no byte of it is known to be on the line.
    Queued,
    /// Written whole; the question that comes after it has not been written yet.
    Written,
    /// Written whole, and the question after it is the `n`th that this connection wrote: its answer is the proof.
    Asked(u64),
}

struct Flight {
    attempt: Attempt,
    pane: u32,
    stage: Stage,
}

#[derive(Default)]
struct Flights {
    /// The line is no more: nothing that comes to it is taken, and a message that was written after this is as unknown as one that was written before.
    ended: bool,
    /// How many questions the thread that writes has put on the line, whoever asked them, and how many answers the reader has taken off it. A server
    /// answers in the order that it was asked, so the `n`th answer is the answer to the `n`th question.
    asked: u64,
    answered: u64,
    list: Vec<Flight>,
}

impl Flights {
    fn position(&self, attempt: Attempt) -> Option<usize> {
        self.list.iter().position(|flight| flight.attempt == attempt)
    }

    /// Takes out the flights that `is` says yes to, and reports each as `outcome`, in the order that they were sent.
    fn settle(&mut self, outcome: Outcome, is: impl Fn(&Flight) -> bool) -> Vec<Report> {
        let mut said = Vec::new();
        self.list.retain(|flight| {
            let settled = is(flight);
            if settled {
                said.push(Report { pane: flight.pane, attempt: flight.attempt, outcome });
            }
            !settled
        });
        said
    }

    /// The ones whose question has been answered by now.
    fn settle_answered(&mut self) -> Vec<Report> {
        let answered = self.answered;
        self.settle(Outcome::Heard, |flight| matches!(flight.stage, Stage::Asked(at) if at <= answered))
    }
}

/// The ledger of one connection to the server. A new connection has a new one: what was afloat on the old one is settled when it ends and never moves.
pub struct Wire {
    flights: Mutex<Flights>,
    /// Where the news goes (`bind`). A report made before it is bound is not kept: nothing is sent on a connection that nobody listens to.
    to: Mutex<Option<Box<dyn Fn(Report) + Send + Sync>>>,
    /// What cuts this connection's line (`on_cut`), and no other.
    cutter: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Wire {
    pub fn new() -> Wire {
        Wire { flights: Mutex::new(Flights::default()), to: Mutex::new(None), cutter: Mutex::new(None) }
    }

    /// From now on each report is given to `to`, off every lock of the ledger.
    pub fn bind(&self, to: impl Fn(Report) + Send + Sync + 'static) {
        *locked(&self.to) = Some(Box::new(to));
    }

    /// From now on `cut` is what ends this connection's line when the reader is done with it and the writer still owes a message (`end`).
    pub fn on_cut(&self, cut: impl Fn() + Send + Sync + 'static) {
        *locked(&self.cutter) = Some(Box::new(cut));
    }

    fn say(&self, reports: Vec<Report>) {
        if reports.is_empty() {
            return;
        }
        if let Some(to) = &*locked(&self.to) {
            for report in reports {
                to(report);
            }
        }
    }

    /// A message is about to be queued. False when this connection has ended or has too many afloat: the message is not queued, and whoever sent it is told
    /// so at once, as for a line that is down.
    pub fn begin(&self, pane: u32, attempt: Attempt) -> bool {
        let mut flights = locked(&self.flights);
        if flights.ended || flights.list.len() >= MOST_AFLOAT {
            return false;
        }
        flights.list.push(Flight { attempt, pane, stage: Stage::Queued });
        true
    }

    /// The queue would not take what `begin` let in: the writer is gone. The message is taken back without a word; whoever sent it was told that it was not sent.
    pub fn withdraw(&self, attempt: Attempt) {
        let mut flights = locked(&self.flights);
        if let Some(at) = flights.position(attempt) {
            flights.list.remove(at);
        }
    }

    /// The writer put the whole frame of a message on the line.
    pub fn written(&self, attempt: Attempt) {
        let said = {
            let mut flights = locked(&self.flights);
            let ended = flights.ended;
            match flights.position(attempt) {
                // The line ended while this was being written: the frame is whole, and nobody will say whether the server read it.
                Some(at) if ended => {
                    let flight = flights.list.remove(at);
                    vec![Report { pane: flight.pane, attempt, outcome: Outcome::Unsure }]
                }
                Some(at) => {
                    flights.list[at].stage = Stage::Written;
                    Vec::new()
                }
                None => Vec::new(),
            }
        };
        self.say(said);
    }

    /// The writer put a whole question on the line, a message that was written before it among the ones it follows.
    pub fn asked(&self) {
        let said = {
            let mut flights = locked(&self.flights);
            flights.asked += 1;
            let asked = flights.asked;
            for flight in flights.list.iter_mut().filter(|flight| flight.stage == Stage::Written) {
                flight.stage = Stage::Asked(asked);
            }
            // The server may have answered before the writer got to say that the question was written.
            flights.settle_answered()
        };
        self.say(said);
    }

    /// The reader took an answer to a question off the line.
    pub fn answered(&self) {
        let said = {
            let mut flights = locked(&self.flights);
            flights.answered += 1;
            flights.settle_answered()
        };
        self.say(said);
    }

    /// The writer could not write a frame, so no frame that waits behind it will be written either: what was queued did not leave. What was written whole before it is
    /// not touched here, for the server may have it (`end`).
    pub fn broke(&self) {
        let said = {
            let mut flights = locked(&self.flights);
            flights.ended = true;
            flights.settle(Outcome::NotSent, |flight| flight.stage == Stage::Queued)
        };
        self.say(said);
    }

    /// The reader's line is over. What was written whole and has no answer is unsure; what is still queued is settled by the writer, which writes it (unsure, for the line
    /// is over) or fails (not sent). Where the writer still owes something the line is cut, so that a writer that waits on a line that nobody reads goes on and says which.
    /// Whether it owed something.
    pub fn end(&self) -> bool {
        let (said, owed) = {
            let mut flights = locked(&self.flights);
            flights.ended = true;
            let said = flights.settle(Outcome::Unsure, |flight| flight.stage != Stage::Queued);
            (said, !flights.list.is_empty())
        };
        self.say(said);
        if owed && let Some(cut) = &*locked(&self.cutter) {
            cut();
        }
        owed
    }

    /// Whether the connection has ended, for the tests.
    #[cfg(test)]
    pub fn is_over(&self) -> bool {
        locked(&self.flights).ended
    }

    /// How many messages are afloat, for the tests.
    #[cfg(test)]
    pub fn afloat(&self) -> usize {
        locked(&self.flights).list.len()
    }

    /// How many questions the writer has put on the line and how many answers the reader has taken off it, for the tests.
    #[cfg(test)]
    pub fn questions(&self) -> (u64, u64) {
        let flights = locked(&self.flights);
        (flights.asked, flights.answered)
    }
}

impl Default for Wire {
    fn default() -> Wire {
        Wire::new()
    }
}

/// What the writer is to tell the ledger once a frame is on the line.
enum What {
    Plain,
    Message(Attempt),
    Question,
}

/// A frame on its way to the thread that writes.
pub struct Out {
    frame: Vec<u8>,
    what: What,
}

/// The queue has no writer any more: the thread that wrote to the line is gone.
#[derive(Debug)]
pub struct Gone;

/// The way to a connection's writer: the queue that its thread takes frames from, and the ledger of the messages that were marked.
#[derive(Clone)]
pub struct Writer {
    queue: Sender<Out>,
    wire: Arc<Wire>,
    /// The frame that asks for the list of the server's panes: it is the question that a marked message is followed by, and every frame that is the same is counted
    /// whoever put it on the line, for the answers are counted the same way.
    question: &'static [u8],
}

impl Writer {
    pub fn new(queue: Sender<Out>, wire: Arc<Wire>, question: &'static [u8]) -> Writer {
        Writer { queue, wire, question }
    }

    /// The ledger of this connection.
    pub fn wire(&self) -> &Arc<Wire> {
        &self.wire
    }

    /// Queues a frame that nobody follows.
    pub fn send(&self, frame: Vec<u8>) -> Result<(), Gone> {
        let what = if frame == self.question { What::Question } else { What::Plain };
        self.queue.send(Out { frame, what }).map_err(|_| Gone)
    }

    /// Queues a message that the window follows, and the question after it. False when the connection cannot take it (it has ended, or too many are afloat, or the writer
    /// is gone); nothing was queued then, and nothing will be said of the try.
    pub fn send_marked(&self, frame: Vec<u8>, pane: u32, attempt: Attempt) -> bool {
        if !self.wire.begin(pane, attempt) {
            return false;
        }
        if self.queue.send(Out { frame, what: What::Message(attempt) }).is_err() {
            self.wire.withdraw(attempt);
            return false;
        }
        // The writer may have failed in the moment between the two: the message is settled by it, whichever way it went.
        let _ = self.queue.send(Out { frame: self.question.to_vec(), what: What::Question });
        true
    }
}

/// The thread that writes to the line: takes frames in the order that they were queued and writes each whole. When one cannot be written the line is of no more use,
/// since a part of a frame may be on it: the ledger is told, `cut` is called so that the reader finds out, and the thread ends, with what waits behind the frame unwritten.
pub fn write_frames<W: Write>(frames: Receiver<Out>, mut line: W, wire: &Wire, cut: impl Fn()) {
    while let Ok(Out { frame, what }) = frames.recv() {
        if line.write_all(&frame).is_err() {
            wire.broke();
            cut();
            return;
        }
        match what {
            What::Plain => {}
            What::Message(attempt) => wire.written(attempt),
            What::Question => wire.asked(),
        }
    }
}
