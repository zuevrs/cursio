//! What an agent's answer to `initialize` says, read once into a `Said` (`vendors::session_actions`): the adapter projection of the Agent Client Protocol.
//!
//! The engine used to read the same answer into a dozen booleans of its own (`can_load`, `can_resume`, `can_embed`, `fork_method`, `steering`, `prompt_in_turn` ...) and tell a window a
//! few of them one event at a time. The words are read HERE, and the engine's booleans are what this makes of them (`Engine::initialized` keeps both and a test holds them to each
//! other), so that what a window, a spoken turn or an assistant is told is never read a second way.
//!
//! Three kinds of answer arrive through this one door and are not alike:
//! - an agent that speaks the protocol itself, or the adapter in front of it (Claude Code's, Codex's): its words are its own (`Route::Acp`);
//! - omp's RPC mode, which Cursio's bridge answers for from what was audited of omp's surface (`Route::OmpRpc`, `acp::omp_rpc`);
//! - another agent's own protocol behind a bridge of Cursio's (pi, the SDK of dsh): the bridge marks its answer with the version `rpc` or `sdk` (`Route::Bridge`).
//!
//! A native call is read from NOWHERE: no word of any answer is one. An audio block that the agent takes in a message is a file, a name in a list of methods is a name, and an agent's
//! brand is not a promise (`session_actions::voice`).

use super::wire;
use crate::vendors::session_actions::{Fork, Route, Said};
use crate::vendors::VendorSpec;
use serde_json::{json, Value};

/// Whether the agent says in its `initialize` answer that it takes a message into the turn that runs: `_meta.steering.supported` is true, at the top
/// of the answer and not in `agentCapabilities` (claude-agent-acp 0.99.0, `InitializeResponse._meta`). A word that is not the boolean is no.
pub(super) fn steering_said(result: &Value) -> bool {
    result.get("_meta").and_then(|meta| meta.get("steering")).and_then(|steering| steering.get("supported")).and_then(Value::as_bool).unwrap_or(false)
}

/// The route an answer came by, from what the engine was started with and what the answer marks itself as: the bridges of Cursio write `rpc` or `sdk` where an agent writes its version.
pub(super) fn route_of(result: &Value, omp_rpc: bool) -> Route {
    if omp_rpc {
        return Route::OmpRpc;
    }
    match result.pointer("/agentInfo/version").and_then(Value::as_str) {
        Some("rpc" | "sdk") => Route::Bridge,
        _ => Route::Acp,
    }
}

/// What the agent of `card` said in its answer `result` to `initialize`, in its start number `run`, reached by `route`. `link_loses_address` is what `dialect::link_keeps_address` says of
/// its command. The account it runs on is not in the answer: the engine puts it in (`Said::on_account`).
pub(crate) fn of_initialize(run: u32, result: &Value, card: Option<&VendorSpec>, route: Route, link_loses_address: bool) -> Said {
    let can = result.get("agentCapabilities").unwrap_or(&Value::Null);
    let sessions = can.get("sessionCapabilities");
    let prompts = can.get("promptCapabilities").unwrap_or(&Value::Null);
    let said_yes = |value: Option<&Value>| value.and_then(Value::as_bool).unwrap_or(false);
    let present = |value: Option<&Value>| value.is_some_and(|value| !value.is_null());
    let steering = steering_said(result);
    // Whether it takes a second prompt into the turn that runs: its card says where in this answer it says so (Droid and Devin do).
    let prompt_in_turn = card.and_then(|card| card.acp_quirks.prompt_in_turn_flag()).is_some_and(|flag| result.pointer(flag).and_then(Value::as_bool) == Some(true));
    // The WHOLE message goes into the turn by the steering request, where the card has it and the agent said it takes it, or by a second prompt. Over omp's RPC it is neither: its
    // follow-up carries words and nothing else.
    let has_request = card.is_some_and(|card| card.acp_quirks.steer_into_turn_request("s", &json!([{"type": "text", "text": "."}])).is_some());
    let whole_in_turn = route != Route::OmpRpc && (prompt_in_turn || steering && has_request);
    let mut said = Said {
        run,
        spoke: true,
        agent: card.map(|card| card.key.to_string()).unwrap_or_default(),
        route,
        load: said_yes(can.get("loadSession")),
        resume: present(sessions.and_then(|sessions| sessions.get("resume"))),
        fork: match wire::fork_method_of(can) {
            None => Fork::None,
            Some("unstable_forkSession") => Fork::Unstable,
            Some(_) => Fork::Session,
        },
        image: said_yes(prompts.get("image")),
        audio: said_yes(prompts.get("audio")),
        embedded: said_yes(prompts.get("embeddedContext")),
        link_loses_address,
        steering,
        prompt_in_turn,
        whole_in_turn,
        ..Said::default()
    };
    let info = result.get("agentInfo").unwrap_or(&Value::Null);
    said.named(info.get("title").or_else(|| info.get("name")).and_then(Value::as_str).unwrap_or_default(), info.get("version").and_then(Value::as_str).unwrap_or_default());
    said
}
