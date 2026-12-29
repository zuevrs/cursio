//! Luau, the language of the plugins that draw in the window with no program of their own.
//!
//! A plugin of that kind is a folder of `.luau` files. Each runs in a VM of its own on a thread of its own, so that the window never waits for a script and one
//! plugin cannot reach another's state. The engine is `mlua` on Luau (the `luau` feature, which the default features turn on and the session server does not: it is C++, and a
//! plugin runs in the window and nowhere else). There is no native code generation in it, so it needs no memory that may be executed. The callers are `cursio plugin check`
//! (`plugin_check`, b2709) and the window's own half (`luau_window`, b2711), which starts each plugin from the code that it read once (`Spec::bundle`) and keeps it under the
//! breaker (`runner`); what a thread that may wait does not use (`Pending::poll`, `Vm::is_gone`) is built for the tests only and is not left to `allow(dead_code)`. The VM is
//! held to this:
//!
//! - Memory: a cap on every byte the VM allocates, the engine's own tables and libraries included (`Limits::memory`).
//! - Time: a deadline for the load and for each call (`Limits::load`, `Limits::call`). The engine's interrupt reads the clock at the safepoints of Luau code (a call,
//!   a return, the back edge of a loop) and, once the deadline is past, raises an error at every one of them, so that `pcall` and a coroutine cannot take the plugin
//!   beyond it. The engine's own libraries have safepoints too (the pattern matcher has one at each step, `table.sort` calls the plugin's function), so a pattern that
//!   backtracks for ever is stopped like a loop. A call that is stuck inside a function of the program, where there is none, is given up by the caller after
//!   `Limits::grace`: the caller is never held, the VM takes no more work, and its thread ends when that call returns.
//! - What it can name: the libraries `table`, `string`, `math`, `utf8`, `bit32`, `coroutine` and `os` (the clock and the date only) and the plain functions of the
//!   base library. No `io`, no `package`, no `debug`, no `loadstring`, no function of the environment. `require` reads the `.luau` files of the plugin's own folder and
//!   nothing else (`modules`). Nothing in the VM opens a file, a connection or a program, and the window has no HTTP client to lend it: the only way out of the VM
//!   is the table `cursio`, whose functions the program puts there (`Spec::natives`) and which a plugin cannot change.
//! - What crosses: values go in and out as JSON, up to a depth, a count of values and a count of bytes (`convert`).
//! - What it can call and make: `cursio.place` and `cursio.panel` are the calls that a plugin that is a program makes (`ui.place.set`, `ui.panel.set`), read as a program's are and
//!   answered at one door (`api`); `ui.col`, `ui.text` and the rest are builders of the nodes of a document, which is finished and held to a panel's budget at the call
//!   (`ui`, `document`). A plugin that fails is held to the circuit breaker that a program is (`runner`, `plugin_host::breaker`), and told in the same words (`told`).
//!
//! A VM takes one call at a time: `Vm::submit` answers `Failure::Busy` while another is running, and the caller keeps what it wants to say until the answer is
//! in, as the window does with a plugin that is another program.

use std::collections::VecDeque;
use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
#[cfg(test)]
use std::sync::mpsc::TryRecvError;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value as Json;

use crate::plugin_host::luau_files::Bundle;

pub mod api;
mod convert;
pub mod document;
mod modules;
// The supervisor that keeps a plugin running in the window: the breaker and the restarts (`luau_window`).
pub mod runner;
mod sandbox;
pub mod told;
mod ui;
mod vm_thread;

pub use convert::DataCaps;

/// How long dropping a VM waits for its thread to end. A thread that is idle ends at once and one that runs Luau code at its next safepoint; one that is inside a function
/// that nothing stops ends by itself when that returns, and its owner (the window's thread, as a rule) is not held for it.
const DROP_WAIT: Duration = Duration::from_millis(50);

/// How often dropping a VM looks again at whether its thread has ended, while it waits.
const DROP_STEP: Duration = Duration::from_micros(200);

/// The stack of a VM's thread. Luau keeps its own stack on the heap; this is for the engine's C code (the compiler, the pattern matcher) and the host's.
const STACK_BYTES: usize = 4 << 20;

