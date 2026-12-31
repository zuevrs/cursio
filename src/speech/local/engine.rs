//! One pinned recognizer per host. A resident program acknowledges its model load before it can take audio.
//! A batch-only program still runs once per piece. Ending the process interrupts even a blocked native decode.
//!
//! The rules, each of which a test below holds:
//! - One program at a time (`Host::recognize` waits its turn, and gives up the wait if it is superseded or cancelled while it waits).
//! - A new capture (`Host::begin`) supersedes the one before: its program is ended within a few milliseconds and its answer, if one was on the way, is thrown away.
//! - The sound that is sent, what is read of the program's output and error lines, and the time it is given are all bounded.
//! - The processor is the fallback: a program that fails on the graphics side (or is killed by a driver) is run once more on the processor, and the next ones begin there.
//! - The model cannot be taken away while a program reads it (`Store::use_model`), the program is the one that was pinned (checked once), and the model is of the size and head that was pinned.
//! - Batch sound is a file in a folder for the person alone, which is removed on every way out, and old ones that a crash left are swept at the start.

use super::audio::{wav, RATE};
use super::bundle_health::{RecognizerState, TranscriptTimes};
use super::cancel::Cancel;
use super::catalogue::Platform;
use super::pins::{self, Model, Program, SystemVersion};
use super::store::Store;
use super::verify::{self, Wrong};
use crate::{atomic_file, graphemes, io_words, os_exec};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant, SystemTime};

/// Which side of the computer does the work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    /// What the engine picks: the graphics card where it can use one.
    Auto,
    /// The processor, which every computer has.
    Cpu,
}

impl Backend {
    fn word(self) -> &'static str {
        match self {
            Backend::Auto => "auto",
            Backend::Cpu => "cpu",
        }
    }
}

/// The bounds. A program that goes past any of them is ended, and what it said past them is not kept.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// The most sound that is sent at once, in samples (a piece is far shorter: `Cut::longest`).
    pub most_samples: usize,
    /// The time the program is given, besides the length of the sound.
    pub base: Duration,
    /// The most that is read of what the program writes, and of what it says on its error line.
    pub most_output: usize,
    pub most_errors: usize,
    /// How often the wait looks at the stop and at the program.
    pub look: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { most_samples: 60 * RATE as usize, base: Duration::from_secs(30), most_output: 1 << 20, most_errors: 16 << 10, look: Duration::from_millis(20) }
    }
}

/// What the engine is run with.
#[derive(Clone, Debug)]
pub struct Setup {
    program: PathBuf,
    /// Optional separately pinned sibling. The 0.6.0 batch CLI is never
    /// probed with unknown arguments, even during background prewarm.
    helper: Option<PathBuf>,
    /// Words that come before the engine's own on the command line: none in the app (a test runs a script by `sh` with this).
    leading: Vec<OsString>,
    /// What the program has to be, checked once before it is first run: always set in the app, so that a file that was swapped is not run.
    pin: Option<Program>,
    pub model: Model,
    pub store: Store,
    /// Where the sound of a piece is put for as long as the engine reads it.
    work: PathBuf,
    pub backend: Backend,
    pub threads: Option<u32>,
    pub limits: Limits,
}

impl Setup {
    /// The setup of the app: the program as it is staged beside Cursio for this kind of computer, held to its pin, and the pinned model. Nothing where no program is staged, which is how the
    /// recognizer stays out of a build that has none.
    pub fn staged(platform: Platform, exe_dir: &Path, store: Store, work: PathBuf) -> Option<Setup> {
        Setup::staged_on(platform, pins::this_system(), exe_dir, store, work)
    }

    /// `staged` for a system of the version `system`, `None` where it could not be told: nothing for a program that was linked for a newer system, and nothing where the system is not known
    /// (`pins::program`), so that a program is never started on a system that it was not made for.
    pub fn staged_on(platform: Platform, system: Option<SystemVersion>, exe_dir: &Path, store: Store, work: PathBuf) -> Option<Setup> {
        let pin = pins::program(platform, system)?;
        let program = pins::program_path(exe_dir, platform)?;
        Some(Setup { helper: companion(exe_dir, platform), program, leading: Vec::new(), pin: Some(pin), model: pins::MODEL, store, work, backend: Backend::Auto, threads: None, limits: Limits::default() })
    }

    #[cfg(test)]
    pub(super) fn resident(&mut self) { self.helper = Some(self.program.clone()); }

    /// A script that stands in for the engine, run by `sh`, over the model `model`.
    #[cfg(test)]
    pub fn standing_in(script: &Path, model: Model, store: Store, work: PathBuf) -> Setup {
        Setup {
            program: PathBuf::from("sh"),
            helper: None,
            leading: vec![script.into()],
            pin: None,
            model,
            store,
            work,
            backend: Backend::Auto,
            threads: None,
            limits: Limits { base: Duration::from_secs(10), ..Limits::default() },
        }
    }

    /// A program that is run as it stands, on the processor and held to no pin: for the test of the real engine, on the files that a person names.
    #[cfg(test)]
    pub fn running(program: &Path, model: Model, store: Store, work: PathBuf) -> Setup {
        let helper = pins::resident_file(Platform::this()).and_then(|file| verified_helper(program.with_file_name(file)));
        Setup { helper, program: program.into(), leading: Vec::new(), pin: None, model, store, work, backend: Backend::Cpu, threads: None, limits: Limits::default() }
    }
}

/// What came of a recognition: the words, and what the engine said of itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Transcript {
    /// The words, on one line, with no space at either end.
    pub text: String,
    /// How long the engine took to load the model, in thousandths of a second, when it said.
    pub load_ms: Option<u32>,
    /// The engine stopped the words short (too long, or a loop of the same words) and gave what it had.
    pub cut: bool,
}

/// Why there are no words. It says what, and no more: the words for a person are `says`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The person ended it.
    Cancelled,
    /// A newer capture took its place.
    Superseded,
    /// The program did not answer in the time it was given, and was ended.
    TimedOut,
    /// The sound is longer than what is sent at once.
    TooLong,
    /// The model does not take the language.
    Language,
    /// The program is not there.
    ProgramMissing,
    /// The program is not the one that was pinned.
    ProgramWrong,
    /// The program could not be started: the system's words.
    NotStarted(String),
    /// The model is not there.
    ModelMissing,
    /// The model is there and is not the size or the head that was pinned.
    ModelDamaged,
    /// The model cannot be read: the system's words.
    ModelUnreadable(String),
    /// The engine says that it cannot read the model.
    ModelRefused(String),
    /// The graphics side failed (the engine's words).
    Backend(String),
    /// There was not the memory.
    OutOfMemory,
    /// The sound could not be put where the engine reads it: the system's words (the disk is full, or the folder is closed).
    Disk(String),
    /// The program ended with no answer, or was ended from outside: how, and its last words.
    Crashed(String),
    /// The program ended well and said nothing that can be read as an answer.
    NoAnswer,
    /// The engine said that it failed, in its words.
    Engine(String),
}

impl Trouble {
    /// Whether it is the end of a capture that was meant, and not a fault: nothing is to be said of it.
    pub fn is_a_stop(&self) -> bool {
        matches!(self, Trouble::Cancelled | Trouble::Superseded)
    }
}

/// A capture's claim on the engine: it holds while no newer capture has begun and nobody has cancelled it.
#[derive(Clone, Debug)]
pub struct Ticket {
    latest: Arc<AtomicU64>,
    mine: u64,
    stop: Cancel,
    first: Arc<Mutex<FirstTranscript>>,
}

/// Start at the first audio submitted for recognition. Silence and subsequent pieces
/// of the same capture must not overwrite the time to its first words.
#[derive(Debug, Default)]
struct FirstTranscript {
    started: Option<Instant>,
    cold: bool,
    reported: bool,
}

impl Ticket {
    /// Ends this capture's work: a program that is running for it is ended within a few milliseconds.
    pub fn cancel(&self) {
        self.stop.cancel();
    }

    /// Why this capture's work is to end, if it is.
    pub fn over(&self) -> Option<Trouble> {
        if self.latest.load(Ordering::SeqCst) != self.mine {
            Some(Trouble::Superseded)
        } else if self.stop.is_cancelled() {
            Some(Trouble::Cancelled)
        } else {
            None
        }
    }
}

