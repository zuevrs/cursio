//! A plugin of Luau code as the host keeps it: started, called, and held to the circuit breaker that stands in front of a plugin that is a program.
//!
//! A program that fails (it exits, it does not answer in time, it grows past its memory) is stopped and started again after a second, then after two, and when it has failed
//! three times within a minute it stays down until the person turns it off and on (`plugin_host::breaker::strike`, the one function that both kinds of plugin are held to,
//! with the same `Budgets`). A VM is held to it the same way: the failures that a program has have their VM kinds (`Failure`): a call that ran past its deadline, a VM that ran out of
//! memory or ended, a load that did not work. An error that a script raised in a call that was made to it is told to whoever asked and the plugin stays up, as a program that answers
//! with an error does; and a folder or an entry file that cannot be used trips the breaker at once, for starting again changes nothing.
//!
//! The runner is a plain value that is given the time (`now`) and does nothing of its own: whoever owns it (the window's supervisor) starts it, calls it, and ticks it. `call` waits for
//! the VM, as `Vm::call` does, and is for a thread that may wait; `begin` and `settle` are the same call in two parts for one that may not (`begin` sends, the `Pending` is polled, and
//! `settle` hands its answer to the breaker).

use std::time::Instant;

use serde_json::Value as Json;

use crate::plugin_host::Budgets;
use crate::plugin_host::breaker::{self, Verdict};
use crate::plugin_proto::{ERR_REFUSED, PluginStatus};

use super::told::{self, Told};
use super::{Failure, Pending, Spec, Vm};

/// Where in its life a failure came: the plugin was being loaded, or a call that was made to it was running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Load,
    Call,
}

/// What a failure costs the plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cost {
    /// It is told to whoever asked and nothing else happens.
    Nothing,
    /// The VM is dropped and the breaker counts a failure (`Verdict::Restart` or `Verdict::Trip`).
    Strike,
    /// The VM is dropped and the breaker trips: starting again would fail the same way.
    Permanent,
}

/// What `failure` costs a plugin in `phase`. Every failure of a VM is named here (there is no `_`), so a new one has to be given its cost before the code builds.
pub fn cost(failure: &Failure, phase: Phase) -> Cost {
    match (failure, phase) {
        (Failure::Files(_), _) => Cost::Permanent,
        (Failure::Deadline | Failure::Memory | Failure::Gone, _) => Cost::Strike,
        (Failure::Script(_) | Failure::Missing(_) | Failure::Data(_) | Failure::Busy, Phase::Load) => Cost::Strike,
        (Failure::Script(_) | Failure::Missing(_) | Failure::Data(_) | Failure::Busy, Phase::Call) => Cost::Nothing,
    }
}

/// How the plugin stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Not started, or stopped by `stop`.
    Off,
    Running,
    /// It failed and is started again by the first `tick` at or after `at`.
    Waiting { reason: String, at: Instant },
    /// The breaker tripped: it stays down until `enable`.
    Failed { reason: String },
}

enum State {
    Off,
    Running(Vm),
    Waiting { reason: String, at: Instant },
    Failed { reason: String },
}

/// A plugin of Luau code, with the VM that runs it while it runs.
pub struct Runner {
    /// A new `Spec` for each start: the natives of a VM are its own, so they are made again with it.
    make: Box<dyn Fn() -> Spec + Send>,
    budgets: Budgets,
    strikes: Vec<Instant>,
    state: State,
    /// A call was sent to the VM that runs now (`begin`) and its answer has not been settled. What a call comes to is counted against the VM it was sent to, so this is
    /// put out when that VM is dropped, whether by `stop`, by a start, or by a failure: an answer that comes after is told to whoever asked and counts for nothing.
    sent: bool,
    /// How many VMs this runner has made: a caller that reads what the VM printed starts from the beginning when this is another number.
    starts: u32,
}

impl Runner {
    /// A plugin that is not started. `make` gives the `Spec` of each start.
    pub fn new(budgets: Budgets, make: impl Fn() -> Spec + Send + 'static) -> Runner {
        Runner { make: Box::new(make), budgets, strikes: Vec::new(), state: State::Off, sent: false, starts: 0 }
    }

    /// How many VMs have been made for the plugin, the one that runs among them.
    pub fn starts(&self) -> u32 {
        self.starts
    }

    /// What the VM that runs has printed after the first `seen` lines, and how many it has printed in all (`Vm::printed_since`); nothing while there is no VM.
    pub fn printed_since(&self, seen: usize) -> (Vec<String>, usize) {
        match &self.state {
            State::Running(vm) => vm.printed_since(seen),
            _ => (Vec::new(), seen),
        }
    }

