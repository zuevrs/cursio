//! What dsh's own modes and commands are over its SDK: the two modes that the Thread's Mode control drives, the commands that its `/` menu lists, the line that each is sent to the server as
//! (`session/query`), and the readers of what the server says of them.
//!
//! The ACP profile of dsh leaves all of this outside its wire: no mode, no list of commands, and a message that begins with `/` goes to the model as words. The SDK profile has them. Its pages say that
//! `session/prompt` queues a message and reads no command, that `session/query` runs `/compact`, `/permission <preset>`, `/plan [off|message]` and `/goal [objective|pause|resume|clear|edit objective]` through the
//! program's own commands, that the server says `session.query.completed`, and that the events of a session include `command/run`, `command/done`, `plan/mode`, `permission/preset` and `goal/change` (the last
//! with the operation that made the change and the goal whole after it, `phase` being `active`, `paused`, `blocked` or `complete`). Nothing was run: the names of those shapes are what the published types say
//! (`wire.rs`), a recorded session log of dsh shows `permission/preset` as `{preset}`, and every reader below still reads the likelier names of an older, guessed reading beside the documented ones, takes
//! nothing it cannot read as a fact, and says nothing of a payload that it cannot read.
//!
//! What the Thread gets of it:
//! - A Mode control with the two modes that dsh's older ACP package offered, `agent` and `plan` (the card's rows are for these two: `plan` is a mode that only plans). `plan` is `/plan` and `agent` is `/plan off`. There is
//!   no ask mode in dsh, so none is shown.
//! - A Permissions option beside it, with the presets that the card lists (`SDK_PRESETS`) and the one that dsh says it is in: a pick is `/permission <preset>`. dsh has no list of presets on the wire and no word for the
//!   one in effect before its first event, so no preset is marked until an event or a command says it is, and one that dsh says and the card does not list is a row named as dsh names it.
//! - The commands `compact`, `goal` and `permission` in the `/` menu, which the Thread then sends as the agent's own and no longer says are of dsh's screen. `plan` has the Mode control and is not listed twice.
//! - A message that begins with one of the three names goes to the server as a query. A message that has such a word further in, or pictures with it, goes as the message it is. A typed `/plan` is the window's own
//!   (it sets the Mode control and says what follows as a message), so it never needs a query of its own here. `/permission` with no preset is no command of the program's (the server reads it as words for the model),
//!   so the Thread says what the presets are instead of sending it.
//! - A goal that dsh says it works towards is the goal's line of the Thread, as the state of the session that an agent keeps: Pause, Resume and Clear are the buttons of it (`_session/goal`, which the answer to
//!   `initialize` names), and each is `/goal pause`, `/goal resume` or `/goal clear`. What the line shows comes from the server's own `goal/change`, never from the press.
//! - A permission preset that dsh says it is in is a note, once for each change, and the Permissions option shows it.

use super::*;
use crate::vendors::dsh::SDK_PRESETS;

/// The two modes of the session, by the ids that the Thread keeps them under.
pub(super) const AGENT: &str = "agent";
pub(super) const PLAN: &str = "plan";

/// The id of the option that holds the mode: the one that the Thread's Mode control and the card's rows are named by.
const MODE_ID: &str = "mode";

/// The id of the option that holds the permission preset.
const PERMISSION_ID: &str = "permission";

/// The most characters of what a command printed that is said as a note.
const MOST_WORDS: usize = 600;

/// The most characters of the reason that a refused command gives.
const MOST_REASON: usize = 300;

/// The commands that go to the server as a query when they are what a message begins with: the three that the menu lists. A name here is a command of the program's own, by its pages. `plan` is not among them:
/// it is the Mode control (`plan_line`), and the window's own `/plan` sets that and sends what follows it as a message, so a state of plan mode that only a typed line changed could not be told to the control.
const NAMES: [&str; 3] = ["compact", "goal", "permission"];

/// The option of the session that is its mode, with the one that it is in now: the words of the two modes are the ones that dsh's own ACP package said for them.
pub(super) fn mode_option(plan: bool) -> Value {
    json!({
        "id": MODE_ID,
        "name": "Mode",
        "category": "mode",
        "type": "select",
        "currentValue": if plan { PLAN } else { AGENT },
        "options": [
            {"value": AGENT, "name": "Agent", "description": "Default coding agent"},
            {"value": PLAN, "name": "Plan", "description": "Read-only planning mode"},
        ],
    })
}