#[derive(Debug)]
pub struct Host {
    setup: Setup,
    latest: Arc<AtomicU64>,
    /// The stop of the newest capture, which the next one to begin takes the place of and ends.
    newest: Mutex<Option<Cancel>>,
    /// Serializes model loads and requests. Health reads never wait for a decode.
    turn: Mutex<Session>,
    state: Mutex<Option<RecognizerState>>,
    times: Mutex<TranscriptTimes>,
    stop_loading: Cancel,
    backend: Mutex<Backend>,
    /// Whether the program was found to be the pinned one.
    program_checked: Mutex<bool>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The folders of sound that a crash left are swept when they are this old: no recognition is given as long as this.
const LEFT_OVER: Duration = Duration::from_secs(15 * 60);
/// What the folders for the sound are called.
const STEM: &str = "utterance";

impl Host {
    pub fn new(setup: Setup) -> Host {
        sweep(&setup.work, SystemTime::now());
        let backend = setup.backend;
        Host {
            setup, latest: Arc::new(AtomicU64::new(0)), newest: Mutex::new(None), turn: Mutex::default(),
            backend: Mutex::new(backend), program_checked: Mutex::new(false), state: Mutex::new(None),
            times: Mutex::default(), stop_loading: Cancel::new(),
        }
    }

    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    /// Which side the next piece is run on: the processor once the graphics side has failed.
    pub fn backend(&self) -> Backend {
        *lock(&self.backend)
    }

    /// A capture begins: whatever an earlier one still has running is ended, and its answer, if one is on the way, is not given.
    pub fn begin(&self) -> Ticket {
        let stop = Cancel::new();
        let mut newest = lock(&self.newest);
        let mine = self.latest.fetch_add(1, Ordering::SeqCst) + 1;
        if self.stop_loading.is_cancelled() { stop.cancel(); }
        if let Some(older) = newest.replace(stop.clone()) {
            older.cancel();
        }
        Ticket { latest: Arc::clone(&self.latest), mine, stop, first: Arc::default() }
    }

    /// Whether a program is running now.
    pub fn busy(&self) -> bool {
        matches!(self.turn.try_lock(), Err(TryLockError::WouldBlock))
    }

    /// The words of `samples`, in `language`.
    pub fn recognize(&self, ticket: &Ticket, samples: &[i16], language: &str) -> Result<Transcript, Trouble> {
        if let Some(over) = ticket.over() {
            return Err(over);
        }
        if samples.len() > self.setup.limits.most_samples {
            return Err(Trouble::TooLong);
        }
        let language = if language.trim().is_empty() { "auto" } else { language };
        if !self.setup.model.takes(language) {
            return Err(Trouble::Language);
        }
        if samples.is_empty() {
            return Ok(Transcript { text: String::new(), load_ms: None, cut: false });
        }
        let started = Instant::now();
        let was_ready = self.state() == Some(RecognizerState::Ready);
        let _in_use = self.setup.store.use_model(&self.setup.model);
        let mut session = self.wait_turn(ticket)?;
        self.verify(&mut session)?;
        let mut first = lock(&ticket.first);
        first.started.get_or_insert(started);
        first.cold |= !was_ready || session.worker.is_none();
        let mut answer = self.attempt(&mut session, ticket, samples, language);
        // Share the single retry with the graphics fallback. A resident CPU worker
        // can also crash, in which case we restart it once on the same backend.
        let auto = self.backend() == Backend::Auto;
        let retry = match &answer {
            Err(Trouble::Backend(_)) => auto,
            Err(Trouble::Crashed(_)) => auto || session.resident == Some(true),
            _ => false,
        };
        if retry && ticket.over().is_none() {
            if auto { *lock(&self.backend) = Backend::Cpu; }
            first.cold = true;
            answer = self.attempt(&mut session, ticket, samples, language);
        }
        if let Some(over) = ticket.over() { return Err(over) }
        if !first.reported && answer.as_ref().is_ok_and(|words| !words.text.is_empty()) {
            let elapsed = first.started.unwrap_or(started).elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
            let mut times = lock(&self.times);
            if first.cold { times.cold_ms = Some(elapsed); } else { times.warm_ms = Some(elapsed); }
            first.reported = true;
        }
        answer
    }

    pub(super) fn times(&self) -> TranscriptTimes { *lock(&self.times) }

    pub(super) fn state(&self) -> Option<RecognizerState> {
        if let Ok(mut session) = self.turn.try_lock() {
            self.reap(&mut session);
        }
        *lock(&self.state)
    }

    fn reap(&self, session: &mut Session) {
        if session.worker.as_mut().is_some_and(|worker| !worker.alive()) {
            *lock(&self.state) = Some(RecognizerState::Verified);
            session.worker = None;
        }
    }

    pub(super) fn cancel_prewarm(&self) { self.stop_loading.cancel(); }

    // A replacement must also revoke a decode already waiting for its reply.
    pub(super) fn retire(&self) {
        self.cancel_prewarm();
        if let Some(stop) = lock(&self.newest).take() { stop.cancel(); }
        self.latest.fetch_add(1, Ordering::SeqCst);
    }

