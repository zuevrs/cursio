//! How the fire of a task that an agent's own schedule runs (`/loop`) is read, for the two cards of the one program that tells it: Grok Build's, and Cursor Agent's, whose updated program is Grok's
//! (`cursor/kind.rs`). It is one place so that the two cards cannot read a fire in two ways. SEEN on Grok Build 1.0.89 (`/loop 1m say ok`, the real wire, `traces/grok/grok_loop.jsonl`): the program tells
//! each fire with a notice, spawns the helper that runs it right after, and tells the task's own prompt as the words of the person (`<system-reminder>` and the name of the task). What Cursor Agent says
//! for a fire of its own `/loop` was not recorded: its card reads it as Grok's does, and a real run of it is owed.

use super::VendorRpcAction;
use crate::hooks::text;
use serde_json::Value;

/// The method of the notices that the program tells about a session (the start and the end of a helper, the end of a turn).
const NOTICE_METHOD: &str = "_x.ai/session_notification";

/// The name under which the program tells that a task of its own schedule fired: a NOTICE, as the real wire of `/loop 1m say ok` (1.0.89) showed it, right before the helper that the fire runs is spawned.
const FIRE_METHOD: &str = "_x.ai/scheduled_task_fired";

/// The longest account of how often a scheduled task runs that the note repeats: the agent says a few words (`1 minute`, `5 minutes`, `day at 9am`).
const MOST_OFTEN: usize = 40;

/// How the `description` of the helper that a fire of the schedule runs begins: `loop: `, then the first words of the task and how often it runs (as the same wire showed it).
const LOOP_WORDS: &str = "loop: ";

/// A fire of the schedule as the engine keeps it: the session that it was told on, which tells the engine that the helper that comes next is the loop's own turn (`is_turn`). `None` for any other method, for a
/// request of that name (a fire has nobody to answer it), and where the notice does not carry the update that names it (`sessionUpdate` is `scheduled_task_fired`) or has no session to keep it for: a fire
/// of any other shape is not guessed at.
pub(super) fn fired(method: &str, id: Option<&Value>, params: &Value) -> Option<VendorRpcAction> {
    if id.is_some() || method != FIRE_METHOD {
        return None;
    }
    if params.pointer("/update/sessionUpdate").and_then(Value::as_str) != Some("scheduled_task_fired") {
        return None;
    }
    Some(VendorRpcAction::TaskFired { session: text(params, "sessionId")?.to_string() })
}

/// The end of a turn as the program says it in a notice of its own: SEEN on Grok Build 1.0.89 (`traces/grok/grok_loop_fire.jsonl`: the parent's turn that a helper's end began, with its words under a prompt named
/// `subagent-completed-` and the helper's id and no `session/prompt` open, ends with `response_completed` and then `turn_completed` {prompt_id, stop_reason: `end_turn`, usage}), told on the session of the turn:
/// a helper's own turn is told the same way on the helper's session. `None` for any other method, for a request of that name, for a notice of another kind and for one that names no session. A word of
/// `stop_reason` that is not text is read as `end_turn`.
pub(super) fn turn_over(method: &str, id: Option<&Value>, params: &Value) -> Option<VendorRpcAction> {
    if id.is_some() || method != NOTICE_METHOD {
        return None;
    }
    let update = params.get("update")?;
    if text(update, "sessionUpdate") != Some("turn_completed") {
        return None;
    }
    let session = text(params, "sessionId")?;
    let reason = text(update, "stop_reason").unwrap_or("end_turn");
    Some(VendorRpcAction::OwnTurnOver { session: session.to_string(), reason: reason.to_string() })
}

/// The fire of a scheduled task, as `/loop` makes it: the words begin with `<system-reminder>` and its first line names the task and how often it runs (`Scheduled task ID (every 1 minute). Earlier iterations, if
/// any, appear above.`, SEEN at 609 and 801 characters). The note says that it ran, with the agent's own words for how often when the line has them in brackets after `every`. A `<system-reminder>` that names no
/// scheduled task is no fire, and neither is any other text.
pub(super) fn note(words: &str) -> Option<String> {
    let first = words.trim_start().strip_prefix("<system-reminder>")?.trim_start().lines().next()?;
    if !first.starts_with("Scheduled task") {
        return None;
    }
    let often = first
        .split_once("(every ")
        .and_then(|(_, after)| after.split_once(')'))
        .map(|(often, _)| often.trim())
        .filter(|often| !often.is_empty() && often.len() <= MOST_OFTEN && often.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, ' ' | ',' | '-' | '.')));
    Some(match often {
        Some(often) => format!("Scheduled task ran (every {often})"),
        None => "Scheduled task ran".to_string(),
    })
}

/// Whether a helper is the one that a fire runs: SEEN on 1.0.89 (the real wire of `/loop 1m say ok`), each fire of the schedule runs in a helper of its own, told by `subagent_spawned` right after the fire with a
/// `description` that begins `loop: ` and goes on with the first words of the task and how often it runs (`loop: Say ok. ... (every 1 minute)`). That helper is the loop's turn and no work of the person's, so the
/// Thread draws no helper for it. The words are exactly `loop: ` at the start, with the case and the space as they were seen; words that only look like them are an ordinary helper's.
pub(super) fn is_turn(description: &str) -> bool {
    description.starts_with(LOOP_WORDS)
}
