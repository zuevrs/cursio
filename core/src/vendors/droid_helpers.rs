//! What Droid's `Task` tool says of a helper that goes on apart from the turn (the real wire is `traces/droid/droid_helper.jsonl`, Droid 1.25.0): the call begins as `pending` with the helper's kind, what it is for and what it was
//! sent to do in its input, is answered `in_progress` with `Running in background` while the helper works, and says the helper's report as the `completed` end of the same call, after the turn that began it has ended. No other
//! frame names the helper. So the card reads those two frames: a helper is at work from the answer that says it runs in the background, and it is over with its call (`Engine::helpers_of_call_over`); what neither says (a helper
//! whose report never came) is closed by the turns (`holds_helpers_by_turn`).

use super::reword::{Earlier, HelperFrame};
use crate::hooks::text;
use serde_json::Value;

/// The whole answer of a `Task` call whose helper goes on apart from it (SEEN on Droid 1.25.0).
const RUNNING_APART: &str = "Running in background";

/// The words that the frame of an answer says: its text blocks, as one text.
fn words_of(update: &Value) -> Option<String> {
    let blocks = update.get("content")?.as_array()?;
    let words: Vec<&str> = blocks.iter().filter_map(|block| block.get("content").unwrap_or(block).get("text").and_then(Value::as_str)).collect();
    (!words.is_empty()).then(|| words.join("\n"))
}

/// One word of what the call was given (its first frame's `rawInput`), where it says one.
fn said<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    input.get(key).and_then(Value::as_str).map(str::trim).filter(|words| !words.is_empty())
}

/// The answer that says a `Task` call runs its helper in the background, read as the helper at work: the roster has it running apart from the turn, and the card of the call stays open for as long as it does. The call's own input
/// must say that it asked for a helper (`subagent_type`), because the same words from any other call are not a helper's. The call's id is the helper's: the frame names no other, and the helper's own session is in an earlier
/// frame that says no state. A frame that says anything else, and every other frame, is left as it came.
pub(super) fn launched(update: &Value, earlier: Option<Earlier<'_>>) -> Option<HelperFrame> {
    if text(update, "sessionUpdate")? != "tool_call_update" || text(update, "status")? != "in_progress" {
        return None;
    }
    if words_of(update)?.trim() != RUNNING_APART {
        return None;
    }
    let call = text(update, "toolCallId")?;
    let input = earlier?.input?;
    let kind = said(input, "subagent_type")?;
    Some(HelperFrame::Launched {
        update: update.clone(),
        helper: call.to_string(),
        kind: Some(kind.to_string()),
        title: said(input, "description").map(str::to_string),
        task: said(input, "prompt").map(str::to_string),
    })
}

/// The end of a call that asked for a helper, which is the helper's end: `completed` carries the helper's report, `failed` says that it did not go well. The engine ends the helpers that the call launched and goes on with the frame as
/// it came, so that the card ends with the report. A call that launched none (the helper ran in the foreground, or the launch was never seen) changes nothing there.
pub(super) fn ended(update: &Value, earlier: Option<Earlier<'_>>) -> Option<HelperFrame> {
    if text(update, "sessionUpdate")? != "tool_call_update" {
        return None;
    }
    let ok = match text(update, "status")? {
        "completed" => true,
        "failed" => false,
        _ => return None,
    };
    said(earlier?.input?, "subagent_type")?;
    Some(HelperFrame::CallEnded { ok })
}