    /// The idle watcher has removed this host from the cache. Give the worker
    /// a bounded chance to release its model on EOF, outside the cache lock.
    pub(super) fn shutdown(&self) {
        if let Some(mut worker) = lock(&self.turn).worker.take() {
            *lock(&self.state) = Some(RecognizerState::Verified);
            worker.input.take();
            let until = Instant::now() + Duration::from_millis(100);
            while worker.alive() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    /// A concurrent load or recognition already owns this turn. Never supersede a capture.
    pub(super) fn prewarm(&self) -> Result<(), Trouble> {
        let Ok(mut session) = self.turn.try_lock() else { return Ok(()) };
        let _in_use = self.setup.store.use_model(&self.setup.model);
        self.verify(&mut session)?;
        self.load(&mut session, None)
    }

    fn verify(&self, session: &mut Session) -> Result<(), Trouble> {
        if let Err(error) = self.check_program().and_then(|()| self.check_model()) {
            *lock(&self.state) = None;
            session.worker = None;
            return Err(error);
        }
        self.reap(session);
        let resident = self.setup.helper.is_some();
        session.resident = Some(resident);
        if session.worker.is_none() {
            *lock(&self.state) = Some(if resident { RecognizerState::Verified } else { RecognizerState::VerifiedOneShot });
        }
        Ok(())
    }

    fn load(&self, session: &mut Session, ticket: Option<&Ticket>) -> Result<(), Trouble> {
        if session.worker.is_some() || session.resident != Some(true) { return Ok(()) }
        if ticket.is_none() && self.stop_loading.is_cancelled() { return Err(Trouble::Cancelled) }
        *lock(&self.state) = Some(RecognizerState::Loading);
        let result = Worker::start(&self.setup, self.backend(), ticket, &self.stop_loading);
        match result {
            Ok(worker) => {
                // Only a completed inference proves readiness.
                let state = if worker.warmed { RecognizerState::Ready } else { RecognizerState::Verified };
                session.worker = Some(worker);
                *lock(&self.state) = Some(state);
                Ok(())
            }
            Err(error) => {
                *lock(&self.state) = Some(RecognizerState::Verified);
                Err(error)
            }
        }
    }

    fn attempt(&self, session: &mut Session, ticket: &Ticket, samples: &[i16], language: &str) -> Result<Transcript, Trouble> {
        if let Some(over) = ticket.over() { return Err(over) }
        self.load(session, Some(ticket))?;
        let Some(worker) = &mut session.worker else { return self.once(ticket, samples, language, self.backend()) };
        // Digital silence is not evidence that the worker can decode. Leave its state alone.
        if worker.pcm && samples.iter().all(|sample| *sample == 0) {
            return Ok(Transcript { text: String::new(), load_ms: None, cut: false });
        }
        let result = worker.recognize(ticket, samples, language, self.setup.limits);
        // A complete, matching per-utterance error leaves the pipe synchronized.
        let reset = !matches!(&result, Ok(_) | Err(Trouble::Language | Trouble::Engine(_)));
        if reset || ticket.over().is_some() || !worker.alive() {
            *lock(&self.state) = Some(RecognizerState::Verified);
            session.worker = None;
        } else if result.as_ref().is_ok_and(|words| !words.cut) {
            *lock(&self.state) = Some(RecognizerState::Ready);
        }
        result
    }

    fn wait_turn(&self, ticket: &Ticket) -> Result<MutexGuard<'_, Session>, Trouble> {
        loop {
            if let Some(over) = ticket.over() {
                return Err(over);
            }
            match self.turn.try_lock() {
                Ok(guard) => return Ok(guard),
                Err(TryLockError::Poisoned(poisoned)) => return Ok(poisoned.into_inner()),
                Err(TryLockError::WouldBlock) => std::thread::sleep(self.setup.limits.look),
            }
        }
    }

    /// The program is the one that was pinned: its size and its digest, read once for as long as the app runs.
    pub fn check_program(&self) -> Result<(), Trouble> {
        let Some(pin) = self.setup.pin else { return Ok(()) };
        let mut checked = lock(&self.program_checked);
        if *checked {
            return Ok(());
        }
        let path = &self.setup.program;
        if !path.exists() {
            return Err(Trouble::ProgramMissing);
        }
        match verify::size_of(path) {
            Ok(got) if got == pin.bytes => {}
            _ => return Err(Trouble::ProgramWrong),
        }
        match verify::sha256_of(path, &mut |_| {}, &Cancel::new()) {
            Ok(digest) if digest == pin.sha256 => {
                *checked = true;
                Ok(())
            }
            _ => Err(Trouble::ProgramWrong),
        }
    }

    /// The model is there, of the size and the head that was pinned. The digest was checked when it was installed, and the engine reads every tensor when it loads, so a damage that
    /// these two do not see is the engine's to say (`ModelRefused`); reading all of it here at every piece would cost seconds that a person waits.
    pub fn check_model(&self) -> Result<(), Trouble> {
        let path = self.setup.store.path(&self.setup.model);
        // Staged builds also require the installation record from digest verification.
        if self.setup.pin.is_some() {
            use super::store::Standing;
            return match self.setup.store.standing(&self.setup.model) {
                Standing::Installed => Ok(()),
                Standing::Absent | Standing::Partial { .. } => Err(Trouble::ModelMissing),
                Standing::Unreadable(why) => Err(Trouble::ModelUnreadable(why)),
                Standing::Unverified | Standing::Damaged(_) => Err(Trouble::ModelDamaged),
            };
        }
        match verify::quick(&path, self.setup.model.bytes) {
            Ok(_) => Ok(()),
            Err(Wrong::Unreadable(_)) if !path.exists() => Err(Trouble::ModelMissing),
            Err(Wrong::Unreadable(why)) => Err(Trouble::ModelUnreadable(why)),
            Err(_) => Err(Trouble::ModelDamaged),
        }
    }

    /// One run of the program, on `backend`.
    fn once(&self, ticket: &Ticket, samples: &[i16], language: &str, backend: Backend) -> Result<Transcript, Trouble> {
        let limits = self.setup.limits;
        let work = Work::new(&self.setup.work).map_err(|error| Trouble::Disk(io_words::why(&error)))?;
        let sound = work.path().join("speech.wav");
        let list = work.path().join("list.txt");
        let disk = |error: std::io::Error| Trouble::Disk(io_words::why(&error));
        atomic_file::write_quick(&sound, &wav::encode(samples), atomic_file::PRIVATE).map_err(disk)?;
        atomic_file::write_quick(&list, format!("{}\n", sound.display()).as_bytes(), atomic_file::PRIVATE).map_err(disk)?;
        let model = self.setup.store.path(&self.setup.model);
        let mut command = os_exec::command(&self.setup.program);
        command
            .args(&self.setup.leading)
            .args(arguments(&list, &model, language, backend, self.setup.threads))
            .current_dir(work.path())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => Trouble::ProgramMissing,
            _ => Trouble::NotStarted(io_words::why_not_started(&error)),
        })?;
        let output = drain(child.stdout.take(), limits.most_output);
        let errors = drain(child.stderr.take(), limits.most_errors);
        let deadline = Instant::now() + limits.base + Duration::from_secs((samples.len() / RATE as usize) as u64);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {}
                Err(error) => {
                    end(&mut child);
                    return Err(Trouble::Crashed(io_words::why(&error)));
                }
            }
            if let Some(over) = ticket.over() {
                end(&mut child);
                return Err(over);
            }
            if Instant::now() >= deadline {
                end(&mut child);
                return Err(Trouble::TimedOut);
            }
            std::thread::sleep(limits.look);
        };
        // The pipes are closed with the program; a grandchild that holds one open is not waited for past a second.
        let said = output.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
        let complained = errors.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
        answer(status, &said, &complained, &sound)
    }
}

#[derive(Debug, Default)]
struct Session {
    resident: Option<bool>,
    worker: Option<Worker>,
}

const RESIDENT: &str = "--resident-stdio-v1";

/// A release can stage the helper beside the CLI without changing the batch
/// pin. Never execute a file just because it has the right name or a marker.
pub(super) fn companion(exe_dir: &Path, platform: Platform) -> Option<PathBuf> {
    verified_helper(pins::resident_path(exe_dir, platform)?)
}

fn verified_helper(helper: PathBuf) -> Option<PathBuf> {
    let digest = option_env!(stringify!(CURSIO_SPEECH_RESIDENT_SHA256))?;
    if !helper.symlink_metadata().ok()?.is_file() { return None }
    (verify::sha256_of(&helper, &mut |_| {}, &Cancel::new()).ok()? == digest).then_some(helper)
}

/// Version 1 uses a JSON line on stdout after the model loads (type ready, version 1).
/// A ready frame may specify audio="pcm_s16le", rate=16000, channels=1.
/// Without this negotiation v1 means WAV. Each request is an ASCII line
/// "id language bytes" and exactly that many bytes in the negotiated format.
/// One JSON line echoes the numeric id with text and optional error. EOF ends the session.
/// Pipe I/O runs separately so even a process that stops reading audio can be cancelled.
#[derive(Debug)]
struct Worker {
    child: Child,
    pcm: bool,
    automatic: bool,
    warmed: bool,
    input: Option<mpsc::SyncSender<Vec<u8>>>,
    output: mpsc::Receiver<Result<serde_json::Value, Trouble>>,
    id: u64,
    _model: super::store::InUse,
}

fn read_frame(reader: &mut impl BufRead, cap: usize) -> Result<serde_json::Value, Trouble> {
    let mut bytes = Vec::new();
    let count = reader.take(cap as u64 + 1).read_until(b'\n', &mut bytes)
        .map_err(|error| Trouble::Crashed(io_words::why(&error)))?;
    if count > cap { return Err(Trouble::NoAnswer) }
    if bytes.last() != Some(&b'\n') { return Err(Trouble::Crashed(tr!("ended by the system").to_string())) }
    serde_json::from_slice(&bytes).map_err(|_| Trouble::NoAnswer)
}

