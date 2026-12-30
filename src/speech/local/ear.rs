//! The recognizer that listens: sound comes in from a source, is cut at the pauses of speech, and is answered a piece at a time while the person is still speaking, so that when the key is let go
//! only the last piece is left to wait for. It is an `Ear` as the system's recognizer is, and says what it hears through the same `Sink`, so that nothing that takes the system's takes anything new.
//!
//! Two threads, neither of them the window's: one reads the sound, cuts it and says how loud it is (and goes on doing that while the engine works, so that the level that the person sees
//! does not freeze), and one gives the pieces to the engine one at a time. Between them is a queue of a few pieces: a computer that cannot keep up says so (`Fault::TooSlow`) and does not
//! hold more and more sound. `stop` ends the sound and has the last words said; `cancel` ends everything, the program that is running with it, and nothing is said after it.

use super::audio::{level, Cut, Segmenter};
use super::engine::{Host, Ticket, Transcript, Trouble};
use crate::speech::{Ear, Heard, Sink};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

mod timing;
pub use timing::SampleClock;

/// The pieces that wait for the engine: at the longest a piece is `Cut::longest`, so this is the most sound that is held, and it is a little over a minute and a half.
const QUEUE: usize = 8;
/// How often the threads look at the flags, and how long the reader waits for sound.
const LOOK: Duration = Duration::from_millis(20);
/// The sound that a level is told of, in samples: about a twenty-fifth of a second.
const LEVEL_EVERY: usize = 640;

/// Where the sound comes from: the microphone where there is one, and a file in a test. The samples are 16 kHz, mono, 16-bit, whatever the device gives (the source converts), and the
/// source is dropped when the capture ends, which is when the microphone is let go.
pub trait Pcm: Send {
    fn meter_separate(&self) -> bool { false }
    /// Puts into `into` the samples that came since the last call, waiting up to `wait` for some, and says whether the sound goes on.
    fn read(&mut self, into: &mut Vec<i16>, wait: Duration) -> Result<Flow, Lost>;
}

/// Whether the sound goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// There may be more: none came in the time that was given is not the end.
    More,
    /// There is no more (the end of a file).
    End,
}

/// The source failed (the device went away): in the system's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lost(pub String);

/// Why a capture could not go on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The sound stopped coming: the device's words.
    Source(String),
    /// The engine could not answer.
    Engine(Trouble),
    /// The pieces came faster than they were answered, for longer than the queue holds.
    TooSlow,
    /// A thread could not be made: the system's words.
    Threads(String),
}

/// What a capture is run with.
pub struct Listen {
    /// A language such as `ru-RU`.
    pub language: String,
    pub cut: Cut,
    /// The words of a fault, which the window says as they are given.
    pub say: Box<dyn Fn(&Fault) -> String + Send + Sync>,
}

/// What a piece of work for the engine is.
enum Job {
    Piece(u64, Vec<i16>),
    /// No more pieces come: say what was heard.
    End,
}

/// What the two threads and the window share.
struct Shared {
    clock: Arc<SampleClock>,
    stopping: AtomicBool,
    cancelled: AtomicBool,
    /// A fault was told (or the receiver is gone), so nothing else is said.
    over: Mutex<bool>,
    sink: Sink,
    say: Box<dyn Fn(&Fault) -> String + Send + Sync>,
}

impl Shared {
    fn ended(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst) || *self.over.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells the window, unless the capture was cancelled or has already failed. A window that has gone ends the capture.
    fn tell(&self, heard: Heard) {
        if self.ended() {
            return;
        }
        if self.sink.unbounded_send(heard).is_err() {
            self.cancelled.store(true, Ordering::SeqCst);
        }
    }

    /// The capture failed: the first fault is told, once, and is the end of it.
    fn fail(&self, fault: Fault) {
        let mut over = self.over.lock().unwrap_or_else(PoisonError::into_inner);
        if *over || self.cancelled.load(Ordering::SeqCst) {
            return;
        }
        *over = true;
        let _ = self.sink.unbounded_send(Heard::Failed((self.say)(&fault)));
    }
}

