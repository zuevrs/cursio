//! What the tests of Gemini CLI and of Grok against the engine share: a Thread as the window starts it (the card's own line, named as the card names it), a message of
//! the person's, how a turn is ended, and the state that the Thread was last told.

use super::*;
use crate::vendors::VendorId;
use crate::wire::AgentState;

/// A Thread of the agent whose card is `vendor`, as the window starts it: the card's own line for ACP, named as the card names it, in a folder that is there.
pub(super) fn thread_of(vendor: VendorId) -> Options {
    let spec = vendor.spec();
    let command = spec.default_acp_command.expect("a card that has a line for ACP").split_whitespace().map(str::to_string).collect();
    Options { command, name: Some(spec.display_name.to_string()), cwd: std::env::temp_dir(), ..chatty() }
}

/// A message of the person's, sent to the Thread.
pub(super) fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

/// The id of the prompt that was sent last: what its end is told by.
pub(super) fn last_prompt(talk: &Talk) -> u64 {
    talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64()).expect("a prompt was sent")
}

/// The agent says that the turn it was prompted with is over, for `reason`.
pub(super) fn ends_turn(talk: &mut Talk, reason: &str) {
    let id = last_prompt(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": reason}}));
}

/// The state that the Thread was told last: what the pane's dot shows.
pub(super) fn state_of(talk: &Talk) -> Option<AgentState> {
    talk.told.iter().rev().find_map(|told| told.state)
}
