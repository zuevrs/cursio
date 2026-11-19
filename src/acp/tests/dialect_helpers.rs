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

/// Whether the Thread was told that it is ready.
pub(super) fn ready(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. }))
}

/// The values of the choices of a setting, in the order the agent listed them.
pub(super) fn values(setting: &chat::Setting) -> Vec<&str> {
    setting.choices.iter().map(|choice| choice.value.as_str()).collect()
}

/// The setting of `id` among those that were told.
pub(super) fn setting<'a>(items: &'a [chat::Setting], id: &str) -> &'a chat::Setting {
    items.iter().find(|item| item.id == id).unwrap_or_else(|| panic!("no setting {id} in {items:?}"))
}

/// The ids of the settings that were told, in order of name, for a list that does not depend on the order the agent gave them in.
pub(super) fn ids(items: &[chat::Setting]) -> Vec<&str> {
    let mut ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
    ids.sort_unstable();
    ids
}

/// The lines of a window's log that end a turn, as `ChatLog::describe` words them.
pub(super) fn footers(log: &chat::ChatLog) -> Vec<String> {
    log.describe().into_iter().filter(|line| line.starts_with("footer")).collect()
}

/// What the agent was sent from `from` on, by method, where an answer has none.
pub(super) fn methods_since(talk: &Talk, from: usize) -> Vec<String> {
    talk.sent[from..].iter().map(|line| line["method"].as_str().unwrap_or("(answer)").to_string()).collect()
}