/// What the host holds a VM to. The defaults suit a plugin that draws a card; a plugin that is given more is the decision of whoever starts it.
#[derive(Clone, Debug)]
pub struct Limits {
    /// Bytes that the VM may hold at once, the engine's own tables and libraries included.
    pub memory: usize,
    /// How long one call into the plugin may run, from the moment the VM's thread takes it up.
    pub call: Duration,
    /// How long the load may run: the entry file and every file it requires, with their top-level code.
    pub load: Duration,
    /// How much longer than `call` (or `load`) the caller waits for an answer before it gives the thread up. The engine stops Luau code at the deadline itself;
    /// this is for a call that is inside a function of the program (`Native`), where nothing can stop it.
    pub grace: Duration,
    /// The largest `.luau` file that is read.
    pub source_bytes: usize,
    /// How many lines of `print` are kept (the newest) and how long a line may be, in characters.
    pub log_lines: usize,
    pub log_line_chars: usize,
    /// What a value that goes into the VM or comes out of it may hold.
    pub data: DataCaps,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            memory: 64 << 20,
            call: Duration::from_secs(2),
            load: Duration::from_secs(5),
            grace: Duration::from_secs(1),
            source_bytes: 1 << 20,
            log_lines: 200,
            log_line_chars: 400,
            data: DataCaps::default(),
        }
    }
}

/// Why a start or a call did not give a value. The texts are the host's own and for a log; the window words them for a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The load or the call ran past its deadline, or the VM did not answer within the grace after it.
    Deadline,
    /// The VM reached its memory cap.
    Memory,
    /// The script's own error: a syntax error, an `error(...)`, a mistake at run time. The text is the engine's, with the place in the file.
    Script(String),
    /// The plugin has no function of that name.
    Missing(String),
    /// A value could not cross: a function, a table that holds itself, a list with a hole, text that is not UTF-8, more than the caps allow. The text names the place.
    Data(String),
    /// The plugin's folder or its entry file could not be used, or the thread could not be started.
    Files(String),
    /// A call is running; the VM takes one at a time.
    Busy,
    /// The VM has ended: it was given up, or its thread stopped.
    Gone,
}

impl fmt::Display for Failure {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Deadline => write!(out, "the plugin ran out of time"),
            Failure::Memory => write!(out, "the plugin ran out of memory"),
            Failure::Script(why) => write!(out, "the plugin's script failed: {why}"),
            Failure::Missing(name) => write!(out, "the plugin has no function {name}"),
            Failure::Data(why) => write!(out, "a value could not cross to or from the plugin: {why}"),
            Failure::Files(why) => write!(out, "{why}"),
            Failure::Busy => write!(out, "the plugin is busy with a call"),
            Failure::Gone => write!(out, "the plugin's VM has ended"),
        }
    }
}

impl std::error::Error for Failure {}

/// A function of the program that a plugin may call as `cursio.NAME(value)`. It runs on the VM's thread, takes the value as JSON and answers with JSON or with the text of
/// an error, which the plugin sees as a Lua error (it may `pcall` it). The deadline cannot stop it, so it must not wait for long on anything.
#[derive(Clone)]
pub struct Native {
    name: &'static str,
    run: Arc<dyn Fn(Json) -> Result<Json, String> + Send + Sync>,
}

impl Native {
    pub fn new(name: &'static str, run: impl Fn(Json) -> Result<Json, String> + Send + Sync + 'static) -> Native {
        Native { name, run: Arc::new(run) }
    }
}

/// Everything a VM is started from.
pub struct Spec {
    /// A short name for the thread, which shows in a sample of the process.
    pub name: String,
    /// The plugin's folder: the only place the host reads from, when no `bundle` is given.
    pub folder: PathBuf,
    /// The code of the plugin as it was read once (`Bundle`): when it is given, `require` serves these bytes and the folder is never looked at again, so that the code that runs is the
    /// code that an approval was judged against (b2711). The window starts every plugin from one.
    pub bundle: Option<Arc<Bundle>>,
    /// The first module to run, as `require` names modules: the folder's path to the file, with no extension (`main` is `main.luau`).
    pub entry: String,
    /// The functions of the program that the plugin may call, as members of the table `cursio`.
    pub natives: Vec<Native>,
    pub limits: Limits,
}

impl Spec {
    pub fn new(name: impl Into<String>, folder: impl Into<PathBuf>) -> Spec {
        Spec { name: name.into(), folder: folder.into(), bundle: None, entry: "main".to_string(), natives: Vec::new(), limits: Limits::default() }
    }
}

