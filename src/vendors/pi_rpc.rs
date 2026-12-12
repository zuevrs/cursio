//! The road of a Thread of pi that Cursio drives itself, and the one a Thread takes unless a word picks the adapter: `pi --mode rpc` (`acp::pi_rpc`) in place of the adapter `pi-acp`. The road has a card of its own, which is the card of
//! pi with the words that the engine asks of a card to take a message into a turn that runs. Nothing else of pi's card changes: its sign-in, its sign-out, its files, its hooks and its
//! settings are the same on both roads, which is why this is a copy of `pi::SPEC` and not another card (`VendorId::Pi` still names it).
//!
//! The road is told from the line that starts the agent (`pi::is_rpc_line`), the one place that decides it: the engine asks `acp_vendor` for the card of its command, and a command
//! that is pi's own protocol gets this one.

use super::{ToolsDoor, VendorAcpQuirks, VendorSpec, pi};
use serde_json::{Value, json};

/// The request by which the engine takes a message into the turn that runs, as Claude Code's adapter takes it. The bridge says in `initialize` that it takes it
/// (`_meta.steering.supported`) and answers with what became of the message: `injected`, or `promptRequired` where nothing was at work after all.
pub const STEER_METHOD: &str = "_session/steering";

pub struct RpcQuirks;
pub static QUIRKS: RpcQuirks = RpcQuirks;

/// The word that tells the extension of pi that the Thread it runs in has an address for the tool that asks the person (`asks_env` gives it to the start), and the title of the one dialog by which the extension asks the
/// bridge where that address is and what its key is: the bridge answers it at once and shows nothing of it (`acp::pi_rpc`). Both are written in the extension too (`extensions/pi.ts`), and a test holds the three together.
pub const ASKS_ENV: &str = "CURSIO_PI_ASKS";
pub const DOOR_DIALOG: &str = "cursio:door";

/// pi's card as the road of `pi --mode rpc` sees it: the same card with the quirks below, and with the way that Cursio's tools reach pi on this road. The bridge takes the address of the Thread and hands it to the extension
/// of pi, which puts the tool that asks the person among pi's own (`ASKS_ENV`): pi has no question tool of its own, so the Thread's address lists Cursio's, the briefing of the first turn tells how to ask with it and a call of it is a
/// card of the Thread. The other tools of Cursio reach pi as they did, through the program that the extension starts (`CURSIO_TOOLS`), and the person's own programs go beside the address as they go to every agent that
/// starts programs. The card of pi itself is the adapter's, which takes no tool server at all, and says what it always did.
pub static SPEC: VendorSpec = VendorSpec { acp_quirks: &QUIRKS, tools_door: ToolsDoor::Http, lacks_question_tool: true, ..pi::SPEC };

/// What the start of `command` is given besides the rest, where the Thread has tools of Cursio's (`tools_word` is the level, `none` for no tools): the word that the extension of pi reads to put the tool that asks the person
/// among its own. Only the start of pi's own protocol is given it: the adapter's road has no address to put a question at.
pub fn asks_env(command: &[String], tools_word: &str) -> Option<(&'static str, &'static str)> {
    (tools_word != "none" && pi::is_rpc_line(command)).then_some((ASKS_ENV, "1"))
}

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