/// The option of the session that is its permission preset: the presets that the card lists, and the one that dsh says it is in (none until it says one, for the wire has no word of it before its first event). A
/// preset that dsh says it is in and that the card does not list is a row too, named as dsh names it, so that the control shows what is true and a pick of it is `/permission` with dsh's own word.
pub(super) fn permission_option(current: Option<&str>) -> Value {
    let mut rows: Vec<Value> = SDK_PRESETS.iter().map(|(name, title, words)| json!({"value": name, "name": title, "description": words})).collect();
    if let Some(now) = current.filter(|now| !SDK_PRESETS.iter().any(|(name, _, _)| name == now)) {
        rows.push(json!({"value": now, "name": now, "description": "A permission preset of this dsh"}));
    }
    let mut option = json!({"id": PERMISSION_ID, "name": "Permissions", "category": "permission", "type": "select", "options": rows});
    if let Some(now) = current {
        option["currentValue"] = json!(now);
    }
    option
}

/// The options of the session, each with the one it is in now: the mode, and the permission preset.
fn options(plan: bool, preset: Option<&str>) -> Value {
    json!([mode_option(plan), permission_option(preset)])
}

/// What tells the Thread the options of the session (`config_option_update`).
pub(super) fn options_update(plan: bool, preset: Option<&str>) -> Value {
    json!({"sessionUpdate": "config_option_update", "configOptions": options(plan, preset)})
}

/// The answer to a request to change an option, which ACP says holds the options as they are now.
pub(super) fn options_answer(plan: bool, preset: Option<&str>) -> Value {
    json!({"configOptions": options(plan, preset)})
}

/// What tells the Thread that the mode is another now (`current_mode_update`).
pub(super) fn mode_update(plan: bool) -> Value {
    json!({"sessionUpdate": "current_mode_update", "currentModeId": if plan { PLAN } else { AGENT }})
}

/// Whether a request to change an option names the mode, by the id that the option has.
pub(super) fn is_mode_option(id: &str) -> bool {
    id == MODE_ID
}

/// Whether a request to change an option names the permission preset, by the id that the option has.
pub(super) fn is_permission_option(id: &str) -> bool {
    id == PERMISSION_ID
}

/// The preset that a request names, where it is a word that can stand in a line as it is: letters, digits, `-`, `_` and `.`, and no more than 80 of them, so that no value of an option can carry a second line or a
/// second command into the one that is sent.
pub(super) fn preset_named(value: &str) -> Option<&str> {
    let fits = !value.is_empty() && value.chars().count() <= 80 && value.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '_' | '.'));
    fits.then_some(value)
}

/// The line that puts the session in a permission preset: dsh's own `/permission <preset>`.
pub(super) fn permission_line(preset: &str) -> String {
    format!("/permission {preset}")
}

/// Whether a mode that a request names is `plan`; none where it is not one of the two.
pub(super) fn plan_named(mode: &str) -> Option<bool> {
    match mode {
        PLAN => Some(true),
        AGENT => Some(false),
        _ => None,
    }
}

/// The line that puts the session in a mode or takes it out: dsh's own `/plan` and `/plan off`.
pub(super) fn plan_line(plan: bool) -> &'static str {
    if plan { "/plan" } else { "/plan off" }
}

/// The commands that the `/` menu lists for dsh over its SDK, as ACP says them (`available_commands_update`). The words are the bridge's own, plain, and say no more than the names of the commands do: the pages
/// give nothing of what `/goal` or `/permission` take after their names, so the hints say only that something follows.
pub(super) fn commands_update() -> Value {
    json!({
        "sessionUpdate": "available_commands_update",
        "availableCommands": [
            {"name": "compact", "description": "Compact the conversation to free context", "input": {"hint": "[instructions]"}},
            {"name": "goal", "description": "Set a goal that dsh works towards over several turns", "input": {"hint": "[objective]"}},
            {"name": "permission", "description": "Choose a permission preset", "input": {"hint": "<preset>"}},
        ],
    })
}

/// A message that is a command of the program's: its name, and the line as it was typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Typed {
    pub(super) name: &'static str,
    pub(super) line: String,
}

/// The command that a message is, if it is one: ONE block of text that begins with `/` and one of the three names. A message with a picture or a file with it, one that has the name after other words, and a
/// word that only begins with the name (`/compaction`) are messages for the model.
pub(super) fn typed(blocks: &[Value]) -> Option<Typed> {
    let [block] = blocks else { return None };
    if text(block, "type") != Some("text") {
        return None;
    }
    let line = text(block, "text")?.trim_end();
    // The name follows the slash at once: `/ compact` is words.
    let word = line.strip_prefix('/')?.split(char::is_whitespace).next()?;
    let name = *NAMES.iter().find(|name| **name == word)?;
    Some(Typed { name, line: line.to_string() })
}