    pub fn standing(&self) -> Standing {
        match &self.state {
            State::Off => Standing::Off,
            State::Running(_) => Standing::Running,
            State::Waiting { reason, at } => Standing::Waiting { reason: reason.clone(), at: *at },
            State::Failed { reason } => Standing::Failed { reason: reason.clone() },
        }
    }

    /// The status that the plugin's card shows: a plugin that is waiting to be started again is `Failed` with its reason, as a program is.
    pub fn status(&self) -> PluginStatus {
        match &self.state {
            State::Off => PluginStatus::Off,
            State::Running(_) => PluginStatus::Running,
            State::Waiting { reason, .. } | State::Failed { reason } => PluginStatus::Failed(reason.clone()),
        }
    }

    /// The plugin is turned on, or the plugins are loaded again: what the breaker counted is forgotten and the VM is made. It waits for the load.
    pub fn enable(&mut self, now: Instant) -> Result<(), Told> {
        self.strikes.clear();
        self.start(now)
    }

    /// The plugin is turned off: the VM is dropped and nothing starts it again, not even the answer of a call that was still running.
    pub fn stop(&mut self) {
        self.state = State::Off;
        self.sent = false;
    }

    /// Starts the plugin again when it has waited out the breaker's delay. Nothing happens before that, or when the plugin is not waiting. A start that fails is a failure like any
    /// other and is read from `standing`.
    pub fn tick(&mut self, now: Instant) {
        if matches!(&self.state, State::Waiting { at, .. } if now >= *at) {
            let _ = self.start(now);
        }
    }

    /// Sends a call of the plugin's function and returns at once. The caller polls the `Pending` and hands what it says to `settle`.
    pub fn begin(&mut self, function: &str, argument: Json, now: Instant) -> Result<Pending, Told> {
        let State::Running(vm) = &self.state else {
            return Err(self.not_running());
        };
        match vm.submit(function, argument) {
            Ok(pending) => {
                self.sent = true;
                Ok(pending)
            }
            Err(failure) => Err(self.failed(failure, Phase::Call, now)),
        }
    }

    /// The answer of a call that `begin` sent: the value, or what it comes to (`told::of_failure`), with the breaker told of it when it costs the plugin something. That is
    /// done only while the VM that was called is the one that runs: when the plugin was turned off or started again before the answer came, the failure of the call that was
    /// cut off is told to whoever asked and nothing else happens, so that an answer that comes late does not start a plugin that a person turned off.
    pub fn settle(&mut self, outcome: Result<Json, Failure>, now: Instant) -> Result<Json, Told> {
        let counts = std::mem::take(&mut self.sent);
        outcome.map_err(|failure| if counts { self.failed(failure, Phase::Call, now) } else { told::of_failure(&failure) })
    }

    /// `begin`, wait for the answer, `settle`. For a thread that may wait for as long as the call may run and the grace after it. A failure is dated `now`, the time that the
    /// call was made at; a caller that needs it dated by the time the answer came uses `begin` and `settle` and gives `settle` that time.
    pub fn call(&mut self, function: &str, argument: Json, now: Instant) -> Result<Json, Told> {
        let outcome = self.begin(function, argument, now)?.wait();
        self.settle(outcome, now)
    }

    fn start(&mut self, now: Instant) -> Result<(), Told> {
        self.state = State::Off;
        self.sent = false;
        self.starts += 1;
        match Vm::start((self.make)()) {
            Ok(vm) => {
                self.state = State::Running(vm);
                Ok(())
            }
            Err(failure) => Err(self.failed(failure, Phase::Load, now)),
        }
    }

    /// What `failure` is to whoever asked, and what it costs the plugin: the VM is dropped and the breaker counts it, or nothing else happens.
    fn failed(&mut self, failure: Failure, phase: Phase, now: Instant) -> Told {
        let told = told::of_failure(&failure);
        let permanent = match cost(&failure, phase) {
            Cost::Nothing => return told,
            Cost::Strike => false,
            Cost::Permanent => true,
        };
        let reason = failure.to_string();
        self.sent = false;
        self.state = match breaker::strike(&mut self.strikes, &self.budgets, now, permanent) {
            Verdict::Restart(wait) => State::Waiting { reason, at: now + wait },
            Verdict::Trip => State::Failed { reason },
        };
        told
    }

    /// The refusal of a call to a plugin that has no VM, in words that say why.
    fn not_running(&self) -> Told {
        let words = match &self.state {
            State::Off => "the plugin is not running".to_string(),
            State::Running(_) => "the plugin is running".to_string(),
            State::Waiting { reason, .. } => format!("the plugin failed ({reason}) and is started again soon"),
            State::Failed { reason } => format!("the plugin failed ({reason}) and stays down until it is turned off and on"),
        };
        Told::new(ERR_REFUSED, words)
    }
}