/// An open microphone with the engine behind it.
pub struct LocalEar {
    shared: Arc<Shared>,
    ticket: Ticket,
}

impl LocalEar {
    pub(super) fn clock(&self) -> std::sync::Weak<SampleClock> { Arc::downgrade(&self.shared.clock) }

    /// Starts listening to `pcm`. Whatever an earlier capture still has running at the engine is ended.
    pub fn start(host: Arc<Host>, pcm: Box<dyn Pcm>, listen: Listen, sink: Sink) -> Result<LocalEar, Fault> {
        let Listen { language, cut, say } = listen;
        let shared = Arc::new(Shared { clock: Arc::new(SampleClock::default()), stopping: AtomicBool::new(false), cancelled: AtomicBool::new(false), over: Mutex::new(false), sink, say });
        let ticket = host.begin();
        let (jobs, queue) = mpsc::sync_channel(QUEUE);
        let reading = {
            let (shared, ticket) = (Arc::clone(&shared), ticket.clone());
            move || read(&shared, &ticket, pcm, Segmenter::new(cut), &jobs)
        };
        let answering = {
            let (shared, ticket) = (Arc::clone(&shared), ticket.clone());
            move || answer(&shared, &ticket, &host, &language, &queue)
        };
        let spawn = |name: &str, work: Box<dyn FnOnce() + Send>| std::thread::Builder::new().name(name.into()).spawn(work).map(drop);
        spawn("speech-local-listen", Box::new(reading)).map_err(|error| Fault::Threads(crate::io_words::why(&error)))?;
        if let Err(error) = spawn("speech-local-answer", Box::new(answering)) {
            // The reader that is running has nothing to give its pieces to: it is ended.
            shared.cancelled.store(true, Ordering::SeqCst);
            ticket.cancel();
            return Err(Fault::Threads(crate::io_words::why(&error)));
        }
        Ok(LocalEar { shared, ticket })
    }
}

impl Ear for LocalEar {
    fn stop(&self) {
        self.shared.stopping.store(true, Ordering::SeqCst);
    }

    fn cancel(&self) {
        self.shared.cancelled.store(true, Ordering::SeqCst);
        self.ticket.cancel();
    }
}

impl Drop for LocalEar {
    /// An ear that is let go with its microphone still open closes it. One that was told to stop is left to say its last words.
    fn drop(&mut self) {
        if !self.shared.stopping.load(Ordering::SeqCst) {
            self.cancel();
        }
    }
}

/// The reading thread: sound in, levels out, pieces to the queue.
fn read(shared: &Shared, ticket: &Ticket, mut pcm: Box<dyn Pcm>, mut segmenter: Segmenter, jobs: &SyncSender<Job>) {
    let mut samples = Vec::new();
    let mut block = Vec::new();
    loop {
        if shared.ended() || ticket.over().is_some() {
            return;
        }
        let stopping = shared.stopping.load(Ordering::SeqCst);
        samples.clear();
        let flow = match pcm.read(&mut samples, if stopping { Duration::ZERO } else { LOOK }) {
            Ok(flow) => flow,
            Err(Lost(why)) => {
                shared.fail(Fault::Source(why));
                return;
            }
        };
        let pieces = segmenter.push_timed(&samples);
        shared.clock.record(segmenter.position(), pieces.last().map(|(through, _)| *through));
        let meter = if pcm.meter_separate() { &[][..] } else { &samples[..] };
        for chunk in meter.chunks(LEVEL_EVERY) {
            block.extend_from_slice(chunk);
            if block.len() >= LEVEL_EVERY {
                shared.tell(Heard::Level(level(&block)));
                block.clear();
            }
        }
        for (through, piece) in pieces {
            match jobs.try_send(Job::Piece(through, piece)) {
                Ok(()) => {}
                Err(TrySendError::Full(_)) => {
                    shared.fail(Fault::TooSlow);
                    return;
                }
                Err(TrySendError::Disconnected(_)) => return,
            }
        }
        // Stopped, and what the source had is all read: or the file is at its end.
        if flow == Flow::End || (stopping && samples.is_empty()) {
            if let Some(last) = segmenter.finish() {
                let position = segmenter.position();
                shared.clock.record(position, Some(position.0));
                if jobs.try_send(Job::Piece(position.0, last)).is_err() {
                    shared.fail(Fault::TooSlow);
                    return;
                }
            }
            // The end is not a piece, and the queue may be full of them: it is waited for, and it is looked at while it waits.
            let mut end = Job::End;
            loop {
                match jobs.try_send(end) {
                    Ok(()) | Err(TrySendError::Disconnected(_)) => return,
                    Err(TrySendError::Full(back)) => end = back,
                }
                if shared.ended() || ticket.over().is_some() {
                    return;
                }
                std::thread::sleep(LOOK);
            }
        }
    }
}

