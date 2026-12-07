//! What dsh's own modes and commands are over its SDK: the two modes that the Thread's Mode control drives, the commands that its `/` menu lists, the line that each is sent to the server as
//! (`session/query`), and the readers of what the server says of them.
//!
//! The ACP profile of dsh leaves all of this outside its wire: no mode, no list of commands, and a message that begins with `/` goes to the model as words. The SDK profile has them. Its pages say that
//! `session/prompt` queues a message and reads no command, that `session/query` takes a string or blocks and runs `/compact`, `/permission <preset>`, `/plan [off|message]` and `/goal ...` through the program's
//! own commands, that the server says `session.query.completed`, and that the events of a session include `command/run`, `command/done`, `plan/mode`, `permission/preset` and `goal/change`. That is ALL
//! that is known: nothing was run, and the pages give no field name for the line of a query, no shape for its answer or for its notice, and none for the payload of those events. Every reader below says what
//! it assumes and reads the likely names, takes nothing it cannot read as a fact, and says nothing of a payload that it cannot read; the real run that is owed corrects them, and each is in this file.
//!
//! What the Thread gets of it:
//! - A Mode control with the two modes that dsh's older ACP package offered, `agent` and `plan` (the card's rows are for these two: `plan` is a mode that only plans). `plan` is `/plan` and `agent` is `/plan off`. There is
//!   no ask mode and no mode that is a level of permission in dsh, so none is shown.
//! - The commands `compact`, `goal` and `permission` in the `/` menu, which the Thread then sends as the agent's own and no longer says are of dsh's screen. `plan` has the Mode control and is not listed twice.
//! - A message that begins with one of the three names goes to the server as a query. A message that has such a word further in, or pictures with it, goes as the message it is. A typed `/plan` is the window's own
//!   (it sets the Mode control and says what follows as a message), so it never needs a query of its own here.
//! - A goal that dsh says it works towards is the goal's line of the Thread, with no button: the pages name no word of `/goal` but its name, so nothing here offers to pause, resume or clear it.
//! - A permission preset that dsh says it is in is a note, once for each change; the pages list no preset, so there is no control for it.

use super::*;

/// The two modes of the session, by the ids that the Thread keeps them under.
pub(super) const AGENT: &str = "agent";
pub(super) const PLAN: &str = "plan";

/// The id of the option that holds the mode: the one that the Thread's Mode control and the card's rows are named by.
const MODE_ID: &str = "mode";

/// The most characters of what a command printed that is said as a note.
const MOST_WORDS: usize = 600;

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

/// What tells the Thread the options of the session (`config_option_update`): the mode, with the one it is in.
pub(super) fn options_update(plan: bool) -> Value {
    json!({"sessionUpdate": "config_option_update", "configOptions": [mode_option(plan)]})
}

/// The answer to a request to change an option, which ACP says holds the options as they are now.
pub(super) fn options_answer(plan: bool) -> Value {
    json!({"configOptions": [mode_option(plan)]})
}

/// What tells the Thread that the mode is another now (`current_mode_update`).
pub(super) fn mode_update(plan: bool) -> Value {
    json!({"sessionUpdate": "current_mode_update", "currentModeId": if plan { PLAN } else { AGENT }})
}

/// Whether a request to change an option names the mode, by the id that the option has.
pub(super) fn is_mode_option(id: &str) -> bool {
    id == MODE_ID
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

/// The preset that a `permission/preset` event says the session is in. ASSUMED: a word in `preset`, `name`, `id`, `value` or `mode`, kept to one line.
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

/// The goal that a `goal/change` event says the session works towards, as the update that the Thread's goal line reads (`goal_updated`); the goal is gone (`null`) where the payload says it was cleared. ASSUMED: the
/// payload is the goal or holds it as `goal`; its words are in `objective`, `goal`, `text`, `description`, `title` or `prompt`, its state in `status`, `state` or `phase` (`active`, `paused`, `blocked`, `complete`: the
/// phase that the server's own record of a change gives the goal). A change whose `operation` is `clear` leaves no goal, though the record still holds the goal that was cleared. A payload with no words of a goal
/// says nothing.
/// The goal is told as the agent's own state with NO action listed (`actions` is empty): the line is drawn and no button is, since no word of `/goal` but its name is known.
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
    Some(json!({"sessionUpdate": "goal_updated", "goal": {"id": id, "objective": cut(&objective, MOST_WORDS), "status": state, "actions": []}}))
}

/// How a command ended: done, with the words it printed where the payload has them, or failed, with the reason where it says one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ended {
    Done(Option<String>),
    Failed(String),
}

/// How a command ended, from what the server says of it (the answer to the query, `session.query.completed` or the event `command/done`). ASSUMED: a failure is an `error` (words, or an object with `message`), an
/// `ok` or `success` that is false, an `isError` that is true, or a `status` of `error` or `failed`; anything else is done.
pub(super) fn ended(data: &Value) -> Ended {
    let error = data.get("error").filter(|error| !error.is_null()).map(|error| error.as_str().map(str::to_string).or_else(|| text(error, "message").map(str::to_string)).unwrap_or_default());
    let flagged = data.get("ok").or_else(|| data.get("success")).and_then(Value::as_bool) == Some(false)
        || data.get("isError").and_then(Value::as_bool) == Some(true)
        || matches!(text(data, "status"), Some("error" | "failed" | "failure"));
    if error.is_some() || flagged {
        let why = error.map(|why| why.trim().to_string()).filter(|why| !why.is_empty()).or_else(|| words_of(data)).unwrap_or_default();
        return Ended::Failed(why);
    }
    Ended::Done(words_of(data))
}

/// The words that a command printed, where the payload has them: the payload itself where it is words, or a `message`, an `output` or a `text`.
pub(super) fn words_of(data: &Value) -> Option<String> {
    let words = data.as_str().or_else(|| ["message", "output", "text"].iter().find_map(|key| text(data, key)))?.trim();
    (!words.is_empty()).then(|| cut(words, MOST_WORDS))
}

/// Whether the words of a command that is done are said in the Thread: the commands that have no row of their own for what they did (`permission`, `goal`) say what the server printed; `compact` has its card of
/// compaction, and `plan` the Mode control.
pub(super) fn says_words(name: &str) -> bool {
    matches!(name, "permission" | "goal")
}