/// What the caller and the VM's thread both read and write.
struct Shared {
    /// A call is in flight: set by `submit`, cleared by the thread before it answers.
    busy: AtomicBool,
    /// The caller gave the thread up, or the VM was dropped while it ran.
    stuck: AtomicBool,
    /// The VM is being dropped or given up: whatever runs unwinds at its next safepoint.
    stop: AtomicBool,
    /// The thread has ended.
    gone: AtomicBool,
    /// The bytes the VM held when its last call ended.
    memory: AtomicUsize,
    log: Mutex<VecDeque<String>>,
    /// How many lines the plugin has printed in all: `log` keeps only the newest of them, and this says which ones it holds (`Vm::printed_since`).
    printed: AtomicUsize,
    modules: Mutex<Vec<String>>,
}

impl Shared {
    fn new() -> Shared {
        Shared {
            busy: AtomicBool::new(false),
            stuck: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            gone: AtomicBool::new(false),
            memory: AtomicUsize::new(0),
            log: Mutex::new(VecDeque::new()),
            printed: AtomicUsize::new(0),
            modules: Mutex::new(Vec::new()),
        }
    }

    /// The VM will take no more work, and what runs in it is stopped as soon as the engine can.
    fn give_up(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.stuck.store(true, Ordering::SeqCst);
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One call to run on the VM's thread, and where its answer goes.
struct Job {
    function: String,
    argument: Json,
    reply: Sender<Result<Json, Failure>>,
}

/// The name of a function a plugin defines: what a Lua global can be called with no quoting.
fn plain_name(name: &str) -> bool {
    let mut chars = name.chars();
    name.len() <= 64
        && chars.next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|next| next.is_ascii_alphanumeric() || next == '_')
}

/// A running VM: a plugin's script on a thread of its own. Dropping it stops the thread.
pub struct Vm {
    shared: Arc<Shared>,
    jobs: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
    limits: Limits,
}

impl Vm {
    /// Makes the VM, loads the plugin's entry file in it and returns when that has run. It waits for as long as the load may take, so a caller that must not
    /// wait (the window's own thread) starts a VM from another one.
    pub fn start(spec: Spec) -> Result<Vm, Failure> {
        let limits = spec.limits.clone();
        let shared = Arc::new(Shared::new());
        let (jobs, inbox) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let name = format!("luau {}", crate::graphemes::head(&spec.name, 24));
        let thread = thread::Builder::new()
            .name(name)
            .stack_size(STACK_BYTES)
            .spawn({
                let shared = shared.clone();
                move || vm_thread::run(spec, shared, inbox, ready)
            })
            .map_err(|error| Failure::Files(format!("the plugin's thread could not be started: {}", crate::io_words::why(&error))))?;
        match started.recv_timeout(limits.load + limits.grace) {
            Ok(Ok(())) => Ok(Vm { shared, jobs: Some(jobs), thread: Some(thread), limits }),
            Ok(Err(failure)) => {
                let _ = thread.join();
                Err(failure)
            }
            Err(RecvTimeoutError::Timeout) => {
                shared.give_up();
                Err(Failure::Deadline)
            }
            Err(RecvTimeoutError::Disconnected) => {
                let _ = thread.join();
                Err(Failure::Gone)
            }
        }
    }

    /// Sends a call of the plugin's global function `function` with `argument` and returns at once. `Pending` says when the answer is in.
    pub fn submit(&self, function: &str, argument: Json) -> Result<Pending, Failure> {
        if self.shared.gone.load(Ordering::SeqCst) || self.shared.stuck.load(Ordering::SeqCst) {
            return Err(Failure::Gone);
        }
        if !plain_name(function) {
            return Err(Failure::Missing(function.to_string()));
        }
        if self.shared.busy.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return Err(Failure::Busy);
        }
        let (reply, answer) = mpsc::channel();
        let sent = self.jobs.as_ref().map(|jobs| jobs.send(Job { function: function.to_string(), argument, reply }));
        if !matches!(sent, Some(Ok(()))) {
            self.shared.busy.store(false, Ordering::SeqCst);
            return Err(Failure::Gone);
        }
        Ok(Pending {
            answer,
            give_up_at: Instant::now() + self.limits.call + self.limits.grace,
            shared: self.shared.clone(),
            #[cfg(test)]
            finished: false,
        })
    }

