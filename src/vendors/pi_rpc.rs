//! The road of a Thread of pi that Cursio drives itself, and the one a Thread takes unless a word picks the adapter: `pi --mode rpc` (`acp::pi_rpc`) in place of the adapter `pi-acp`. The road has a card of its own, which is the card of
//! pi with the words that the engine asks of a card to take a message into a turn that runs. Nothing else of pi's card changes: its sign-in, its sign-out, its files, its hooks and its
//! settings are the same on both roads, which is why this is a copy of `pi::SPEC` and not another card (`VendorId::Pi` still names it).
//!
//! The road is told from the line that starts the agent (`pi::is_rpc_line`), the one place that decides it: the engine asks `acp_vendor` for the card of its command, and a command
//! that is pi's own protocol gets this one.

use super::{VendorAcpQuirks, VendorSpec, pi};
use serde_json::{Value, json};

/// The request by which the engine takes a message into the turn that runs, as Claude Code's adapter takes it. The bridge says in `initialize` that it takes it
/// (`_meta.steering.supported`) and answers with what became of the message: `injected`, or `promptRequired` where nothing was at work after all.
pub const STEER_METHOD: &str = "_session/steering";

pub struct RpcQuirks;
pub static QUIRKS: RpcQuirks = RpcQuirks;

/// pi's card as the road of `pi --mode rpc` sees it: the same card with the quirks below.
pub const SPEC: VendorSpec = VendorSpec { acp_quirks: &QUIRKS, ..pi::SPEC };

impl VendorAcpQuirks for RpcQuirks {
    /// A message that is sent now goes into the turn that runs: `steer` of pi's own protocol delivers it after the tool that is at work, before the next call of the model. The request carries
    /// the blocks that a prompt would, and says what to do where the turn has just ended (`promptRequired`: the message is the next prompt, no fault and no note).
    fn steer_into_turn_request(&self, session_id: &str, prompt: &Value) -> Option<(&'static str, Value)> {
        if session_id.trim().is_empty() || prompt.as_array().is_none_or(|blocks| blocks.is_empty()) {
            return None;
        }
        Some((STEER_METHOD, json!({"sessionId": session_id, "prompt": prompt, "_meta": {"steering": {"idleBehavior": "promptRequired"}}})))
    }
}