/// What a typed command says in place of being sent: `/permission` with no preset is no command of the program's (the server reads such a line as an ordinary message, which the model would take for words), so the
/// Thread says what the presets are and which one dsh is on. None for every other line.
pub(super) fn says_instead(typed: &Typed, preset: Option<&str>) -> Option<String> {
    if typed.name != "permission" || typed.line != "/permission" {
        return None;
    }
    let names = SDK_PRESETS.iter().map(|(name, _, _)| *name).collect::<Vec<_>>().join(", ");
    Some(match preset {
        Some(now) => tr_f!("dsh is on {preset}. Its presets: {names}", preset = now, names = names),
        None => tr_f!("Presets of dsh: {names}", names = names),
    })
}

/// The mode that a `plan/mode` event says the session is in: `Some(true)` for plan, `Some(false)` for the other, none where the payload says neither. ASSUMED: the pages name the kind and no field; a word
/// in `mode`, `to`, `next`, `state` or `status` (`plan`, `agent`, `on`, `off`...) or a flag in `enabled`, `on`, `active`, `planMode` or `plan` is read, and a payload that has neither is no word of the mode.
pub(super) fn plan_of_event(data: &Value) -> Option<bool> {
    if let Some(word) = ["mode", "to", "next", "state", "status"].iter().find_map(|key| text(data, key)) {
        return match word.trim().to_ascii_lowercase().as_str() {
            "plan" | "planning" | "on" | "enabled" | "active" => Some(true),
            "agent" | "default" | "normal" | "off" | "disabled" | "inactive" | "exited" | "none" => Some(false),
            _ => None,
        };
    }
    ["enabled", "on", "active", "planMode", "plan"].iter().find_map(|key| data.get(key).and_then(Value::as_bool))
}

/// The preset that a `permission/preset` event says the session is in: the word in `preset`, which is the field that a real session's log has. `name`, `id`, `value` and `mode` are read as well (ASSUMED, never seen), kept to one line.
pub(super) fn preset_of_event(data: &Value) -> Option<String> {
    let word = ["preset", "name", "id", "value", "mode"].iter().find_map(|key| text(data, key))?.split_whitespace().collect::<Vec<_>>().join(" ");
    (!word.is_empty()).then(|| cut(&word, 80))
}

/// The note for a preset, in the Thread's own words.
pub(super) fn preset_words(preset: &str) -> String {
    tr_f!("Permission preset: {preset}", preset = preset)
}

/// What a command that dsh did not take says in the Thread: the name, and why where the server said.
pub(super) fn refused_words(name: &str, why: &str) -> String {
    if why.is_empty() { tr_f!("dsh did not take /{name}", name = name) } else { tr_f!("dsh did not take /{name}: {why}", name = name, why = why) }
}

/// The actions of the goal's line that dsh takes, as the engine reads them (`_session/goal`): each is a form of `/goal` (`goal_line`).
pub(super) fn goal_actions() -> Value {
    json!(["pause", "resume", "clear"])
}

/// The line that a press on a button of the goal's line is: dsh's own `/goal pause`, `/goal resume` and `/goal clear`. None for an action that dsh has no form of.
pub(super) fn goal_line(action: &str) -> Option<&'static str> {
    match action {
        "pause" => Some("/goal pause"),
        "resume" => Some("/goal resume"),
        "clear" => Some("/goal clear"),
        _ => None,
    }
}

/// The goal that a `goal/change` event says the session works towards, as the update that the Thread's goal line reads (`goal_updated`); the goal is gone (`null`) where the payload says it was cleared. ASSUMED: the
/// payload is the goal or holds it as `goal`; its words are in `objective`, `goal`, `text`, `description`, `title` or `prompt`, its state in `status`, `state` or `phase` (`active`, `paused`, `blocked`, `complete`: the
/// phase that the server's own record of a change gives the goal). A change whose `operation` is `clear` leaves no goal, though the record still holds the goal that was cleared. A payload with no words of a goal
/// says nothing.
/// The goal is told as the agent's own state, with the actions that the line may offer (`goal_actions`): the line is drawn from what the server says, and a button asks the server (`goal_line`).
pub(super) fn goal_update(data: &Value) -> Option<Value> {
    let gone = || Some(json!({"sessionUpdate": "goal_updated", "goal": null}));
    if matches!(data.get("goal"), Some(Value::Null)) || data.get("cleared").and_then(Value::as_bool) == Some(true) || text(data, "operation") == Some("clear") {
        return gone();
    }
    let goal = data.get("goal").filter(|goal| goal.is_object()).unwrap_or(data);
    let state = ["status", "state", "phase"].iter().find_map(|key| text(goal, key)).map(|word| word.trim().to_ascii_lowercase()).unwrap_or_else(|| "active".to_string());
    if matches!(state.as_str(), "cleared" | "dropped" | "removed" | "cancelled" | "canceled" | "none" | "inactive") {
        return gone();
    }
    let state = match state.as_str() {
        "" | "running" | "pursuing" | "in_progress" | "in-progress" => "active".to_string(),
        "achieved" | "reached" | "complete" | "done" => "completed".to_string(),
        other => other.to_string(),
    };
    let objective = ["objective", "goal", "text", "description", "title", "prompt"].iter().find_map(|key| text(goal, key)).map(|words| words.split_whitespace().collect::<Vec<_>>().join(" "))?;
    if objective.is_empty() {
        return None;
    }
    let id = text(goal, "id").filter(|id| !id.is_empty()).unwrap_or("goal");
    Some(json!({"sessionUpdate": "goal_updated", "goal": {"id": id, "objective": cut(&objective, MOST_WORDS), "status": state, "actions": goal_actions()}}))
}

