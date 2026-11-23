//! What runs on a VM's own thread: the VM is made here, the plugin is loaded here and its calls run here, one after the other. Nothing of the VM leaves this thread
//! (an `mlua::Lua` is not `Send` in this build, and that is the point), so everything that crosses to the caller is JSON or a `Failure`.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use mlua::{Error, Value};
use serde_json::Value as Json;

use super::convert::{self, Refused};
use super::sandbox::{self, Clock, Opened};
use super::{Failure, Job, Limits, Shared, Spec};

/// How much of an engine error is kept in a `Failure::Script`, in characters.
pub(super) const MOST_SCRIPT_TEXT: usize = 1200;

/// What an error of the engine is, to a caller.
pub(super) fn failure(error: &Error) -> Failure {
    match error {
        Error::MemoryError(_) => Failure::Memory,
        Error::CallbackError { cause, .. } => failure(cause),
        Error::RuntimeError(text) => Failure::Script(crate::graphemes::head(text, MOST_SCRIPT_TEXT).to_string()),
        Error::SyntaxError { message, .. } => Failure::Script(crate::graphemes::head(message, MOST_SCRIPT_TEXT).to_string()),
        other => Failure::Script(crate::graphemes::head(&other.to_string(), MOST_SCRIPT_TEXT).to_string()),
    }
}

fn failure_of(refused: Refused) -> Failure {
    match refused {
        Refused::Data(why) => Failure::Data(why),
        Refused::Engine(error) => failure(&error),
    }
}

/// Marks the thread as ended when it returns or unwinds.
struct GoneOnExit(Arc<Shared>);

impl Drop for GoneOnExit {
    fn drop(&mut self) {
        self.0.gone.store(true, Ordering::SeqCst);
    }
}

pub(super) fn run(spec: Spec, shared: Arc<Shared>, inbox: Receiver<Job>, ready: Sender<Result<(), Failure>>) {
    let _gone = GoneOnExit(shared.clone());
    let clock = Clock::new();
    let opened = match sandbox::open(&spec, &shared, &clock) {
        Ok(opened) => opened,
        Err(failure) => {
            let _ = ready.send(Err(failure));
            return;
        }
    };
    let loaded = opened.load(&spec.entry, &clock, spec.limits.load);
    shared.memory.store(opened.lua.used_memory(), Ordering::SeqCst);
    if let Err(failure) = loaded {
        let _ = ready.send(Err(failure));
        return;
    }
    let _ = ready.send(Ok(()));
    while let Ok(job) = inbox.recv() {
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        let answer = opened.serve(&job, &clock, &spec.limits);
        shared.memory.store(opened.lua.used_memory(), Ordering::SeqCst);
        // Cleared before the answer is sent, so that a caller that has the answer can send the next call at once.
        shared.busy.store(false, Ordering::SeqCst);
        let _ = job.reply.send(answer);
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
    }
}

impl Opened {
    /// Runs the entry module under the load's deadline.
    fn load(&self, entry: &str, clock: &Clock, budget: Duration) -> Result<(), Failure> {
        clock.arm(budget);
        let outcome = self.require.call::<Value>(entry.to_string());
        let overran = clock.tripped();
        clock.disarm();
        match outcome {
            _ if overran => Err(Failure::Deadline),
            Ok(_) => Ok(()),
            Err(error) => Err(failure(&error)),
        }
    }

    /// Runs one call under the call's deadline. A call that went past it fails with `Deadline` whatever the plugin made of the error (it may have caught it and gone on).
    fn serve(&self, job: &Job, clock: &Clock, limits: &Limits) -> Result<Json, Failure> {
        clock.arm(limits.call);
        let outcome = self.call(&job.function, &job.argument, limits);
        let overran = clock.tripped();
        clock.disarm();
        let answer = if overran { Err(Failure::Deadline) } else { outcome };
        if matches!(answer, Err(Failure::Memory | Failure::Deadline)) {
            // What the failed call left behind is garbage by now; collected at once, the VM is not left near its cap by it.
            let _ = self.lua.gc_collect();
        }
        answer
    }

    fn call(&self, function: &str, argument: &Json, limits: &Limits) -> Result<Json, Failure> {
        // Raw: only what the plugin itself defined is an entry point, never a function of the base library.
        let Value::Function(target) = self.lua.globals().raw_get::<Value>(function).map_err(|error| failure(&error))? else {
            return Err(Failure::Missing(function.to_string()));
        };
        let argument = convert::from_json(&self.lua, argument, &limits.data).map_err(failure_of)?;
        let result: Value = target.call(argument).map_err(|error| failure(&error))?;
        convert::to_json(&result, &limits.data).map_err(failure_of)
    }
}
