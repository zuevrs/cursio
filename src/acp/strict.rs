//! Strict mode (fix135): every line that Cursio builds for an agent is checked against the schema of the Agent Client Protocol, as a real adapter
//! checks it (the validators of `@agentclientprotocol/sdk` answer `-32602 Invalid params` to a request that does not fit).
//!
//! WHY. A stand-in answers whatever it is sent, so until r124 no test and no script could say that the Thread's switch for Codex's fast mode
//! and Claude's ultracode sent `{"sessionId", "configId", "value": true}` with no `"type": "boolean"`, which both real adapters refuse. This
//! module is the stand-in that refuses what a real agent refuses, once, at the one place where the lines are built (`wire::request`, `notice`,
//! `reply` and `refuse`), and so for every method at once.
//!
//! WHAT IT IS NOT. It is compiled into test builds and the offscreen app only (`#[cfg(any(test, feature = "offscreen"))]` in `acp.rs`), and the
//! engine reaches it through `host` (`host::Strict`), which only a test and the scripted app tell, so the app that is shipped, and the headless server, hold none of it
//! and pay nothing but a look at an empty hook. It judges the lines that Cursio
//! says. What an agent says to Cursio is read by the engine as it is; the recorded conversations are held against the schema by a test
//! (`tests/strict_wires.rs`) and the deviations that are known are pinned there.
//!
//! THE PARTS. `walk` reads a schema (a small JSON Schema checker over `serde_json::Value`), `table` holds the two copies of the schema and says
//! which definition a method is checked against, `mode` says what a violation does (`CURSIO_ACP_STRICT=off|warn|fail`). The hooks below are
//! what the four builders call.

pub(crate) mod mode;
pub(crate) mod table;
pub(crate) mod walk;

use self::mode::Mode;
use self::table::{Kind, Verdict};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// The method of each request that an agent made and that is not answered yet, by its id as the agent wrote it: an answer is checked
    /// against the answer of that method. A thread is a conversation here (the engine runs on one), and the table is bounded.
    static HEARD: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// The most requests that are remembered at once.
const MOST_HEARD: usize = 512;

/// The engine heard a request of the agent: its answer is checked against the answer of this method.
pub(crate) fn heard(id: &Value, method: &str) {
    HEARD.with(|heard| {
        let mut heard = heard.borrow_mut();
        if heard.len() >= MOST_HEARD {
            heard.clear();
        }
        heard.insert(id.to_string(), method.to_string());
    });
}

/// The method of a request that was heard and is not forgotten, for the tests of the hooks.
#[cfg(test)]
pub(crate) fn heard_of(id: &Value) -> Option<String> {
    HEARD.with(|heard| heard.borrow().get(&id.to_string()).cloned())
}

fn judge(kind: Kind, method: &str, payload: &Value) {
    let mode = mode::mode();
    if mode != Mode::Off {
        mode::report(mode, table::kind_word(kind), method, &table::check(kind, method, payload));
    }
}

/// A request is built: `wire::request`.
pub(crate) fn on_request(method: &str, params: &Value) {
    judge(Kind::Request, method, params);
}

/// A notice is built: `wire::notice`.
pub(crate) fn on_notice(method: &str, params: &Value) {
    judge(Kind::Notification, method, params);
}

/// An answer to a request of the agent is built: `wire::reply`. It is checked against the answer of the method the agent asked; one whose
/// request was not heard here (a test that answers a request nobody made) is counted and judged by nothing.
pub(crate) fn on_reply(id: &Value, result: &Value) {
    let mode = mode::mode();
    if mode == Mode::Off {
        return;
    }
    match table::check_id(id) {
        Verdict::Invalid(why) => mode::report(mode, "answer", "(an answer)", &Verdict::Invalid(why)),
        _ => match HEARD.with(|heard| heard.borrow().get(&id.to_string()).cloned()) {
            Some(method) => judge(Kind::Response, &method, result),
            None => mode::unmatched(),
        },
    }
}

/// A refusal is built: `wire::refuse`.
pub(crate) fn on_refuse(id: &Value, code: i64, message: &str) {
    let mode = mode::mode();
    if mode == Mode::Off {
        return;
    }
    if let Verdict::Invalid(why) = table::check_id(id) {
        mode::report(mode, "refusal", "(a refusal)", &Verdict::Invalid(why));
    }
    mode::report(mode, "refusal", "(a refusal)", &table::check_error(code, message, None));
}

/// What `main` hands to the engine in the scripted app, and a test finds without being told (`host::Strict`): the hooks above, as one thing.
pub(crate) struct Checks;

pub(crate) static CHECKS: Checks = Checks;

impl crate::host::Strict for Checks {
    fn heard(&self, id: &Value, method: &str) {
        heard(id, method);
    }

    fn on_request(&self, method: &str, params: &Value) {
        on_request(method, params);
    }

    fn on_notice(&self, method: &str, params: &Value) {
        on_notice(method, params);
    }

    fn on_reply(&self, id: &Value, result: &Value) {
        on_reply(id, result);
    }

    fn on_refuse(&self, id: &Value, code: i64, message: &str) {
        on_refuse(id, code, message);
    }
}