/// How a command ended: done, with the words it printed where the payload has them, or failed, with the reason where it says one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ended {
    Done(Option<String>),
    Failed(String),
}

/// How a command ended, from what the server says of it (the answer to the query, `session.query.completed` or the event `command/done`). The answer to a query for a command holds how it came out in
/// `execution.result`: a result of kind `error` is the refusal, with its words as the reason (the first line of them), and any other result is done, with its words. The notice that the activity of a command
/// is over says `finishReason` and `finalResponse`: a reason of `error` or `failed` is a failure, and the response is its words. Beside those, the likelier names of an older, guessed reading: a failure is an
/// `error` (words, or an object with `message`), an `ok` or `success` that is false, an `isError` that is true, or a `status` of `error` or `failed`; anything else is done.
pub(super) fn ended(data: &Value) -> Ended {
    if let Some(result) = data.pointer("/execution/result").filter(|result| result.is_object()) {
        let words = words_of(result);
        if text(result, "kind") == Some("error") {
            return Ended::Failed(words.map(|words| cut(words.lines().next().unwrap_or_default(), MOST_REASON)).unwrap_or_default());
        }
        return Ended::Done(words);
    }
    let error = data.get("error").filter(|error| !error.is_null()).map(|error| error.as_str().map(str::to_string).or_else(|| text(error, "message").map(str::to_string)).unwrap_or_default());
    let flagged = data.get("ok").or_else(|| data.get("success")).and_then(Value::as_bool) == Some(false)
        || data.get("isError").and_then(Value::as_bool) == Some(true)
        || matches!(text(data, "status"), Some("error" | "failed" | "failure"))
        || matches!(text(data, "finishReason"), Some("error" | "failed" | "failure"));
    if error.is_some() || flagged {
        let why = error.map(|why| why.trim().to_string()).filter(|why| !why.is_empty()).or_else(|| words_of(data)).unwrap_or_default();
        return Ended::Failed(why);
    }
    Ended::Done(words_of(data))
}

/// The id that the server gave to a command: `execution.commandId` in the answer to its query, and `commandId` in the notice that its activity is over (`session.query.completed`), which the pages say correlates the two.
/// A payload that has none says nothing, and the order of the queries is what tells which one an end is of.
pub(super) fn command_id(data: &Value) -> Option<String> {
    data.pointer("/execution/commandId").or_else(|| data.get("commandId")).and_then(Value::as_str).filter(|id| !id.is_empty()).map(str::to_string)
}

/// The words that a command printed, where the payload has them: the payload itself where it is words, or a `message`, an `output`, a `text` or a `finalResponse`.
pub(super) fn words_of(data: &Value) -> Option<String> {
    let words = data.as_str().or_else(|| ["message", "output", "text", "finalResponse"].iter().find_map(|key| text(data, key)))?.trim();
    (!words.is_empty()).then(|| cut(words, MOST_WORDS))
}

/// Whether the words of a command that is done are said in the Thread: the commands that have no row of their own for what they did (`permission`, `goal`) say what the server printed; `compact` has its card of
/// compaction, and `plan` the Mode control.
pub(super) fn says_words(name: &str) -> bool {
    matches!(name, "permission" | "goal")
}

/// The kinds of update by which the Thread is told what a typed command did, for the commands whose effect dsh says as an event of its own (`goal/change`, `permission/preset`) and not in the words of its answer: the goal's
/// line, and the options that hold the preset. The event may come after the answer to the command, so the answer names these kinds (`finish_query`) and the engine does not call it empty until they have had a moment to come
/// (`engine/late_state.rs`). A kind is named only where no other command's event makes it: a note is not (a change of any state has one), nor is the mode, which `plan/mode` tells as `current_mode_update`.
pub(super) fn effect_updates(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "goal" => Some(&["goal_updated"]),
        "permission" => Some(&["config_option_update"]),
        _ => None,
    }
}