impl Worker {
    fn start(setup: &Setup, backend: Backend, ticket: Option<&Ticket>, stop: &Cancel) -> Result<Self, Trouble> {
        let helper = setup.helper.as_ref().ok_or(Trouble::ProgramMissing)?;
        if setup.pin.is_some() && verified_helper(helper.clone()).is_none() { return Err(Trouble::ProgramWrong) }
        let mut command = os_exec::command(helper);
        command.args(&setup.leading).arg(RESIDENT).arg("-m").arg(setup.store.path(&setup.model))
            .args(["--backend", backend.word()]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        if let Some(threads) = setup.threads { command.arg("--threads").arg(threads.to_string()); }
        let not_started = |error| Trouble::NotStarted(io_words::why_not_started(&error));
        let child = command.spawn().map_err(not_started)?;
        let (input, requests) = mpsc::sync_channel::<Vec<u8>>(1);
        let (replies, output) = mpsc::sync_channel(1);
        let mut worker = Self { child, pcm: false, automatic: false, warmed: false, input: Some(input), output, id: 0, _model: setup.store.use_model(&setup.model) };
        let mut stdin = worker.child.stdin.take().ok_or(Trouble::NoAnswer)?;
        let mut stdout = BufReader::new(worker.child.stdout.take().ok_or(Trouble::NoAnswer)?);
        let limits = setup.limits;
        std::thread::Builder::new().name("speech-resident".into()).spawn(move || {
            loop {
                let frame = read_frame(&mut stdout, limits.most_output);
                let failed = frame.is_err();
                if replies.send(frame).is_err() || failed { break }
                let Ok(request) = requests.recv() else { break };
                if stdin.write_all(&request).and_then(|()| stdin.flush()).is_err() { break }
            }
        }).map_err(not_started)?;
        let hello = worker.receive(limits, limits.base, || match ticket {
            Some(ticket) => ticket.over(),
            None => stop.is_cancelled().then_some(Trouble::Cancelled),
        })?;
        if hello["type"] == "error" && hello["version"] == 1 {
            let why = graphemes::head(hello["error"].as_str().ok_or(Trouble::NoAnswer)?, 160).to_owned();
            return Err(match hello["kind"].as_str() {
                Some("memory") => Trouble::OutOfMemory,
                Some("backend") => Trouble::Backend(why),
                Some("model") => Trouble::ModelRefused(why),
                _ => Trouble::NoAnswer,
            });
        }
        if hello["type"] != "ready" || hello["version"] != 1 || !hello["error"].is_null() {
            return Err(hello["error"].as_str().and_then(classify).unwrap_or(Trouble::NoAnswer));
        }
        worker.pcm = match hello.get("audio") {
            None => false,
            Some(audio) if audio == "wav" => false,
            Some(audio) if audio == "pcm_s16le" && hello["rate"] == RATE && hello["channels"] == 1 => true,
            _ => return Err(Trouble::NoAnswer),
        };
        worker.automatic = hello["auto"] == true;
        if ticket.is_none() && worker.pcm && worker.automatic && hello["warmup"] == true {
            // Reserve id zero for a short non-silent signal. No capture, transcript,
            // disk file or first-word timing is associated with this exchange.
            let tone: Vec<i16> = (0..RATE / 4).map(|i| if i % 64 < 32 { 128 } else { -128 }).collect();
            let warm = Limits { base: limits.base.min(Duration::from_secs(5)), ..limits };
            let answer = worker.decode(&tone, "auto", warm, || stop.is_cancelled().then_some(Trouble::Cancelled))?;
            worker.warmed = !answer.cut;
        }
        if !worker.alive() { return Err(Trouble::Crashed(tr!("ended by the system").to_string())) }
        Ok(worker)
    }

    fn alive(&mut self) -> bool { matches!(self.child.try_wait(), Ok(None)) }

    fn receive(&self, limits: Limits, timeout: Duration, stop: impl Fn() -> Option<Trouble>) -> Result<serde_json::Value, Trouble> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(over) = stop() { return Err(over) }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() { return Err(Trouble::TimedOut) }
            match self.output.recv_timeout(left.min(limits.look)) {
                Ok(frame) => return frame,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Trouble::Crashed(tr!("ended by the system").to_string())),
            }
        }
    }

    fn recognize(&mut self, ticket: &Ticket, samples: &[i16], language: &str, limits: Limits) -> Result<Transcript, Trouble> {
        self.id += 1;
        self.decode(samples, language, limits, || ticket.over())
    }

    fn decode(&self, samples: &[i16], language: &str, limits: Limits, stop: impl Fn() -> Option<Trouble>) -> Result<Transcript, Trouble> {
        if let Some(over) = stop() { return Err(over) }
        let language = if language.trim().eq_ignore_ascii_case("auto") {
            if !self.automatic { return Err(Trouble::Language) }
            "auto".to_owned()
        } else { super::catalogue::base_language(language).ok_or(Trouble::Language)? };
        let request = if self.pcm {
            let mut frame = format!("{} {language} {}\n", self.id, samples.len() * 2).into_bytes();
            frame.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
            frame
        } else {
            let wav = wav::encode(samples);
            let mut frame = format!("{} {language} {}\n", self.id, wav.len()).into_bytes();
            frame.extend_from_slice(&wav);
            frame
        };
        self.input.as_ref().ok_or(Trouble::NoAnswer)?.try_send(request)
            .map_err(|_| Trouble::Crashed(tr!("ended by the system").to_string()))?;
        let timeout = limits.base + Duration::from_secs((samples.len() / RATE as usize) as u64);
        let reply = self.receive(limits, timeout, stop)?;
        if reply["id"].as_u64() != Some(self.id) { return Err(Trouble::NoAnswer) }
        transcript(&reply, None)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.input.take();
        end(&mut self.child);
    }
}

/// The command line of one run: the list that holds the file, the model, the language and the side that works.
pub fn arguments(list: &Path, model: &Path, language: &str, backend: Backend, threads: Option<u32>) -> Vec<OsString> {
    let mut words: Vec<OsString> = vec!["-q".into(), "--batch".into(), list.into(), "--batch-jsonl".into(), "-m".into(), model.into()];
    if let Some(language) = super::catalogue::base_language(language) {
        words.push("-l".into());
        words.push(language.into());
    }
    words.push("--backend".into());
    words.push(backend.word().into());
    if let Some(threads) = threads {
        words.push("--threads".into());
        words.push(threads.to_string().into());
    }
    words
}

/// Ends the program and waits for it, so that it is not left running or as a defunct one.
fn end(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Reads what a pipe gives, to its end, and keeps the first `cap` bytes of it: the reader is never blocked on, and a program that is loud cannot fill the memory.
fn drain(from: Option<impl Read + Send + 'static>, cap: usize) -> mpsc::Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    let reading = move || {
        let mut kept = Vec::new();
        if let Some(mut from) = from {
            let mut piece = [0u8; 8192];
            loop {
                match from.read(&mut piece) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => {
                        let room = cap.saturating_sub(kept.len());
                        kept.extend_from_slice(&piece[..count.min(room)]);
                    }
                }
            }
        }
        let _ = send.send(kept);
    };
    // A thread that could not be made leaves the receiver with nothing, which is told as no answer.
    let _ = std::thread::Builder::new().name("speech-engine-pipe".into()).spawn(reading);
    receive
}

/// What the program said, as an answer or as the trouble that it was.
fn answer(status: ExitStatus, said: &[u8], complained: &[u8], sound: &Path) -> Result<Transcript, Trouble> {
    let said = String::from_utf8_lossy(said);
    let complained = String::from_utf8_lossy(complained);
    match parse(&said, sound) {
        Parsed::Words(transcript) => Ok(transcript),
        Parsed::Failed(trouble) => Err(trouble),
        Parsed::Nothing => {
            if status.success() {
                return Err(Trouble::NoAnswer);
            }
            Err(classify(&complained).unwrap_or_else(|| Trouble::Crashed(how_it_ended(status, &complained))))
        }
    }
}

/// How a program ended, with the last thing it said on its error line.
fn how_it_ended(status: ExitStatus, complained: &str) -> String {
    let how = match status.code() {
        Some(code) => tr_f!("exit {code}", code = code),
        None => tr!("ended by the system").to_string(),
    };
    match complained.lines().rev().map(str::trim).find(|line| !line.is_empty()) {
        Some(line) => format!("{how}: {}", graphemes::head(line, 160)),
        None => how,
    }
}

/// What the lines of a run hold.
#[derive(Debug, PartialEq)]
enum Parsed {
    Words(Transcript),
    Failed(Trouble),
    Nothing,
}

/// The answer in the engine's JSON lines: a header with the time the load took, and a line with the words (and the engine's word for why there are none, when there are none).
fn parse(lines: &str, sound: &Path) -> Parsed {
    let mut load_ms = None;
    for line in lines.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line.trim()) else { continue };
        if value.get("type").and_then(|kind| kind.as_str()) == Some("batch_header") {
            load_ms = value.get("load_ms").and_then(|ms| ms.as_f64()).map(|ms| ms.clamp(0.0, f64::from(u32::MAX)) as u32);
            continue;
        }
        if !value["text"].is_string() { continue }
        // The line is about the one file that was given; a line about another is not an answer.
        if value.get("file").and_then(|file| file.as_str()).is_some_and(|file| Path::new(file) != sound) {
            continue;
        }
        return match transcript(&value, load_ms) {
            Ok(words) => Parsed::Words(words),
            Err(error) => Parsed::Failed(error),
        };
    }
    Parsed::Nothing
}

