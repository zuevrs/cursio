//! What the tests of the API share: a door that writes down every call it is given and answers as the test says, and a VM that has `cursio` and `ui` as a plugin gets them.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value as Json, json};

use super::api::{self, Door};
use super::locked;
use super::support::start_with;
use super::{Limits, Vm};
use crate::plugin_host::Budgets;
use crate::plugin_proto::HostCall;
use crate::testkit::slack_for;

/// A door that keeps what it was asked. It answers `{ "ok": true }`, as the engine does, unless the test has it refuse.
#[derive(Default)]
pub(super) struct Recorder {
    calls: Mutex<Vec<HostCall>>,
    refusal: Mutex<Option<(String, String)>>,
}

impl Door for Recorder {
    fn call(&self, call: HostCall) -> Result<Json, (String, String)> {
        locked(&self.calls).push(call);
        match locked(&self.refusal).clone() {
            Some(refusal) => Err(refusal),
            None => Ok(json!({ "ok": true })),
        }
    }
}

impl Recorder {
    pub(super) fn new() -> Arc<Recorder> {
        Arc::new(Recorder::default())
    }

    /// From now on the door refuses every call with this code and these words.
    pub(super) fn refuse_with(&self, code: &str, words: &str) {
        *locked(&self.refusal) = Some((code.to_string(), words.to_string()));
    }

    /// The calls that reached the door, the oldest first.
    pub(super) fn heard(&self) -> Vec<HostCall> {
        locked(&self.calls).clone()
    }
}

/// The limits that a plugin is held to (`api::limits`), with a call that has time to build a document of thousands of nodes on a machine that is busy.
pub(super) fn plugin_limits() -> Limits {
    let mut limits = api::limits(&Budgets::default());
    limits.call = slack_for(Duration::from_secs(30));
    limits.load = slack_for(Duration::from_secs(30));
    limits
}

/// A VM of the script `main`, with the functions of `cursio` that `api::natives` gives on `door`, and `plugin_limits`.
pub(super) fn start_on(name: &str, main: &str, door: &Arc<Recorder>) -> Vm {
    start_with(name, main, plugin_limits(), api::natives(door.clone())).expect("the plugin starts")
}