/// The answering thread: pieces from the queue, one at a time, to the engine, and the words so far to the window.
fn answer(shared: &Shared, ticket: &Ticket, host: &Host, language: &str, queue: &mpsc::Receiver<Job>) {
    let mut said: Vec<String> = Vec::new();
    loop {
        if shared.ended() {
            return;
        }
        match queue.recv_timeout(LOOK) {
            Ok(Job::Piece(through, samples)) => match host.recognize(ticket, &samples, language) {
                Ok(Transcript { cut: true, .. }) => {
                    shared.fail(Fault::TooSlow);
                    return;
                }
                Ok(Transcript { text, .. }) => {
                    if text.is_empty() {
                        shared.clock.decoded(through, None);
                    } else {
                        said.push(text);
                        let words = said.join(" ");
                        shared.clock.decoded(through, Some(&words));
                        shared.tell(Heard::Words(words));
                    }
                }
                Err(trouble) if trouble.is_a_stop() => return,
                Err(trouble) => {
                    shared.fail(Fault::Engine(trouble));
                    return;
                }
            },
            Ok(Job::End) => {
                shared.tell(Heard::Said(said.join(" ")));
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    #![cfg(unix)]
    use super::*;
    use crate::speech::local::fake_tests::{quiet, tone};
    use crate::speech::local::engine::Setup;
    use crate::speech::local::fake_tests::{model_bytes, model_of};
    use crate::speech::local::store::Store;
    use crate::testkit::{scratch::Scratch, slack_for};
    use futures::channel::mpsc::{unbounded, TryRecvError, UnboundedReceiver};
    use std::time::Instant;

    /// A source made of a sound that is given a piece at a time, and then ends (a file) or goes on in silence (an open microphone), or fails.
    struct Script {
        samples: Vec<i16>,
        at: usize,
        step: usize,
        then: Then,
        /// Counts how many are let go of: the microphone is closed when the source is dropped.
        dropped: Arc<AtomicBool>,
    }

    #[derive(Clone)]
    enum Then {
        End,
        Hold,
        Lose(&'static str),
    }

    impl Script {
        fn new(parts: &[Vec<i16>], then: Then) -> (Script, Arc<AtomicBool>) {
            let dropped = Arc::new(AtomicBool::new(false));
            (Script { samples: parts.iter().flatten().copied().collect(), at: 0, step: 1600, then, dropped: Arc::clone(&dropped) }, dropped)
        }
    }

    impl Drop for Script {
        fn drop(&mut self) {
            self.dropped.store(true, Ordering::SeqCst);
        }
    }

    impl Pcm for Script {
        fn read(&mut self, into: &mut Vec<i16>, wait: Duration) -> Result<Flow, Lost> {
            if self.at < self.samples.len() {
                let end = (self.at + self.step).min(self.samples.len());
                into.extend_from_slice(&self.samples[self.at..end]);
                self.at = end;
                return Ok(Flow::More);
            }
            match &self.then {
                Then::End => Ok(Flow::End),
                Then::Hold => {
                    std::thread::sleep(wait.min(Duration::from_millis(5)));
                    Ok(Flow::More)
                }
                Then::Lose(why) => Err(Lost((*why).to_string())),
            }
        }
    }

    struct Rig {
        scratch: Scratch,
        host: Arc<Host>,
    }

    /// The counter of pieces is in a file, and each run of the stand-in engine says `piece N`.
    const COUNTS_PIECES: &str = r#"
while [ $# -gt 0 ]; do
  case "$1" in
    --batch) list="$2"; shift ;;
  esac
  shift
done
wav=$(head -n 1 "$list")
root="$(dirname "$list")/../.."
n=$(cat "$root/count.txt" 2>/dev/null || echo 0)
n=$((n + 1))
echo $n > "$root/count.txt"
"#;

    fn rig(engine: &str) -> Rig {
        let scratch = Scratch::new("speech_ear");
        let root = scratch.create().to_path_buf();
        let bytes = model_bytes(4096);
        let model = model_of(&bytes);
        let store = Store::new(root.join("store"));
        store.make_dir(&model).expect("a folder");
        std::fs::write(store.path(&model), &bytes).expect("the model");
        std::fs::write(root.join("engine.sh"), format!("{COUNTS_PIECES}\n{engine}")).expect("the script");
        let host = Arc::new(Host::new(Setup::standing_in(&root.join("engine.sh"), model, store, root.join("work"))));
        Rig { scratch, host }
    }

    /// An engine that says `piece N` for the Nth piece that it is given.
    fn pieces() -> &'static str {
        "printf '%s\\n' \"{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"piece $n\\\"}\"\n"
    }

    fn listen() -> Listen {
        Listen { language: "ru-RU".into(), cut: Cut::default(), say: Box::new(|fault| format!("{fault:?}")) }
    }

    impl Rig {
        fn start(&self, pcm: Script) -> (LocalEar, UnboundedReceiver<Heard>) {
            let (sink, heard) = unbounded();
            (LocalEar::start(Arc::clone(&self.host), Box::new(pcm), listen(), sink).expect("an ear"), heard)
        }

        fn count(&self) -> usize {
            std::fs::read_to_string(self.scratch.path().join("count.txt")).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0)
        }
    }

    /// Everything that is told, until `done` says that it is enough or the time is up.
    fn told(heard: &mut UnboundedReceiver<Heard>, done: impl Fn(&Heard) -> bool) -> Vec<Heard> {
        let mut all = Vec::new();
        let until = Instant::now() + slack_for(Duration::from_secs(10));
        while Instant::now() < until {
            match heard.try_recv() {
                Ok(one) => {
                    let finished = done(&one);
                    all.push(one);
                    if finished {
                        break;
                    }
                }
                Err(TryRecvError::Closed) => break,
                Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        all
    }

    fn is_end(heard: &Heard) -> bool {
        matches!(heard, Heard::Said(_) | Heard::Failed(_))
    }

    fn words_only(all: &[Heard]) -> Vec<&Heard> {
        all.iter().filter(|one| !matches!(one, Heard::Level(_))).collect()
    }

    #[test]
    fn each_phrase_is_answered_as_it_ends_and_all_of_them_are_said_at_the_end() {
        let rig = rig(pieces());
        let (script, _) = Script::new(&[tone(800, 3000.0), quiet(1800), tone(800, 3000.0), quiet(1800)], Then::End);
        let (_ear, mut heard) = rig.start(script);
        let all = told(&mut heard, is_end);
        assert_eq!(
            words_only(&all),
            [&Heard::Words("piece 1".into()), &Heard::Words("piece 1 piece 2".into()), &Heard::Said("piece 1 piece 2".into())],
            "{all:?}"
        );
        assert!(all.iter().any(|one| matches!(one, Heard::Level(level) if *level > 0.0)), "the level is told");
    }

    #[test]
    fn stopping_gives_the_piece_that_was_being_said_and_closes_the_microphone() {
        let rig = rig(pieces());
        let (script, dropped) = Script::new(&[tone(500, 3000.0)], Then::Hold);
        let (ear, mut heard) = rig.start(script);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(rig.count(), 0, "a piece that has no pause after it is not answered before the key is let go");
        ear.stop();
        let all = told(&mut heard, is_end);
        assert_eq!(words_only(&all), [&Heard::Words("piece 1".into()), &Heard::Said("piece 1".into())], "{all:?}");
        let until = Instant::now() + slack_for(Duration::from_secs(5));
        while !dropped.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(dropped.load(Ordering::SeqCst), "the source is let go");
    }

    #[test]
    fn nothing_said_is_said_as_nothing_and_the_engine_is_not_run() {
        let rig = rig(pieces());
        let (script, _) = Script::new(&[quiet(2000)], Then::Hold);
        let (ear, mut heard) = rig.start(script);
        std::thread::sleep(Duration::from_millis(100));
        ear.stop();
        let all = told(&mut heard, is_end);
        assert_eq!(words_only(&all), [&Heard::Said(String::new())], "{all:?}");
        assert_eq!(rig.count(), 0);
    }

    #[test]
    fn a_cancel_ends_the_engine_closes_the_microphone_and_nothing_is_said_after_it() {
        let rig = rig("echo $$ > \"$root/pid.txt\"\nexec sleep 30\n");
        let (script, dropped) = Script::new(&[tone(800, 3000.0), quiet(1800)], Then::Hold);
        let (ear, mut heard) = rig.start(script);
        let pid_file = rig.scratch.path().join("pid.txt");
        let until = Instant::now() + slack_for(Duration::from_secs(10));
        while !pid_file.exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(pid_file.exists(), "the engine is running on the first piece");
        let before = Instant::now();
        ear.cancel();
        let pid: i32 = std::fs::read_to_string(&pid_file).expect("pid").trim().parse().expect("a number");
        let until = Instant::now() + slack_for(Duration::from_secs(5));
        while (crate::os_process::exists(pid) || !dropped.load(Ordering::SeqCst)) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!crate::os_process::exists(pid), "the engine is gone");
        assert!(dropped.load(Ordering::SeqCst), "the microphone is closed");
        assert!(before.elapsed() < slack_for(Duration::from_secs(5)));
        std::thread::sleep(Duration::from_millis(100));
        let late: Vec<_> = std::iter::from_fn(|| heard.try_recv().ok()).filter(|one| !matches!(one, Heard::Level(_))).collect();
        assert!(late.is_empty(), "{late:?}");
        assert!(!rig.host.busy());
    }

    #[test]
    fn a_failure_of_the_engine_is_told_once_and_ends_the_capture() {
        let rig = rig("echo 'out of memory' >&2\nexit 1\n");
        let (script, dropped) = Script::new(&[tone(800, 3000.0), quiet(1800), tone(800, 3000.0), quiet(1800)], Then::Hold);
        let (ear, mut heard) = rig.start(script);
        let all = told(&mut heard, is_end);
        assert_eq!(words_only(&all), [&Heard::Failed(format!("{:?}", Fault::Engine(Trouble::OutOfMemory)))], "{all:?}");
        let until = Instant::now() + slack_for(Duration::from_secs(5));
        while !dropped.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(dropped.load(Ordering::SeqCst), "the microphone is closed after a failure");
        ear.stop();
        std::thread::sleep(Duration::from_millis(100));
        assert!(std::iter::from_fn(|| heard.try_recv().ok()).all(|one| matches!(one, Heard::Level(_))), "nothing but levels after the failure");
    }

    #[test]
    fn words_that_were_heard_before_a_failure_are_kept_by_what_comes_first() {
        // The first piece is answered, the second fails: the window gets the words and then the failure, in that order.
        let rig = rig("if [ \"$n\" -ge 2 ]; then echo 'out of memory' >&2; exit 1; fi\nprintf '%s\\n' \"{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"piece $n\\\"}\"\n");
        let (script, _) = Script::new(&[tone(800, 3000.0), quiet(1800), tone(800, 3000.0), quiet(1800)], Then::Hold);
        let (_ear, mut heard) = rig.start(script);
        let all = told(&mut heard, is_end);
        let said = words_only(&all);
        assert_eq!(said.len(), 2, "{all:?}");
        assert_eq!(said[0], &Heard::Words("piece 1".into()));
        assert!(matches!(said[1], Heard::Failed(_)));
    }

    #[test]
    fn a_microphone_that_goes_away_is_told_in_its_own_words() {
        let rig = rig(pieces());
        let (script, _) = Script::new(&[tone(300, 3000.0)], Then::Lose("the device was unplugged"));
        let (_ear, mut heard) = rig.start(script);
        let all = told(&mut heard, is_end);
        assert_eq!(words_only(&all), [&Heard::Failed(format!("{:?}", Fault::Source("the device was unplugged".into())))], "{all:?}");
    }

    #[test]
    fn a_computer_that_cannot_keep_up_says_so_and_holds_no_more_than_the_queue() {
        // The engine takes a second for a piece; forty pieces arrive at once.
        let rig = rig(&format!("sleep 1\n{}", pieces()));
        let mut parts = Vec::new();
        for _ in 0..40 {
            parts.push(tone(400, 3000.0));
            parts.push(quiet(1800));
        }
        let (script, _) = Script::new(&parts, Then::Hold);
        let (ear, mut heard) = rig.start(script);
        let all = told(&mut heard, is_end);
        assert_eq!(words_only(&all), [&Heard::Failed(format!("{:?}", Fault::TooSlow))], "{all:?}");
        ear.cancel();
        let until = Instant::now() + slack_for(Duration::from_secs(5));
        while rig.host.busy() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(rig.count() <= 2, "the engine was not asked the pieces that were dropped: {}", rig.count());
    }

    #[test]
    fn the_level_goes_on_while_the_engine_works() {
        let rig = rig(&format!("sleep 0.6\n{}", pieces()));
        let (script, _) = Script::new(&[tone(500, 3000.0), quiet(1800), tone(3000, 3000.0)], Then::Hold);
        let (ear, mut heard) = rig.start(script);
        let all = told(&mut heard, |one| matches!(one, Heard::Words(_)));
        // The levels of the second phrase were read (and told) while the first was at the engine.
        let before_words = all.iter().filter(|one| matches!(one, Heard::Level(_))).count();
        assert!(before_words > 60, "levels went on while the engine worked: {before_words}");
        ear.cancel();
    }

    #[test]
    fn a_new_capture_ends_the_one_before_it() {
        let rig = rig("echo $$ > \"$root/pid.txt\"\nexec sleep 30\n");
        let (script, _) = Script::new(&[tone(800, 3000.0), quiet(1800)], Then::Hold);
        let (_first, mut first_heard) = rig.start(script);
        let pid_file = rig.scratch.path().join("pid.txt");
        let until = Instant::now() + slack_for(Duration::from_secs(10));
        while !pid_file.exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let pid: i32 = std::fs::read_to_string(&pid_file).expect("pid").trim().parse().expect("a number");
        let (script, _) = Script::new(&[quiet(500)], Then::Hold);
        let (second, _second_heard) = rig.start(script);
        let until = Instant::now() + slack_for(Duration::from_secs(5));
        while crate::os_process::exists(pid) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!crate::os_process::exists(pid), "the first capture's engine was ended by the second's beginning");
        std::thread::sleep(Duration::from_millis(100));
        let said: Vec<_> = std::iter::from_fn(|| first_heard.try_recv().ok()).filter(|one| !matches!(one, Heard::Level(_))).collect();
        assert!(said.is_empty(), "the first says nothing more: {said:?}");
        second.cancel();
    }

    #[test]
    fn an_ear_that_is_let_go_while_listening_closes_the_microphone() {
        let rig = rig(pieces());
        let (script, dropped) = Script::new(&[quiet(200)], Then::Hold);
        let (ear, _heard) = rig.start(script);
        drop(ear);
        let until = Instant::now() + slack_for(Duration::from_secs(5));
        while !dropped.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn a_window_that_is_gone_ends_the_capture() {
        let rig = rig(pieces());
        let (script, dropped) = Script::new(&[tone(800, 3000.0), quiet(1800)], Then::Hold);
        let (_ear, heard) = rig.start(script);
        drop(heard);
        let until = Instant::now() + slack_for(Duration::from_secs(5));
        while !dropped.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(dropped.load(Ordering::SeqCst), "nobody is listening, so the microphone is let go");
    }
}
