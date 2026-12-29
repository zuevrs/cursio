//! What each agent that attended actions are offered to can take, read from the starts that were recorded of the real ones (`src/acp/tests/wires`) and from stand-ins
//! that say less. Nothing here starts an agent.

use super::super::{Attended, Origin};
use super::super::capabilities::{OFFERED_TO, discover};
use crate::vendors::VendorId;
use crate::vendors::thread_caps::tests::start_of;
use serde_json::{Value, json};

const WIRES: [(VendorId, &str); 3] = [
    (VendorId::Claude, "core/src/acp/tests/wires/claude-0.99.0-handshake.jsonl"),
    (VendorId::Codex, "core/src/acp/tests/wires/codex-2.3.0-handshake.jsonl"),
    (VendorId::Omp, "core/src/acp/tests/wires/omp-18.13.3-acp-handshake.jsonl"),
];

pub(super) fn recorded(id: VendorId) -> Value {
    let file = WIRES.iter().find(|(own, _)| *own == id).map(|(_, file)| *file).expect("a recorded start");
    let (init, _) = start_of(file);
    assert!(!init.is_null(), "{file} holds an answer to initialize");
    init
}

#[test]
fn the_three_agents_are_the_ones_whose_starts_are_recorded() {
    assert_eq!(OFFERED_TO.len(), WIRES.len());
    for (id, _) in WIRES {
        assert!(OFFERED_TO.contains(&id), "{}", id.spec().display_name);
    }
}

#[test]
fn what_each_recorded_agent_says_it_takes_is_what_is_read() {
    // (images, http, sse, steering), each as the recorded answer to `initialize` has it.
    let facts = [(VendorId::Claude, (true, true, true, true)), (VendorId::Codex, (true, true, false, true)), (VendorId::Omp, (true, true, true, true))];
    for (id, (images, http, sse, steering)) in facts {
        let caps = discover(id, &recorded(id)).expect("an agent that is offered the tools");
        assert_eq!(caps.agent, id.spec().key);
        assert_eq!((caps.images, caps.http, caps.sse, caps.steering), (images, http, sse, steering), "{}", id.spec().display_name);
        assert!(["stdio", "http"].contains(&caps.door), "{}: {}", id.spec().display_name, caps.door);
        assert!(caps.gaps().is_empty(), "{}: {:?}", id.spec().display_name, caps.gaps());
        assert_eq!(caps.to_json()["gaps"], json!([]));
    }
}

#[test]
fn an_agent_that_says_less_is_read_as_taking_less() {
    for id in OFFERED_TO {
        let mut start = recorded(id);
        start["agentCapabilities"]["promptCapabilities"]["image"] = json!(false);
        start["_meta"] = json!({});
        let caps = discover(id, &start).expect("offered");
        assert_eq!((caps.images, caps.steering), (false, false), "{}", id.spec().display_name);
        assert_eq!(caps.gaps(), ["images", "steering"]);
        assert_eq!(caps.lacks(true), ["images"]);
        assert!(caps.lacks(false).is_empty(), "a request that wants no picture lacks nothing");
    }
}

#[test]
fn an_agent_that_has_said_nothing_is_read_as_taking_nothing() {
    for id in OFFERED_TO {
        let caps = discover(id, &Value::Null).expect("offered");
        assert_eq!((caps.images, caps.http, caps.sse, caps.steering), (false, false, false, false), "{}", id.spec().display_name);
    }
}

#[test]
fn window_control_binds_every_known_agent_and_refuses_invalid_names() {
    let attended = Attended::new();
    // Window control now accepts every registered agent, including those without a recorded start.
    for &id in crate::vendors::all() {
        let key = id.spec().key;
        let caps = attended.bind("thread", key, &json!({}), Origin::Person).expect("known agent");
        assert_eq!(caps.agent, key);
    }
    for name in ["unknown-agent", "", "   ", "codex/invalid"] {
        let error = attended.bind("unbound", name, &json!({}), Origin::Person).expect_err("invalid agent");
        assert!(!error.trim().is_empty(), "{name:?}");
        assert!(attended.capabilities("unbound").is_none(), "{name:?}");
    }
}
