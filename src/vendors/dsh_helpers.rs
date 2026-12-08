//! What dsh's ACP profile says of a helper, which is little (the real wire is `traces/dsh/dsh_first.jsonl`): the call `subagent` is answered at once with `started subagent NAME` while the helper goes on apart, `wait_agent`
//! says whether its wait ran out, and `list_agents` lists every agent with its state, one line each. No frame says that a helper is working or that it ended, and the notice that a helper settled, with the signals between it
//! and its parent, is in dsh's own log of the session and on the SDK route, never on this wire. So the card reads those three answers: a helper is at work from the answer of the call that launched it, it is over when a
//! list of the agents says that it is inactive or a wait on them ended and it was the only one at work (`Engine::helpers_heard`), and what none of them says is closed by the turns (`holds_helpers_by_turn`).

use super::reword::{Earlier, HelperFrame};
use crate::hooks::text;
use serde_json::{Value, json};

/// How the answer of the call that launches a helper begins: `started subagent NAME`.
const STARTED: &str = "started subagent ";

/// The titles that the card gives dsh's two calls about helpers (`DshQuirks::reword_call`), by which the frame of an answer is known to be theirs: that frame has no name of a tool.
pub(super) const WAITING: &str = "Waiting on subagents";
pub(super) const LISTING: &str = "Listing agents";

/// What the card makes of the answer of a wait that ended (`DshQuirks::result_without_marks`, which the engine applies before it asks for the frame of a helper): a helper finished.
pub(super) const WAIT_ENDED: &str = "A subagent finished";

/// The most lines of a list of the agents that are read: a list is a few lines, and what is longer is no list of this program's.
const MOST_LISTED: usize = 200;

/// The words that the frame of an answer says: its text blocks, as one text.
fn words_of(update: &Value) -> Option<String> {
    let blocks = update.get("content")?.as_array()?;
    let words: Vec<&str> = blocks.iter().filter_map(|block| block.get("content").unwrap_or(block).get("text").and_then(Value::as_str)).collect();
    (!words.is_empty()).then(|| words.join("\n"))
}

/// The completed answer of a call that asked for a helper, read as the call still at work: the helper runs on, and a card that said Done at its launch said it while the helper works. The call's own input must say
/// that it asked for one (a task of its own, the `prompt`), because the answer of any other call may begin with the same words. The name is the one that dsh says it gave the helper; what it is for and what it was sent to
/// do are the input's. An answer that says anything else (a helper that could not be made, a call that failed) and every other frame are left as they came.
pub(super) fn launched(update: &Value, earlier: Option<Earlier<'_>>) -> Option<HelperFrame> {
    if text(update, "sessionUpdate")? != "tool_call_update" || text(update, "status")? != "completed" {
        return None;
    }
    let input = earlier?.input?;
    let said = |key: &str| input.get(key).and_then(Value::as_str).map(str::trim).filter(|words| !words.is_empty());
    let task = said("prompt")?;
    let answer = words_of(update)?;
    let name = answer.trim().strip_prefix(STARTED)?.trim();
    if name.is_empty() || name.contains('\n') {
        return None;
    }
    let mut frame = update.as_object()?.clone();
    frame.insert("status".into(), json!("in_progress"));
    frame.remove("content");
    Some(HelperFrame::Launched { update: Value::Object(frame), helper: name.to_string(), kind: None, title: said("description").map(str::to_string), task: Some(task.to_string()) })
}

/// The answer of `list_agents`, which says of each agent `NAME [STATE] - WHAT IT IS` (the lead is in the list, as `running`), and the answer of a wait that ended, which says that a helper finished and not which: what they
/// say of the helpers (`HelperFrame::Heard`). A line that is none of that shape and a state that is neither `running` nor `inactive` are left out, and so is any other call.
pub(super) fn heard(update: &Value, earlier: Option<Earlier<'_>>) -> Option<HelperFrame> {
    if text(update, "sessionUpdate")? != "tool_call_update" || text(update, "status")? != "completed" {
        return None;
    }
    let words = words_of(update)?;
    match earlier?.title.trim() {
        LISTING => listed(&words),
        WAITING if words.trim() == WAIT_ENDED => Some(HelperFrame::Heard { at_work: Vec::new(), over: Vec::new(), one_over: true }),
        _ => None,
    }
}

/// The names that a list of the agents gives to the ones that run and to the ones that are inactive (the helper that settled, which dsh keeps to be spoken to).
fn listed(words: &str) -> Option<HelperFrame> {
    let (mut at_work, mut over) = (Vec::new(), Vec::new());
    for line in words.lines().take(MOST_LISTED) {
        let Some((name, rest)) = line.split_once(" [") else { continue };
        let Some((state, _)) = rest.split_once(']') else { continue };
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        match state.trim() {
            "running" => at_work.push(name.to_string()),
            "inactive" => over.push(name.to_string()),
            _ => {}
        }
    }
    (!at_work.is_empty() || !over.is_empty()).then_some(HelperFrame::Heard { at_work, over, one_over: false })
}
