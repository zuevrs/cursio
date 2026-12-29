//! The names that a call is read by here are the names that were read in the open source of Codex (`vendors/fixtures/native_call.json`, with the commit they were read at), and the requests that the
//! relay refuses are the ones that were read to spend. The fixture and this code move together: a name that one gains and the other does not fails the test of the one that was left behind, so
//! that a change in what Codex offers is found when somebody reads it again, and by no polling.

use super::negotiate::REALTIME_OVERRIDES;
use super::wire::{self, Heard, Reason};
use crate::codex_bridge::live::SPENDING;
use serde_json::{json, Value};

const FIXTURE: &str = include_str!("../../../vendors/fixtures/native_call.json");

fn codex() -> Value {
    serde_json::from_str::<Value>(FIXTURE).expect("the fixture is JSON")["codex"].clone()
}

fn names(list: &Value) -> Vec<String> {
    list.as_array().expect("a list").iter().map(|name| name.as_str().expect("a name").to_string()).collect()
}

#[test]
fn the_requests_that_the_relay_refuses_are_the_requests_that_were_read_to_spend() {
    let codex = codex();
    let requests = codex["requests"].as_array().expect("a list");
    let mut spending: Vec<&str> = requests.iter().filter(|request| request["spends"] == true).map(|request| request["method"].as_str().expect("a method")).collect();
    let mut refused: Vec<&str> = SPENDING.to_vec();
    spending.sort_unstable();
    refused.sort_unstable();
    assert_eq!(refused, spending, "the relay refuses another set of requests than the ones that were read to spend");
    // All seven are of the family, and the three that the call here sends and reads are among them, by the names that it sends.
    let methods: Vec<String> = requests.iter().map(|request| request["method"].as_str().expect("a method").to_string()).collect();
    assert!(methods.iter().all(|method| method.starts_with("thread/realtime/")), "{methods:?}");
    for used in [wire::START, wire::STOP, wire::LIST_VOICES] {
        assert!(methods.iter().any(|method| method == used), "{used}");
    }
    assert_eq!(methods.len(), 7);
}

#[test]
fn the_names_that_a_call_is_read_by_are_the_names_that_were_read() {
    let codex = codex();
    assert_eq!(names(&codex["notifications"]), wire::NOTIFICATIONS);
    assert_eq!(names(&codex["start_keys"]), wire::START_KEYS);
    // Each reason that the server was read to give for closing a call has a reading of its own, in the order that it was read.
    let said: Vec<Reason> = names(&codex["closed_reasons"])
        .iter()
        .map(|reason| match wire::hear(&json!({"method": "thread/realtime/closed", "params": {"threadId": "t", "reason": reason}})) {
            Heard::Closed { reason, .. } => reason,
            other => panic!("{reason}: {other:?}"),
        })
        .collect();
    assert_eq!(said, [Reason::Requested, Reason::TransportClosed, Reason::Error, Reason::HistoryRecoveryRequired]);
}

#[test]
fn the_free_reads_and_the_settings_that_a_negotiation_looks_at_are_the_ones_that_were_read() {
    let codex = codex();
    assert_eq!(names(&codex["reads"]), [wire::ACCOUNT_READ, wire::CONFIG_READ, wire::REQUIREMENTS_READ]);
    assert_eq!(names(&codex["realtime_overrides"]), REALTIME_OVERRIDES);
}

#[test]
fn what_a_start_leaves_to_the_server_is_what_was_read_to_be_decided_there() {
    let codex = codex();
    let left: Vec<&str> = codex["left_to_the_server"].as_object().expect("a table").keys().map(String::as_str).collect();
    assert_eq!(left, wire::LEFT_TO_THE_SERVER);
    assert!(codex["left_to_the_server"]["includeStartupContext"].as_str().is_some_and(|said| said.contains("includes it")));
}

#[test]
fn the_call_names_no_transport_but_the_one_that_signs_in_with_the_persons_account() {
    // The fixture says which transport is the default and what it signs in with; the call here names the other one, always.
    let codex = codex();
    assert!(codex["transports"]["websocket"].as_str().is_some_and(|said| said.contains("API key")));
    assert!(codex["transports"]["webrtc"].as_str().is_some_and(|said| said.contains("sign-in")));
    let request = wire::start_request(1, "t", "s", "v=0 an offer").expect("a start");
    assert_eq!(request["params"]["transport"]["type"], "webrtc");
}