fn transcript(value: &serde_json::Value, load_ms: Option<u32>) -> Result<Transcript, Trouble> {
    let text = value["text"].as_str().map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "));
    if let Some(error) = value["error"].as_str() {
        if let Some(text) = text.filter(|text| !text.is_empty() && is_cut_short(error)) {
            return Ok(Transcript { text, load_ms, cut: true });
        }
        return Err(classify(error).unwrap_or_else(|| Trouble::Engine(graphemes::head(error, 160).to_string())));
    }
    Ok(Transcript { text: text.ok_or(Trouble::NoAnswer)?, load_ms, cut: false })
}

/// The two ways the engine ends words early and still gives them: it ran out of room, or it began to say the same again.
fn is_cut_short(error: &str) -> bool {
    let error = error.to_ascii_lowercase();
    error.contains("truncat") || error.contains("repetition") || error.contains("repeat")
}

/// What kind of trouble the engine's words are, where they say.
fn classify(words: &str) -> Option<Trouble> {
    let lower = words.to_ascii_lowercase();
    let line = || graphemes::head(words.lines().rev().map(str::trim).find(|line| !line.is_empty()).unwrap_or(""), 160).to_string();
    if lower.contains("out of memory") || lower.contains("bad_alloc") {
        Some(Trouble::OutOfMemory)
    } else if lower.contains("backend") || lower.contains("vulkan") || lower.contains("cuda") {
        Some(Trouble::Backend(line()))
    } else if lower.contains("gguf") || lower.contains("file not found") || lower.contains("unsupported architecture") || lower.contains("unsupported variant") {
        Some(Trouble::ModelRefused(line()))
    } else if lower.contains("unsupported language") {
        Some(Trouble::Language)
    } else {
        None
    }
}

/// A folder for the sound of one piece, for the person alone, which is gone when this is.
struct Work(PathBuf);

impl Work {
    fn new(base: &Path) -> std::io::Result<Work> {
        atomic_file::fresh_private_folder(base, STEM).map(Work)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Removes the folders of sound that an earlier run left (it was ended while it was on), when they are old enough that no run of this one can be using them.
fn sweep(base: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(base) else { return };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(STEM) {
            continue;
        }
        let old = entry.metadata().and_then(|meta| meta.modified()).ok().and_then(|made| now.duration_since(made).ok()).is_some_and(|age| age >= LEFT_OVER);
        if old && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    #![cfg(unix)]
    use super::*;
    use crate::speech::local::fake_tests::{model_bytes, model_of};
    use crate::testkit::{scratch::Scratch, slack_for};

    /// A host over a script that stands in for the engine, a model of a few thousand bytes that the store holds, and folders of its own.
    struct Rig {
        scratch: Scratch,
        host: Host,
        model: Model,
    }

    fn rig(script: &str) -> Rig {
        rig_with(script, |_| {})
    }

    fn rig_with(script: &str, change: impl FnOnce(&mut Setup)) -> Rig {
        let scratch = Scratch::new("speech_engine");
        let root = scratch.create().to_path_buf();
        let bytes = model_bytes(4096);
        let model = model_of(&bytes);
        let store = Store::new(root.join("store"));
        store.make_dir(&model).expect("a folder for the model");
        std::fs::write(store.path(&model), &bytes).expect("the model");
        let script_path = root.join("engine.sh");
        std::fs::write(&script_path, script).expect("the script");
        let mut setup = Setup::standing_in(&script_path, model, store, root.join("work"));
        change(&mut setup);
        Rig { scratch, host: Host::new(setup), model }
    }

    impl Rig {
        fn path(&self, name: &str) -> PathBuf {
            self.scratch.path().join(name)
        }

        fn silence(&self, samples: usize) -> Vec<i16> {
            vec![100; samples]
        }

        fn work_entries(&self) -> usize {
            std::fs::read_dir(self.path("work")).map(|entries| entries.count()).unwrap_or(0)
        }
    }

    /// The part of every script that finds the file that it was asked about, in `$wav`, and the side it was asked to work on, in `$backend`.
    const READS_ARGUMENTS: &str = r#"
while [ $# -gt 0 ]; do
  case "$1" in
    --batch) list="$2"; shift ;;
    --backend) backend="$2"; shift ;;
    -l) language="$2"; shift ;;
  esac
  shift
done
wav=$(head -n 1 "$list")
"#;

    fn script(body: &str) -> String {
        format!("{READS_ARGUMENTS}\n{body}")
    }

    /// A script that answers as the engine does, with these words.
    fn answers(words: &str) -> String {
        script(&format!(
            "printf '%s\\n' '{{\"type\":\"batch_header\",\"load_ms\":412.5}}'\nprintf '%s\\n' \"{{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"{words}\\\",\\\"mel_ms\\\":1.0}}\"\n"
        ))
    }

    fn ticket(rig: &Rig) -> Ticket {
        rig.host.begin()
    }

    const RESIDENT_SCRIPT: &str = r#"
[ "$1" = --resident-stdio-v1 ] || exit 2
root=$(dirname "$0")
echo "$$" >> "$root/loads"
echo '{"type":"ready","version":1}'
while read -r id lang bytes; do
    count=$(head -c "$bytes" | wc -c)
    [ "$count" -eq "$bytes" ] || exit 3
    printf '{"id":%s,"text":"%s %s"}\n' "$id" "$lang" "$bytes"
done
"#;

    #[test]
    fn resident_loads_once_for_multiple_captures_and_times_only_the_first_words() {
        let rig = rig_with(RESIDENT_SCRIPT, Setup::resident);
        let host = &rig.host;
        assert_eq!(host.state(), None);
        host.prewarm().unwrap();
        // A live PID with a valid greeting is still unproven until its first matching decode.
        assert_eq!(host.state(), Some(RecognizerState::Verified));
        let first = host.begin();
        assert_eq!(host.recognize(&first, &[0; 1600], "en").unwrap().text, "en 3244");
        assert_eq!(host.state(), Some(RecognizerState::Ready));
        let cold = host.times();
        assert!(cold.cold_ms.is_some());
        assert_eq!(cold.warm_ms, None);
        host.prewarm().unwrap();
        host.recognize(&first, &[0; 1600], "en").unwrap();
        assert_eq!(host.times(), cold);
        assert_eq!(host.recognize(&host.begin(), &[0; 800], "ru-RU").unwrap().text, "ru 1644");
        assert!(host.times().warm_ms.is_some());
        assert_eq!(host.times().cold_ms, cold.cold_ms);
        assert_eq!(std::fs::read_to_string(rig.path("loads")).unwrap().lines().count(), 1);
        assert_eq!(host.setup.store.users(), 1);
        assert_eq!(rig.work_entries(), 0);
    }

