//! The adapter of the program: one, shared, refusing until a core is connected. This is the only test that touches it, so that nothing else sees what it connects.

use super::super::mcp::{self, Host};
use super::super::{Origin, bind, connect, counts, handle, unbind};
use super::kit::{initialize, said};
use serde_json::{Value, json};

#[test]
fn the_adapter_of_the_program_refuses_until_a_core_is_connected_and_then_answers() {
    let thread = "program-thread";
    let ask = json!({ "v": 1, "op": "preview", "thread": thread, "lease": "l", "window": "w", "generation": "g" });
    let code = |answer: &Value| answer["evidence"]["code"].as_str().unwrap_or("").to_string();

    // Nothing is bound and nothing is connected.
    let said_first = handle(&ask);
    assert_eq!((said_first["ok"].clone(), code(&said_first)), (json!(false), "unbound".to_string()));

    // A Thread is bound, and there is still no core: no window is lent.
    let bound = bind(thread, "claude", &initialize(false), Origin::Person).expect("a Claude Code Thread is bound");
    assert_eq!((bound.agent, bound.images), ("claude", false));
    assert_eq!(code(&handle(&ask)), "unwired");

    // A core is connected, and the same ask is answered.
    connect(|_: &Value| {
        json!({ "ok": true, "reason": "the window", "tree": { "window": "w", "generation": "g", "frame": "f1", "root": { "id": "r", "role": "window", "name": "Synthetic" } } })
    });
    let answer = handle(&ask);
    assert_eq!((answer["ok"].clone(), answer["tree"]["frame"].as_str()), (json!(true), Some("f1")), "{answer}");

    // The tool of the MCP server goes through the same adapter, with the host's keys.
    let host = Host { thread: thread.into(), lease: "l".into(), window: Some("w".into()), generation: "g".into() };
    let (through_the_tool, was_error) = said(&mcp::call(&host, &json!({ "op": "preview" })));
    assert_eq!((through_the_tool["ok"].clone(), was_error), (json!(true), false));

    // The Thread ends.
    unbind(thread);
    assert_eq!(code(&handle(&ask)), "unbound");
    let counted = counts();
    assert!(counted.requests >= 5 && counted.frames >= 2 && counted.refused >= 3, "{counted:?}");
}
