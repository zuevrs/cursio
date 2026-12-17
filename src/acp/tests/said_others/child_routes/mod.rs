//! OpenCode, Hermes and dsh in a Thread, from the first message to the recovery: the places where what the Thread holds and what the agent holds can part. `said_others` holds each start of the
//! three to what the view of a session says and to the frames that a key sends; `settings_parity` holds their lists to what a Thread lets a person set; `steer_opencode`, `asleep_opencode`,
//! the helper files and `dsh_sdk_wired` hold what is particular to one. What is here is what those do not reach: a program that comes back as another build, the chips when two answers cross, two
//! questions that wait for leave in two sessions, and what the program of one account leaves behind, a helper and a question, when the agent is begun again on another.
//! Recordings and stand-ins only: no agent is started, no account is read and nothing that costs is sent. What each test takes from a recording and what it makes up is said over it.

use super::*;

mod account;
mod asks;
mod build;
mod picks;

/// The three offers of a permission as OpenCode's adapter words them: the id of each, its name and its kind. No ask of OpenCode was recorded; these are read from its adapter.
const OPENCODE_OFFERS: [(&str, &str, &str); 3] =
    [("once", "Allow once", "allow_once"), ("always", "Always allow", "allow_always"), ("reject", "Reject", "reject_once")];

/// The request for leave that an agent makes for the call `call` of the session `session`.
fn asks_leave(id: u64, session: &str, call: &str, options: &[(&str, &str, &str)]) -> Value {
    let mut ask = permission_request(id, call, options);
    ask["params"]["sessionId"] = json!(session);
    ask
}

/// What the agent was answered to its request `id`, each answer that was sent.
fn answers_to(talk: &Talk, id: u64) -> Vec<Value> {
    talk.sent.iter().filter(|sent| sent["id"] == id && sent.get("method").is_none()).map(|sent| sent["result"].clone()).collect()
}

fn selected(option: &str) -> Value {
    json!({"outcome": {"outcome": "selected", "optionId": option}})
}

fn cancelled() -> Value {
    json!({"outcome": {"outcome": "cancelled"}})
}