    #[test]
    fn resident_open_error_arrives_before_exit_and_is_not_a_crash() {
        let rig = rig_with(r#"echo '{"type":"error","version":1,"kind":"model","error":"bad weights"}'
exit 1"#, Setup::resident);
        assert_eq!(rig.host.prewarm(), Err(Trouble::ModelRefused("bad weights".into())));
        assert_eq!(rig.host.setup.store.users(), 0);
    }

    #[test]
    fn optional_warmup_uses_nonzero_pcm_without_consuming_a_capture() {
        let rig = rig_with(r#"
echo '{"type":"ready","version":1,"audio":"pcm_s16le","channels":1,"rate":16000,"auto":true,"warmup":true}'
read -r id lang bytes
[ "$id $lang" = "0 auto" ] || exit 2
[ "$(head -c "$bytes" | LC_ALL=C tr -d '\000' | wc -c)" -gt 0 ] || exit 3
echo '{"id":0,"text":"discard me"}'
while read -r id lang bytes; do
    head -c "$bytes" >/dev/null
    printf '{"id":%s,"text":"%s %s"}\n' "$id" "$id" "$lang"
done
"#, Setup::resident);
        let host = &rig.host;
        host.prewarm().unwrap();
        assert_eq!(host.state(), Some(RecognizerState::Ready));
        assert_eq!(host.times().cold_ms, None);
        assert_eq!(host.times().warm_ms, None);
        for (i, language) in ["auto", ""].into_iter().enumerate() {
            assert_eq!(host.recognize(&host.begin(), &[1], language).unwrap().text, format!("{} auto", i + 1));
        }
    }

    #[test]
    fn raw_pcm_requires_an_explicit_mono_16k_greeting() {
        for rate in [16000, 24000] {
            let hello = format!(r#""version":1,"audio":"pcm_s16le","channels":1,"rate":{rate}"#);
            let script = RESIDENT_SCRIPT.replace(r#""version":1"#, &hello);
            let rig = rig_with(&script, Setup::resident);
            let answer = rig.host.recognize(&ticket(&rig), &[-256, 511], "ru");
            if rate == 16000 { assert_eq!(answer.unwrap().text, "ru 4"); }
            else { assert_eq!(answer, Err(Trouble::NoAnswer)); }
            assert_eq!(rig.work_entries(), 0);
        }
    }

    #[test]
    fn resident_pcm_is_little_endian_and_escaped_replies_keep_their_frame_boundary() {
        let script = r#"
echo '{"type":"ready","version":1,"audio":"pcm_s16le","rate":16000,"channels":1}'
while read -r id lang bytes; do
    [ "$lang $bytes" = "ru 8" ] || exit 2
    [ "$(head -c "$bytes" | od -An -tx1 | tr -d ' \n')" = "00800a00ffffff7f" ] || exit 3
    printf '%s\n' '{"id":'"$id"',"text":"\"Привет\"\\path\n\t\u0001"}'
done
"#;
        let rig = rig_with(script, Setup::resident);
        for _ in 0..2 {
            let heard = rig.host.recognize(&ticket(&rig), &[i16::MIN, 10, -1, i16::MAX], "ru-RU").unwrap();
            assert_eq!(heard.text, "\"Привет\"\\path \u{1}");
        }
        assert_eq!(rig.work_entries(), 0);
    }

    #[test]
    fn empty_pcm_silence_and_a_recoverable_error_leave_the_worker_available() {
        let script = r#"
echo $$ >> "$(dirname "$0")/loads"
echo '{"type":"ready","version":1,"audio":"pcm_s16le","rate":16000,"channels":1}'
while read -r id lang bytes; do
    head -c "$bytes" >/dev/null
    case "$id" in
        1) echo '{"id":1,"text":"","error":"unsupported language"}' ;;
        2) echo '{"id":2,"text":""}' ;;
        3) echo '{"id":3,"text":"next"}' ;;
        *) exit 1 ;;
    esac
done
"#;
        let rig = rig_with(script, Setup::resident);
        let host = &rig.host;
        let claim = host.begin();
        assert_eq!(host.recognize(&claim, &[], "en").unwrap().text, "");
        assert!(!rig.path("loads").exists());
        host.prewarm().unwrap();
        assert_eq!(host.recognize(&claim, &[0; 800], "en").unwrap().text, "");
        assert_eq!(host.state(), Some(RecognizerState::Verified));
        assert_eq!(host.recognize(&claim, &[1], "en"), Err(Trouble::Language));
        assert_eq!(host.recognize(&claim, &[2], "en").unwrap().text, "");
        assert_eq!(host.times(), TranscriptTimes::default());
        assert_eq!(host.recognize(&claim, &[3], "en").unwrap().text, "next");
        assert_eq!(host.state(), Some(RecognizerState::Ready));
        assert_eq!(std::fs::read_to_string(rig.path("loads")).unwrap().lines().count(), 1);
    }

    #[test]
    fn batch_only_prewarm_verifies_without_launching_or_claiming_residency() {
        let rig = rig(&format!("echo launch >> \"$(dirname \"$0\")/batches\"\n{}", answers("cold")));
        let host = &rig.host;
        host.prewarm().unwrap();
        assert!(!rig.path("batches").exists());
        assert_eq!(host.state(), Some(RecognizerState::VerifiedOneShot));
        assert_eq!(host.setup.store.users(), 0);
        for _ in 0..2 {
            assert_eq!(host.recognize(&host.begin(), &[0; 1600], "en").unwrap().text, "cold");
            assert_eq!(host.state(), Some(RecognizerState::VerifiedOneShot));
        }
        assert_eq!(std::fs::read_to_string(rig.path("batches")).unwrap().lines().count(), 2);
        assert!(host.times().cold_ms.is_some());
        assert_eq!(host.times().warm_ms, None);
    }

    #[test]
    fn resident_crash_replays_once_even_on_cpu_and_a_second_crash_stops() {
        for always in [false, true] {
            let crash = if always { "exit 1" } else { "[ -f \"$root/failed\" ] || { touch \"$root/failed\"; exit 1; }" };
            let script = RESIDENT_SCRIPT.replace("    count=", &format!("    {crash}\n    count="));
            let rig = rig_with(&script, |setup| { setup.resident(); setup.backend = Backend::Cpu; });
            let host = &rig.host;
            host.prewarm().unwrap();
            let result = host.recognize(&host.begin(), &[0; 800], "en");
            if always {
                assert!(matches!(result, Err(Trouble::Crashed(_))));
                assert_eq!(host.state(), Some(RecognizerState::Verified));
                assert_eq!(host.times(), TranscriptTimes::default());
            } else {
                assert_eq!(result.unwrap().text, "en 1644");
                assert!(host.times().cold_ms.is_some());
                assert_eq!(host.times().warm_ms, None);
                assert_eq!(host.state(), Some(RecognizerState::Ready));
            }
            assert_eq!(std::fs::read_to_string(rig.path("loads")).unwrap().lines().count(), 2);
        }
    }