    /// `submit` and wait. For a caller that is not the window's thread (a test, a command).
    pub fn call(&self, function: &str, argument: Json) -> Result<Json, Failure> {
        self.submit(function, argument)?.wait()
    }

    /// The lines the plugin has printed, the oldest first. Only the newest `Limits::log_lines` are kept.
    pub fn log(&self) -> Vec<String> {
        locked(&self.shared.log).iter().cloned().collect()
    }

    /// The lines printed after the first `seen` of them that are still kept, and how many have been printed in all: a caller that keeps the second number and gives it back is given each
    /// line once, however many there were (a plugin that printed more than the log keeps loses the oldest, and the caller is not given what was lost twice).
    pub fn printed_since(&self, seen: usize) -> (Vec<String>, usize) {
        let log = locked(&self.shared.log);
        let total = self.shared.printed.load(Ordering::SeqCst);
        let first_kept = total.saturating_sub(log.len());
        let skip = seen.saturating_sub(first_kept).min(log.len());
        (log.iter().skip(skip).cloned().collect(), total)
    }

    /// The bytes the VM held when its last call ended.
    pub fn memory(&self) -> usize {
        self.shared.memory.load(Ordering::SeqCst)
    }

    /// The files that have been loaded, as the folder's path to each, in the order they ran.
    pub fn modules(&self) -> Vec<String> {
        locked(&self.shared.modules).clone()
    }

    /// Whether the VM can no longer take a call.
    #[cfg(test)]
    pub fn is_gone(&self) -> bool {
        self.shared.gone.load(Ordering::SeqCst) || self.shared.stuck.load(Ordering::SeqCst)
    }
}

impl Drop for Vm {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        drop(self.jobs.take());
        let Some(thread) = self.thread.take() else { return };
        let began = Instant::now();
        while !thread.is_finished() && began.elapsed() < DROP_WAIT {
            thread::sleep(DROP_STEP);
        }
        if thread.is_finished() {
            let _ = thread.join();
        } else {
            // It is inside a call that nothing stops. It ends by itself when that call returns.
            self.shared.give_up();
        }
    }
}

/// A call that has been sent. `poll` is for the window's thread (it never waits), `wait` for a thread that may.
pub struct Pending {
    answer: Receiver<Result<Json, Failure>>,
    give_up_at: Instant,
    shared: Arc<Shared>,
    #[cfg(test)]
    finished: bool,
}

impl Pending {
    /// The answer, once it is in; `None` while the call runs and after the answer was taken. Past the grace after the deadline it answers `Failure::Deadline`
    /// and the VM is given up.
    #[cfg(test)]
    pub fn poll(&mut self) -> Option<Result<Json, Failure>> {
        if self.finished {
            return None;
        }
        let answer = match self.answer.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Disconnected) => Err(Failure::Gone),
            Err(TryRecvError::Empty) if Instant::now() >= self.give_up_at => {
                self.shared.give_up();
                Err(Failure::Deadline)
            }
            Err(TryRecvError::Empty) => return None,
        };
        self.finished = true;
        Some(answer)
    }

    /// Waits for the answer, for no longer than the deadline and the grace after it.
    pub fn wait(self) -> Result<Json, Failure> {
        let left = self.give_up_at.saturating_duration_since(Instant::now());
        match self.answer.recv_timeout(left) {
            Ok(answer) => answer,
            Err(RecvTimeoutError::Timeout) => {
                self.shared.give_up();
                Err(Failure::Deadline)
            }
            Err(RecvTimeoutError::Disconnected) => Err(Failure::Gone),
        }
    }
}

#[cfg(test)]
mod engine_tests;
#[cfg(test)]
mod support;
#[cfg(test)]
mod convert_tests;
#[cfg(test)]
mod limits_tests;
#[cfg(test)]
mod modules_tests;
#[cfg(test)]
mod natives_tests;
#[cfg(test)]
mod reach_tests;
#[cfg(test)]
mod sandbox_tests;
#[cfg(test)]
mod rig;
#[cfg(test)]
mod ui_tests;
#[cfg(test)]
mod document_tests;
#[cfg(test)]
mod api_tests;
#[cfg(test)]
mod runner_tests;
// The guide page of the Luau API is held to the code that it describes (b2710).
#[cfg(test)]
mod guide_tests;
// A VM started from the code that was read once (`Bundle`): what is written to the folder after is not what loads (b2711).
#[cfg(test)]
mod bundle_tests;