    #[test]
    fn loading_needs_an_acknowledgement_and_can_be_cancelled() {
        let rig = rig_with("exec sleep 30\n", Setup::resident);
        let host = &rig.host;
        std::thread::scope(|scope| {
            let running = scope.spawn(|| host.prewarm());
            let deadline = Instant::now() + slack_for(Duration::from_secs(5));
            while host.state() != Some(RecognizerState::Loading) {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(5));
            }
            host.cancel_prewarm();
            assert_eq!(running.join().unwrap(), Err(Trouble::Cancelled));
        });
        assert_eq!(host.state(), Some(RecognizerState::Verified));
        assert_eq!(host.setup.store.users(), 0);
    }

    #[test]
    fn cancellation_interrupts_a_worker_that_stops_reading_audio() {
        let rig = rig_with(&RESIDENT_SCRIPT.replace("    count=", "    echo blocked > \"$root/reading\"\n    exec sleep 30\n    count="), Setup::resident);
        let host = &rig.host;
        host.prewarm().unwrap();
        let claim = host.begin();
        std::thread::scope(|scope| {
            let running = scope.spawn(|| host.recognize(&claim, &rig.silence(500_000), "en"));
            let deadline = Instant::now() + slack_for(Duration::from_secs(5));
            while !rig.path("reading").exists() {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(5));
            }
            claim.cancel();
            assert_eq!(running.join().unwrap(), Err(Trouble::Cancelled));
        });
        assert_eq!(host.state(), Some(RecognizerState::Verified));
        assert_eq!(host.times(), TranscriptTimes::default());
        assert_eq!(host.setup.store.users(), 0);
        assert_eq!(std::fs::read_to_string(rig.path("loads")).unwrap().lines().count(), 1);
    }

    #[test]
    fn malformed_or_stale_frames_never_supply_words() {
        for script in [
            RESIDENT_SCRIPT.replace("\"version\":1", "\"version\":2"),
            RESIDENT_SCRIPT.replace("\"id\":%s", "\"id\":9%s"),
            RESIDENT_SCRIPT.replace("    count=", "    head -c 8192 /dev/zero\n    count="),
        ] {
            let rig = rig_with(&script, |setup| { setup.resident(); setup.limits.most_output = 1024; });
            assert_eq!(rig.host.recognize(&ticket(&rig), &[0; 800], "en"), Err(Trouble::NoAnswer));
            assert_eq!(rig.host.state(), Some(RecognizerState::Verified));
            assert_eq!(rig.host.setup.store.users(), 0);
        }
    }

    #[test]
    fn the_words_and_the_load_time_come_back() {
        let rig = rig(&answers("привет  мир"));
        let heard = rig.host.recognize(&ticket(&rig), &rig.silence(16_000), "ru-RU").expect("words");
        assert_eq!(heard, Transcript { text: "привет мир".into(), load_ms: Some(412), cut: false });
        assert_eq!(rig.work_entries(), 0, "the sound is not kept");
        assert!(!rig.host.busy());
    }

    #[test]
    fn the_engine_is_given_the_file_the_language_and_the_side() {
        let rig = rig(&script(
            "echo \"$backend $language $(wc -c < \"$wav\" | tr -d ' ') $(head -c 4 \"$wav\")\" > \"$(dirname \"$list\")/../../seen.txt\"\nprintf '%s\\n' \"{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"ok\\\"}\"\n",
        ));
        let heard = rig.host.recognize(&ticket(&rig), &rig.silence(8_000), "en").expect("words");
        assert_eq!(heard.text, "ok");
        assert_eq!(std::fs::read_to_string(rig.path("seen.txt")).expect("the log").trim(), format!("auto en {} RIFF", 44 + 16_000));
    }

    #[test]
    fn a_language_the_model_does_not_take_is_refused_before_anything_runs() {
        let rig = rig(&answers("x"));
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "ja"), Err(Trouble::Language));
        // An absent hint is valid and leaves language selection to the recognizer.
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "").unwrap().text, "x");
    }

    #[test]
    fn sound_past_the_bound_is_refused() {
        let rig = rig_with(&answers("x"), |setup| setup.limits.most_samples = 1000);
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1001), "en"), Err(Trouble::TooLong));
        assert!(rig.host.recognize(&ticket(&rig), &rig.silence(1000), "en").is_ok());
    }

    #[test]
    fn a_cancel_ends_the_program_within_a_moment_and_leaves_none_behind() {
        let pid_file_name = "pid.txt";
        let rig = rig(&script("echo $$ > \"$(dirname \"$list\")/../../pid.txt\"\nexec sleep 30\n"));
        let pid_file = rig.path(pid_file_name);
        let claim = ticket(&rig);
        let host = &rig.host;
        let started = Instant::now();
        let outcome = std::thread::scope(|scope| {
            let running = scope.spawn(|| host.recognize(&claim, &rig.silence(1600), "en"));
            // Wait until the program is really running.
            let began = Instant::now();
            while !pid_file.exists() && began.elapsed() < slack_for(Duration::from_secs(5)) {
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(pid_file.exists(), "the program began");
            claim.cancel();
            running.join().expect("the run")
        });
        assert_eq!(outcome, Err(Trouble::Cancelled));
        assert!(started.elapsed() < slack_for(Duration::from_secs(5)), "it did not wait for the program's own end: {:?}", started.elapsed());
        let pid: i32 = std::fs::read_to_string(&pid_file).expect("the pid").trim().parse().expect("a number");
        assert!(!crate::os_process::exists(pid), "the program is ended and gone");
        assert!(!rig.host.busy());
        assert_eq!(rig.work_entries(), 0);
    }

    #[test]
    fn a_new_capture_ends_the_one_before_and_its_late_answer_is_not_given() {
        // The first run answers, but only after a wait; the second begins in the meantime.
        let rig = rig(&script("sleep 0.6\nprintf '%s\\n' \"{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"late\\\"}\"\n"));
        let older = ticket(&rig);
        let host = &rig.host;
        let outcome = std::thread::scope(|scope| {
            let running = scope.spawn(|| host.recognize(&older, &rig.silence(1600), "en"));
            std::thread::sleep(Duration::from_millis(100));
            let newer = host.begin();
            assert_eq!(older.over(), Some(Trouble::Superseded));
            assert!(newer.over().is_none());
            running.join().expect("the run")
        });
        assert_eq!(outcome, Err(Trouble::Superseded));
    }

    #[test]
    fn an_answer_that_comes_as_the_capture_is_cancelled_is_thrown_away() {
        let rig = rig(&answers("never shown"));
        let claim = ticket(&rig);
        claim.cancel();
        assert_eq!(rig.host.recognize(&claim, &rig.silence(1600), "en"), Err(Trouble::Cancelled));
    }

    #[test]
    fn two_calls_of_one_capture_never_have_two_programs_running_together() {
        let rig = rig(&script(
            "marks=\"$(dirname \"$list\")/../../marks.txt\"\necho start >> \"$marks\"\nsleep 0.3\necho end >> \"$marks\"\nprintf '%s\\n' \"{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"done\\\"}\"\n",
        ));
        let host = &rig.host;
        let claim = ticket(&rig);
        let both = std::thread::scope(|scope| {
            let one = scope.spawn(|| host.recognize(&claim, &rig.silence(1600), "en"));
            let two = scope.spawn(|| host.recognize(&claim, &rig.silence(1600), "en"));
            (one.join().expect("one"), two.join().expect("two"))
        });
        assert!(both.0.is_ok() && both.1.is_ok());
        assert_eq!(std::fs::read_to_string(rig.path("marks.txt")).expect("the marks").lines().collect::<Vec<_>>(), ["start", "end", "start", "end"]);
    }

    #[test]
    fn a_capture_that_waits_for_the_program_gives_up_when_it_is_superseded() {
        let rig = rig(&answers("never"));
        let host = &rig.host;
        let waiting_claim = host.begin();
        // Somebody holds the turn, as a program that is running does.
        let held = lock(&host.turn);
        let outcome = std::thread::scope(|scope| {
            let waiting = scope.spawn(|| host.recognize(&waiting_claim, &rig.silence(1600), "en"));
            std::thread::sleep(Duration::from_millis(100));
            assert!(!waiting.is_finished(), "it waits");
            host.begin();
            waiting.join().expect("the waiting call")
        });
        drop(held);
        assert_eq!(outcome, Err(Trouble::Superseded));
        assert_eq!(rig.work_entries(), 0, "it never started a program");
    }

    #[test]
    fn a_graphics_failure_is_run_again_on_the_processor_and_the_next_ones_begin_there() {
        let log = "backends.txt";
        let rig = rig(&script(&format!(
            "echo \"$backend\" >> \"$(dirname \"$list\")/../../{log}\"\nif [ \"$backend\" = auto ]; then echo 'backend error: no device' >&2; exit 1; fi\nprintf '%s\\n' \"{{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"cpu words\\\"}}\"\n"
        )));
        assert_eq!(rig.host.backend(), Backend::Auto);
        let heard = rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en").expect("words on the processor");
        assert_eq!(heard.text, "cpu words");
        assert_eq!(rig.host.backend(), Backend::Cpu);
        rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en").expect("words again");
        assert_eq!(std::fs::read_to_string(rig.path(log)).expect("the log").lines().collect::<Vec<_>>(), ["auto", "cpu", "cpu"]);
    }

    #[test]
    fn a_program_that_is_killed_by_the_system_is_run_again_on_the_processor_once() {
        let rig = rig(&script("if [ \"$backend\" = auto ]; then kill -9 $$; fi\nprintf '%s\\n' \"{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"survived\\\"}\"\n"));
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en").expect("words").text, "survived");
        assert_eq!(rig.host.backend(), Backend::Cpu);
    }

    #[test]
    fn a_failure_on_the_processor_too_is_told_and_is_not_run_a_third_time() {
        let rig = rig(&script("echo \"$backend\" >> \"$(dirname \"$list\")/../../tries.txt\"\necho 'backend error' >&2\nexit 3\n"));
        let outcome = rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en");
        assert!(matches!(outcome, Err(Trouble::Backend(_))), "{outcome:?}");
        assert_eq!(std::fs::read_to_string(rig.path("tries.txt")).expect("the log").lines().count(), 2);
    }

    #[test]
    fn a_program_that_does_not_answer_in_time_is_ended() {
        let rig = rig_with(&script("exec sleep 30\n"), |setup| setup.limits.base = Duration::from_millis(300));
        let began = Instant::now();
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en"), Err(Trouble::TimedOut));
        assert!(began.elapsed() < slack_for(Duration::from_secs(5)));
        assert!(!rig.host.busy());
        assert_eq!(rig.work_entries(), 0);
    }

    #[test]
    fn a_loud_program_cannot_fill_the_memory_and_says_no_answer() {
        let rig = rig_with(&script("head -c 6000000 /dev/zero | tr '\\0' 'x'\necho\n"), |setup| setup.limits.most_output = 10_000);
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en"), Err(Trouble::NoAnswer));
    }

    #[test]
    fn the_engines_words_for_its_failures_are_told_apart() {
        for (said, want) in [
            ("out of memory", Trouble::OutOfMemory),
            ("gguf load error", Trouble::ModelRefused("gguf load error".into())),
            ("unsupported language", Trouble::Language),
        ] {
            let rig = rig(&script(&format!("printf '%s\\n' \"{{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"\\\",\\\"error\\\":\\\"{said}\\\"}}\"\n")));
            assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en"), Err(want), "{said}");
        }
        let rig = rig(&script("printf '%s\\n' \"{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"\\\",\\\"error\\\":\\\"something new\\\"}\"\n"));
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en"), Err(Trouble::Engine("something new".into())));
    }

    #[test]
    fn words_that_the_engine_cut_short_are_given_and_marked() {
        let rig = rig(&script("printf '%s\\n' \"{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"a b\\\",\\\"error\\\":\\\"output truncated\\\"}\"\n"));
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en"), Ok(Transcript { text: "a b".into(), load_ms: None, cut: true }));
    }

    #[test]
    fn a_program_that_says_nothing_readable_is_no_answer_or_a_crash_by_how_it_ended() {
        let plain = rig(&script("echo 'not json at all'\n"));
        assert_eq!(plain.host.recognize(&ticket(&plain), &plain.silence(1600), "en"), Err(Trouble::NoAnswer));
        let rig = rig(&script("echo 'something broke' >&2\nexit 7\n"));
        match rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en") {
            Err(Trouble::Crashed(how)) => assert!(how.contains("exit 7") && how.contains("something broke"), "{how}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_answer_about_another_file_is_not_the_answer() {
        let rig = rig(&script("printf '%s\\n' '{\"file\":\"/somewhere/else.wav\",\"text\":\"wrong\"}'\n"));
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en"), Err(Trouble::NoAnswer));
    }

    #[test]
    fn a_missing_program_is_told_as_missing() {
        let rig = rig_with(&answers("x"), |setup| {
            setup.program = PathBuf::from("/nonexistent/transcribe-cli");
            setup.leading.clear();
        });
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en"), Err(Trouble::ProgramMissing));
        assert_eq!(rig.work_entries(), 0);
    }

    /// The shell of this computer is the program that is pinned: a file that is there already, so that none is written and run in a test.
    fn pin_the_shell(setup: &mut Setup, sha256: &'static str, bytes: Option<u64>) {
        let shell = Path::new("/bin/sh");
        setup.store.adopt(&setup.model, 1, &mut |_| {}, &Cancel::new()).unwrap();
        setup.program = shell.to_path_buf();
        setup.pin = Some(Program { file: "sh", bytes: bytes.unwrap_or_else(|| std::fs::metadata(shell).expect("a shell").len()), sha256 });
    }

    #[test]
    fn a_program_that_is_not_the_pinned_one_is_not_run() {
        let marks = "ran.txt";
        let rig = rig_with(&script(&format!("echo ran > \"$(dirname \"$list\")/../../{marks}\"\n")), |setup| {
            pin_the_shell(setup, "0000000000000000000000000000000000000000000000000000000000000000", None);
        });
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en"), Err(Trouble::ProgramWrong));
        assert!(!rig.path(marks).exists(), "a program that is not the pinned one is not started");
        let rig = rig_with(&answers("x"), |setup| pin_the_shell(setup, "0000000000000000000000000000000000000000000000000000000000000000", Some(5)));
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en"), Err(Trouble::ProgramWrong), "a size that is not the pinned one");
    }

    #[test]
    fn a_program_that_is_the_pinned_one_is_run_and_its_digest_is_read_once() {
        let digest = crate::speech::local::fake_tests::digest(&std::fs::read("/bin/sh").expect("a shell"));
        let rig = rig_with(&answers("pinned"), |setup| pin_the_shell(setup, Box::leak(digest.into_boxed_str()), None));
        assert!(!*lock(&rig.host.program_checked));
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en").map(|heard| heard.text), Ok("pinned".to_string()));
        assert!(*lock(&rig.host.program_checked), "it is remembered, and the next piece does not read the file again");
    }

    #[test]
    fn a_missing_or_damaged_model_is_told_before_the_program_is_run() {
        let rig = rig(&answers("x"));
        let path = rig.host.setup().store.path(&rig.model);
        std::fs::write(&path, b"GGUF but short").expect("a short model");
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en"), Err(Trouble::ModelDamaged));
        std::fs::remove_file(&path).expect("remove");
        assert_eq!(rig.host.recognize(&ticket(&rig), &rig.silence(1600), "en"), Err(Trouble::ModelMissing));
        assert_eq!(rig.work_entries(), 0);
    }

    #[test]
    fn a_model_in_use_is_not_removed_and_is_free_when_the_run_ends() {
        let rig = rig(&script("sleep 0.4\nprintf '%s\\n' \"{\\\"file\\\":\\\"$wav\\\",\\\"text\\\":\\\"held\\\"}\"\n"));
        let host = &rig.host;
        let claim = host.begin();
        let model = rig.model;
        std::thread::scope(|scope| {
            let running = scope.spawn(|| host.recognize(&claim, &rig.silence(1600), "en"));
            std::thread::sleep(Duration::from_millis(150));
            let settings = Store::new(host.setup().store.root());
            assert_eq!(settings.remove(&model), Err(super::super::store::NotRemoved::InUse));
            assert!(running.join().expect("the run").is_ok());
        });
        assert!(host.setup().store.remove(&model).is_ok(), "and is free when it has ended");
    }

    #[test]
    fn folders_of_sound_that_a_crash_left_are_swept_and_new_ones_are_not() {
        let scratch = Scratch::new("speech_sweep");
        let base = scratch.create().to_path_buf();
        for name in ["utterance-1-0", "utterance-1-1", "other-folder"] {
            std::fs::create_dir_all(base.join(name)).expect("folder");
            std::fs::write(base.join(name).join("speech.wav"), b"RIFF").expect("file");
        }
        sweep(&base, SystemTime::now());
        assert!(base.join("utterance-1-0").exists(), "a young one may be in use");
        sweep(&base, SystemTime::now() + LEFT_OVER + Duration::from_secs(60));
        assert!(!base.join("utterance-1-0").exists());
        assert!(!base.join("utterance-1-1").exists());
        assert!(base.join("other-folder").join("speech.wav").exists(), "what is not ours is left alone");
    }

    #[test]
    fn the_command_line_is_what_the_engine_takes() {
        let words = arguments(Path::new("/w/list.txt"), Path::new("/m/model.gguf"), "ru-RU", Backend::Cpu, Some(4));
        let words: Vec<String> = words.iter().map(|word| word.to_string_lossy().into_owned()).collect();
        assert_eq!(words, ["-q", "--batch", "/w/list.txt", "--batch-jsonl", "-m", "/m/model.gguf", "-l", "ru", "--backend", "cpu", "--threads", "4"]);
        let words = arguments(Path::new("l"), Path::new("m"), "en", Backend::Auto, None);
        assert!(!words.iter().any(|word| word == "--threads"));
    }

    #[test]
    fn setup_requires_an_approved_runtime_for_the_system() {
        let store = Store::new("/nonexistent/store");
        for platform in [Platform::WindowsX64, Platform::MacArm, Platform::Other] {
            // A Windows package can now provide its own build-time CLI pin.
            let expected = pins::staged(platform, pins::this_system());
            assert_eq!(Setup::staged(platform, Path::new("/app"), store.clone(), PathBuf::from("/work")).is_some(), expected);
        }
    }

    /// A program is not set up on a system that is older than it was linked for, or that did not say its version, whether or not a row is written for the kind of computer.
    #[test]
    fn the_app_has_no_setup_on_a_system_that_the_program_was_not_made_for() {
        let store = Store::new("/nonexistent/store");
        for system in [None, Some(SystemVersion::new(15, 6)), Some(SystemVersion::new(25, 9))] {
            assert!(Setup::staged_on(Platform::MacArm, system, Path::new("/app"), store.clone(), PathBuf::from("/work")).is_none(), "{system:?}");
        }
    }
}
